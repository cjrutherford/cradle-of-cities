//! Leading a battle in its own scene: choosing squads and sending them, and going
//! between the battlefield and the town.

use battle::field::{Command as Orders, Field, Squad, Target, Tile};
use bevy::prelude::*;
use content::Battlefield;
use sim::town::{Command, Town};

use crate::draw::MapEdits;
use crate::iso::View;
use crate::play::{Hold, Play, TAP_SLOP, Touching};
use crate::{Camera, Turns, World};

/// How far from a squad a finger still means it, in logical pixels.
const REACH: f32 = 34.0;

/// What the player has in hand on a battlefield.
#[derive(Default)]
pub struct Fight {
    chosen: Vec<u32>,
    /// Tapping adds squads and takes them away, and dragging draws a box.
    pub several: bool,
    /// Squads go where they are sent without stopping to fight.
    pub straight: bool,
    /// Asked to confirm giving up.
    pub yields: bool,
    /// The box that is being drawn, on the window.
    pub boxed: Option<Rect>,
    /// This battle has been shown already.
    pub met: bool,
    /// Asked for the other scene.
    goes: bool,
    /// Where in the town the player was looking.
    home: Option<(Vec2, f32)>,
}

/// The buttons of a battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lead {
    All,
    Several,
    Straight,
    /// Stop, and stay there whatever comes or guard the place.
    Halt {
        stands: bool,
    },
    /// By position in the adventure's formations.
    Form(usize),
    Captains,
    /// Asks before it is done.
    Yield,
    /// The answer.
    Yields(bool),
    /// To the battlefield, or to the town.
    Scene,
}

/// Something on the battlefield that can be tapped, and where on the window.
pub enum Spot {
    Own(u32),
    Foe(Target),
}

impl World {
    /// The battle on show.
    pub fn field(&self) -> Option<(&Town, &Field, &Battlefield)> {
        let World::Field(town) = self else {
            return None;
        };
        let field = &town.afield()?.field;
        let place = town.rules().adventure.battlefields.get(field.place())?;
        Some((town, field, place))
    }
}

/// Everything that can be tapped.
pub fn spots(world: &World, view: View, camera: &Camera, window: Vec2) -> Vec<(Vec2, Spot)> {
    // The middle of a man, not his feet.
    const UP: f32 = 14.0;
    let Some((_, field, _)) = world.field() else {
        return Vec::new();
    };
    let on_screen = |x: f32, y: f32| {
        let at = world.place(view, x, y) + Vec2::Y * UP;
        camera.on_screen(at, window)
    };
    let squads = field.squads.iter().map(|s| {
        let (x, y) = middle(s);
        let spot = match field.is_own(s) {
            true => Spot::Own(s.id),
            false => Spot::Foe(Target::Squad(s.id)),
        };
        (on_screen(x, y), spot)
    });
    let forts = field.forts.iter().enumerate();
    let forts = forts.filter(|(_, f)| field.attacking && f.stands());
    let forts = forts.map(|(i, f)| {
        let at = on_screen(f.at.0 as f32 + 0.5, f.at.1 as f32 + 0.5);
        (at, Spot::Foe(Target::Fort(i)))
    });
    squads.chain(forts).collect()
}

/// In tiles.
fn middle(squad: &Squad) -> (f32, f32) {
    let (x, y) = squad.place();
    let tiles = |v: i32| v as f32 / battle::field::TILE as f32;
    (tiles(x), tiles(y))
}

impl Fight {
    /// Those of the chosen that are still there.
    pub fn chosen<'a>(&'a self, field: &'a Field) -> impl Iterator<Item = &'a Squad> {
        let mine = field.squads.iter().filter(|s| field.is_own(s));
        mine.filter(|s| self.chosen.contains(&s.id))
    }

    pub fn is_chosen(&self, id: u32) -> bool {
        self.chosen.contains(&id)
    }

    /// Lets go of everyone.
    pub fn release(&mut self) {
        self.chosen.clear();
        self.yields = false;
    }

    fn order(&mut self, town: &mut Town, orders: impl FnOnce(Vec<u32>) -> Orders) {
        let Some(field) = town.afield().map(|a| &a.field) else {
            return;
        };
        self.chosen = self.chosen(field).map(|s| s.id).collect();
        // Refused if nobody is chosen, or if nobody can stand there.
        let _ = town.apply(&Command::Battle(orders(self.chosen.clone())));
    }

    pub fn lead(&mut self, lead: Lead, town: &mut Town) {
        self.yields = lead == Lead::Yield;
        let Some(field) = town.afield().map(|a| &a.field) else {
            return;
        };
        match lead {
            Lead::All => {
                let own = field.squads.iter().filter(|s| field.is_own(s));
                let own: Vec<u32> = own.map(|s| s.id).collect();
                let all = own.iter().all(|id| self.chosen.contains(id));
                self.chosen = if all { Vec::new() } else { own };
            }
            Lead::Several => self.several = !self.several,
            Lead::Straight => self.straight = !self.straight,
            Lead::Halt { stands } => {
                self.order(town, |squads| Orders::Halt { squads, stands });
            }
            Lead::Form(formation) => {
                self.order(town, |squads| Orders::Form { squads, formation });
            }
            Lead::Captains => {
                let on = !field.captains;
                self.order(town, |_| Orders::Captains(on));
            }
            Lead::Yields(true) => self.order(town, |_| Orders::Yield),
            Lead::Yield | Lead::Yields(false) => {}
            Lead::Scene => self.goes = true,
        }
    }

    /// Asks to go to the town, if the player is not there.
    pub fn leave(&mut self) {
        self.goes = true;
    }

    fn tap(&mut self, at: Vec2, tile: Tile, adds: bool, spots: &[(Vec2, Spot)], town: &mut Town) {
        let near = spots.iter().map(|(spot, what)| (spot.distance(at), what));
        let near = near.filter(|s| s.0 <= REACH);
        let nearest = near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|s| s.1);
        match nearest {
            Some(Spot::Own(id)) if adds => match self.chosen.iter().position(|c| c == id) {
                Some(i) => drop(self.chosen.remove(i)),
                None => self.chosen.push(*id),
            },
            Some(Spot::Own(id)) if self.chosen == [*id] => self.chosen.clear(),
            Some(Spot::Own(id)) => self.chosen = vec![*id],
            Some(Spot::Foe(target)) => {
                let target = *target;
                self.order(town, |squads| Orders::Strike { squads, target });
            }
            None => {
                let fights = !self.straight;
                self.order(town, |squads| Orders::Go {
                    squads,
                    to: tile,
                    fights,
                });
            }
        }
    }

    /// Dragging looks around, and tapping chooses and sends.
    pub fn follow(
        &mut self,
        hold: &mut Hold,
        touch: &Touching,
        shift: bool,
        spots: &[(Vec2, Spot)],
        town: &mut Town,
    ) {
        if touch.fingers >= 2 {
            self.boxed = None;
            *hold = Hold::Pinching;
            return;
        }
        let adds = self.several || shift;
        if touch.down && *hold == Hold::Idle {
            *hold = match touch.on_ui {
                true => Hold::Ignored,
                false => touch.pressed(),
            };
        }
        if let Hold::Pressed { at, .. } = *hold
            && at.distance(touch.at) > TAP_SLOP
        {
            *hold = Hold::Panning;
            if adds {
                *hold = Hold::Boxing(at);
            }
        }
        if let Hold::Boxing(from) = *hold {
            self.boxed = Some(Rect::from_corners(from, touch.at));
        }
        if touch.up {
            match std::mem::take(hold) {
                Hold::Pressed { at, .. } => self.tap(at, touch.tile, adds, spots, town),
                Hold::Boxing(_) => {
                    let boxed = self.boxed.unwrap_or_default();
                    for (at, spot) in spots {
                        if let Spot::Own(id) = spot
                            && boxed.contains(*at)
                            && !self.chosen.contains(id)
                        {
                            self.chosen.push(*id);
                        }
                    }
                }
                _ => {}
            }
            self.boxed = None;
        }
    }
}

/// Where another scene has to be shown now. A battle that begins is shown at once.
fn next_scene(world: &World, fight: &Fight) -> Option<bool> {
    match world {
        World::Bench(_) => None,
        World::Game(town) => {
            let on = town.afield().is_some();
            (on && (fight.goes || !fight.met)).then_some(true)
        }
        World::Field(town) => (fight.goes || town.afield().is_none()).then_some(false),
    }
}

pub fn changes(world: Res<World>, play: Res<Play>) -> bool {
    let over = matches!(&*world, World::Game(t) if t.afield().is_none());
    next_scene(&world, &play.fight).is_some() || over && (play.fight.met || play.fight.goes)
}

pub fn change_scene(all: &mut bevy::ecs::world::World) {
    let world = all.resource::<World>();
    let next = next_scene(world, &all.resource::<Play>().fight);
    let mut play = all.resource_mut::<Play>();
    play.fight.goes = false;
    let Some(to_field) = next else {
        // This battle is over, and the next one will be shown.
        play.fight = Fight::default();
        return;
    };
    *all.resource_mut::<Hold>() = Hold::Idle;
    let camera = all.resource::<Camera>();
    let looked = (camera.centre, camera.scale);
    let town = match all.remove_resource::<World>() {
        Some(World::Game(town) | World::Field(town)) => town,
        other => return other.into_iter().for_each(|w| all.insert_resource(w)),
    };
    let world = match to_field {
        true => World::Field(town),
        false => World::Game(town),
    };
    let turns = all.resource::<Turns>();
    let view = world.view(turns);
    let mut play = all.resource_mut::<Play>();
    let mut looks = None;
    if to_field {
        if !play.fight.met {
            // Nobody should fall before the player has seen where they are.
            play.paused = true;
        }
        play.fight.met = true;
        play.fight.home = Some(looked);
        if let Some((_, field, _)) = world.field() {
            let own = field.squads.iter().filter(|s| field.is_own(s));
            let own: Vec<Vec2> = own.map(|s| Vec2::from(middle(s))).collect();
            let at = own.iter().sum::<Vec2>() / own.len().max(1) as f32;
            looks = Some((world.place(view, at.x, at.y), looked.1.min(1.0)));
        }
    } else {
        looks = play.fight.home.take();
    }
    play.fight.boxed = None;
    all.insert_resource(world);
    if let Some((centre, scale)) = looks {
        let mut camera = all.resource_mut::<Camera>();
        (camera.centre, camera.scale) = (centre, scale);
    }
    all.resource_mut::<MapEdits>().0 += 1;
}

#[cfg(test)]
mod tests {
    use super::*;
    use battle::field::Order;

    /// The fleet of The Black Sails is there.
    fn battle() -> World {
        let mut games = crate::games().into_iter();
        let game = games.find(|a| !a.battlefields.is_empty()).unwrap();
        let mut town = Town::new(game, 1).unwrap();
        crate::demo::run(&mut town, 5_000);
        let mut play = Play::default();
        crate::demo::show("field", &mut town, &mut play).unwrap();
        assert!(town.afield().is_some());
        World::Field(town)
    }

    struct Finger {
        world: World,
        fight: Fight,
        hold: Hold,
        /// Every squad is this far from the next on the window.
        spots: Vec<(Vec2, Spot)>,
    }

    impl Finger {
        fn new() -> Self {
            let world = battle();
            let (_, field, _) = world.field().unwrap();
            let spots = field.squads.iter().enumerate().map(|(i, s)| {
                let spot = match field.is_own(s) {
                    true => Spot::Own(s.id),
                    false => Spot::Foe(Target::Squad(s.id)),
                };
                (Vec2::new(100.0 * i as f32, 0.0), spot)
            });
            let spots = spots.collect();
            Self {
                world,
                fight: Fight::default(),
                hold: Hold::Idle,
                spots,
            }
        }

        /// Where the squads are, ours or theirs.
        fn places(&self, own: bool) -> Vec<Vec2> {
            let all = self.spots.iter();
            all.filter(|(_, s)| matches!(s, Spot::Own(_)) == own)
                .map(|s| s.0)
                .collect()
        }

        fn frame(&mut self, at: Vec2, tile: Tile, down: bool, up: bool) {
            let touch = Touching::at(at, tile, down, up);
            let town = self.world.town_mut().unwrap();
            let (hold, spots) = (&mut self.hold, &self.spots);
            self.fight.follow(hold, &touch, false, spots, town);
        }

        fn tap(&mut self, at: Vec2, tile: Tile) {
            self.frame(at, tile, true, false);
            self.frame(at, tile, false, true);
        }

        fn orders(&self) -> Vec<Order> {
            let (_, field, _) = self.world.field().unwrap();
            self.fight.chosen(field).map(|s| s.order).collect()
        }
    }

    const AWAY: Vec2 = Vec2::new(0.0, 500.0);

    #[test]
    fn a_tap_chooses_a_squad_and_the_next_one_sends_it() {
        let mut f = Finger::new();
        let own = f.places(true);
        f.tap(own[0], (0, 0));
        f.tap(own[1], (0, 0));
        assert_eq!(f.orders().len(), 1, "only the last one");
        f.tap(AWAY, (9, 9));
        assert_eq!(f.orders(), [Order::Advance((9, 9))]);
        f.fight.straight = true;
        f.tap(AWAY, (9, 9));
        assert_eq!(f.orders(), [Order::Go((9, 9))]);
        let foe = f.places(false)[0];
        f.tap(foe, (0, 0));
        assert!(matches!(f.orders()[..], [Order::Strike(_)]));
        f.tap(own[1], (0, 0));
        assert!(f.orders().is_empty(), "tapped again");
    }

    #[test]
    fn several_are_chosen_one_by_one_or_with_a_box() {
        let mut f = Finger::new();
        let own = f.places(true);
        f.fight.several = true;
        f.tap(own[0], (0, 0));
        f.tap(own[1], (0, 0));
        assert_eq!(f.orders().len(), 2);
        f.tap(own[0], (0, 0));
        assert_eq!(f.orders().len(), 1);
        f.frame(Vec2::splat(-50.0), (0, 0), true, false);
        f.frame(Vec2::new(9_000.0, 50.0), (0, 0), false, false);
        assert!(f.fight.boxed.is_some());
        f.frame(Vec2::new(9_000.0, 50.0), (0, 0), false, true);
        assert_eq!(f.orders().len(), own.len());
        assert!(f.fight.boxed.is_none());
    }

    #[test]
    fn dragging_without_several_only_looks_around() {
        let mut f = Finger::new();
        f.tap(f.places(true)[0], (0, 0));
        let before = f.orders();
        f.frame(AWAY, (3, 3), true, false);
        f.frame(AWAY * 2.0, (9, 9), false, false);
        assert_eq!(f.hold, Hold::Panning);
        f.frame(AWAY * 2.0, (9, 9), false, true);
        assert_eq!(f.orders(), before);
    }

    #[test]
    fn a_battle_is_shown_once_and_left_when_it_is_over() {
        let world = battle();
        let World::Field(town) = &world else { panic!() };
        let mut fight = Fight::default();
        let town = World::Game(town.clone());
        assert_eq!(next_scene(&town, &fight), Some(true));
        fight.met = true;
        assert_eq!(next_scene(&town, &fight), None, "back to the town");
        assert_eq!(next_scene(&world, &fight), None);
        fight.leave();
        assert_eq!(next_scene(&world, &fight), Some(false));
        let World::Field(mut town) = world else {
            panic!()
        };
        fight.goes = false;
        fight.lead(Lead::Yields(true), &mut town);
        for _ in 0..3 * content::TICKS_PER_DAY {
            town.step();
        }
        assert_eq!(next_scene(&World::Field(town), &fight), Some(false));
    }
}
