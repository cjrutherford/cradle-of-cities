//! What the player is doing: the tool in hand, the plan awaiting confirmation,
//! and how taps and drags change them. Everything works with one finger.

use bevy::input::touch::Touches;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use content::{Adventure, Moment, Staffing};
use sim::Status;
use sim::TICKS_PER_SECOND;
use sim::events::News;
use sim::rules::{GoodId, KindId};
use sim::town::{Command, Cover, Refusal, Tile, Town};
use sim::world::Errand;

use crate::draft::{self, Draft, Grab};
use crate::draw::MapEdits;
use crate::field::{self, Fight, Lead};
use crate::iso::TILE_H;
use crate::place::{self, Beside};
use crate::sound::Dial;
use crate::story::{self, Stage};
use crate::ui::panel::Tab;
use crate::ui::scroll::{Pages, Press, Seen, is_under};
use crate::ui::threats::endangered;
use crate::workshop::Stall;
use crate::{Art, Camera, Look, Turns, World, route, turn_view};

/// Moving less than this, in logical pixels, is a tap.
pub const TAP_SLOP: f32 = 10.0;

/// A second finger this many seconds after a drawing began is a hand resting on
/// the screen or the start of a pinch, and what was drawn stays.
const MEANT: f32 = 0.3;

/// How much of its room for a good a store may use, in percent, as tapping
/// goes through them.
const SHARES: [i32; 4] = [100, 50, 25, 0];

/// Said once, as such a town is opened.
pub const CHANGED: &str = "The adventure has changed since you began this town, which stays \
     as it was. To play the new one, start again under Games.";

/// The one that follows, and the first after the last.
fn after<T: Copy + PartialEq>(all: &[T], now: &T) -> T {
    let at = all.iter().position(|x| x == now);
    all[at.map_or(0, |i| (i + 1) % all.len())]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// Drag to move the view, tap to inspect.
    Look,
    Road,
    Build(KindId),
    Roadblock,
    Clear,
}

/// Someone to deal with besides the people of the town, by position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    God(usize),
    Hero(usize),
    Monster(usize),
    City(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// Gods, heroes and monsters.
    Gods,
    /// The map of the world.
    World,
    /// Where people work, and who gets workers first.
    Work,
    /// Soldiers, and who is on the way to attack.
    Army,
    /// Money, people and goods over the last year.
    Books,
}

impl Page {
    /// Whether the adventure has anything for it.
    pub fn is_in(self, a: &Adventure) -> bool {
        match self {
            Page::Gods => !(a.gods.is_empty() && a.heroes.is_empty() && a.monsters.is_empty()),
            Page::World => !a.cities.is_empty(),
            Page::Work => a.buildings.iter().any(|b| b.jobs > 0),
            Page::Army => a.war.is_some(),
            Page::Books => true,
        }
    }
}

#[derive(Resource)]
pub struct Play {
    pub tool: Tool,
    /// The category of buildings on show.
    pub menu: Option<usize>,
    /// Building IDs grouped by the displayed menus, refreshed with the town UI.
    pub build_groups: Vec<Vec<KindId>>,
    pub coverage: Option<usize>,
    /// The last one that was open.
    last_menu: Option<usize>,
    /// Shown on the map, and done when the player confirms.
    pub plan: Option<Command>,
    /// The road being planned. It waits while another tool is in hand.
    road: Option<Draft>,
    /// How it was before each change to it.
    roads: Vec<Option<Draft>>,
    /// Where the part of it that is held was led last.
    led: Option<Tile>,
    pub selected: Option<u32>,
    /// What its panel shows.
    pub tab: Tab,
    /// Soldiers on the map, instead of a building.
    pub squad: Option<u32>,
    /// Who was tapped last and spoke.
    pub heard: Option<Heard>,
    /// How often anyone was, so that they do not repeat themselves.
    taps: usize,
    pub paused: bool,
    /// How fast time passes when not paused: a place in [`SPEEDS`].
    pub speed: usize,
    pub page: Option<Page>,
    /// Whom on that page.
    pub who: Option<Who>,
    /// The town before each change since it was paused.
    past: Vec<Town>,
    /// Something to tell the player until they do something.
    pub notice: Option<String>,
    /// What is shown instead of the town, the one that the player sees last.
    pub stages: Vec<Stage>,
    /// Index in the current library's civilization groups. None shows everything.
    pub civilization: Option<usize>,
    /// How hard the new town should be, once the player has chosen.
    pub level: Option<usize>,
    /// The news that a scene or a chapter's page has told of.
    pub told: Option<News>,
    /// The town was begun with another version of its adventure.
    pub stale: bool,
    /// Showing what the workshop has, and what to do there next.
    pub shopping: bool,
    pub stall: Option<Stall>,
    /// Asked to choose a file with an adventure.
    pub picks: bool,
    /// The player turned it to the next level.
    pub dial: Option<Dial>,
    pub reduced_motion: bool,
    /// What they just did, for it to be heard.
    pub did: Option<Moment>,
    pub archive: Option<crate::archive::Op>,
    pub leaving: Leaving,
    /// The goals are out of the way, all but their heading.
    pub goals_folded: bool,
    /// Goods to and from what is selected.
    pub trips: Vec<crate::trips::Trip>,
    /// A battle in its own scene.
    pub fight: Fight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaving {
    No,
    /// Waiting for the player to confirm giving up this town.
    Asked,
    /// Begin this game again.
    Again,
    AskedArchive(crate::archive::Op),
    Restore(usize),
    AskedReset,
    Reset,
    /// Waiting for the player to confirm removing this game.
    AskedRemove,
    /// Remove this game and its town, and go to the first one.
    Remove,
    /// Go to another game, by its position.
    To(usize),
    /// Begin this game at one of its levels of difficulty.
    At(usize),
    Sail(usize),
    Home,
}

pub fn leaves(play: Res<Play>) -> bool {
    is_leaving(&play)
}

pub fn is_leaving(play: &Play) -> bool {
    matches!(
        play.leaving,
        Leaving::Again
            | Leaving::Restore(_)
            | Leaving::Reset
            | Leaving::Remove
            | Leaving::To(_)
            | Leaving::At(_)
            | Leaving::Sail(_)
            | Leaving::Home
    )
}

impl Default for Play {
    fn default() -> Self {
        Self {
            tool: Tool::Look,
            menu: None,
            build_groups: Vec::new(),
            coverage: None,
            last_menu: None,
            plan: None,
            road: None,
            roads: Vec::new(),
            led: None,
            selected: None,
            tab: Tab::Now,
            squad: None,
            heard: None,
            taps: 0,
            paused: false,
            speed: NORMAL,
            page: None,
            who: None,
            past: Vec::new(),
            notice: None,
            stages: Vec::new(),
            civilization: None,
            level: None,
            told: None,
            stale: false,
            shopping: false,
            stall: None,
            picks: false,
            dial: None,
            reduced_motion: false,
            did: None,
            archive: None,
            leaving: Leaving::No,
            goals_folded: false,
            trips: Vec::new(),
            fight: Fight::default(),
        }
    }
}

#[derive(Resource, Default)]
pub struct Marks {
    pub tiles: Vec<(Tile, [f32; 4])>,
    pub buildings: Vec<(u32, Color)>,
    /// The edge of a planned building: a tile, which side of it, and a colour
    /// that tells what it touches.
    pub edges: Vec<(Tile, usize, [f32; 4])>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Sail(usize),
    Tool(Tool),
    Coverage(usize),
    /// Show or hide the buildings of a category.
    Menu(usize),
    /// Show the categories, and the buildings of the one that was open last.
    Build,
    /// Stop time, or let it go on at the speed it had.
    Pause,
    Slower,
    Faster,
    Undo,
    Turn,
    /// Move the planned building one tile, clockwise from up-right on screen.
    Nudge(usize),
    FindSite,
    /// Fold the goals away, or show them again.
    Goals,
    /// Fill the screen with this.
    Show(Stage),
    /// The next page of the scene, or on after the last one.
    Next,
    /// How hard the new town should be.
    Choose(usize),
    Civilization(Option<usize>),
    /// Go on from what fills the screen, into the town if it is a briefing.
    Begin,
    /// Put away what fills the screen.
    Leave,
    /// Back to the town that is being played.
    Stay,
    /// Bring in another one from a file.
    Pick,
    /// Look for others in the workshop.
    Workshop(Stall),
    /// Go to one of them. The town here is kept.
    Open(usize),
    /// Give up this town for a new one, once confirmed.
    Restart,
    ResetProgress,
    Archive(crate::archive::Op),
    /// Remove a game that the player brought in, once confirmed.
    Remove,
    /// Show or hide it.
    Page(Page),
    About(Who),
    Back,
    /// Asks it of a god, a hero or a city at once. A deal is turned on or off.
    Errand(Errand),
    /// The chosen squad leaves its place and goes after any enemy.
    Charge,
    /// On a battlefield, or on the way there and back.
    Lead(Lead),
    /// Workers for this kind of building sooner, later or not at all.
    Staff(KindId),
    /// The same for the selected building's kind.
    StaffThis,
    /// Another part of the selected building's panel.
    Tab(Tab),
    /// Plan a road to the selected building.
    Link,
    /// More or less room for this good in the selected store.
    Keep(GoodId),
    Confirm,
    Cancel,
    /// To the news on show.
    Answer(bool),
    /// Louder, quieter or not at all.
    Loudness(Dial),
    ToggleMotion,
}

/// A button on screen.
#[derive(Component)]
pub struct Act(pub Action);

/// Part of the interface that keeps touches from reaching the map.
#[derive(Component)]
pub struct Solid;

/// The finger or mouse button being held, if any.
#[derive(Resource, Default, Debug, PartialEq)]
pub enum Hold {
    #[default]
    Idle,
    /// It began on the interface: a button to press, or a row to scroll.
    OnPanel(Press<Action>),
    /// Given up.
    Ignored,
    /// Not yet known whether this is a tap or a drag.
    Pressed {
        at: Vec2,
        tile: Tile,
        spot: Vec2,
        on_plan: bool,
        grab: Option<Grab>,
        walker: Option<u32>,
        before: Before,
    },
    Panning,
    Drawing {
        from: Tile,
        /// The same, as a point of the map.
        spot: Vec2,
        /// The part of the planned road that moves.
        grab: Option<Grab>,
        since: f32,
        before: Before,
    },
    /// Two fingers, until both are lifted.
    Pinching,
    /// A box around squads on a battlefield, from here.
    Boxing(Vec2),
}

/// The plan when a finger came down.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Before {
    plan: Option<Command>,
    road: Option<Draft>,
}

impl Hold {
    pub fn pans(&self) -> bool {
        matches!(self, Hold::Idle | Hold::Panning | Hold::Pinching)
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Play>()
        .init_resource::<Hold>()
        .add_systems(
            Update,
            (
                gesture,
                keyboard,
                keep_pace,
                story::tell_of_the_end,
                story::tell,
                crate::trips::follow,
            )
                .chain()
                .before(Look)
                .run_if(crate::playing),
        )
        // After the view has moved, so that they stay on the road.
        .add_systems(
            PostUpdate,
            draft::show_handles
                .before(bevy::ui::UiSystems::Prepare)
                .run_if(crate::playing),
        );
}

pub fn running(play: Res<Play>) -> bool {
    !play.stands()
}

/// Of the normal speed, in percent.
pub const SPEEDS: [u32; 7] = [25, 50, 75, 100, 150, 200, 300];
const NORMAL: usize = 3;

impl Play {
    /// Whether time stands still: the player paused it, or a page of the
    /// story is over the town.
    pub fn stands(&self) -> bool {
        self.paused || !self.stages.is_empty()
    }

    /// How far everyone is drawn between their last step and this one. The
    /// clock behind `part` runs on while time stands still.
    pub fn within_step(&self, part: f32) -> f32 {
        if self.stands() { 1.0 } else { part }
    }

    /// "1x", "1.5x" and so on.
    pub fn speed_in_words(&self) -> String {
        format!("{}x", f64::from(SPEEDS[self.speed]) / 100.0)
    }

    /// A new town begins with its story.
    pub fn welcome(town: &Town) -> Self {
        Self {
            stages: story::beginning(town),
            ..Self::default()
        }
    }

    /// The game goes on with a town from before, of this adventure.
    pub fn welcome_back(town: &Town, adventure: &Adventure) -> Self {
        let new = Self::welcome(town);
        if !new.stages.is_empty() {
            return new;
        }
        // A town keeps to the rules it was begun with.
        let saved = &town.rules().adventure;
        // Adding a library label does not change the rules of an existing town.
        let same = town.colony().is_some() || {
            let current = match town.rules().difficulty() {
                Some(level) => adventure.at(&level.id),
                None => Some(adventure.clone()),
            };
            current.is_some_and(|mut a| {
                if let (Some(new), Some(old)) = (&mut a.campaign, &saved.campaign) {
                    new.civilization.clone_from(&old.civilization);
                }
                a == *saved
            })
        };
        let changed = if same { "" } else { CHANGED };
        let name = &adventure.name;
        Self {
            paused: true,
            notice: Some(format!(
                "Welcome back to {name}. {changed} Tap Play to go on."
            )),
            stale: !same,
            ..Self::default()
        }
    }

    /// Whether the player has to answer Confirm or Cancel.
    pub fn asks(&self) -> bool {
        self.plan.is_some()
            || matches!(
                self.leaving,
                Leaving::Asked
                    | Leaving::AskedRemove
                    | Leaving::AskedReset
                    | Leaving::AskedArchive(_)
            )
    }

    pub fn can_undo(&self) -> bool {
        self.can_undo_road() || self.paused && !self.past.is_empty()
    }

    fn can_undo_road(&self) -> bool {
        self.tool == Tool::Road && !self.roads.is_empty()
    }

    /// The road being planned, while it can be changed.
    pub fn draft(&self) -> Option<&Draft> {
        self.road.as_ref().filter(|_| self.tool == Tool::Road)
    }

    fn plan_road(&mut self, road: Option<Draft>) {
        self.plan = road.as_ref().map(|r| Command::Road(r.path().to_vec()));
        self.road = road;
    }

    /// A change to the planned road is complete, and can be undone.
    fn keep_road(&mut self, before: Option<Draft>, town: &Town) {
        if self.tool == Tool::Road && self.road != before {
            let road = self.road.take().map(|r| r.simple(town));
            self.plan_road(road);
            self.roads.push(before);
        }
    }

    /// The finger is gone, whether it was lifted or not.
    fn let_go(&mut self, hold: &mut Hold, town: &Town) {
        if let Hold::Drawing { before, .. } = std::mem::take(hold) {
            self.keep_road(before.road, town);
        }
    }

    pub fn planned_building(&self) -> Option<(KindId, Tile)> {
        match self.plan {
            Some(Command::Build(kind, at)) => Some((kind, at)),
            _ => None,
        }
    }

    /// Close enough to take hold of it. Some buildings are smaller than a finger.
    fn is_near_plan(&self, spot: Vec2, town: &Town) -> bool {
        const MARGIN: f32 = 0.75;
        self.planned_building().is_some_and(|(kind, (x, y))| {
            let half = town.rules().kinds[kind].size as f32 / 2.0;
            let from_middle = spot - Vec2::new(x as f32, y as f32) - half;
            from_middle.abs().max_element() <= half + MARGIN
        })
    }

    fn plan_covers(&self, tile: Tile, town: &Town) -> bool {
        match &self.plan {
            Some(Command::Road(tiles) | Command::Remove(tiles)) => tiles.contains(&tile),
            Some(Command::Roadblock(at)) => *at == tile,
            Some(Command::Build(kind, at)) => footprint(town, *kind, *at).any(|t| t == tile),
            Some(Command::Row(_, tiles)) => tiles.contains(&tile),
            _ => false,
        }
    }

    /// What the tool would do for a drag, or a tap when both ends are the same.
    /// `spot` is the finger's place in the last tile.
    fn propose(&mut self, from: Tile, to: Tile, spot: Vec2, town: &Town) {
        self.plan = match self.tool {
            Tool::Look => None,
            Tool::Road => return self.plan_road(Some(Draft::new(town, from, to))),
            Tool::Clear => Some(Command::Remove(route::corner_path(from, to))),
            Tool::Roadblock => Some(Command::Roadblock(to)),
            Tool::Build(kind) if in_rows(town, kind) => {
                Some(row(town, kind, Vec::new(), route::corner_path(from, to)))
            }
            Tool::Build(kind) => {
                let at = place::centred(town, kind, spot);
                Some(Command::Build(kind, place::snapped(town, kind, at)))
            }
        };
    }

    /// Moves the planned building by exactly one tile, wherever that is.
    pub fn nudge(&mut self, step: Tile, town: &Town) {
        if let Some(Command::Build(kind, at)) = &mut self.plan {
            let most = town.size() - town.rules().kinds[*kind].size;
            at.0 = (at.0 + step.0).clamp(0, most);
            at.1 = (at.1 + step.1).clamp(0, most);
        }
    }

    /// Lets a walker of this kind speak, if it has anything to say.
    fn hear(&mut self, id: u32, kind: Option<usize>, town: &Town) -> bool {
        let said = kind.and_then(|kind| {
            self.taps += 1;
            let saying = town.saying(kind, id as usize + self.taps)?;
            Some(Heard {
                id,
                kind,
                text: saying.text.clone(),
                voice: saying.voice.clone(),
                tap: self.taps,
            })
        });
        self.heard = said;
        self.heard.is_some()
    }

    /// The player tapped someone in the streets.
    pub fn greet(&mut self, id: u32, town: &Town) -> bool {
        let walker = town.walkers().iter().find(|w| w.id == id);
        if !self.hear(id, walker.map(|w| w.looks), town) {
            return false;
        }
        (self.selected, self.squad) = (None, None);
        true
    }

    /// Tapping a plan a second time confirms it.
    fn tap(&mut self, tile: Tile, spot: Vec2, on_plan: bool, town: &mut Town) -> bool {
        self.heard = None;
        if self.tool == Tool::Look {
            if let Some(squad) = squad_at(town, spot) {
                let of = |s: &&sim::war::Squad| s.id == squad;
                let looks = town.squads().iter().find(of).map(|s| {
                    let troop = &town.rules().adventure.troops[s.troop];
                    content::find(&town.rules().adventure.walkers, &troop.walker)
                });
                self.hear(squad, looks.flatten(), town);
                self.squad = Some(squad);
                self.selected = None;
                (self.page, self.who) = (None, None);
                return false;
            }
            if let Some(squad) = self.squad {
                let to = Some(tile);
                let post = Command::Errand(Errand::Post { squad, to });
                if town.check(&post).is_ok() {
                    return self.decide(post, town);
                }
            }
            self.squad = None;
            let before = self.selected;
            self.selected = match town.cover(tile) {
                Some(Cover::Building(id) | Cover::Gate(id)) => Some(id),
                _ => None,
            };
            if self.selected != before {
                self.tab = Tab::Now;
            }
        } else if self.tool == Tool::Road {
            // Never builds: a finger that meant to move the road would.
            let before = self.road.clone();
            match &before {
                None => self.propose(tile, tile, spot, town),
                Some(road) => {
                    if let Some(longer) = road.extended(town, tile) {
                        self.plan_road(Some(longer));
                    }
                }
            }
            self.keep_road(before, town);
        } else if let (Some(Command::Row(kind, tiles)), false) = (&self.plan, on_plan) {
            // One more of them, or one fewer.
            let (kind, mut tiles) = (*kind, tiles.clone());
            self.plan = match tiles.iter().position(|&t| t == tile) {
                None => Some(row(town, kind, tiles, vec![tile])),
                Some(at) => {
                    tiles.remove(at);
                    (!tiles.is_empty()).then_some(Command::Row(kind, tiles))
                }
            };
        } else if self.plan_covers(tile, town) {
            return self.confirm(town);
        } else if on_plan {
            // On the picture but behind where it stands. It could mean either
            // to build it or to move it back, so it does neither.
        } else {
            let before = self.plan.clone();
            self.propose(tile, tile, spot, town);
            // Such as the same place, further from the finger.
            if self.plan == before {
                return self.confirm(town);
            }
        }
        false
    }

    /// As if the player tapped a building without a road.
    pub fn tap_unlinked(&mut self, town: &mut Town) {
        let first = unlinked(town).next().and_then(|id| town.building(id));
        if let Some(at) = first.map(|b| (b.x, b.y)) {
            self.tap(at, middle_of(at), false, town);
        }
    }

    /// Whether the town changed. A plan that is refused stays, to be moved.
    fn confirm(&mut self, town: &mut Town) -> bool {
        let Some(plan) = &self.plan else { return false };
        if town.check(plan).is_err() {
            return false;
        }
        if self.paused {
            self.past.push(town.clone());
        }
        let done = town.apply(plan).is_ok();
        self.did = match plan {
            Command::Remove(_) => Some(Moment::Clear),
            Command::Errand(_) => self.did,
            _ => Some(Moment::Build),
        };
        if matches!(plan, Command::Road(_)) {
            self.road = None;
            self.roads.clear();
        }
        self.plan = None;
        done
    }

    /// The building the player looks at, while nothing else is being said.
    pub fn inspected(&self) -> Option<u32> {
        let busy = self.plan.is_some()
            || self.notice.is_some()
            || self.page.is_some()
            || self.leaving != Leaving::No;
        self.selected.filter(|_| !busy)
    }

    /// The part of its panel to show, which every building has not.
    pub fn tab_of(&self, town: &Town) -> Tab {
        let tabs = self.inspected().map(|id| crate::ui::panel::tabs(town, id));
        let has = tabs.is_some_and(|t| t.contains(&self.tab));
        if has { self.tab } else { Tab::Now }
    }

    fn staff(&mut self, kind: KindId, town: &mut Town) -> bool {
        let next = after(&Staffing::ALL, &town.staffing(kind));
        self.decide(Command::Staff(kind, next), town)
    }

    /// Done at once, as it costs nothing. Whether the town changed.
    fn decide(&mut self, command: Command, town: &mut Town) -> bool {
        if town.check(&command).is_err() {
            return false;
        }
        if self.paused {
            self.past.push(town.clone());
        }
        town.apply(&command).is_ok()
    }

    /// Puts away whatever is open, and takes this tool in hand.
    fn take(&mut self, tool: Tool, town: &Town) {
        self.tool = tool;
        self.coverage = None;
        if !matches!(tool, Tool::Build(_)) {
            self.menu = None;
        }
        self.plan = None;
        if tool == Tool::Road {
            let road = self.road.take().map(|r| r.checked(town));
            self.plan_road(road);
        }
        self.selected = None;
        self.squad = None;
        self.heard = None;
        self.shopping = false;
        (self.page, self.who) = (None, None);
    }

    pub(crate) fn put_away(&mut self, town: &Town) {
        self.take(Tool::Look, town);
    }

    /// Whether the town changed.
    pub fn act(&mut self, action: Action, town: &mut Town) -> bool {
        if let Action::Lead(lead) = action {
            // Taking back something in the town would take back the orders too.
            self.past.clear();
            self.fight.lead(lead, town);
            return false;
        }
        if let Action::Answer(yes) = action {
            // Whatever else the player was doing goes on. A request that
            // cannot be met stays, and says what is missing.
            let _ = town.apply(&Command::Answer(yes));
            return false;
        }
        if action == Action::Goals {
            self.goals_folded = !self.goals_folded;
            return false;
        }
        // First things first.
        let builds = matches!(
            action,
            Action::Tool(_)
                | Action::Coverage(_)
                | Action::Menu(_)
                | Action::Build
                | Action::Page(_)
        );
        if self.stage().is_some() && (builds || action == Action::Pause) {
            return false;
        }
        self.notice = None;
        let asked = std::mem::replace(&mut self.leaving, Leaving::No);
        if self.act_on_stage(action, town) {
            return false;
        }
        match action {
            Action::Archive(op) => {
                use crate::archive::Op;
                match op {
                    Op::Export(_) | Op::Import => self.archive = Some(op),
                    Op::Save(i) if crate::archive::read(i).is_err() => self.archive = Some(op),
                    _ => self.leaving = Leaving::AskedArchive(op),
                }
            }
            Action::Confirm if matches!(asked, Leaving::AskedArchive(_)) => {
                if let Leaving::AskedArchive(op) = asked {
                    match op {
                        crate::archive::Op::Load(i) => self.leaving = Leaving::Restore(i),
                        _ => self.archive = Some(op),
                    }
                }
            }
            Action::Confirm if asked == Leaving::Asked => self.leaving = Leaving::Again,
            Action::Confirm if asked == Leaving::AskedReset => self.leaving = Leaving::Reset,
            Action::ResetProgress if self.stage() == Some(crate::story::Stage::Sound) => {
                self.leaving = Leaving::AskedReset;
            }
            Action::ResetProgress => return false,
            Action::Confirm if asked == Leaving::AskedRemove => self.leaving = Leaving::Remove,
            Action::Sail(index) => self.leaving = Leaving::Sail(index),
            Action::Open(game) => self.leaving = Leaving::To(game),
            Action::Workshop(stall) => {
                self.put_away(town);
                self.shopping = stall != Stall::Close;
                self.stall = Some(stall);
            }
            Action::Restart => {
                self.put_away(town);
                self.leaving = Leaving::Asked;
            }
            Action::Remove => {
                self.put_away(town);
                self.leaving = Leaving::AskedRemove;
            }
            Action::Coverage(service) => {
                if service < town.rules().adventure.services.len() {
                    self.take(Tool::Look, town);
                    self.coverage = Some(service);
                }
            }
            Action::Tool(tool) => self.take(tool, town),
            Action::Page(page) => {
                let open = self.page != Some(page);
                self.act(Action::Tool(Tool::Look), town);
                self.page = open.then_some(page);
            }
            Action::About(who) => self.who = Some(who),
            Action::Back => self.who = None,
            Action::Errand(mut errand) => {
                if let Errand::Deal {
                    city,
                    sells,
                    deal,
                    on,
                } = &mut errand
                {
                    *on = !town.deals_in(*city, *sells, *deal);
                }
                self.plan = Some(Command::Errand(errand));
                let refused = town.check(&Command::Errand(errand)).err();
                self.confirm(town);
                self.plan = None;
                self.notice = refused.map(|r| explain(r, &town.rules().adventure));
            }
            Action::Charge => {
                if let Some(squad) = self.squad {
                    let post = Errand::Post { squad, to: None };
                    return self.decide(Command::Errand(post), town);
                }
            }
            Action::Staff(kind) => return self.staff(kind, town),
            Action::StaffThis => {
                if let Some(b) = self.inspected().and_then(|id| town.building(id)) {
                    return self.staff(b.kind, town);
                }
            }
            Action::Tab(tab) => self.tab = tab,
            Action::Link => {
                let chosen = self.inspected().and_then(|id| town.building(id));
                if let Some(at) = chosen.map(|b| (b.x, b.y)) {
                    // A road that waits elsewhere would be led on to it.
                    (self.road, self.roads) = (None, Vec::new());
                    self.act(Action::Tool(Tool::Road), town);
                    self.tap(at, middle_of(at), false, town);
                }
            }
            Action::Keep(good) => {
                if let Some(store) = self.inspected() {
                    let share = after(&SHARES, &town.share_kept(store, good));
                    return self.decide(Command::Keep { store, good, share }, town);
                }
            }
            Action::Menu(category) => {
                let open = self.menu != Some(category);
                self.act(Action::Tool(Tool::Look), town);
                self.menu = open.then_some(category);
                self.last_menu = Some(category);
            }
            Action::Build => {
                let known = crate::ui::known_categories(town, &self.build_groups);
                let last = self.last_menu.filter(|&m| known.get(m) == Some(&true));
                if let Some(category) = last.or_else(|| known.iter().position(|&k| k)) {
                    self.menu = None;
                    self.act(Action::Menu(category), town);
                }
            }
            Action::Pause => {
                self.paused = !self.paused;
                self.past.clear();
            }
            Action::Slower => self.speed = self.speed.saturating_sub(1),
            Action::Faster => self.speed = (self.speed + 1).min(SPEEDS.len() - 1),
            Action::Undo if self.can_undo_road() => {
                let before = self.roads.pop().flatten().map(|r| r.checked(town));
                self.plan_road(before);
            }
            Action::Undo => {
                if let Some(before) = self.past.pop_if(|_| self.paused) {
                    *town = before;
                    return true;
                }
            }
            Action::Confirm => return self.confirm(town),
            Action::Cancel => {
                // Even that can be undone.
                if self.draft().is_some() {
                    self.roads.push(self.road.take());
                }
                self.plan = None;
                self.selected = None;
                self.squad = None;
                self.heard = None;
            }
            Action::Pick => self.picks = true,
            Action::Loudness(dial) => self.dial = Some(dial),
            Action::ToggleMotion => {
                self.reduced_motion = !self.reduced_motion;
                let value = if self.reduced_motion {
                    "reduced"
                } else {
                    "full"
                };
                if let Err(problem) = crate::saves::store::write("motion", value) {
                    self.notice = Some(format!("Could not save motion preference: {problem}"));
                }
            }
            Action::Turn
            | Action::Show(_)
            | Action::Next
            | Action::Civilization(_)
            | Action::Choose(_)
            | Action::Begin
            | Action::Leave
            | Action::Stay
            | Action::FindSite
            | Action::Nudge(_)
            | Action::Goals
            | Action::Answer(_)
            | Action::Lead(_) => {}
        }
        false
    }

    /// Use the same visit expiry as housing and emergency response.
    pub fn service_map(&self, town: &Town) -> (Marks, usize, usize) {
        let mut marks = Marks::default();
        let (mut served, mut total) = (0, 0);
        let Some(service) = self.coverage else {
            return (marks, 0, 0);
        };
        let rules = town.rules();
        let protective = rules.hazards.iter().any(|h| h.service == Some(service));
        for (id, b) in town.buildings() {
            if !town.is_built(id) {
                continue;
            }
            let kind = town.kind(b);
            if kind
                .round
                .as_ref()
                .is_some_and(|r| r.services.contains(&service))
            {
                marks.buildings.push((id, Color::srgb(0.35, 0.75, 1.0)));
                continue;
            }
            let mut risk = 0;
            let covered = if protective {
                let mut matching = town
                    .risks(id)
                    .into_iter()
                    .filter(|(h, _, _)| rules.hazards[*h].service == Some(service))
                    .peekable();
                if matching.peek().is_none() {
                    continue;
                }
                let mut kept = true;
                for (h, n, safe) in matching {
                    kept &= safe && town.struck(id).is_none_or(|(hit, _)| hit != h);
                    risk = risk.max(if town.struck(id).is_some_and(|(hit, _)| hit == h) {
                        100
                    } else {
                        n
                    });
                }
                kept
            } else if kind.is_home() {
                town.met(b, sim::rules::Need::Service(service))
            } else {
                continue;
            };
            total += 1;
            served += usize::from(covered);
            let colour = if covered {
                Color::srgb(0.35, 1.0, 0.53)
            } else if risk >= crate::ui::threats::CLOSE {
                Color::srgb(1.0, 0.14, 0.12)
            } else {
                Color::srgb(1.0, 0.58, 0.22)
            };
            marks.buildings.push((id, colour));
        }
        (marks, served, total)
    }

    /// What to colour: the plan or selection, and what it would reach.
    pub fn marks(&self, town: &Town) -> Marks {
        if self.coverage.is_some() {
            return self.service_map(town).0;
        }
        const GOOD: [f32; 4] = [0.25, 1.0, 0.35, 0.8];
        const BAD: [f32; 4] = [0.95, 0.12, 0.08, 0.75];
        const ROUTE: [f32; 4] = [0.15, 0.4, 1.0, 0.45];
        let served = Color::srgb(0.5, 0.75, 1.0);
        let chosen = Color::srgb(1.0, 0.95, 0.45);
        let doomed = Color::srgb(1.0, 0.45, 0.4);
        let mut marks = Marks::default();
        // Still there for when the player comes back to it.
        if let (Some(road), None) = (&self.road, self.draft()) {
            const WAITS: [f32; 4] = [1.0, 1.0, 1.0, 0.45];
            marks.tiles.extend(road.path().iter().map(|&t| (t, WAITS)));
        }
        let lay_appeal = |town: &Town, kind: KindId, marks: &mut Marks| {
            if town.rules().kinds[kind].minds_appeal() {
                marks.tiles.extend(appeal(town));
            }
        };
        // At the back, so that whatever else marks a home shows instead.
        let slipping = |town: &Town, marks: &mut Marks| {
            let homes = town.homes_about_to_shrink();
            marks.buildings.extend(homes.map(|id| (id, FADING)));
            let all = town.buildings().map(|(id, _)| id);
            let near = all.filter(|&id| endangered(town, id).next().is_some());
            marks.buildings.extend(near.map(|id| (id, NEARING)));
        };
        let reach = |town: &Town, id: u32, marks: &mut Marks| {
            let mut route = town.reach(id);
            let houses = town.houses_along(&route).into_iter();
            marks.buildings.extend(houses.map(|id| (id, served)));
            route.sort_unstable();
            route.dedup();
            marks.tiles.extend(route.into_iter().map(|t| (t, ROUTE)));
        };
        let lay_unlinked = |town: &Town, marks: &mut Marks| {
            if self.tool != Tool::Look {
                marks
                    .buildings
                    .extend(unlinked(town).map(|id| (id, NO_ROAD)));
            }
        };
        if let Tool::Build(kind) = self.tool
            && let Some(ground) = place::required_ground(town, kind)
        {
            let preview = self
                .planned_building()
                .map(|(_, at)| footprint(town, kind, at).collect::<Vec<_>>())
                .unwrap_or_default();
            for y in 0..town.size() {
                for x in 0..town.size() {
                    let tile = (x, y);
                    if town.terrain(tile) == Some(ground)
                        && town.cover(tile) == Some(Cover::Empty)
                        && !preview.contains(&tile)
                    {
                        marks.tiles.push((tile, [0.0, 0.85, 1.0, 0.48]));
                    }
                }
            }
        }
        let Some(plan) = &self.plan else {
            let squad = town.squads().iter().find(|s| Some(s.id) == self.squad);
            if let Some(post) = squad.and_then(|s| s.post) {
                marks.tiles.push((post, [1.0, 0.95, 0.45, 0.7]));
            }
            if let Some(b) = self.selected.and_then(|id| town.building(id)) {
                let id = self.selected.unwrap_or_default();
                if town.kind(b).round.is_some() {
                    reach(town, id, &mut marks);
                }
                lay_appeal(town, b.kind, &mut marks);
                marks.buildings.push((id, chosen));
            } else if let Tool::Build(kind) = self.tool {
                lay_appeal(town, kind, &mut marks);
            }
            lay_unlinked(town, &mut marks);
            slipping(town, &mut marks);
            return marks;
        };
        // Try it on a copy, to show exactly what would happen.
        let mut after = town.clone();
        let allowed = after.apply(plan).is_ok();
        let newest = after.buildings().last().map(|(id, _)| id);
        if let &Command::Build(kind, _) = plan {
            lay_appeal(&after, kind, &mut marks);
            if let (true, Some(id)) = (allowed, newest)
                && town.rules().kinds[kind].round.is_some()
            {
                reach(&after, id, &mut marks);
            }
        }
        // Only what is in the way is red, if it is one tile or another.
        let on_road = matches!(plan, Command::Road(_));
        let in_the_way =
            |tile: Tile| !route::could_be_road(town, &[tile]) || !on_road && town.is_road(tile);
        let colour = |tiles: &[Tile], tile: Tile| {
            let some = tiles.iter().any(|&t| in_the_way(t));
            match allowed || some && !in_the_way(tile) {
                true => GOOD,
                false => BAD,
            }
        };
        match plan {
            Command::Road(tiles) => {
                marks.tiles.extend(tiles.iter().map(|&t| {
                    let tint = if allowed && town.water(t) {
                        [1.0, 0.72, 0.18, 0.85]
                    } else {
                        colour(tiles, t)
                    };
                    (t, tint)
                }));
            }
            Command::Row(_, tiles) => {
                marks
                    .tiles
                    .extend(tiles.iter().map(|&t| (t, colour(tiles, t))));
            }
            Command::Roadblock(tile) => {
                marks.tiles.push((*tile, if allowed { GOOD } else { BAD }));
            }
            Command::Build(kind, at) => {
                let tiles: Vec<Tile> = footprint(town, *kind, *at).collect();
                marks
                    .tiles
                    .extend(tiles.iter().map(|&t| (t, colour(&tiles, t))));
                let edge = place::edge(town, *kind, *at).into_iter();
                marks.edges.extend(edge.map(|(tile, side, beside)| {
                    let colour = match beside {
                        Beside::Nothing => [1.0, 1.0, 1.0, 0.35],
                        Beside::Road => ON_ROAD,
                        Beside::LooseRoad => [1.0, 0.45, 0.05, 1.0],
                        Beside::Building(_) => FLUSH,
                    };
                    (tile, side, colour)
                }));
            }
            Command::Remove(tiles) => {
                for tile in town.bridge_removal(tiles) {
                    match town.cover(tile) {
                        Some(Cover::Building(id) | Cover::Gate(id)) => {
                            marks.buildings.push((id, doomed));
                        }
                        _ => marks.tiles.push((tile, BAD)),
                    }
                }
            }
            Command::Answer(_)
            | Command::Errand(_)
            | Command::Staff(..)
            | Command::Keep { .. }
            | Command::Battle(_) => {}
        }
        // With the plan done, so that they change as a road reaches them.
        lay_unlinked(&after, &mut marks);
        slipping(&after, &mut marks);
        marks
    }

    /// Follows one finger or the mouse. Returns whether the town changed.
    fn follow(&mut self, hold: &mut Hold, touch: Touching, town: &mut Town) -> bool {
        if touch.fingers >= 2 {
            match hold {
                Hold::Drawing { since, .. } if touch.now - *since > MEANT => {
                    self.let_go(hold, town);
                }
                // The first finger was not drawing after all.
                Hold::Pressed { before, .. } | Hold::Drawing { before, .. } => {
                    let before = std::mem::take(before);
                    (self.plan, self.road) = (before.plan, before.road);
                }
                _ => {}
            }
            *hold = Hold::Pinching;
            return false;
        }
        if touch.down && *hold == Hold::Idle {
            self.led = None;
            *hold = match touch.on_ui {
                true => Hold::Ignored,
                false => touch.pressed(),
            };
            if let Hold::Pressed { before, .. } = hold {
                before.plan = self.plan.clone();
                before.road = self.road.clone();
            }
        }
        if let Hold::Pressed {
            at,
            tile,
            spot,
            on_plan,
            grab,
            before,
            ..
        } = &mut *hold
            && at.distance(touch.at) > TAP_SLOP
        {
            let draws = match self.tool {
                Tool::Clear => true,
                // Once there is a road, only from the road itself.
                Tool::Road => self.road.is_none() || grab.is_some(),
                Tool::Look => false,
                // Once there are some, only from those.
                Tool::Build(kind) if in_rows(town, kind) => match &self.plan {
                    Some(Command::Row(_, tiles)) => tiles
                        .iter()
                        .any(|t| (t.0 - tile.0).abs().max((t.1 - tile.1).abs()) <= 1),
                    _ => true,
                },
                // Drag the building itself to move it, or elsewhere to look around.
                Tool::Build(_) => *on_plan || self.is_near_plan(*spot, town),
                Tool::Roadblock => self.plan_covers(*tile, town),
            };
            *hold = match draws {
                true => Hold::Drawing {
                    from: *tile,
                    spot: *spot,
                    grab: *grab,
                    since: touch.now,
                    before: std::mem::take(before),
                },
                false => Hold::Panning,
            };
        }
        if let Hold::Drawing {
            from,
            spot,
            grab,
            before,
            ..
        } = &*hold
        {
            match (self.tool, &before.plan) {
                (Tool::Road, _) if let (Some(road), Some(grab)) = (&before.road, *grab) => {
                    // As far as the finger went, so that the finger does not
                    // have to cover it.
                    let to = road.stop(grab).map_or(touch.tile, |stop| {
                        let (moved, last) = (touch.spot - *spot, town.size() - 1);
                        let to = middle_of(stop) + moved;
                        let on_map = |v: f32| (v.floor() as i32).clamp(0, last);
                        (on_map(to.x), on_map(to.y))
                    });
                    if self.led != Some(to) {
                        self.plan_road(Some(road.moved(town, grab, to)));
                        self.led = Some(to);
                    }
                }
                (Tool::Build(_), Some(Command::Row(kind, tiles))) => {
                    let more = route::corner_path(*from, touch.tile);
                    self.plan = Some(row(town, *kind, tiles.clone(), more));
                }
                // It moves as far as the finger does, from wherever it is held.
                (Tool::Build(_), Some(Command::Build(kind, at))) => {
                    let at = Vec2::new(at.0 as f32, at.1 as f32) + touch.spot - *spot;
                    self.plan = Some(Command::Build(*kind, place::snapped(town, *kind, at)));
                }
                _ => self.propose(*from, touch.tile, touch.spot, town),
            }
        }
        let mut changed = false;
        if touch.up {
            if let Hold::Pressed {
                tile,
                spot,
                on_plan,
                walker,
                ..
            } = *hold
            {
                // A squad that waits for its place may be sent where one walks.
                let greets = self.tool == Tool::Look
                    && self.squad.is_none()
                    && squad_at(town, spot).is_none();
                let greeted = walker.is_some_and(|w| greets && self.greet(w, town));
                changed = !greeted && self.tap(tile, spot, on_plan, town);
            }
            self.let_go(hold, town);
        }
        changed
    }
}

/// One frame of input.
pub struct Touching {
    pub at: Vec2,
    pub tile: Tile,
    /// Where on the map, in tiles.
    spot: Vec2,
    /// Whether that is on the picture of the planned building.
    on_plan: bool,
    /// The part of the planned road that is near.
    grab: Option<Grab>,
    /// Whoever walks there.
    walker: Option<u32>,
    /// In seconds.
    now: f32,
    pub fingers: usize,
    pub on_ui: bool,
    pub down: bool,
    pub up: bool,
}

impl Touching {
    pub fn pressed(&self) -> Hold {
        Hold::Pressed {
            at: self.at,
            tile: self.tile,
            spot: self.spot,
            on_plan: self.on_plan,
            grab: self.grab,
            walker: self.walker,
            before: Before::default(),
        }
    }

    #[cfg(test)]
    pub fn at(at: Vec2, tile: Tile, down: bool, up: bool) -> Self {
        Self {
            at,
            tile,
            spot: Vec2::ZERO,
            on_plan: false,
            grab: None,
            walker: None,
            now: 0.0,
            fingers: usize::from(!up),
            on_ui: false,
            down,
            up,
        }
    }
}

/// The edge of a planned building where it touches a road, or a building.
const ON_ROAD: [f32; 4] = [0.1, 0.45, 1.0, 1.0];
const FLUSH: [f32; 4] = [1.0, 0.85, 0.1, 1.0];

/// Whether many of these are laid at once, as walls are.
pub fn in_rows(town: &Town, kind: KindId) -> bool {
    let kind = &town.rules().kinds[kind];
    kind.size == 1 && kind.defence.is_some() && !kind.is_gate()
}

/// With as many more as there is room for. If there is none for any, the last
/// is in it all the same, to show why.
fn row(town: &Town, kind: KindId, mut tiles: Vec<Tile>, more: Vec<Tile>) -> Command {
    let last = more.last().copied();
    for tile in more {
        let answer = town.check(&Command::Build(kind, tile));
        let fits = matches!(answer, Ok(_) | Err(Refusal::NoMoney));
        if fits && !tiles.contains(&tile) {
            tiles.push(tile);
        }
    }
    if tiles.is_empty() {
        tiles.extend(last);
    }
    Command::Row(kind, tiles)
}

/// What someone in the streets said.
pub struct Heard {
    pub id: u32,
    /// By position in the adventure's walkers.
    pub kind: usize,
    pub text: String,
    pub voice: Option<content::Voice>,
    /// Tells this from the same line said again.
    pub tap: usize,
}

/// The soldiers at or near a point of the map. They are smaller than a finger.
fn squad_at(town: &Town, spot: Vec2) -> Option<u32> {
    const NEAR: f32 = 1.2;
    let far = |s: &sim::war::Squad| {
        let at = Vec2::new(s.x as f32, s.y as f32) / sim::TILE as f32;
        (at.distance(spot), s.id)
    };
    let near = town.squads().iter().map(far).filter(|s| s.0 <= NEAR);
    near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|s| s.1)
}

fn middle_of((x, y): Tile) -> Vec2 {
    Vec2::new(x as f32 + 0.5, y as f32 + 0.5)
}

/// The colour of a building that no road reaches, while a tool is in hand.
const NO_ROAD: Color = Color::srgb(1.0, 0.55, 0.15);

/// Buildings that need a road and have none that settlers can reach.
pub fn unlinked(town: &Town) -> impl Iterator<Item = u32> {
    let ids = town.buildings().map(|(id, _)| id);
    ids.filter(|&id| town.status(id) == Some(Status::NoRoad))
}

/// The colour of a home that is about to shrink.
const FADING: Color = Color::srgb(1.0, 0.45, 0.4);
const NEARING: Color = Color::srgb(1.0, 0.68, 0.3);

fn footprint(town: &Town, kind: KindId, (x, y): Tile) -> impl Iterator<Item = Tile> + use<> {
    let n = town.rules().kinds[kind].size;
    (0..n * n).map(move |i| (x + i % n, y + i / n))
}

/// Green where living is good, red where it is not, and stronger the more so.
fn appeal(town: &Town) -> Vec<(Tile, [f32; 4])> {
    // What makes a colour as strong as it gets.
    const MOST: f32 = 30.0;
    let all = town.appeal_map();
    let tiles = (0..town.size()).flat_map(|y| (0..town.size()).map(move |x| (x, y)));
    let felt = tiles.zip(all).filter(|&(_, appeal)| appeal != 0);
    felt.map(|(tile, appeal)| {
        let strength = 0.15 + 0.45 * (appeal.abs() as f32 / MOST).min(1.0);
        let [r, g, b] = match appeal > 0 {
            true => [0.3, 0.85, 0.4],
            false => [0.85, 0.3, 0.15],
        };
        (tile, [r, g, b, strength])
    })
    .collect()
}

fn gesture(
    mut play: ResMut<Play>,
    mut hold: ResMut<Hold>,
    mut world: ResMut<World>,
    mut edits: ResMut<MapEdits>,
    mut camera: ResMut<Camera>,
    mut turns: ResMut<Turns>,
    window: Single<&Window, With<PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    touches: Res<Touches>,
    ui: Query<(Entity, Seen, Option<&Act>), With<Solid>>,
    mut pages: Pages,
    art: Res<Art>,
    time: Res<Time<Real>>,
) {
    let give_up = |play: &mut Play, hold: &mut Hold, world: &World| match world {
        World::Game(town) => play.let_go(hold, town),
        World::Bench(_) | World::Field(_) => {
            play.fight.boxed = None;
            *hold = Hold::Idle;
        }
    };
    if touches.any_just_canceled() {
        give_up(&mut play, &mut hold, &world);
        return;
    }
    let held = touches.iter().next().map(|t| t.position());
    let lifted = touches.iter_just_released().next().map(|t| t.position());
    let (at, down, up) = match held.or(lifted) {
        Some(at) => (at, touches.any_just_pressed(), held.is_none()),
        None => {
            let left = MouseButton::Left;
            let up = mouse.just_released(left);
            // Leaving the window ends a drag too.
            match window.cursor_position() {
                Some(at) => (at, mouse.just_pressed(left), up),
                None if *hold == Hold::Idle => return,
                None => {
                    give_up(&mut play, &mut hold, &world);
                    return;
                }
            }
        }
    };
    if *hold == Hold::Idle && !down && touches.iter().count() < 2 {
        return;
    }
    let point = at * window.scale_factor();
    let touched: Vec<(Entity, Option<Action>)> = ui
        .iter()
        .filter(|(_, seen, _)| is_under(*seen, point))
        .map(|(id, .., act)| (id, act.map(|a| a.0)))
        .collect();
    if down && *hold == Hold::Idle && !touched.is_empty() {
        let button = touched.iter().find_map(|(id, act)| Some((*id, (*act)?)));
        *hold = Hold::OnPanel(Press::new(button, at, point, &mut pages));
    }
    if let Hold::OnPanel(press) = &mut *hold {
        press.follow(at, time.delta_secs(), &mut pages);
        // A second finger means something else.
        if touches.iter().count() > 1 {
            *hold = Hold::Ignored;
        } else if up
            && let Hold::OnPanel(press) = std::mem::take(&mut *hold)
            && let Some(action) = press.end(&mut pages)
        {
            perform(
                action,
                &mut play,
                &mut world,
                &mut edits,
                &mut camera,
                &mut turns,
            );
        }
        return;
    }
    let offset = (at - window.size() / 2.0) * Vec2::new(1.0, -1.0);
    let view = world.view(&turns);
    let under = camera.centre + offset * camera.scale;
    let (x, y) = world.pick(view, under);
    let last = world.size() - 1;
    let tile = |v: f32| (v.floor() as i32).clamp(0, last);
    let on_plan = play.planned_building().is_some_and(|(kind, (left, top))| {
        let World::Game(town) = &*world else {
            return false;
        };
        let size = town.rules().kinds[kind].size;
        let look = art.0.building(kind, 0);
        let tall = look.turn(turns.0).1.y + look.shift(turns.0).y - size as f32 * TILE_H;
        // Is any height of the building there?
        const STEPS: i32 = 8;
        (0..=STEPS).any(|i| {
            let up = tall.max(0.0) * i as f32 / STEPS as f32;
            let (x, y) = world.pick(view, under - Vec2::Y * up);
            let inside = |v: f32, from: i32| (from as f32..(from + size) as f32).contains(&v);
            inside(x, left) && inside(y, top)
        })
    });
    let under_finger = (tile(x), tile(y));
    let grab = play.draft().filter(|_| down).and_then(|road| {
        road.grab(|(x, y)| match (x, y) == under_finger {
            true => 0.0,
            false => {
                let middle = world.place(view, x as f32 + 0.5, y as f32 + 0.5);
                camera.on_screen(middle, window.size()).distance(at)
            }
        })
    });
    let walker = match &*world {
        World::Game(town) if down => {
            // In pixels of the screen. They are smaller than a finger.
            const NEAR: f32 = 12.0;
            let far = |w: &sim::town::Walker| {
                let look = art.0.walker(w.looks);
                let (size, lift) = look.shape(w.dir as usize + usize::from(turns.0));
                let on_map = |v: i32| v as f32 / sim::TILE as f32;
                let middle = world.place(view, on_map(w.x), on_map(w.y)) + lift;
                let away = (camera.on_screen(middle, window.size()) - at).abs();
                (away - size / 2.0 / camera.scale).max(Vec2::ZERO).length()
            };
            let near = town.walkers().iter().map(|w| (far(w), w.id));
            let nearest = near.min_by(|a, b| a.0.total_cmp(&b.0));
            nearest.filter(|w| w.0 <= NEAR).map(|w| w.1)
        }
        _ => None,
    };
    let touch = Touching {
        at,
        tile: under_finger,
        spot: Vec2::new(x, y),
        on_plan,
        grab,
        walker,
        now: time.elapsed_secs(),
        fingers: touches.iter().count(),
        on_ui: !touched.is_empty(),
        down,
        up,
    };
    if let World::Field(_) = &*world {
        let spots = field::spots(&world, view, &camera, window.size());
        let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        if let Some(town) = world.town_mut() {
            play.fight.follow(&mut hold, &touch, shift, &spots, town);
        }
        return;
    }
    let World::Game(town) = &mut *world else {
        return;
    };
    // Panning must not count as a change to the plan: marks would be redrawn.
    let quiet = matches!(*hold, Hold::Panning | Hold::Ignored | Hold::Pinching);
    let play = match quiet {
        true => play.bypass_change_detection(),
        false => &mut *play,
    };
    if play.follow(&mut hold, touch, town) {
        edits.0 += 1;
    }
}

/// Shortcuts. Nothing needs them.
fn keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    mut play: ResMut<Play>,
    mut world: ResMut<World>,
    mut edits: ResMut<MapEdits>,
    mut camera: ResMut<Camera>,
    mut turns: ResMut<Turns>,
) {
    let pressed = keys.get_just_pressed().next();
    let action = match pressed {
        Some(&key) if play.stage().is_some() => match play.key(key) {
            Some(action) => action,
            None => return,
        },
        Some(KeyCode::Escape) => Action::Cancel,
        Some(KeyCode::Enter) => Action::Confirm,
        Some(KeyCode::ArrowUp) => Action::Nudge(0),
        Some(KeyCode::ArrowRight) => Action::Nudge(1),
        Some(KeyCode::ArrowDown) => Action::Nudge(2),
        Some(KeyCode::ArrowLeft) => Action::Nudge(3),
        Some(KeyCode::KeyZ) => Action::Undo,
        Some(KeyCode::Space) => Action::Pause,
        Some(KeyCode::Minus | KeyCode::NumpadSubtract) => Action::Slower,
        Some(KeyCode::Equal | KeyCode::NumpadAdd) => Action::Faster,
        Some(KeyCode::KeyA) => Action::Lead(Lead::All),
        _ => return,
    };
    perform(
        action,
        &mut play,
        &mut world,
        &mut edits,
        &mut camera,
        &mut turns,
    );
}

/// More ticks a second, not more per tick, so that walkers stay smooth.
fn keep_pace(play: Res<Play>, mut time: ResMut<Time<Fixed>>) {
    let hz = f64::from(TICKS_PER_SECOND * SPEEDS[play.speed]) / 100.0;
    if play.is_changed() {
        time.set_timestep_hz(hz);
    }
}

fn perform(
    action: Action,
    play: &mut Play,
    world: &mut World,
    edits: &mut MapEdits,
    camera: &mut Camera,
    turns: &mut Turns,
) {
    play.did = Some(Moment::Press);
    if action == Action::Turn {
        turn_view(world, turns, camera);
    }
    if action == Action::FindSite {
        if let World::Game(town) = world
            && let Some((kind, from)) = play.planned_building()
        {
            if let Some(at) = place::find_site(town, kind, from) {
                let half = town.rules().kinds[kind].size as f32 * 0.5;
                play.plan = Some(Command::Build(kind, at));
                play.notice = None;
                camera.centre =
                    world.place(world.view(turns), at.0 as f32 + half, at.1 as f32 + half);
            } else {
                play.notice = Some(
                    "No suitable site remains. Clear space around the required ground.".into(),
                );
            }
        }
        return;
    }
    if let Action::Nudge(way) = action {
        const WAYS: [Tile; 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
        let step = world.view(turns).step(WAYS[way % 4]);
        if let World::Game(town) = world {
            play.nudge(step, town);
        }
        return;
    }
    if let World::Field(town) = world {
        // Nothing is built from here.
        match action {
            Action::Cancel => play.fight.release(),
            Action::Pause | Action::Slower | Action::Faster | Action::Lead(_) => {
                play.act(action, town);
            }
            _ => {}
        }
        return;
    }
    if let World::Game(town) = world
        && play.act(action, town)
    {
        edits.0 += 1;
    }
}

pub fn explain(refusal: Refusal, adventure: &Adventure) -> String {
    let text = match refusal {
        Refusal::OffMap => "That is off the map.",
        Refusal::Occupied => "Something is in the way, where it is red.",
        Refusal::NeedsBanks => {
            "Drag straight across water between two clear banks. Keep the sides of the bridge clear."
        }
        Refusal::BadGround => "Nothing can be built on the ground that is red.",
        Refusal::NoPassage => "Ships need a clear channel to the edge of the map.",
        Refusal::NeedsEdge(needed) => {
            return format!("One side must touch {}.", adventure.terrain[needed].name);
        }
        Refusal::NeedsTerrain(needed) => {
            return format!(
                "Cover at least one tile of {}. Look for blue ground or tap Find site.",
                adventure.terrain[needed].name
            );
        }
        Refusal::Uneven => "The ground here is not level.",
        Refusal::TooSteep => "Too steep for a road.",
        Refusal::NeedsRoad => "This goes on a road.",
        Refusal::NoMoney => "Not enough money.",
        Refusal::NotEnough(good) => {
            return format!("Not enough {} in stores.", adventure.goods[good].name);
        }
        Refusal::NotYet(chapter) => {
            return format!("This can be built from chapter {} on.", chapter + 1);
        }
        Refusal::NothingThere => "Nothing to clear there.",
        Refusal::Entrance => "Settlers arrive by this road.",
        Refusal::NeedsWorking(kind) => {
            let name = adventure.buildings[kind].name.to_lowercase();
            return format!("This needs a working {name}.");
        }
        Refusal::OutOfFavour => "The town is not liked well enough for this.",
        Refusal::NotReady => "The town does not have all that this needs yet.",
        Refusal::Already => "This is done already.",
        Refusal::NoSoldiers => "There are no soldiers to send.",
    };
    text.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(id: &str) -> KindId {
        content::find(&crate::games().remove(0).buildings, id).unwrap()
    }

    /// A finger that touches, moves through tiles and lifts.
    struct Finger {
        play: Play,
        hold: Hold,
        town: Town,
        now: f32,
        walker: Option<u32>,
    }

    impl Finger {
        fn new(tool: Tool) -> Self {
            let play = Play { tool, ..default() };
            let town = Town::new(crate::games().remove(0), 1).unwrap();
            let hold = Hold::Idle;
            Self {
                play,
                hold,
                town,
                now: 0.0,
                walker: None,
            }
        }

        fn frame(&mut self, tile: Tile, fingers: usize, down: bool, up: bool) -> bool {
            let touch = Touching {
                at: Vec2::new(tile.0 as f32, tile.1 as f32) * 32.0,
                tile,
                spot: middle_of(tile),
                on_plan: false,
                grab: self
                    .play
                    .draft()
                    .and_then(|road| road.grab(|t| middle_of(t).distance(middle_of(tile)) * 32.0)),
                walker: self.walker,
                now: self.now,
                fingers,
                on_ui: false,
                down,
                up,
            };
            self.play.follow(&mut self.hold, touch, &mut self.town)
        }

        fn drag(&mut self, from: Tile, to: Tile) {
            self.frame(from, 1, true, false);
            self.frame(to, 1, false, false);
            self.frame(to, 0, false, true);
        }

        fn tap(&mut self, tile: Tile) -> bool {
            self.frame(tile, 1, true, false);
            self.frame(tile, 0, false, true)
        }
    }

    #[test]
    fn sesame_site_from_a_reloaded_nile_town_waits_for_confirmation() {
        let a = crate::games()
            .into_iter()
            .find(|a| a.name == "The Measure of the Nile")
            .unwrap();
        let kind = content::find(&a.buildings, "olive-grove").unwrap();
        let mut town = Town::at(&a, "standard", crate::SEED).unwrap();
        let mut orders = crate::demo::orders(&town).into_iter().peekable();
        for _ in 0..3600 {
            if town.is_known(kind) {
                break;
            }
            while orders
                .next_if(|command| town.apply(command).is_ok())
                .is_some()
            {}
            for _ in 0..content::TICKS_PER_DAY {
                town.step();
            }
        }
        assert!(town.is_known(kind));
        let town = Town::load(&town.save()).unwrap();
        let money = town.money();
        let mut play = Play {
            tool: Tool::Build(kind),
            ..default()
        };
        let tap = (31, 30);
        play.propose(tap, tap, middle_of(tap), &town);
        assert!(matches!(
            town.check(play.plan.as_ref().unwrap()),
            Err(Refusal::NeedsTerrain(_))
        ));
        assert!(
            play.marks(&town).tiles.iter().any(|&(tile, c)| c[2] == 1.0
                && town.terrain(tile) == place::required_ground(&town, kind))
        );
        let mut world = World::Game(town);
        let mut camera = Camera {
            centre: Vec2::ZERO,
            scale: 1.0,
            show_all: false,
        };
        let mut edits = MapEdits(0);
        perform(
            Action::FindSite,
            &mut play,
            &mut world,
            &mut edits,
            &mut camera,
            &mut Turns(1),
        );
        let World::Game(town) = &mut world else {
            unreachable!()
        };
        let (_, at) = play.planned_building().unwrap();
        assert_eq!(place::coverage(town, kind, at), 9);
        assert_eq!(town.money(), money);
        assert_eq!(edits.0, 0);
        assert_ne!(camera.centre, Vec2::ZERO);
        let cost = town.check(play.plan.as_ref().unwrap()).unwrap();
        assert!(play.act(Action::Confirm, town));
        assert_eq!(town.money(), money - cost);
    }

    #[test]
    fn dragging_plans_a_road_that_waits_for_confirmation() {
        let mut f = Finger::new(Tool::Road);
        let money = f.town.money();
        f.drag((24, 22), (28, 24));
        assert!(!f.town.is_road((26, 22)));
        assert!(f.play.act(Action::Confirm, &mut f.town));
        for tile in [(24, 22), (28, 22), (28, 23), (28, 24)] {
            assert!(f.town.is_road(tile), "{tile:?}");
        }
        assert_eq!(f.town.money(), money - 7 * 4);
    }

    /// A house out on the grass, seven tiles from the road.
    fn far_house() -> (Finger, u32) {
        let mut f = Finger::new(Tool::Build(kind("house")));
        let (_, y) = f.town.entrance();
        f.tap((10, y - 8));
        assert!(f.tap((10, y - 8)));
        f.play.act(Action::Tool(Tool::Road), &mut f.town);
        let id = f.town.buildings().next().unwrap().0;
        (f, id)
    }

    #[test]
    fn tapping_a_building_leads_a_road_to_it() {
        let (mut f, id) = far_house();
        let at = f.town.building(id).map(|b| (b.x, b.y)).unwrap();
        assert_eq!(f.play.marks(&f.town).buildings, [(id, NO_ROAD)]);
        assert!(!f.tap(at), "the first tap only shows it");
        assert_eq!(f.play.marks(&f.town).buildings, [], "the plan reaches it");
        assert!(!f.tap(at), "nor does the second build it");
        assert!(f.play.act(Action::Confirm, &mut f.town));
        assert_eq!(unlinked(&f.town).count(), 0);
    }

    #[test]
    fn a_bridge_drag_crosses_the_nile_with_confirmation_and_undo() {
        let mut f = Finger::new(Tool::Road);
        let nile = crate::games()
            .into_iter()
            .find(|a| a.name == "The Measure of the Nile")
            .unwrap();
        f.town = Town::new(nile, 1).unwrap();
        f.play.paused = true;
        let (a, b) = (0..f.town.size())
            .find_map(|y| {
                let left = (1..f.town.size()).find(|&x| f.town.water((x, y)))?;
                let right = (left..f.town.size()).find(|&x| !f.town.water((x, y)))?;
                let ends = ((left - 1, y), (right, y));
                (right - left > 4
                    && route::could_be_road(&f.town, &route::corner_path(ends.0, ends.1)))
                .then_some(ends)
            })
            .unwrap();
        f.drag(a, b);
        let mid = (a.0 + 1, a.1);
        assert_eq!(planned_road(&f), route::corner_path(a, b));
        assert!(!f.town.bridge(mid));
        assert!(
            f.play
                .marks(&f.town)
                .tiles
                .iter()
                .any(|&(t, c)| t == mid && c[0] == 1.0 && c[1] > 0.6)
        );
        assert!(f.play.act(Action::Confirm, &mut f.town));
        assert!(f.town.bridge(mid));
        assert!(f.play.act(Action::Undo, &mut f.town));
        assert!(!f.town.bridge(mid));
    }

    #[test]
    fn routed_bridge_finds_clear_banks_and_previews_full_removal() {
        let mut a = crate::games().remove(0);
        for y in 0..a.map.size() {
            for x in 20..=28 {
                a.map
                    .set_ground(x, y, if (23..=25).contains(&x) { 'w' } else { '.' });
            }
        }
        a.map.set_ground(22, 32, 'f');
        let mut f = Finger::new(Tool::Road);
        f.town = Town::new(a, 1).unwrap();
        f.drag((20, 32), (28, 32));
        let road = planned_road(&f);
        let span: Vec<_> = road.iter().copied().filter(|&t| f.town.water(t)).collect();
        assert_eq!(span.len(), 3);
        assert_ne!(span[0].1, 32);
        assert_eq!(crate::ui::words::message(&f.play, &f.town).title, "Bridge");
        assert!(f.play.act(Action::Confirm, &mut f.town));
        f.play.act(Action::Tool(Tool::Clear), &mut f.town);
        f.tap(span[1]);
        assert_eq!(
            crate::ui::words::message(&f.play, &f.town).title,
            "Remove bridge"
        );
        assert_eq!(f.play.marks(&f.town).tiles.len(), 3);
        assert!(f.play.act(Action::Confirm, &mut f.town));
        assert!(span.iter().all(|&t| !f.town.is_road(t)));
    }

    #[test]
    fn a_road_goes_around_a_building_and_is_red_only_where_it_cannot_go() {
        let (mut f, id) = far_house();
        let (x, y) = f.town.building(id).map(|b| (b.x, b.y)).unwrap();
        f.drag((x - 3, y), (x + 5, y));
        let Some(Command::Road(tiles)) = f.play.plan.clone() else {
            panic!("no road is planned");
        };
        assert_eq!((tiles[0], *tiles.last().unwrap()), ((x - 3, y), (x + 5, y)));
        assert!(f.town.check(&Command::Road(tiles)).is_ok());

        let on_it = vec![(x - 1, y), (x, y)];
        f.play.plan = Some(Command::Road(on_it));
        let tiles = f.play.marks(&f.town).tiles;
        assert_ne!(tiles[0].1, tiles[1].1);
    }

    #[test]
    fn errands_are_done_from_the_pages() {
        let mut town = Town::new(crate::games().remove(5), 1).unwrap();
        let mut play = Play::default();
        play.act(Action::Page(Page::World), &mut town);
        play.act(Action::About(Who::City(0)), &mut town);
        assert_eq!(
            (play.page, play.who),
            (Some(Page::World), Some(Who::City(0)))
        );

        let money = town.money();
        play.act(Action::Errand(Errand::Join { city: 0 }), &mut town);
        assert!(town.has_joined(0) && play.notice.is_none());
        assert_eq!(town.money(), money - 200);
        // The same button agrees to a deal and ends it.
        for agreed in [true, false] {
            let deal = Errand::Deal {
                city: 0,
                sells: true,
                deal: 0,
                on: true,
            };
            play.act(Action::Errand(deal), &mut town);
            assert_eq!(town.deals_in(0, true, 0), agreed);
        }
        // What cannot be done says why, and changes nothing.
        play.act(Action::Errand(Errand::Summon { hero: 0 }), &mut town);
        assert!(play.notice.is_some() && !town.has_hero(0));

        play.act(Action::Back, &mut town);
        assert_eq!((play.page, play.who), (Some(Page::World), None));
        play.act(Action::Page(Page::World), &mut town);
        assert_eq!(play.page, None);
    }

    #[test]
    fn a_second_finger_gives_up_the_drawing() {
        let mut f = Finger::new(Tool::Road);
        f.frame((10, 5), 1, true, false);
        f.frame((14, 5), 1, false, false);
        assert!(f.play.plan.is_some());
        f.frame((14, 5), 2, true, false);
        assert_eq!((&f.play.plan, f.hold.pans()), (&None, true));
        // The finger that stays down must not start drawing again.
        f.frame((20, 9), 1, false, false);
        assert_eq!(f.play.plan, None);
    }

    fn planned_road(f: &Finger) -> Vec<Tile> {
        f.play.draft().map_or(Vec::new(), |d| d.path().to_vec())
    }

    #[test]
    fn a_hand_on_the_screen_does_not_lose_what_was_drawn() {
        let mut f = Finger::new(Tool::Road);
        f.frame((10, 40), 1, true, false);
        f.frame((14, 40), 1, false, false);
        f.now = 1.0;
        f.frame((14, 40), 2, true, false);
        f.frame((14, 40), 0, false, true);
        assert_eq!(planned_road(&f).len(), 5);
    }

    #[test]
    fn a_planned_road_stays_until_it_is_built_or_given_up() {
        let mut f = Finger::new(Tool::Road);
        f.drag((10, 40), (20, 40));
        let road = planned_road(&f);

        // Beside it the view moves.
        f.frame((15, 44), 1, true, false);
        f.frame((19, 47), 1, false, false);
        assert_eq!(f.hold, Hold::Panning);
        f.frame((19, 47), 0, false, true);
        assert_eq!(planned_road(&f), road);
        // Touching it, or its button again, does nothing.
        assert!(!f.tap((15, 40)));
        f.play.act(Action::Tool(Tool::Road), &mut f.town);
        assert_eq!(planned_road(&f), road);
        // It waits, in sight, while another tool is in hand.
        f.play.act(Action::Menu(0), &mut f.town);
        assert_eq!((&f.play.plan, planned_road(&f).len()), (&None, 0));
        assert_eq!(f.play.marks(&f.town).tiles.len(), road.len());
        f.play.act(Action::Tool(Tool::Road), &mut f.town);
        assert_eq!(planned_road(&f), road);

        assert!(f.play.act(Action::Confirm, &mut f.town));
        assert!(road.iter().all(|&t| f.town.is_road(t)));
        assert!(!f.play.can_undo() && planned_road(&f).is_empty());
    }

    #[test]
    fn a_planned_road_is_changed_by_its_ends_and_each_change_undone() {
        let mut f = Finger::new(Tool::Road);
        f.drag((10, 40), (20, 40));
        f.drag((20, 40), (23, 40));
        assert_eq!(planned_road(&f).len(), 14, "an end is moved");
        f.drag((21, 40), (21, 43));
        assert!(planned_road(&f).contains(&(21, 43)), "the middle is bent");
        f.tap((23, 36));
        assert_eq!(planned_road(&f).last(), Some(&(23, 36)), "led on by a tap");
        f.play.act(Action::Cancel, &mut f.town);
        assert_eq!(planned_road(&f), []);

        let mut left = Vec::new();
        while f.play.can_undo() {
            f.play.act(Action::Undo, &mut f.town);
            left.push(planned_road(&f));
        }
        assert_eq!(left.len(), 5);
        assert_eq!(left[0].last(), Some(&(23, 36)), "even giving it up");
        assert_eq!(left[2].len(), 14);
        assert_eq!((left[3].len(), left[4].len()), (11, 0));
    }

    #[test]
    fn work_and_stores_are_decided_with_a_tap_and_undone_while_paused() {
        let mut town = Town::new(crate::games().remove(0), 1).unwrap();
        crate::demo::run(&mut town, 8_000);
        let mut play = Play::default();
        let farm = kind("wheat-farm");
        play.act(Action::Page(Page::Work), &mut town);
        for wanted in [Staffing::Last, Staffing::Closed, Staffing::First] {
            assert!(play.act(Action::Staff(farm), &mut town));
            assert_eq!(town.staffing(farm), wanted);
        }
        // A page hides the building, so its buttons do nothing.
        let store = town.buildings().find(|(_, b)| b.kind == kind("storehouse"));
        let store = store.unwrap().0;
        let fleece = content::find(&town.rules().adventure.goods, "fleece").unwrap();
        play.selected = Some(store);
        assert!(!play.act(Action::Keep(fleece), &mut town));

        play.page = None;
        play.act(Action::Pause, &mut town);
        for wanted in [50, 25, 0, 100, 50] {
            assert!(play.act(Action::Keep(fleece), &mut town));
            assert_eq!(town.share_kept(store, fleece), wanted);
        }
        assert!(play.act(Action::StaffThis, &mut town));
        assert_eq!(town.staffing(kind("storehouse")), Staffing::Last);
        assert_eq!(play.selected, Some(store));
        play.act(Action::Undo, &mut town);
        assert_eq!(town.staffing(kind("storehouse")), Staffing::Normal);
        play.act(Action::Undo, &mut town);
        assert_eq!(town.share_kept(store, fleece), 100);
    }

    #[test]
    fn tap_to_place_tap_again_to_build_and_undo_while_paused() {
        let mut f = Finger::new(Tool::Build(kind("house")));
        f.play.act(Action::Pause, &mut f.town);
        let before = f.town.checksum();
        assert!(!f.tap((20, 20)), "the first tap only shows it");
        assert!(f.tap((21, 21)), "the second builds it");
        assert_eq!(f.town.buildings().count(), 1);
        assert!(f.play.act(Action::Undo, &mut f.town));
        assert_eq!(f.town.checksum(), before);
        assert!(!f.play.act(Action::Undo, &mut f.town));
    }

    #[test]
    fn speed_goes_a_step_at_a_time_and_is_kept_while_paused() {
        let mut f = Finger::new(Tool::Look);
        assert_eq!(f.play.speed_in_words(), "1x");
        for (action, words) in [
            (Action::Faster, "1.5x"),
            (Action::Pause, "1.5x"),
            (Action::Slower, "1x"),
            (Action::Slower, "0.75x"),
        ] {
            f.play.act(action, &mut f.town);
            assert_eq!(f.play.speed_in_words(), words);
        }
        assert!(f.play.paused);
        (0..9).for_each(|_| _ = f.play.act(Action::Slower, &mut f.town));
        assert_eq!(f.play.speed_in_words(), "0.25x");
        (0..9).for_each(|_| _ = f.play.act(Action::Faster, &mut f.town));
        assert_eq!(f.play.speed_in_words(), "3x");
    }

    #[test]
    fn a_planned_building_can_be_dragged_and_the_view_panned_beside_it() {
        let mut f = Finger::new(Tool::Build(kind("house")));
        f.tap((20, 20));
        f.drag((21, 21), (30, 31));
        // As far as the finger moved, wherever it was held.
        assert_eq!(f.play.planned_building(), Some((kind("house"), (29, 30))));
        f.frame((5, 5), 1, true, false);
        f.frame((9, 9), 1, false, false);
        assert_eq!(f.hold, Hold::Panning);
        assert_eq!(f.play.planned_building(), Some((kind("house"), (29, 30))));
    }

    #[test]
    fn planning_a_fountain_colours_the_houses_it_would_serve() {
        let mut f = Finger::new(Tool::Build(kind("house")));
        let (_, y) = f.town.entrance();
        for tile in [(6, y + 1), (30, 5)] {
            f.tap(tile);
            assert!(f.tap(tile));
        }
        f.play
            .act(Action::Tool(Tool::Build(kind("fountain"))), &mut f.town);
        f.tap((10, y - 1));
        let near = f.town.buildings().next().map(|(id, _)| id);
        let marked = f.play.marks(&f.town).buildings;
        let served = marked.iter().filter(|m| m.1 != NO_ROAD);
        assert_eq!(served.map(|m| Some(m.0)).collect::<Vec<_>>(), [near]);
        assert_eq!(marked.len(), 2, "the far one has no road");
    }

    #[test]
    fn a_refused_plan_stays_to_be_moved() {
        let mut f = Finger::new(Tool::Build(kind("house")));
        let road = f.town.entrance();
        f.play.plan = Some(Command::Build(kind("house"), road));
        assert!(!f.tap(road));
        assert!(f.play.plan.is_some());
    }

    /// Where the house goes for a tap, and what it touches there.
    fn planned(f: &mut Finger, tile: Tile) -> (Tile, Vec<Beside>) {
        f.play.plan = None;
        f.tap(tile);
        let (kind, at) = f.play.planned_building().unwrap();
        let edge = place::edge(&f.town, kind, at).into_iter();
        (at, edge.map(|e| e.2).collect())
    }

    #[test]
    fn a_building_goes_to_the_road_and_then_flush_with_its_neighbour() {
        let mut f = Finger::new(Tool::Build(kind("house")));
        let (x, road) = f.town.entrance();
        let x = (x - 8).max(x.min(8));
        // A tile short of the road, and then right on it.
        for y in [road + 2, road] {
            let (at, beside) = planned(&mut f, (x, y));
            assert_eq!(beside.iter().filter(|&&b| b == Beside::Road).count(), 2);
            assert!(!(at.1..at.1 + 2).contains(&road));
        }
        let (first, _) = planned(&mut f, (x, road + 1));
        assert!(f.play.act(Action::Confirm, &mut f.town));
        // It leaves a gap of one tile, which closes.
        let (second, beside) = planned(&mut f, (first.0 + 3, first.1));
        assert_eq!(second, (first.0 + 2, first.1));
        let flush = |b: &&Beside| matches!(b, Beside::Building(_));
        assert_eq!(beside.iter().filter(flush).count(), 2);
        // The arrows put the gap back.
        f.play.nudge((1, 0), &f.town);
        assert_eq!(
            f.play.planned_building().map(|p| p.1),
            Some((first.0 + 3, first.1))
        );
    }

    #[test]
    fn a_building_far_from_everything_stays_where_it_is_put() {
        let mut f = Finger::new(Tool::Build(kind("house")));
        assert_eq!(planned(&mut f, (20, 20)).0, (20, 20));
    }

    #[test]
    fn a_plan_can_be_held_by_the_part_of_the_picture_behind_it() {
        let mut f = Finger::new(Tool::Build(kind("house")));
        f.tap((20, 20));
        let mut touch = |tile: Tile, down: bool, up: bool| {
            let touch = Touching {
                at: middle_of(tile) * 32.0,
                tile,
                spot: middle_of(tile),
                on_plan: true,
                walker: None,
                grab: None,
                now: 0.0,
                fingers: 1,
                on_ui: false,
                down,
                up,
            };
            f.play.follow(&mut f.hold, touch, &mut f.town);
            f.play.planned_building().map(|p| p.1)
        };
        touch((17, 17), true, false);
        assert_eq!(touch((17, 17), false, true), Some((20, 20)), "a tap");
        touch((17, 17), true, false);
        assert_eq!(touch((18, 17), false, false), Some((21, 20)), "a drag");
    }

    #[test]
    fn a_category_opens_closes_and_stays_open_while_building() {
        let mut f = Finger::new(Tool::Road);
        f.play.act(Action::Menu(1), &mut f.town);
        assert_eq!((f.play.tool, f.play.menu), (Tool::Look, Some(1)));
        f.play.act(Action::Tool(Tool::Build(2)), &mut f.town);
        assert_eq!(f.play.menu, Some(1));
        f.play.act(Action::Menu(1), &mut f.town);
        assert_eq!((f.play.tool, f.play.menu), (Tool::Look, None));
    }

    #[test]
    fn answering_news_does_not_disturb_a_plan() {
        let mut adventure = crate::games().remove(1);
        adventure.events.truncate(1);
        adventure.events[0].when = content::When::Month {
            month: 1,
            every: None,
        };
        let mut f = Finger::new(Tool::Build(kind("house")));
        f.town = Town::new(adventure, 1).unwrap();
        (0..20).for_each(|_| f.town.step());
        f.tap((20, 20));
        assert!(f.town.news().is_some());
        f.play.act(Action::Answer(false), &mut f.town);
        assert_eq!(f.town.news(), None);
        assert!(f.play.plan.is_some());
    }

    #[test]
    fn a_new_town_waits_for_its_level_and_an_old_one_keeps_it() {
        let game = crate::games().swap_remove(0);
        let mut town = Town::new(game.clone(), 1).unwrap();
        let mut play = Play::welcome(&town);
        while matches!(play.stage(), Some(Stage::Scene { .. })) {
            play.act(Action::Next, &mut town);
        }
        assert_eq!(play.stage(), Some(Stage::Briefing));
        for no in [Action::Pause, Action::Menu(0), Action::Leave] {
            play.act(no, &mut town);
        }
        assert_eq!(play.stage(), Some(Stage::Briefing));
        assert!(!play.paused && play.menu.is_none() && !running_now(&play));
        play.act(Action::Choose(2), &mut town);
        assert_eq!(play.leaving, Leaving::No);
        play.act(Action::Begin, &mut town);
        assert_eq!(play.leaving, Leaving::At(2));

        let level = &game.difficulties[2].id;
        let mut town = Town::at(&game, level, 1).unwrap();
        assert!(Play::welcome(&town).stages.is_empty());
        town.step();
        let same = Play::welcome_back(&town, &game);
        assert!(same.stages.is_empty() && !same.notice.unwrap().contains("changed"));
        let mut other = game.clone();
        other.difficulties[2].prices += 10;
        let changed = Play::welcome_back(&town, &other);
        assert!(changed.notice.unwrap().contains("changed"));
        // One that was begun before there were levels is not asked again.
        let mut old = Town::new(game.clone(), 1).unwrap();
        old.step();
        assert!(Play::welcome_back(&old, &game).stages.is_empty());
    }

    fn running_now(play: &Play) -> bool {
        !play.stands()
    }

    #[test]
    fn nobody_twitches_while_a_scene_is_shown() {
        let mut play = Play::default();
        assert_eq!(play.within_step(0.3), 0.3);
        play.stages = vec![Stage::Scene { scene: 0, page: 0 }];
        assert_eq!(play.within_step(0.3), 1.0);
        play.stages.clear();
        play.paused = true;
        assert_eq!(play.within_step(0.3), 1.0);
    }

    #[test]
    fn reset_requires_confirmation_in_settings() {
        let mut f = Finger::new(Tool::Road);
        f.play
            .act(Action::Show(crate::story::Stage::Sound), &mut f.town);
        f.play.act(Action::ResetProgress, &mut f.town);
        assert!(f.play.asks() && !is_leaving(&f.play));
        assert_eq!(f.play.key(KeyCode::Escape), Some(Action::Cancel));
        f.play.act(Action::Cancel, &mut f.town);
        assert_eq!(f.play.leaving, Leaving::No);
        f.play.act(Action::ResetProgress, &mut f.town);
        f.play.act(Action::Confirm, &mut f.town);
        assert_eq!(f.play.leaving, Leaving::Reset);
        assert!(is_leaving(&f.play));
    }

    #[test]
    fn a_town_is_given_up_only_after_confirming() {
        let mut f = Finger::new(Tool::Road);
        f.play.act(Action::Restart, &mut f.town);
        assert!(f.play.asks());
        f.play.act(Action::Cancel, &mut f.town);
        f.play.act(Action::Confirm, &mut f.town);
        assert_eq!(f.play.leaving, Leaving::No);
        f.play.act(Action::Restart, &mut f.town);
        f.play.act(Action::Confirm, &mut f.town);
        assert_eq!(f.play.leaving, Leaving::Again);
        f.play.act(Action::Remove, &mut f.town);
        assert!(f.play.asks() && !is_leaving(&f.play));
        f.play.act(Action::Confirm, &mut f.town);
        assert_eq!(f.play.leaving, Leaving::Remove);
    }

    /// The Black Sails, once its town has been told of walls and raiders.
    fn at_war() -> Finger {
        let mut f = Finger::new(Tool::Look);
        f.town = crate::new_town(crate::games().remove(6)).unwrap();
        crate::demo::run(&mut f.town, 6 * 40 * content::TICKS_PER_DAY as u64);
        assert!(f.town.chapter() > 0);
        while f.town.news().is_some() {
            f.town.apply(&Command::Answer(false)).unwrap();
        }
        f
    }

    #[test]
    fn a_wall_is_dragged_out_and_changed_before_it_is_built() {
        let mut f = at_war();
        let kinds = &f.town.rules().adventure.buildings;
        let wall = content::find(kinds, "wall").unwrap();
        let walls = |town: &Town| town.buildings().filter(|(_, b)| b.kind == wall).count();
        let (money, before) = (f.town.money(), walls(&f.town));
        f.play.act(Action::Tool(Tool::Build(wall)), &mut f.town);
        f.drag((20, 26), (24, 26));
        assert_eq!(walls(&f.town), before, "it waits");
        f.tap((25, 26));
        f.tap((20, 26));
        let Some(Command::Row(_, mut tiles)) = f.play.plan.clone() else {
            panic!("no wall is planned: {:?}", f.play.plan);
        };
        tiles.sort();
        assert_eq!(tiles, [21, 22, 23, 24, 25].map(|x| (x, 26)));
        assert!(f.play.act(Action::Confirm, &mut f.town));
        assert_eq!(walls(&f.town), before + 5);
        assert_eq!(f.town.money(), money - 5 * 8);
    }

    #[test]
    fn whoever_is_tapped_says_something_until_something_else_is() {
        let mut f = Finger::new(Tool::Look);
        crate::demo::run(&mut f.town, 4000);
        let (id, kind) = f.town.walkers().first().map(|w| (w.id, w.looks)).unwrap();
        let mut adventure = f.town.rules().adventure.clone();
        adventure.walkers[kind].sayings = ["One.", "Two."]
            .map(|text| content::Saying {
                when: None,
                text: text.into(),
                voice: None,
            })
            .to_vec();
        f.town = Town::new(adventure, crate::SEED).unwrap();
        crate::demo::run(&mut f.town, 4000);
        f.walker = Some(id);
        let before = f.town.checksum();
        f.tap((10, 10));
        let first = f.play.heard.as_ref().unwrap().text.clone();
        f.tap((10, 10));
        assert_ne!(f.play.heard.as_ref().unwrap().text, first);
        assert_eq!(f.play.selected, None);
        f.walker = None;
        let house = f.town.buildings().next().unwrap();
        let (at, house) = ((house.1.x, house.1.y), house.0);
        f.tap(at);
        assert!(f.play.heard.is_none());
        assert_eq!(f.play.selected, Some(house));
        assert_eq!(f.town.checksum(), before);
    }

    #[test]
    fn a_squad_is_tapped_and_then_sent_to_its_post() {
        let mut f = at_war();
        f.play.act(Action::Tool(Tool::Look), &mut f.town);
        // Those of the last battle may be on their way home.
        let stays = |s: &&sim::war::Squad| !s.foe && !s.leaving;
        if !f.town.squads().iter().any(|s| stays(&s)) {
            let call = Command::Errand(Errand::Muster { on: true });
            f.town.apply(&call).unwrap();
        }
        let own = f.town.squads().iter().find(stays).unwrap();
        let (id, at) = (own.id, own.tile());
        f.tap(at);
        let chosen = f.play.squad.expect("a squad is chosen");
        f.tap((24, 32));
        let post = |town: &Town, id| town.squads().iter().find(|s| s.id == id).unwrap().post;
        assert_eq!(post(&f.town, chosen), Some((24, 32)), "{id} was tapped");
        f.play.act(Action::Charge, &mut f.town);
        assert_eq!(post(&f.town, chosen), None);
    }
}
