//! What is heard. Here are the voices of the story and of people in the streets,
//! and how loud everything is.

mod around;

use std::num::{NonZeroU16, NonZeroU32};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use bevy::audio::{
    AddAudioSource, AudioPlayer, AudioSink, AudioSinkPlayback, ChannelCount, Decodable,
    PlaybackSettings, Sample, SampleRate, Source, Volume,
};
use bevy::prelude::*;
use bevy::window::AppLifecycle;
use content::Voice;
use package::{Files, sound::Sound};
use sim::town::Town;

use crate::play::Play;
use crate::story::Stage;
use crate::{Games, World, saves};

/// The recordings that come with the game.
pub fn shipped() -> &'static Files {
    static VOICES: OnceLock<Files> = OnceLock::new();
    VOICES.get_or_init(|| {
        let all: &[(&str, &[u8])] = &include!(concat!(env!("OUT_DIR"), "/shipped.rs"));
        let file = |(name, bytes): &(&str, &[u8])| (name.to_string(), Arc::from(*bytes));
        all.iter().map(file).collect()
    })
}

/// The sounds of the games that come with the program, for any creator to use.
pub fn own() -> Vec<content::Sound> {
    let mut all: Vec<content::Sound> = Vec::new();
    for sound in crate::games().into_iter().flat_map(|a| a.sounds) {
        if all.iter().all(|s| s.file != sound.file) {
            all.push(sound);
        }
    }
    all
}

/// A recording, ready to be heard.
#[derive(Asset, TypePath)]
pub struct Recording(Arc<[u8]>);

/// The recording while it is heard. One that cannot be read is silent.
pub struct Heard(Option<Sound>);

impl Iterator for Heard {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        Some(f32::from(self.0.as_mut()?.next()?) / 32_768.0)
    }
}

impl Source for Heard {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        let channels = self.0.as_ref().map(|s| s.channels.into());
        channels
            .and_then(NonZeroU16::new)
            .unwrap_or(NonZeroU16::MIN)
    }

    fn sample_rate(&self) -> SampleRate {
        const PLAIN: SampleRate = NonZeroU32::new(24_000).unwrap();
        let rate = self.0.as_ref().map(|s| s.rate);
        rate.and_then(NonZeroU32::new).unwrap_or(PLAIN)
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

impl Decodable for Recording {
    type Decoder = Heard;

    fn decoder(&self) -> Heard {
        let sound = Sound::read(&self.0);
        Heard(sound.map_err(|e| error!("SOUND unreadable: {e}")).ok())
    }
}

/// On whatever speaks. There is one voice at a time.
#[derive(Component)]
pub struct Speaks;

/// Silences whoever speaks, and lets this be heard. The Studio calls this too.
pub fn say(
    commands: &mut Commands,
    speaking: &Query<Entity, With<Speaks>>,
    recordings: &mut Assets<Recording>,
    voice: Option<Arc<[u8]>>,
    volume: f32,
) {
    for old in speaking {
        commands.entity(old).despawn();
    }
    if let Some(bytes) = voice {
        let how = PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume));
        commands.spawn((Speaks, AudioPlayer(recordings.add(Recording(bytes))), how));
    }
}

/// Lets a window play recordings.
pub fn player(app: &mut App) {
    app.add_audio_source::<Recording>();
}

/// How loud something is. The player's choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    #[default]
    Loud,
    Quiet,
    Off,
}

impl Level {
    const ALL: [Self; 3] = [Self::Loud, Self::Quiet, Self::Off];

    pub fn name(self) -> &'static str {
        match self {
            Self::Loud => "loud",
            Self::Quiet => "quiet",
            Self::Off => "off",
        }
    }

    fn volume(self) -> f32 {
        match self {
            Self::Loud => 1.0,
            Self::Quiet => 0.35,
            Self::Off => 0.0,
        }
    }

    fn next(self) -> Self {
        let now = Self::ALL.iter().position(|v| *v == self).unwrap_or(0);
        Self::ALL[(now + 1) % Self::ALL.len()]
    }
}

/// What the player can turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dial {
    /// On or off.
    All,
    Music,
    Effects,
    Voices,
}

/// Kept for all games.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Levels {
    pub on: bool,
    pub music: Level,
    pub effects: Level,
    pub voices: Level,
}

impl Default for Levels {
    fn default() -> Self {
        let [music, effects, voices] = Default::default();
        Self {
            on: true,
            music,
            effects,
            voices,
        }
    }
}

/// Where the choice is kept.
const KEPT: &str = "sound";

impl Levels {
    fn of(self, dial: Dial) -> f32 {
        let level = match dial {
            Dial::All => Level::Loud,
            Dial::Music => self.music,
            Dial::Effects => self.effects,
            Dial::Voices => self.voices,
        };
        if self.on { level.volume() } else { 0.0 }
    }

    fn turn(&mut self, dial: Dial) {
        let level = match dial {
            Dial::All => {
                self.on = !self.on;
                return;
            }
            Dial::Music => &mut self.music,
            Dial::Effects => &mut self.effects,
            Dial::Voices => &mut self.voices,
        };
        *level = level.next();
        // Whoever turns one of them up wants to hear it.
        self.on = true;
    }

    fn written(self) -> String {
        let all = [self.music, self.effects, self.voices].map(Level::name);
        let on = if self.on { "on" } else { "mute" };
        format!("{on} {}", all.join(" "))
    }

    fn read(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        let on = words.next()? != "mute";
        let mut next = || {
            let name = words.next()?;
            Level::ALL.into_iter().find(|l| l.name() == name)
        };
        Some(Self {
            on,
            music: next()?,
            effects: next()?,
            voices: next()?,
        })
    }

    fn kept() -> Self {
        let text = saves::store::read(KEPT);
        text.and_then(|t| Self::read(&t)).unwrap_or_default()
    }
}

/// What there is to say at the moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Now {
    Page(usize, usize),
    Chapter(usize),
    /// Someone in the streets, at this tap of the player's.
    Street(usize),
}

fn now<'a>(play: &'a Play, town: &'a Town) -> Option<(Now, Option<&'a Voice>)> {
    let a = &town.rules().adventure;
    match play.stage() {
        Some(Stage::Scene { scene, page }) => {
            let of = a.scenes.get(scene).and_then(|s| s.pages.get(page))?;
            Some((Now::Page(scene, page), of.voice.as_ref()))
        }
        Some(Stage::Chapter(i)) => Some((Now::Chapter(i), a.chapters.get(i)?.voice.as_ref())),
        Some(_) => None,
        None => {
            let heard = play.heard.as_ref()?;
            Some((Now::Street(heard.tap), heard.voice.as_ref()))
        }
    }
}

/// Voices come with the game being played, or were kept from it, or are the
/// game's own.
fn found(games: &Games, file: &str) -> Option<Arc<[u8]>> {
    let of = games.all.get(games.now)?;
    let own = of.files.get(file).or_else(|| shipped().get(file)).cloned();
    own.or_else(|| Some(saves::file(file)?.into()))
}

fn speak(
    mut commands: Commands,
    (world, play, games): (Res<World>, Res<Play>, Res<Games>),
    levels: Res<Levels>,
    speaking: Query<Entity, With<Speaks>>,
    mut recordings: ResMut<Assets<Recording>>,
    mut last: Local<Option<(usize, Now)>>,
) {
    let Some(town) = world.town() else { return };
    let new = now(&play, town);
    let what = new.map(|n| (games.now, n.0));
    if what == *last {
        return;
    }
    let before = std::mem::replace(&mut *last, what);
    // People in the streets finish what they say.
    if what.is_none() && matches!(before, Some((_, Now::Street(_)))) {
        return;
    }
    let voice = new
        .and_then(|n| n.1)
        .filter(|_| levels.of(Dial::Voices) > 0.0);
    let bytes = voice.and_then(|v| found(&games, &v.file));
    say(
        &mut commands,
        &speaking,
        &mut recordings,
        bytes,
        levels.of(Dial::Voices),
    );
}

/// The player chose how loud something is. That holds for whoever speaks now, too.
fn choose(
    mut commands: Commands,
    mut play: ResMut<Play>,
    mut levels: ResMut<Levels>,
    mut speaking: Query<(Entity, &mut AudioSink), With<Speaks>>,
) {
    let Some(dial) = play.dial.take() else { return };
    levels.turn(dial);
    for (who, mut sink) in &mut speaking {
        match levels.of(Dial::Voices) {
            0.0 => commands.entity(who).despawn(),
            volume => sink.set_volume(Volume::Linear(volume)),
        }
    }
    if let Err(problem) = saves::store::write(KEPT, &levels.written()) {
        error!("the choice of sound is not kept: {problem}");
    }
}

/// Nothing is heard from a phone that shows something else.
fn hush(mut life: MessageReader<AppLifecycle>, all: Query<&AudioSink>) {
    for change in life.read() {
        for sink in &all {
            match change {
                AppLifecycle::WillSuspend | AppLifecycle::Suspended => sink.pause(),
                AppLifecycle::WillResume | AppLifecycle::Running => sink.play(),
                AppLifecycle::Idle => {}
            }
        }
    }
}

pub fn plugin(app: &mut App) {
    player(app);
    app.insert_resource(Levels::kept())
        .add_systems(Update, choose.run_if(|play: Res<Play>| play.dial.is_some()))
        .add_systems(Update, hush);
    // Pictures are taken in silence.
    if !crate::has("--shot") {
        app.add_systems(Update, speak.run_if(crate::playing).after(crate::Look))
            .add_plugins(around::plugin);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::Action;

    #[test]
    fn every_voice_of_the_games_own_comes_with_it_and_can_be_heard() {
        let needed: std::collections::BTreeSet<String> = crate::games()
            .iter()
            .flat_map(|a| package::needed(a).map(str::to_string).collect::<Vec<_>>())
            .collect();
        assert!(
            needed.iter().eq(shipped().keys()),
            "some are missing, or left over"
        );
        for (name, bytes) in shipped() {
            package::sound::check(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
        let heard = Recording(shipped().values().next().unwrap().clone()).decoder();
        assert!(heard.sample_rate().get() >= 24_000);
        let loudest = heard.map(f32::abs).fold(0.0, f32::max);
        assert!((0.05..=1.0).contains(&loudest), "{loudest}");
        assert_eq!(Recording(b"hello".as_slice().into()).decoder().count(), 0);
    }

    #[test]
    fn each_kind_of_sound_has_a_level_and_one_button_silences_all() {
        let mut levels = Levels::default();
        assert_eq!(Levels::read(&levels.written()), Some(levels));
        levels.turn(Dial::Music);
        assert_eq!(
            (levels.of(Dial::Music), levels.of(Dial::Voices)),
            (0.35, 1.0)
        );
        levels.turn(Dial::All);
        assert_eq!(levels.of(Dial::Voices), 0.0);
        assert_eq!(Levels::read(&levels.written()), Some(levels));
        levels.turn(Dial::Effects);
        assert!(levels.on && levels.of(Dial::Music) == 0.35);
        assert_eq!(Levels::read("loud"), None);
    }

    #[test]
    fn a_page_is_said_while_it_is_shown() {
        let mut town = crate::new_town(crate::games().remove(0)).unwrap();
        let mut play = Play::welcome(&town);
        let Some(Stage::Scene { scene, .. }) = play.stage() else {
            panic!("it opens with a scene");
        };
        let of = |n: usize, town: &Town| {
            let page = &town.rules().adventure.scenes[scene].pages[n];
            page.voice.clone()
        };
        for n in 0..2 {
            let (what, voice) = now(&play, &town).unwrap();
            assert_eq!(what, Now::Page(scene, n));
            assert!(voice.is_some() && voice.cloned() == of(n, &town));
            play.act(Action::Next, &mut town);
        }
        while matches!(play.stage(), Some(Stage::Scene { .. })) {
            play.act(Action::Next, &mut town);
        }
        assert!(now(&play, &town).is_none());
        play.act(Action::Loudness(Dial::Voices), &mut town);
        assert_eq!(play.dial, Some(Dial::Voices));
    }
}
