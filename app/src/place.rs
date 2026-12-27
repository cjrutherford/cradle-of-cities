//! Finds the spot for a building, so that a finger need not be exact, and
//! tells what its sides touch there.

use bevy::math::Vec2;
use sim::rules::KindId;
use sim::town::{Command, Cover, Refusal, Tile, Town};

/// What is on the other side of one tile of a building's edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beside {
    Nothing,
    /// One that settlers can reach.
    Road,
    /// One that leads nowhere yet.
    LooseRoad,
    Building(u32),
}

/// Every piece of the edge: the tile inside, which of its sides (as in
/// `relief::CORNERS`, from that corner to the next), and what is beyond it.
pub fn edge(town: &Town, kind: KindId, (left, top): Tile) -> Vec<(Tile, usize, Beside)> {
    let size = town.rules().kinds[kind].size;
    let last = size - 1;
    let mut all = Vec::new();
    for i in 0..size {
        let pieces = [
            ((left + i, top), (0, -1)),
            ((left + last, top + i), (1, 0)),
            ((left + i, top + last), (0, 1)),
            ((left, top + i), (-1, 0)),
        ];
        for (side, (tile, step)) in pieces.into_iter().enumerate() {
            let next = (tile.0 + step.0, tile.1 + step.1);
            let beside = match town.cover(next) {
                Some(Cover::Building(id) | Cover::Gate(id)) => Beside::Building(id),
                _ if !town.is_road(next) || !town.climbs((left, top), next) => Beside::Nothing,
                _ if town.is_joined(next) => Beside::Road,
                _ => Beside::LooseRoad,
            };
            all.push((tile, side, beside));
        }
    }
    all
}

/// Where a building would stand with its middle at a point of the map.
pub fn centred(town: &Town, kind: KindId, middle: Vec2) -> Vec2 {
    middle - Vec2::splat(town.rules().kinds[kind].size as f32 / 2.0)
}

/// The best spot close to where the player put it: beside a road, then best terrain coverage, then flush
/// with other buildings, then nearest. Where nothing close is allowed it stays
/// as it is, to show why.
pub fn snapped(town: &Town, kind: KindId, at: Vec2) -> Tile {
    let exact = at.round().as_ivec2();
    // Larger buildings are harder to aim.
    let reach = 1 + town.rules().kinds[kind].size / 3;
    let around = (-reach..=reach).flat_map(|y| (-reach..=reach).map(move |x| (x, y)));
    let worth = |spot: Tile| {
        let edge = edge(town, kind, spot);
        let roads = [Beside::LooseRoad, Beside::Road]
            .map(|road| edge.iter().any(|&(_, _, beside)| beside == road));
        let flush = edge
            .iter()
            .filter(|(_, _, beside)| matches!(beside, Beside::Building(_)));
        let away = at.distance_squared(Vec2::new(spot.0 as f32, spot.1 as f32));
        // Any piece of road is as good for one as the next.
        if town.rules().kinds[kind].is_gate() {
            return ((false, false, 0, 0), -away);
        }
        // The joined road counts most. A distance is compared last.
        (
            (
                roads[1],
                roads[0],
                coverage(town, kind, spot),
                flush.count(),
            ),
            -away,
        )
    };
    around
        .map(|(x, y)| (exact.x + x, exact.y + y))
        .filter(|&spot| could_stand(town, kind, spot))
        .map(|spot| (worth(spot), spot))
        .max_by(|(a, _), (b, _)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
        .map_or((exact.x, exact.y), |(_, spot)| spot)
}

/// Whether nothing but money could be missing.
fn could_stand(town: &Town, kind: KindId, at: Tile) -> bool {
    let answer = town.check(&Command::Build(kind, at));
    matches!(answer, Ok(_) | Err(Refusal::NoMoney))
}

pub fn required_ground(town: &Town, kind: KindId) -> Option<usize> {
    town.rules().kinds[kind]
        .makes
        .as_ref()?
        .terrain
        .map(usize::from)
}

pub fn coverage(town: &Town, kind: KindId, at: Tile) -> usize {
    let Some(ground) = required_ground(town, kind) else {
        return 0;
    };
    let n = town.rules().kinds[kind].size;
    (0..n * n)
        .filter(|i| town.terrain((at.0 + i % n, at.1 + i / n)) == Some(ground))
        .count()
}

/// Only run the whole-map search on request. Prefer productive sites, then
/// a connected road and finally the shortest move from the rejected plan.
pub fn find_site(town: &Town, kind: KindId, from: Tile) -> Option<Tile> {
    required_ground(town, kind)?;
    let end = town.size() - town.rules().kinds[kind].size;
    (0..=end)
        .flat_map(|y| (0..=end).map(move |x| (x, y)))
        .filter(|&at| could_stand(town, kind, at))
        .max_by_key(|&at| {
            let road = edge(town, kind, at).iter().any(|e| e.2 == Beside::Road);
            let distance = at.0.abs_diff(from.0) + at.1.abs_diff(from.1);
            (coverage(town, kind, at), road, std::cmp::Reverse(distance))
        })
}
