//! What stands and moves on a battlefield.

use battle::field::{Fort, Order, Squad, TILE, Target, WAYS};
use bevy::prelude::*;
use sim::town::Town;

use super::{Badge, Combat, Placed, Thing, building};
use crate::art::WalkerArt;
use crate::play::{Marks, Play};
use crate::{Art, Turns, World};

const OURS: Color = Color::srgb(0.3, 0.6, 1.0);
const THEIRS: Color = Color::srgb(0.9, 0.2, 0.15);
/// No more soldiers than this are drawn for a squad, however many it has.
const MOST: i32 = 7;
/// A squad stands within its tile, more or less.
const FILLS: f32 = 1.15;
const FRONT: f32 = 0.3;

pub fn things(
    world: &World,
    art: &Art,
    turns: &Turns,
    (t, seconds): (f32, f32),
    play: &Play,
    things: &mut Vec<Thing>,
    combat: &mut Combat,
) {
    let Some((town, field, _)) = world.field() else {
        return;
    };
    for fort in field.forts.iter().filter(|f| f.stands()) {
        let placed = standing(town, fort);
        let on = building(world, &placed, 0, Color::WHITE, art, turns);
        let top = on.centre + Vec2::Y * (on.size.y / 2.0 + 4.0);
        let wide = 24.0 * placed.size as f32;
        combat.fort(town, &placed, things.len());
        things.push(on);
        let sound = fort.soundness() as f32 / 100.0;
        if sound < 1.0 {
            combat.badges.push(Badge {
                at: top,
                wide,
                left: sound,
                colour: THEIRS,
                direction: None,
            });
        }
    }
    for squad in &field.squads {
        let own = field.is_own(squad);
        let chosen = own && play.fight.is_chosen(squad.id);
        let strikes = squad.strikes && !play.stands();
        let seconds = strikes.then_some(seconds);
        soldiers(
            world,
            town,
            art,
            turns,
            squad,
            (t, seconds),
            (own, chosen),
            things,
            combat,
        );
    }
}

/// The picture of a wall. The enemy's have none of their own, and look like ours.
fn standing(town: &Town, fort: &Fort) -> Placed {
    let id = fort.works.first().and_then(|w| w.id);
    let ours = id.and_then(|id| town.building(id));
    let kinds = &town.rules().adventure.buildings;
    let walls = |strong: bool| {
        kinds.iter().position(|b| {
            b.defence
                .is_some_and(|d| !d.gate && (d.strength > 0) == strong)
        })
    };
    let look = match ours {
        Some(b) => Some((b.kind, b.level)),
        None => walls(false).or_else(|| walls(true)).map(|kind| (kind, 0)),
    };
    // Without any wall in the adventure, whatever it lists first.
    let look = look.unwrap_or((0, 0));
    let size = kinds.get(look.0).map_or(1, |b| b.size);
    Placed {
        id: 0,
        look: Some(look),
        x: fort.at.0 - (size - 1) / 2,
        y: fort.at.1 - (size - 1) / 2,
        size,
    }
}

fn soldiers(
    world: &World,
    town: &Town,
    art: &Art,
    turns: &Turns,
    squad: &Squad,
    (t, seconds): (f32, Option<f32>),
    (own, chosen): (bool, bool),
    things: &mut Vec<Thing>,
    combat: &mut Combat,
) {
    let (rules, view) = (town.rules(), world.view(turns));
    let troop = &rules.adventure.troops[squad.troop];
    let look: &WalkerArt = art.0.walker(rules.troops[squad.troop]);
    let now = squad.place();
    let between = |a: i32, b: i32| (a as f32 + (b - a) as f32 * t) / TILE as f32;
    let (x, y) = (between(squad.was.0, now.0), between(squad.was.1, now.1));
    let way = WAYS[squad.faces];
    let ahead = Vec2::new(way.0 as f32, way.1 as f32).normalize();
    // There are pictures from four sides only.
    let heading = squad.faces / 2 + usize::from(turns.0);
    let (size, lift) = look.shape(heading);
    // Keep the feet fixed and leave space between helmets in adjacent ranks.
    let scale = (27.0 / size.y).min(1.0);
    let (size, lift) = (size * scale, lift * scale);

    let most = troop.squad.clamp(1, MOST);
    let men = (squad.count * most + troop.squad - 1) / troop.squad.max(1);
    let men = men.clamp(1, most);
    let formation = rules.adventure.formations.get(squad.formation);
    // As deep as it would be with everyone.
    let wide = formation.map_or(4, |f| f.wide);
    let wide = (wide * most / troop.squad.max(1)).clamp(1, most);
    let deep = (most + wide - 1) / wide;
    let apart = (FILLS / wide.max(deep) as f32).clamp(0.12, 0.3);
    let rows = (men + wide - 1) / wide;
    for i in 0..men {
        let row = i / wide;
        // The last row stands in the middle.
        let in_row = (men - row * wide).min(wide);
        let across = (i % wide) as f32 - (in_row - 1) as f32 / 2.0;
        let mut along = ((rows - 1) as f32 / 2.0 - row as f32) * apart;
        if let Some(seconds) = seconds {
            along += (seconds * 9.0 + i as f32 * 1.7).sin().max(0.0) * 0.16;
        }
        let across = across * apart;
        let at = Vec2::new(x, y) + ahead * along + ahead.perp() * across;
        let depth = view.depth(at.x, at.y);
        combat.ranks.push(things.len());
        things.push(Thing {
            depth,
            front: [depth + FRONT; 2],
            centre: world.place(view, at.x, at.y) + lift,
            size,
            index: look.march(heading, at.dot(ahead), i, now != squad.was),
            colour: match (chosen, look.tint) {
                (true, _) => Color::srgb(1.0, 0.95, 0.45),
                (false, Some([r, g, b])) => Color::srgb_u8(r, g, b),
                (false, None) => Color::WHITE,
            },
        });
    }
    let over = world.place(view, x, y) + Vec2::Y * (lift.y + size.y / 2.0 + 9.0);
    let left = squad.count as f32 / troop.squad.max(1) as f32;
    let side = if own { OURS } else { THEIRS };
    combat.badges.push(Badge {
        at: over,
        wide: 22.0,
        left: left.min(1.0),
        colour: side,
        direction: chosen
            .then(|| (view.project(x + ahead.x, y + ahead.y) - view.project(x, y)).normalize()),
    });
}

/// The place to hold, where the chosen squads stand, and where they go.
pub fn marks(world: &World, play: &Play) -> Marks {
    const PLACE: [f32; 4] = [1.0, 0.8, 0.3, 0.45];
    const CHOSEN: [f32; 4] = [1.0, 0.95, 0.45, 0.6];
    const GOAL: [f32; 4] = [0.3, 0.6, 1.0, 0.6];
    const STRIKE: [f32; 4] = [0.95, 0.12, 0.08, 0.6];
    let mut marks = Marks::default();
    let Some((_, field, place)) = world.field() else {
        return marks;
    };
    let (x, y) = place.map.entrance;
    for (dx, dy) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))) {
        if place.map.contains(x + dx, y + dy) {
            marks.tiles.push(((x + dx, y + dy), PLACE));
        }
    }
    for squad in play.fight.chosen(field) {
        marks.tiles.push((squad.at, CHOSEN));
        let goal = match squad.order {
            Order::Go(to) | Order::Advance(to) => Some((to, GOAL)),
            Order::Strike(Target::Fort(i)) => field.forts.get(i).map(|f| (f.at, STRIKE)),
            Order::Strike(Target::Squad(id)) => {
                let foe = field.squads.iter().find(|s| s.id == id);
                foe.map(|s| (s.at, STRIKE))
            }
            Order::Stand | Order::Guard(_) => None,
        };
        marks.tiles.extend(goal.filter(|g| g.0 != squad.at));
    }
    marks
}
