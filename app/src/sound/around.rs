//! What is heard besides voices: music, the land around, buildings at work,
//! soldiers, and whatever happens. All of it is named by the adventure.

use std::collections::{BTreeMap, HashMap};

use bevy::audio::{AudioPlayer, AudioSink, AudioSinkPlayback, PlaybackSettings, Volume};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use content::{Adventure, During, Moment};
use sim::events::{News, Omen, Raid, Telling};
use sim::rules::KindId;
use sim::town::{Outcome, Town};

use super::{Dial, Levels, Recording, Speaks, found};
use crate::play::Play;
use crate::{Camera, Games, Turns, World};

/// Beside the voices, which matter more.
const MUSIC: f32 = 0.5;
/// How much of the music is left while someone speaks.
const UNDER: f32 = 0.35;
/// In seconds.
const REST: f32 = 6.0;
const FADE: f32 = 2.0;
const LAND: f32 = 0.45;
const WORK: f32 = 0.4;
const FIGHT: f32 = 0.6;
/// Time between buildings that are heard at work, and between the blows of one
/// kind of soldier, in seconds.
const WORK_EVERY: f32 = 1.3;
const BLOWS_EVERY: f32 = 0.9;
/// Homes change so often that not every one can be told.
const HOMES_EVERY: f32 = 5.0;
/// More at once is only noise.
const MOST: usize = 8;

/// On whatever sounds but a voice.
#[derive(Component)]
pub(super) struct Plays {
    dial: Dial,
    /// How loud it is, and how loud it is going to be. It ends at 0.
    now: f32,
    wants: f32,
}

/// The piece of music on, until it is faded out.
#[derive(Component)]
struct Tune;

/// Goes on for as long as there is a reason, which is its sound's id.
#[derive(Component)]
struct Lasts(String);

/// What is needed to begin a sound.
#[derive(bevy::ecs::system::SystemParam)]
struct Band<'w, 's> {
    commands: Commands<'w, 's>,
    recordings: ResMut<'w, Assets<Recording>>,
    games: Res<'w, Games>,
    levels: Res<'w, Levels>,
}

impl Band<'_, '_> {
    /// Nothing if it cannot be found or nobody would hear it.
    fn begin(&mut self, a: &Adventure, id: &str, plays: Plays, on: bool) -> Option<Entity> {
        let level = self.levels.of(plays.dial);
        if level == 0.0 {
            return None;
        }
        let sound = &a.sounds[content::find(&a.sounds, id)?];
        let bytes = found(&self.games, &sound.file)?;
        let how = match on {
            true => PlaybackSettings::LOOP,
            false => PlaybackSettings::DESPAWN,
        };
        let how = how.with_volume(Volume::Linear(plays.now * level));
        let player = AudioPlayer(self.recordings.add(Recording(bytes)));
        Some(self.commands.spawn((plays, player, how)).id())
    }

    fn once(&mut self, a: &Adventure, id: &str, gain: f32) {
        let plays = Plays {
            dial: Dial::Effects,
            now: gain,
            wants: gain,
        };
        self.begin(a, id, plays, false);
    }
}

/// The pieces for this time. Those of the chapter come before those for any, and
/// what has no music of its own has that of the town.
fn pieces(a: &Adventure, chapter: Option<&str>, during: During) -> Vec<String> {
    let of = |during: During, chapter: Option<&str>| -> Vec<String> {
        let fits = a.music.iter().filter(|m| m.during == during);
        let fits = fits.filter(|m| m.chapter.as_deref() == chapter);
        fits.map(|m| m.sound.clone()).collect()
    };
    let mut times = vec![during];
    if during != During::Town {
        times.push(During::Town);
    }
    let either = times.into_iter().flat_map(|d| [(d, chapter), (d, None)]);
    let mut all = either.map(|(d, c)| of(d, c));
    all.find(|p| !p.is_empty()).unwrap_or_default()
}

fn during(world: &World, town: &Town, play: &Play) -> During {
    match world {
        _ if play.stage().is_some() => During::Story,
        World::Field(_) => During::Battle,
        _ if town.under_attack().is_some() => During::Battle,
        _ => During::Town,
    }
}

#[derive(Default)]
struct Program {
    game: usize,
    pieces: Vec<String>,
    /// How many were begun.
    turn: usize,
    rest: f32,
}

fn music(
    mut band: Band,
    (world, play, time): (Res<World>, Res<Play>, Res<Time<Real>>),
    mut tune: Query<(Entity, &mut Plays), With<Tune>>,
    mut program: Local<Program>,
) {
    let Some(town) = world.town() else { return };
    let a = &town.rules().adventure;
    let chapter = town.later_chapter().map(|c| c.id.as_str());
    let pieces = pieces(a, chapter, during(&world, town, &play));
    let new = program.game != band.games.now || program.pieces != pieces;
    if new || band.levels.of(Dial::Music) == 0.0 {
        for (piece, mut plays) in &mut tune {
            plays.wants = 0.0;
            band.commands.entity(piece).remove::<Tune>();
        }
        (program.game, program.pieces) = (band.games.now, pieces);
        program.rest = 0.0;
        return;
    }
    if !tune.is_empty() || pieces.is_empty() {
        return;
    }
    program.rest -= time.delta_secs();
    if program.rest > 0.0 {
        return;
    }
    let plays = Plays {
        dial: Dial::Music,
        now: 0.05,
        wants: MUSIC,
    };
    let id = &pieces[program.turn % pieces.len()];
    if let Some(piece) = band.begin(a, id, plays, false) {
        band.commands.entity(piece).insert(Tune);
    }
    program.turn += 1;
    program.rest = REST;
}

/// The town as it was a moment ago, to hear what changes.
struct Was {
    game: usize,
    ticks: u64,
    homes: BTreeMap<u32, (KindId, usize)>,
    news: Option<News>,
    outcome: Outcome,
    selected: Option<u32>,
    tap: Option<usize>,
}

impl Was {
    fn at(game: usize, town: &Town, play: &Play) -> Self {
        let homes = town.buildings().filter(|(_, b)| b.people > 0);
        Self {
            game,
            ticks: town.ticks(),
            homes: homes.map(|(id, b)| (id, (b.kind, b.level))).collect(),
            news: town.news(),
            outcome: town.outcome(),
            selected: play.inspected(),
            tap: play.heard.as_ref().map(|h| h.tap),
        }
    }

    /// Not another town, nor the same at quite another time.
    fn leads_to(&self, now: &Self) -> bool {
        self.game == now.game && (self.ticks..self.ticks + 100).contains(&now.ticks)
    }
}

/// The adventure's sound of this.
fn cue(a: &Adventure, on: Moment) -> Option<&str> {
    let cue = a.cues.iter().find(|c| c.on == on);
    cue.map(|c| c.sound.as_str())
}

fn of_news(a: &Adventure, news: News) -> Option<&str> {
    let raid = |does: Raid| match does {
        Raid::Comes => Moment::Invasion,
        Raid::Beaten { .. } => Moment::Victory,
        Raid::Wins { .. } => Moment::Defeat,
    };
    let (own, moment) = match news {
        News::Event {
            what: Telling::Late,
            ..
        } => return None,
        News::Event { event, .. } => (a.events[event].sound.as_deref(), Moment::Event),
        News::Hazard { .. } => (None, Moment::Hazard),
        News::Chapter { .. } => (None, Moment::Chapter),
        News::Monster { does, .. } => match does {
            Omen::Comes => (None, Moment::Monster),
            Omen::Beaten => (None, Moment::MonsterBeaten),
            Omen::Leaves => return None,
        },
        News::Invasion { does, .. } => (None, raid(does)),
        News::March { won: true, .. } => (None, Moment::Victory),
        News::March { won: false, .. } => (None, Moment::Defeat),
    };
    own.or_else(|| cue(a, moment))
}

/// What the player hears of what has changed, and homes that did for the better
/// or not.
fn changes<'a>(
    was: &Was,
    now: &Was,
    town: &'a Town,
    play: &Play,
) -> (Vec<&'a str>, Vec<(u32, Moment)>) {
    let a = &town.rules().adventure;
    let mut all = Vec::new();
    if let Some(news) = now.news.filter(|_| now.news != was.news) {
        all.extend(of_news(a, news));
    }
    if now.outcome != was.outcome {
        all.extend(match now.outcome {
            Outcome::Won => cue(a, Moment::Won),
            Outcome::Lost => cue(a, Moment::Lost),
            Outcome::Open => None,
        });
    }
    if now.selected != was.selected
        && let Some(b) = now.selected.and_then(|id| town.building(id))
    {
        all.extend(a.buildings[b.kind].sound.as_deref());
    }
    if now.tap != was.tap
        && let Some(heard) = play.heard.as_ref().filter(|h| h.voice.is_none())
    {
        all.extend(a.walkers[heard.kind].sound.as_deref());
    }
    let homes = now.homes.iter().filter_map(|(id, (kind, level))| {
        let (_, before) = was.homes.get(id).filter(|(k, _)| k == kind)?;
        match level.cmp(before) {
            std::cmp::Ordering::Greater => Some((*id, Moment::Better)),
            std::cmp::Ordering::Less => Some((*id, Moment::Worse)),
            std::cmp::Ordering::Equal => None,
        }
    });
    (all, homes.collect())
}

/// Where the player listens from.
struct Ear<'a> {
    world: &'a World,
    turns: &'a Turns,
    camera: &'a Camera,
    window: Vec2,
}

impl Ear<'_> {
    /// 1 in the middle of the window, and 0 beyond its edge. From high above
    /// there is little to hear.
    fn near(&self, x: f32, y: f32) -> f32 {
        let at = self.world.place(self.world.view(self.turns), x, y);
        let on = (self.camera.on_screen(at, self.window) - self.window / 2.0) / self.window * 2.0;
        let high = (1.8 / self.camera.scale).min(1.0);
        (1.0 - on.abs().max_element().powi(2)).max(0.0) * high * high
    }

    fn near_building(&self, b: &sim::town::Building, size: i32) -> f32 {
        let half = size as f32 / 2.0;
        self.near(b.x as f32 + half, b.y as f32 + half)
    }

    /// By sound, how much of what is in the window is land that has it.
    fn land(&self) -> HashMap<String, f32> {
        const POINTS: i32 = 7;
        let Some(town) = self.world.town() else {
            return HashMap::new();
        };
        let a = &town.rules().adventure;
        let view = self.world.view(self.turns);
        let mut all = HashMap::new();
        let part = |n: i32| (n as f32 + 0.5) / POINTS as f32;
        for at in (0..POINTS * POINTS).map(|n| Vec2::new(part(n % POINTS), part(n / POINTS))) {
            let off = (at - 0.5) * self.window * Vec2::new(1.0, -1.0) * self.camera.scale;
            let (x, y) = self.world.pick(view, self.camera.centre + off);
            let tile = (x.floor() as i32, y.floor() as i32);
            let terrain = match self.world.field() {
                Some((_, _, place)) => (place.map.ground(tile.0, tile.1))
                    .and_then(|g| a.terrain.iter().position(|t| t.symbol == g)),
                None => town.terrain(tile),
            };
            if let Some(sound) = terrain.and_then(|t| a.terrain[t].sound.as_ref()) {
                *all.entry(sound.clone()).or_insert(0.0) += 1.0 / (POINTS * POINTS) as f32;
            }
        }
        // A river is heard, though most of what is seen is grass.
        all.values_mut().for_each(|part| *part = part.sqrt());
        all
    }
}

/// When something may be heard again.
#[derive(Default)]
struct Rests(HashMap<String, f32>);

impl Rests {
    /// Whether it is time, and if so it is not until `rest` seconds later.
    fn is_time(&mut self, id: &str, now: f32, rest: f32) -> bool {
        let time = self.0.get(id).is_none_or(|&next| now >= next);
        if time {
            self.0.insert(id.into(), now + rest);
        }
        time
    }
}

#[derive(Default)]
struct Heard {
    was: Option<Was>,
    rests: Rests,
    /// How many buildings were heard at work.
    works: usize,
    looked: f32,
}

fn effects(
    mut band: Band,
    (world, turns, camera, time): (Res<World>, Res<Turns>, Res<Camera>, Res<Time<Real>>),
    mut play: ResMut<Play>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut plays: Query<(Option<&Lasts>, &mut Plays), Without<Tune>>,
    mut heard: Local<Heard>,
) {
    let Some(town) = world.town() else { return };
    let a = &town.rules().adventure;
    let seconds = time.elapsed_secs();
    let ear = Ear {
        world: &world,
        turns: &turns,
        camera: &camera,
        window: window.size().max(Vec2::ONE),
    };
    let at_once = plays.iter().filter(|p| p.0.is_none()).count();
    let mut room = MOST.saturating_sub(at_once);
    let mut sound = |band: &mut Band, id: &str, gain: f32| {
        if room > 0 && gain > 0.03 {
            room -= 1;
            band.once(a, id, gain);
        }
    };

    let now = Was::at(band.games.now, town, &play);
    let did = play.did.is_some().then(|| play.did.take()).flatten();
    if let Some(was) = heard.was.take().filter(|was| was.leads_to(&now)) {
        let (all, homes) = changes(&was, &now, town, &play);
        for &id in &all {
            sound(&mut band, id, 1.0);
        }
        for (id, moment) in homes {
            let (Some(b), Some(cue)) = (town.building(id), cue(a, moment)) else {
                continue;
            };
            let near = ear.near_building(b, town.kind(b).size);
            if near > 0.1 && heard.rests.is_time(cue, seconds, HOMES_EVERY) {
                sound(&mut band, cue, near * 0.7);
            }
        }
        // Whatever happens says more than the button does.
        if let Some(did) = did.filter(|d| *d != Moment::Press || all.is_empty())
            && let Some(id) = cue(a, did)
        {
            sound(&mut band, id, 0.8);
        }
    }
    heard.was = Some(now);

    let stopped = play.paused || play.stage().is_some();
    let mut blows: Vec<(usize, f32)> = Vec::new();
    if !stopped {
        const SUB: f32 = sim::TILE as f32;
        match world.field() {
            Some((_, field, _)) => {
                let all = field.squads.iter().filter(|s| s.strikes);
                let near = |s: &battle::field::Squad| ear.near(s.at.0 as f32, s.at.1 as f32);
                blows.extend(all.map(|s| (s.troop, near(s))));
            }
            None => {
                let all = town.squads().iter().filter(|s| s.strikes);
                blows.extend(all.map(|s| (s.troop, ear.near(s.x as f32 / SUB, s.y as f32 / SUB))));
            }
        }
        blows.sort_by(|a, b| b.1.total_cmp(&a.1));
        let troops = &a.troops;
        for (troop, near) in blows {
            if let Some(id) = &troops[troop].sound
                && near > 0.05
                && heard.rests.is_time(id, seconds, BLOWS_EVERY)
            {
                sound(&mut band, id, near * FIGHT);
            }
        }
        if world.field().is_none() && heard.rests.is_time("", seconds, WORK_EVERY) {
            let working = working(town, &ear);
            let next = working.iter().nth(heard.works % working.len().max(1));
            if let Some((id, near)) = next {
                sound(&mut band, id, near * WORK);
            }
            heard.works += 1;
        }
    }

    // What lasts. There is no need to look around in every frame.
    if seconds < heard.looked {
        return;
    }
    heard.looked = seconds + 0.25;
    let mut lasting = HashMap::new();
    if play.stage().is_none() {
        lasting = ear.land();
        lasting.values_mut().for_each(|gain| *gain *= LAND);
        if world.field().is_none() {
            burning(town, &ear, &mut lasting);
        }
    }
    lasting.retain(|_, gain| *gain > 0.02);
    for (lasts, mut plays) in &mut plays {
        if let Some(Lasts(id)) = lasts {
            plays.wants = lasting.remove(id).unwrap_or(0.0);
        }
    }
    for (id, gain) in lasting {
        let plays = Plays {
            dial: Dial::Effects,
            now: 0.0,
            wants: gain,
        };
        if let Some(it) = band.begin(a, &id, plays, true) {
            band.commands.entity(it).insert(Lasts(id));
        }
    }
}

/// The sounds of the buildings at work, each as loud as the nearest one.
fn working<'a>(town: &'a Town, ear: &Ear) -> BTreeMap<&'a str, f32> {
    let mut all = BTreeMap::new();
    let a = &town.rules().adventure;
    for (_, b) in town.buildings().filter(|(_, b)| b.workers > 0) {
        if let Some(id) = &a.buildings[b.kind].sound {
            let near = ear.near_building(b, town.kind(b).size);
            if near > 0.05 {
                let most = all.entry(id.as_str()).or_insert(0.0);
                *most = near.max(*most);
            }
        }
    }
    all
}

fn burning(town: &Town, ear: &Ear, all: &mut HashMap<String, f32>) {
    for (id, b) in town.buildings() {
        let hazard = town.struck(id).map(|(hazard, _)| hazard);
        let sound = hazard.and_then(|h| town.rules().adventure.hazards[h].sound.as_ref());
        if let Some(sound) = sound {
            let near = ear.near_building(b, town.kind(b).size);
            let most = all.entry(sound.clone()).or_insert(0.0);
            *most = near.max(*most);
        }
    }
}

/// Everything becomes louder and quieter by and by, and the music makes room for
/// whoever speaks.
fn mix(
    mut commands: Commands,
    (time, levels): (Res<Time<Real>>, Res<Levels>),
    speaking: Query<(), With<Speaks>>,
    mut all: Query<(Entity, &mut Plays, &mut AudioSink)>,
    mut under: Local<f32>,
) {
    let step = time.delta_secs().min(0.1) / FADE;
    let quiet = !speaking.is_empty();
    *under = (*under + if quiet { step * 4.0 } else { -step }).clamp(0.0, 1.0);
    for (it, mut plays, mut sink) in &mut all {
        let wants = plays.wants;
        plays.now += (wants - plays.now).clamp(-step, step);
        let level = levels.of(plays.dial);
        if level == 0.0 || wants == 0.0 && plays.now <= 0.0 {
            commands.entity(it).despawn();
            continue;
        }
        let under = match plays.dial {
            Dial::Music => 1.0 + (UNDER - 1.0) * *under,
            _ => 1.0,
        };
        sink.set_volume(Volume::Linear(plays.now * level * under));
    }
}

pub(super) fn plugin(app: &mut App) {
    let all = (music, effects, mix).chain();
    app.add_systems(Update, all.run_if(crate::playing).after(crate::Look));
}

#[cfg(test)]
mod tests {
    use super::*;
    use content::Music;
    use sim::town::Command;

    fn town() -> Town {
        crate::new_town(crate::games().remove(0)).unwrap()
    }

    #[test]
    fn a_chapter_brings_its_own_music() {
        let mut a = crate::games().remove(0);
        let piece = |sound: &str, during, chapter: Option<&str>| Music {
            sound: sound.into(),
            during,
            chapter: chapter.map(Into::into),
        };
        a.music = vec![
            piece("one", During::Town, None),
            piece("two", During::Town, None),
            piece("late", During::Town, Some("bronze")),
            piece("war", During::Battle, None),
        ];
        assert_eq!(pieces(&a, None, During::Town), ["one", "two"]);
        assert_eq!(pieces(&a, Some("sails"), During::Town), ["one", "two"]);
        assert_eq!(pieces(&a, Some("bronze"), During::Town), ["late"]);
        assert_eq!(pieces(&a, Some("bronze"), During::Battle), ["war"]);
        assert_eq!(pieces(&a, None, During::Story), ["one", "two"]);
        a.music.clear();
        assert!(pieces(&a, None, During::Battle).is_empty());
    }

    #[test]
    fn what_changes_is_heard_once_and_another_town_is_not() {
        let mut town = town();
        let mut play = Play::default();
        let before = Was::at(0, &town, &play);
        let house = content::find(&town.rules().adventure.buildings, "house").unwrap();
        let size = town.size();
        let mut tiles = (0..size * size).map(|n| (n % size, n / size));
        assert!(tiles.any(|t| town.apply(&Command::Build(house, t)).is_ok()));
        let id = town.buildings().last().unwrap().0;
        play.selected = Some(id);
        let mut now = Was::at(0, &town, &play);
        assert!(before.leads_to(&now));
        now.homes.insert(id, (house, 2));
        let mut was = Was::at(0, &town, &play);
        was.homes.insert(id, (house, 1));
        assert_eq!(changes(&was, &now, &town, &play).1, [(id, Moment::Better)]);
        assert_eq!(changes(&now, &was, &town, &play).1, [(id, Moment::Worse)]);
        // It was not there before, so it did not get better.
        assert_eq!(changes(&before, &now, &town, &play).1, []);

        now.news = Some(News::Event {
            event: 0,
            what: Telling::Happened,
        });
        let own = town.rules().adventure.events[0].sound.as_deref();
        let told = own.or(cue(&town.rules().adventure, Moment::Event));
        assert_eq!(changes(&was, &now, &town, &play).0, Vec::from_iter(told));
        assert!(changes(&now, &now, &town, &play).0.is_empty());

        now.game = 1;
        assert!(!was.leads_to(&now));
        (now.game, now.ticks) = (0, was.ticks + 500);
        assert!(!was.leads_to(&now));
    }

    #[test]
    fn only_what_is_near_is_heard() {
        let world = World::Game(town());
        let turns = Turns(0);
        let mut camera = Camera {
            centre: world.place(world.view(&turns), 20.0, 20.0),
            scale: 1.0,
            show_all: false,
        };
        let near = |camera: &Camera, x: f32, y: f32| {
            let ear = Ear {
                world: &world,
                turns: &turns,
                camera,
                window: Vec2::new(800.0, 600.0),
            };
            assert!(ear.land().values().all(|&part| part <= 1.0));
            ear.near(x, y)
        };
        assert!(near(&camera, 20.0, 20.0) > 0.99);
        let beside = near(&camera, 22.0, 20.0);
        assert!(0.3 < beside && beside < 1.0, "{beside}");
        assert_eq!(near(&camera, 60.0, 20.0), 0.0);
        camera.scale = 6.0;
        assert!(near(&camera, 20.0, 20.0) < 0.1);
    }

    #[test]
    fn the_same_is_not_heard_all_the_time() {
        let mut rests = Rests::default();
        assert!(rests.is_time("a", 0.0, 1.0));
        assert!(!rests.is_time("a", 0.5, 1.0));
        assert!(rests.is_time("b", 0.5, 1.0));
        assert!(rests.is_time("a", 1.0, 1.0));
    }
}
