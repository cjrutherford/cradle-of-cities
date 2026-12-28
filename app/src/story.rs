//! What is shown instead of the town: the title, the games there are, a
//! campaign's first page, scenes, briefings and endings. The town stands still
//! behind them. What they say is written in the adventure.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use sim::events::{News, Telling};
use sim::town::{Command, Outcome, Town};
use std::collections::HashSet;

use crate::play::{self, Action, Hold, Leaving, Play};
use crate::saves::{self, Keeper};
use crate::{Camera, Games, Turns, World};

/// What fills the screen. They lie on top of each other, and the player sees the
/// top one until they leave it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Title,
    /// All the games there are.
    Adventures,
    /// How loud everything is.
    Sound,
    Saves,
    Slot(usize),
    /// The first page of the campaign that this game begins.
    Campaign(usize),
    /// By position in the adventure.
    Scene {
        scene: usize,
        page: usize,
    },
    /// What the adventure is about, what it asks for, and how hard it should be.
    Briefing,
    /// This one of the adventure's chapters has begun.
    Chapter(usize),
    Ending,
}

fn scene(scene: usize) -> Stage {
    Stage::Scene { scene, page: 0 }
}

/// The player has yet to begin it, and to choose how hard it is.
pub fn is_unbegun(town: &Town) -> bool {
    let rules = town.rules();
    town.colony().is_none()
        && town.ticks() == 0
        && rules.difficulty().is_none()
        && !rules.adventure.difficulties.is_empty()
}

fn find(town: &Town, id: Option<&String>) -> Option<usize> {
    let scenes = &town.rules().adventure.scenes;
    content::find(scenes, id?).filter(|&s| !scenes[s].pages.is_empty())
}

/// The scene that opens the adventure.
pub fn opening(town: &Town) -> Option<usize> {
    find(town, town.rules().adventure.opening.as_ref())
}

/// What comes before a new town, the first of it last.
pub fn beginning(town: &Town) -> Vec<Stage> {
    let a = &town.rules().adventure;
    if town.colony().is_some() || town.ticks() > 0 || town.rules().difficulty().is_some() {
        return Vec::new();
    }
    let told = is_unbegun(town) || !a.description.is_empty() || !a.goals.is_empty();
    let briefing = told.then_some(Stage::Briefing);
    briefing
        .into_iter()
        .chain(opening(town).map(scene))
        .collect()
}

/// The level that leaves everything as the adventure says, or else the first.
fn plain_level(town: &Town) -> usize {
    let levels = &town.rules().adventure.difficulties;
    let plain = levels.iter().position(|d| {
        *d == content::Difficulty {
            text: d.text.clone(),
            ..content::Difficulty::normal(d.id.clone(), d.name.clone())
        }
    });
    plain.unwrap_or(0)
}

impl Play {
    /// The one that the player sees. The workshop has a panel of its own.
    pub fn stage(&self) -> Option<Stage> {
        self.stages.last().copied().filter(|_| !self.shopping)
    }

    /// How hard the town is going to be, as far as the player has chosen.
    pub fn chosen_level(&self, town: &Town) -> usize {
        self.level.unwrap_or_else(|| plain_level(town))
    }

    /// The first thing a player sees.
    pub fn with_title(mut self) -> Self {
        self.stages.push(Stage::Title);
        self.paused = false;
        self.notice = self.stale.then(|| play::CHANGED.into());
        self
    }

    /// Keys while a stage is on.
    pub fn key(&self, key: KeyCode) -> Option<Action> {
        let on = matches!(key, KeyCode::Enter | KeyCode::Space);
        Some(match (key, self.stage()?) {
            (KeyCode::Escape, _) if self.asks() => Action::Cancel,
            (KeyCode::Enter, _) if self.asks() => Action::Confirm,
            _ if self.asks() => return None,
            (KeyCode::ArrowRight, Stage::Scene { .. }) => Action::Next,
            (_, Stage::Scene { .. }) if on => Action::Next,
            (
                _,
                Stage::Adventures
                | Stage::Sound
                | Stage::Saves
                | Stage::Slot(_)
                | Stage::Campaign(_),
            ) if on => return None,
            _ if on => Action::Begin,
            (KeyCode::Escape, _) => Action::Leave,
            _ => return None,
        })
    }

    /// Whether it had to do with the stages, and is done.
    pub(crate) fn act_on_stage(&mut self, action: Action, town: &mut Town) -> bool {
        match action {
            Action::Show(stage) => {
                self.put_away(town);
                if self.stages.last() != Some(&stage) {
                    self.stages.push(stage);
                }
            }
            Action::Next => {
                if let Some(Stage::Scene { scene, page }) = self.stages.last_mut() {
                    let pages = town.rules().adventure.scenes[*scene].pages.len();
                    match *page + 1 < pages {
                        true => *page += 1,
                        false => _ = self.stages.pop(),
                    }
                }
            }
            Action::Civilization(group) => self.civilization = group,
            Action::Choose(level) => self.level = Some(level),
            Action::Begin => match self.stages.last() {
                Some(Stage::Briefing) if is_unbegun(town) => {
                    self.leaving = Leaving::At(self.chosen_level(town));
                }
                Some(Stage::Title) => self.stay(),
                _ => return self.act_on_stage(Action::Leave, town),
            },
            Action::Leave => match self.stages.last() {
                Some(Stage::Title) => {}
                Some(Stage::Briefing) if is_unbegun(town) => {}
                Some(Stage::Chapter(_)) if town.choosing_colony() => {}
                Some(Stage::Chapter(_)) => {
                    let _ = town.apply(&Command::Answer(false));
                    self.stages.pop();
                }
                _ => _ = self.stages.pop(),
            },
            Action::Stay => self.stay(),
            _ => return false,
        }
        true
    }

    /// Back to the town, or to its story if that goes on.
    fn stay(&mut self) {
        self.stages.retain(|s| {
            !matches!(
                s,
                Stage::Title
                    | Stage::Adventures
                    | Stage::Sound
                    | Stage::Saves
                    | Stage::Slot(_)
                    | Stage::Campaign(_)
            )
        });
    }
}

/// Chapters, and events that a scene tells of, are told as soon as the player's
/// hands are free. The town's news is where they come from, so nothing is told
/// twice or lost.
pub fn tell(world: Res<World>, hold: Res<Hold>, mut play: ResMut<Play>) {
    let World::Game(town) = &*world else { return };
    let news = town.news();
    if play.told.is_some() && play.told != news {
        play.told = None;
    }
    let busy = *hold != Hold::Idle || play.asks() || play::is_leaving(&play);
    if town.choosing_colony() && play.stages.is_empty() && !busy {
        play.stages.push(Stage::Chapter(town.chapter() - 1));
        return;
    }
    let Some(news) = news.filter(|_| !busy && play.stages.is_empty()) else {
        return;
    };
    if play.told == Some(news) {
        return;
    }
    let a = &town.rules().adventure;
    let (chapter, told) = match news {
        News::Chapter { chapter } => (Some(chapter), &a.chapters[chapter].scene),
        News::Event { event, what } if what != Telling::Late => (None, &a.events[event].scene),
        _ => return,
    };
    let told = find(town, told.as_ref());
    if chapter.is_none() && told.is_none() {
        return;
    }
    play.told = Some(news);
    play.stages.extend(chapter.map(Stage::Chapter));
    play.stages.extend(told.map(scene));
}

/// The adventure is won or lost, which in the middle of building is easy to miss.
pub fn tell_of_the_end(
    world: Res<World>,
    games: Res<Games>,
    keeper: Option<Res<Keeper>>,
    mut play: ResMut<Play>,
    mut last: Local<Option<(u64, Outcome)>>,
) {
    let Some(town) = world.town() else { return };
    if town.colony().is_some() && town.outcome() != Outcome::Open {
        play.leaving = Leaving::Home;
        return;
    }
    let now = (town.ticks(), town.outcome());
    let before = last.replace(now);
    if before.is_some_and(|b| b.1 == now.1) || now.1 == Outcome::Open {
        return;
    }
    if now.1 == Outcome::Won && keeper.is_some() {
        saves::win(&games.slot(games.now));
    }
    // Not when a town that was won before is opened.
    if !before.is_some_and(|(tick, _)| (tick..tick + 100).contains(&now.0)) {
        return;
    }
    if let World::Field(_) = &*world {
        play.fight.leave();
    }
    play.goals_folded = false;
    play.end(town);
}

impl Play {
    pub fn end(&mut self, town: &Town) {
        let told = match town.outcome() {
            Outcome::Lost => town.ruin().and_then(|r| r.scene.as_ref()),
            _ => town.rules().adventure.ending.as_ref(),
        };
        self.stages.push(Stage::Ending);
        self.stages.extend(find(town, told).map(scene));
    }
}

impl Games {
    #[cfg(test)]
    pub(crate) fn built_in() -> Games {
        let all: Vec<_> = crate::games()
            .into_iter()
            .map(package::Package::from)
            .collect();
        let ours = all.len();
        Games { all, now: 0, ours }
    }

    /// The position of the one to go on to after this one. The newest version
    /// tells, so that towns begun with an older one can go on too.
    pub fn after(&self, game: usize) -> Option<usize> {
        let now = &self.all.get(game)?.adventure;
        let mut named = self.all.iter().map(|g| &g.adventure).enumerate();
        // Somebody else may have used the name too.
        let same = |&(i, a): &(usize, &content::Adventure)| i != game && a.name == now.next;
        (named.clone().find(|f| same(f) && f.1.author == now.author))
            .or_else(|| named.find(same))
            .map(|f| f.0)
    }

    /// This game and all that follow it.
    pub fn chain(&self, first: usize) -> Vec<usize> {
        let mut all = vec![first];
        while let Some(next) = all.last().and_then(|&last| self.after(last)) {
            if all.contains(&next) {
                break;
            }
            all.push(next);
        }
        all
    }

    /// Group campaign heads only, preserving library order and original game IDs.
    pub fn civilizations(&self, campaigns: &[usize]) -> Vec<(&str, Vec<usize>)> {
        let mut groups: Vec<(&str, Vec<usize>)> = Vec::new();
        for &game in campaigns {
            let Some(campaign) = &self.all[game].adventure.campaign else {
                continue;
            };
            let name = match campaign.civilization.trim() {
                "" => "Other",
                label => label,
            };
            if let Some((_, members)) = groups
                .iter_mut()
                .find(|(label, _)| label.eq_ignore_ascii_case(name))
            {
                members.push(game);
            } else {
                groups.push((name, vec![game]));
            }
        }
        groups
    }

    /// The games that begin a campaign, and those that are in none.
    pub fn sorted(&self) -> (Vec<usize>, Vec<usize>) {
        let begins = |i: &usize| self.all[*i].adventure.campaign.is_some();
        let campaigns: Vec<usize> = (0..self.all.len()).filter(begins).collect();
        let within: HashSet<usize> = campaigns.iter().flat_map(|&c| self.chain(c)).collect();
        let alone = (0..self.all.len()).filter(|i| !within.contains(i));
        (campaigns, alone.collect())
    }
}

/// Where the player was looking before a scene showed them something else.
#[derive(Resource, Default)]
pub struct Eye(pub Option<Vec2>);

/// Looks at what a scene tells of.
pub fn look_there(
    world: Res<World>,
    play: Res<Play>,
    turns: Res<Turns>,
    window: Single<&Window, With<PrimaryWindow>>,
    time: Res<Time<Real>>,
    mut eye: ResMut<Eye>,
    mut camera: ResMut<Camera>,
) {
    let Some(town) = world.town() else { return };
    let Some(Stage::Scene { scene, page }) = play.stage() else {
        if let Some(before) = eye.0.take() {
            camera.centre = before;
        }
        return;
    };
    let pages = &town.rules().adventure.scenes[scene].pages;
    let Some((x, y)) = pages.get(page).and_then(|p| p.look_at) else {
        return;
    };
    let spot = world.place(world.view(&turns), x as f32 + 0.5, y as f32 + 0.5);
    // Above the words.
    let to = spot - Vec2::Y * window.height() * 0.14 * camera.scale;
    if eye.0.is_none() {
        eye.0 = Some(camera.centre);
        camera.centre = to;
    } else if camera.centre.distance(to) > 0.5 {
        let part = 1.0 - (-3.0 * time.delta_secs()).exp();
        camera.centre = camera.centre.lerp(to, part);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use content::{Event, Goal, Page, Scene, When};

    fn names(games: &Games, of: &[usize]) -> Vec<String> {
        let name = |&i: &usize| games.all[i].adventure.name.clone();
        of.iter().map(name).collect()
    }

    #[test]
    fn civilization_filters_keep_campaign_ids_and_back_navigation() {
        let mut games = Games::built_in();
        let (heads, _) = games.sorted();
        let groups = games.civilizations(&heads);
        assert_eq!(groups[0].0, "Greece");
        assert_eq!(groups[0].1.len(), 8);
        for (index, civ, towns) in [
            (
                1,
                "Egypt",
                [
                    "The Measure of the Nile",
                    "The Six Steps",
                    "A Thousand Lamps",
                ],
            ),
            (
                2,
                "China",
                ["The Willow Canal", "The Vermilion Pass", "The River Fair"],
            ),
            (
                3,
                "Mesopotamia",
                ["The First Furrow", "The Reed Ledger", "The Honest Measure"],
            ),
        ] {
            assert_eq!(groups[index].0, civ);
            assert_eq!(groups[index].1.len(), 1);
            assert_eq!(names(&games, &games.chain(groups[index].1[0])), towns);
        }
        let egypt = groups[1].1[0];
        let mut town = Town::new(games.all[0].adventure.clone(), 1).unwrap();
        let mut play = Play::welcome(&town).with_title();
        let before = town.checksum();
        for action in [
            Action::Show(Stage::Adventures),
            Action::Civilization(Some(1)),
            Action::Show(Stage::Campaign(egypt)),
            Action::Leave,
        ] {
            play.act(action, &mut town);
        }
        assert_eq!(play.stage(), Some(Stage::Adventures));
        assert_eq!(play.civilization, Some(1));
        play.act(Action::Civilization(None), &mut town);
        assert_eq!(play.civilization, None);
        assert_eq!(town.checksum(), before);
        assert_eq!(play.leaving, Leaving::No);

        games.all[heads[0]]
            .adventure
            .campaign
            .as_mut()
            .unwrap()
            .civilization
            .clear();
        games.all[heads[1]]
            .adventure
            .campaign
            .as_mut()
            .unwrap()
            .civilization = " greece ".into();
        let groups = games.civilizations(&heads);
        assert_eq!(groups.len(), 5);
        assert_eq!(groups[0], ("Other", vec![heads[0]]));
        assert_eq!(groups[1].1.len(), 7);
    }

    #[test]
    fn campaign_links_do_not_mark_old_towns_as_changed() {
        let mut a = crate::games().remove(0);
        let mut old = a.clone();
        old.campaign = None;
        old.next.clear();
        let old = content::Adventure::read(&old.write()).unwrap();
        let town = Town::at(&old, "standard", 1).unwrap();
        assert!(!Play::welcome_back(&town, &a).stale);
        a.rules.road_cost += 1;
        assert!(Play::welcome_back(&town, &a).stale);
    }

    #[test]
    fn a_campaign_holds_all_that_follow_its_first() {
        let mut games = Games::built_in();
        let (campaigns, alone) = games.sorted();
        assert_eq!(
            names(&games, &campaigns),
            [
                "First City",
                "The Long Table",
                "The Salt Kings",
                "Children of the Forge",
                "The Oracle’s Warning",
                "The Labours of the Crown",
                "The Broken League",
                "The Sunken Kingdom",
                "The Measure of the Nile",
                "The Willow Canal",
                "The First Furrow",
            ]
        );
        let counts = campaigns
            .iter()
            .map(|&id| {
                games
                    .chain(id)
                    .iter()
                    .map(|&i| 1 + games.all[i].adventure.chapters.len())
                    .sum::<usize>()
            })
            .collect::<Vec<_>>();
        assert_eq!(counts, [14, 8, 9, 10, 8, 10, 13, 12, 14, 14, 14]);
        let mut visited = HashSet::new();
        for &head in &campaigns {
            let route = games.chain(head);
            assert!(games.all[*route.last().unwrap()].adventure.next.is_empty());
            for id in route {
                assert!(visited.insert(id));
                let a = &games.all[id].adventure;
                assert!(
                    !a.goals.is_empty() && !a.description.trim().is_empty(),
                    "{}",
                    a.name
                );
                for scene in [&a.opening, &a.ending] {
                    let scene = scene.as_ref().expect("campaign scene");
                    assert!(
                        a.scenes
                            .iter()
                            .any(|s| &s.id == scene && !s.pages.is_empty()),
                        "{} {scene}",
                        a.name
                    );
                }
                for c in &a.chapters {
                    assert!(
                        !c.name.trim().is_empty()
                            && !c.text.trim().is_empty()
                            && !c.goals.is_empty(),
                        "{} {}",
                        a.name,
                        c.id
                    );
                }
            }
        }
        let crown = games.chain(campaigns[1]);
        assert_eq!(names(&games, &crown), ["The Long Table", "The Last Seat"]);
        let chain = games.chain(campaigns[0]);
        assert_eq!(chain.len(), 5);
        assert_eq!(names(&games, &chain)[4], "The Black Sails");
        assert_eq!(
            campaigns
                .iter()
                .map(|&id| games.chain(id).len())
                .sum::<usize>()
                + alone.len(),
            games.all.len()
        );
        // One that leads back to its beginning ends there.
        games.all[chain[4]].adventure.next = "First City".into();
        assert_eq!(games.chain(chain[0]), chain);
    }

    /// The Terraces, whose first goals are met at once, and one more event.
    fn town() -> Town {
        let games = Games::built_in();
        let mut a = games.all[games.chain(0)[1]].adventure.clone();
        a.goals = vec![Goal::Money { amount: 1 }];
        a.scenes.push(Scene {
            id: "rain".into(),
            name: "Rain".into(),
            pages: vec![Page::default(), Page::default()],
        });
        a.events = vec![Event {
            when: When::Month {
                month: 1,
                every: None,
            },
            chapter: None,
            ask: None,
            scene: Some("rain".into()),
            ..a.events[0].clone()
        }];
        Town::at(&a, &a.difficulties[1].id.clone(), 1).unwrap()
    }

    fn town_of(world: &mut bevy::prelude::World) -> &mut Town {
        match world.resource_mut::<World>().into_inner() {
            World::Game(town) => town,
            _ => unreachable!(),
        }
    }

    /// Lets the town go on until something is told, and says what.
    fn told(world: &mut bevy::prelude::World) -> Vec<Stage> {
        for _ in 0..content::TICKS_PER_DAY * 70 {
            town_of(world).step();
            world.run_system_once(tell).unwrap();
            let stages = world.resource::<Play>().stages.clone();
            if !stages.is_empty() {
                return stages;
            }
        }
        panic!("nothing is told")
    }

    fn act(world: &mut bevy::prelude::World, action: Action) -> Option<Stage> {
        world.resource_scope(|world, mut play: Mut<Play>| {
            play.act(action, town_of(world));
            play.stage()
        })
    }

    #[test]
    fn chapters_and_events_are_told_once() {
        let mut world = bevy::prelude::World::new();
        world.insert_resource(World::Game(town()));
        world.insert_resource(Hold::Idle);
        world.insert_resource(Play::default());

        let mut seen = Vec::new();
        for _ in 0..2 {
            let stages = told(&mut world);
            seen.push(stages[0]);
            let Some(&Stage::Scene { scene, page: 0 }) = stages.last() else {
                panic!("{stages:?}")
            };
            let pages = town_of(&mut world).rules().adventure.scenes[scene]
                .pages
                .len();
            for _ in 1..pages {
                let now = act(&mut world, Action::Next);
                assert!(matches!(now, Some(Stage::Scene { .. })));
            }
            let after = act(&mut world, Action::Next);
            if let Stage::Chapter(_) = stages[0] {
                // The page about the chapter is what the news was for.
                assert_eq!(after, Some(stages[0]));
                assert_eq!(act(&mut world, Action::Begin), None);
                assert_eq!(town_of(&mut world).news(), None);
            } else {
                // The card with what the event does is still to be read.
                assert_eq!(after, None);
                assert!(town_of(&mut world).news().is_some());
                world.run_system_once(tell).unwrap();
                assert_eq!(world.resource::<Play>().stage(), None);
                act(&mut world, Action::Answer(false));
            }
        }
        assert!(seen.contains(&Stage::Chapter(0)), "{seen:?}");
    }

    #[test]
    fn the_end_is_told_after_its_scene() {
        let mut town = town();
        let mut play = Play::default();
        play.end(&town);
        assert!(matches!(play.stage(), Some(Stage::Scene { .. })));
        while let Some(Stage::Scene { .. }) = play.stage() {
            play.act(Action::Next, &mut town);
        }
        assert_eq!(play.stage(), Some(Stage::Ending));
        play.act(Action::Leave, &mut town);
        assert_eq!(play.stage(), None);
    }

    #[test]
    fn the_title_leads_to_the_story_of_the_town() {
        let town = Town::new(crate::games().remove(0), 1).unwrap();
        let mut town = town;
        let mut play = Play::welcome(&town).with_title();
        play.act(Action::Leave, &mut town);
        assert_eq!(play.stage(), Some(Stage::Title));
        play.act(Action::Show(Stage::Adventures), &mut town);
        play.act(Action::Show(Stage::Campaign(0)), &mut town);
        play.act(Action::Leave, &mut town);
        assert_eq!(play.stage(), Some(Stage::Adventures));
        assert_eq!(play.key(KeyCode::Escape), Some(Action::Leave));
        play.act(Action::Stay, &mut town);
        assert!(matches!(play.stage(), Some(Stage::Scene { page: 0, .. })));
        assert_eq!(play.key(KeyCode::Space), Some(Action::Next));
    }

    #[test]
    fn a_scene_without_pages_is_never_shown() {
        let mut a = crate::games().remove(0);
        a.scenes[0].pages.clear();
        let town = Town::new(a, 1).unwrap();
        assert_eq!(beginning(&town), [Stage::Briefing]);
    }

    #[test]
    fn what_was_won_stays_won() {
        assert!(!saves::won().contains(&"a-town".to_string()));
        saves::win("a-town");
        saves::win("a-town");
        let won = saves::won();
        assert_eq!(won.iter().filter(|w| *w == "a-town").count(), 1);
    }
}
