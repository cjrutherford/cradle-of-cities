//! Finds the way for a road, so that a drag or a tap need not be exact.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use sim::town::{Command, Cover, Refusal, Tile, Town};

/// What each step costs. Roads that are there already are free, so they are
/// worth a small detour, and so is having fewer corners.
const NEW: u32 = 10;
const THERE: u32 = 5;
const CORNER: u32 = 3;

const WAYS: [Tile; 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

/// A road from one tile to another. Either may be a building, which means a
/// road to its side. Straight where it can be, around what is in the way, and
/// straight through it if there is no way around.
pub fn between(town: &Town, from: Tile, to: Tile) -> Vec<Tile> {
    let straight = corner_path(from, to);
    if could_be_road(town, &straight)
        || [from, to]
            .iter()
            .any(|&t| town.water(t) && !town.is_road(t))
    {
        return straight;
    }
    if building(town, from).is_some() && building(town, from) == building(town, to) {
        return to_nearest_road(town, from).unwrap_or(vec![to]);
    }
    let (starts, ends) = (sides(town, from), sides(town, to));
    search(town, &starts, |tile| ends.contains(&tile)).unwrap_or(straight)
}

/// From a building without a road to the nearest one that settlers can reach.
fn to_nearest_road(town: &Town, tile: Tile) -> Option<Vec<Tile>> {
    let starts = sides(town, tile);
    if starts.iter().any(|&t| town.is_joined(t)) {
        return None;
    }
    search(town, &starts, |tile| town.is_joined(tile))
}

fn building(town: &Town, tile: Tile) -> Option<u32> {
    match town.cover(tile) {
        Some(Cover::Building(id)) => Some(id),
        _ => None,
    }
}

/// Where a road to this tile would end.
fn sides(town: &Town, tile: Tile) -> Vec<Tile> {
    match building(town, tile).and_then(|id| town.building(id)) {
        Some(b) => town.doorsteps(b.kind, (b.x, b.y)),
        None => vec![tile],
    }
}

/// Whether nothing but money could be missing.
pub fn could_be_road(town: &Town, tiles: &[Tile]) -> bool {
    let answer = town.check(&Command::Road(tiles.to_vec()));
    matches!(answer, Ok(_) | Err(Refusal::NoMoney))
}

/// The cheapest road from any of `starts` to the first tile that will do.
fn search(town: &Town, starts: &[Tile], ends: impl Fn(Tile) -> bool) -> Option<Vec<Tile>> {
    let price = |tile: Tile| match town.is_road(tile) {
        true => Some(THERE),
        false => could_be_road(town, &[tile]).then_some(NEW),
    };
    // A place is a tile and the way it was entered, to know what is a corner.
    type Place = (Tile, usize);
    const START: usize = WAYS.len();
    let mut best: HashMap<Place, (u32, Option<Place>)> = HashMap::new();
    let mut queue = BinaryHeap::new();
    for &tile in starts {
        if let Some(cost) = price(tile) {
            best.insert((tile, START), (cost, None));
            queue.push(Reverse((cost, (tile, START))));
        }
    }
    while let Some(Reverse((cost, place))) = queue.pop() {
        if best[&place].0 < cost {
            continue;
        }
        let (tile, entered) = place;
        if ends(tile) {
            let mut path = vec![tile];
            let mut at = place;
            while let Some(before) = best[&at].1 {
                path.extend(corner_path(at.0, before.0).into_iter().skip(1));
                at = before;
            }
            path.reverse();
            return Some(path);
        }
        for (way, step) in WAYS.into_iter().enumerate() {
            let mut next = (tile.0 + step.0, tile.1 + step.1);
            // A bridge is a single edge in the search. No turns or stops midstream.
            let mut span = 0;
            if town.water(next) && !town.is_road(next) {
                while town.water(next) {
                    next = (next.0 + step.0, next.1 + step.1);
                    span += 1;
                }
                if !could_be_road(town, &corner_path(tile, next)) {
                    continue;
                }
            }
            let Some(price) = price(next).filter(|_| town.climbs(tile, next)) else {
                continue;
            };
            let corner = entered != START && entered != way;
            let cost = cost
                + price
                + span * NEW * sim::town::BRIDGE_COST as u32
                + if corner { CORNER } else { 0 };
            if best.get(&(next, way)).is_none_or(|b| cost < b.0) {
                best.insert((next, way), (cost, Some(place)));
                queue.push(Reverse((cost, (next, way))));
            }
        }
    }
    None
}

/// Along the longer side first, then across.
pub fn corner_path(from: Tile, to: Tile) -> Vec<Tile> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let mut path = vec![from];
    let mut at = from;
    let mut walk = |step: Tile, count: i32| {
        for _ in 0..count {
            at = (at.0 + step.0, at.1 + step.1);
            path.push(at);
        }
    };
    let (along_x, along_y) = (((dx.signum(), 0), dx.abs()), ((0, dy.signum()), dy.abs()));
    let legs = match dx.abs() >= dy.abs() {
        true => [along_x, along_y],
        false => [along_y, along_x],
    };
    legs.into_iter().for_each(|(step, count)| walk(step, count));
    path
}
