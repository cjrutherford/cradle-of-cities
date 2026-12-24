//! What is heard: the voices of the story and of people in the streets.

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
pub fn voices() -> &'static Files {
    static VOICES: OnceLock<Files> = OnceLock::new();
    VOICES.get_or_init(|| {
        let all: &[(&str, &[u8])] = &include!(concat!(env!("OUT_DIR"), "/voices.rs"));
        let file = |(name, bytes): &(&str, &[u8])| (name.to_string(), Arc::from(*bytes));
        all.iter().map(file).collect()
    })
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

/// How loud voices are. The player's choice, kept for all games.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Voices {
    #[default]
    Loud,
    Quiet,
    Off,
}

/// Where the choice is kept.
const KEPT: &str = "voices";

impl Voices {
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

    fn kept() -> Self {
        let name = saves::store::read(KEPT);
        let is = |v: &&Self| name.as_deref() == Some(v.name());
        Self::ALL.iter().find(is).copied().unwrap_or_default()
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
    let own = of.files.get(file).or_else(|| voices().get(file)).cloned();
    own.or_else(|| Some(saves::file(file)?.into()))
}

fn speak(
    mut commands: Commands,
    (world, play, games): (Res<World>, Res<Play>, Res<Games>),
    voices: Res<Voices>,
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
    let voice = new.and_then(|n| n.1).filter(|_| *voices != Voices::Off);
    let bytes = voice.and_then(|v| found(&games, &v.file));
    say(
        &mut commands,
        &speaking,
        &mut recordings,
        bytes,
        voices.volume(),
    );
}

/// The player chose how loud voices are. That holds for whoever speaks now, too.
fn choose(
    mut commands: Commands,
    mut play: ResMut<Play>,
    mut voices: ResMut<Voices>,
    mut speaking: Query<(Entity, &mut AudioSink), With<Speaks>>,
) {
    play.hushes = false;
    *voices = voices.next();
    for (who, mut sink) in &mut speaking {
        match *voices {
            Voices::Off => commands.entity(who).despawn(),
            _ => sink.set_volume(Volume::Linear(voices.volume())),
        }
    }
    if let Err(problem) = saves::store::write(KEPT, voices.name()) {
        error!("the choice of voices is not kept: {problem}");
    }
}

/// Nobody speaks from a phone that shows something else.
fn hush(mut life: MessageReader<AppLifecycle>, speaking: Query<&AudioSink, With<Speaks>>) {
    for change in life.read() {
        for sink in &speaking {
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
    app.insert_resource(Voices::kept())
        .add_systems(Update, choose.run_if(|play: Res<Play>| play.hushes))
        .add_systems(Update, hush);
    // Pictures are taken in silence.
    if !crate::has("--shot") {
        app.add_systems(Update, speak.run_if(crate::playing).after(crate::Look));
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
            .flat_map(|a| a.voices().map(|v| v.file.clone()).collect::<Vec<_>>())
            .collect();
        assert!(
            needed.iter().eq(voices().keys()),
            "some are missing, or left over"
        );
        for (name, bytes) in voices() {
            package::sound::check(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
        let heard = Recording(voices().values().next().unwrap().clone()).decoder();
        assert_eq!(heard.sample_rate().get(), 24_000);
        let loudest = heard.map(f32::abs).fold(0.0, f32::max);
        assert!((0.05..=1.0).contains(&loudest), "{loudest}");
        assert_eq!(Recording(b"hello".as_slice().into()).decoder().count(), 0);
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
        play.act(Action::Voices, &mut town);
        assert!(play.hushes);
    }
}
