//! A road being planned. It stays until the player builds it or gives it up:
//! its ends and bends can be moved, and it can be led on.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use sim::town::{Tile, Town};

use crate::play::Play;
use crate::{Camera, Turns, World, route};

/// How near a finger takes hold of a stop, and of the road between two, in
/// logical pixels. A finger covers more than a tile.
const NEAR_STOP: f32 = 34.0;
const NEAR_ROAD: f32 = 22.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    /// Its two ends, and where the player bent it.
    stops: Vec<Tile>,
    path: Vec<Tile>,
}

/// The part of a road that is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grab {
    Stop(usize),
    /// Between this stop and the next, to bend it there.
    After(usize),
}

impl Draft {
    pub fn new(town: &Town, from: Tile, to: Tile) -> Self {
        Self::through(town, vec![from, to])
    }

    pub fn path(&self) -> &[Tile] {
        &self.path
    }

    /// A stop on a building becomes the place beside it where the road ends.
    fn through(town: &Town, mut stops: Vec<Tile>) -> Self {
        if stops.len() == 1 {
            stops.push(stops[0]);
        }
        let mut path: Vec<Tile> = Vec::new();
        let mut at = vec![0];
        for i in 1..stops.len() {
            let from = path.last().copied().unwrap_or(stops[i - 1]);
            let leg = route::between(town, from, stops[i]);
            let known = path.last() == leg.first();
            path.extend(leg.into_iter().skip(known as usize));
            at.push(path.len() - 1);
        }
        at.dedup();
        let stops = at.into_iter().map(|i| path[i]).collect();
        Self { stops, path }
    }

    /// What is held at a place, given how far each tile is from it.
    pub fn grab(&self, far: impl Fn(Tile) -> f32) -> Option<Grab> {
        let nearest = |tiles: &[Tile], most: f32| {
            let all = tiles.iter().enumerate().map(|(i, &t)| (i, far(t)));
            let near = all.filter(|&(_, d)| d <= most);
            near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
        };
        match nearest(&self.stops, NEAR_STOP) {
            // There is nothing to move yet, so the road is drawn from there.
            Some(_) if self.stops.len() == 1 => return Some(Grab::After(0)),
            Some(stop) => return Some(Grab::Stop(stop)),
            None => {}
        }
        let at = nearest(&self.path, NEAR_ROAD)?;
        let passed = self.places().iter().filter(|&&p| p <= at).count();
        let last = self.stops.len().saturating_sub(2);
        Some(Grab::After(passed.saturating_sub(1).min(last)))
    }

    /// Where along the path each stop is.
    fn places(&self) -> Vec<usize> {
        let mut from = 0;
        let find = |&stop: &Tile| {
            let more = self.path[from..].iter().position(|&t| t == stop);
            from += more.unwrap_or(0);
            from
        };
        self.stops.iter().map(find).collect()
    }

    pub fn stop(&self, grab: Grab) -> Option<Tile> {
        match grab {
            Grab::Stop(i) => self.stops.get(i).copied(),
            Grab::After(_) => None,
        }
    }

    /// With the part that is held moved there. An end that goes back along the
    /// road makes it shorter.
    pub fn moved(&self, town: &Town, grab: Grab, to: Tile) -> Self {
        let mut stops = self.stops.clone();
        let last = stops.len() - 1;
        match grab {
            Grab::After(i) => stops.insert(i + 1, to),
            Grab::Stop(i) if i == last && last > 1 => {
                stops.pop();
                let rest = Self::through(town, stops.clone());
                if let Some(at) = rest.path.iter().position(|&t| t == to) {
                    let keep = rest.places().iter().filter(|&&p| p < at).count();
                    stops.truncate(keep);
                }
                stops.push(to);
            }
            Grab::Stop(0) if last > 1 => {
                stops.remove(0);
                let rest = Self::through(town, stops.clone());
                if let Some(at) = rest.path.iter().rposition(|&t| t == to) {
                    let lost = rest.places().iter().filter(|&&p| p <= at).count();
                    stops.drain(..lost);
                }
                stops.insert(0, to);
            }
            Grab::Stop(i) => stops[i] = to,
        }
        Self::through(town, stops)
    }

    /// Led on to there from the nearer end. None if it goes there already.
    pub fn extended(&self, town: &Town, to: Tile) -> Option<Self> {
        if self.path.contains(&to) {
            return None;
        }
        let far = |t: &Tile| (t.0 - to.0).abs() + (t.1 - to.1).abs();
        let mut stops = self.stops.clone();
        match far(&stops[0]) < far(&stops[stops.len() - 1]) {
            true => stops.insert(0, to),
            false => stops.push(to),
        }
        Some(Self::through(town, stops))
    }

    /// Without the bends that change nothing.
    pub fn simple(mut self, town: &Town) -> Self {
        let mut i = 1;
        while i + 1 < self.stops.len() {
            let mut fewer = self.stops.clone();
            fewer.remove(i);
            match Self::through(town, fewer) {
                less if less.path == self.path => self = less,
                _ => i += 1,
            }
        }
        self
    }

    /// Again, if something was built in its way since.
    pub fn checked(self, town: &Town) -> Self {
        match route::could_be_road(town, &self.path) {
            true => self,
            false => Self::through(town, self.stops),
        }
    }
}

/// A round sign on a stop, to be dragged. It lets touches through to the map.
#[derive(Component)]
pub struct Handle;

/// Shows the ends as large rings and the bends as small ones.
pub fn show_handles(
    mut commands: Commands,
    play: Res<Play>,
    world: Res<World>,
    turns: Res<Turns>,
    camera: Res<Camera>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut handles: Query<(Entity, &mut Node), With<Handle>>,
) {
    let draft = play.draft().filter(|_| play.stage().is_none());
    let stops = draft.map_or(&[][..], |d| &d.stops);
    let mut old = handles.iter_mut();
    for (i, &(x, y)) in stops.iter().enumerate() {
        let is_end = i == 0 || i + 1 == stops.len();
        let size = if is_end { 34.0 } else { 20.0 };
        let on_map = world.place(world.view(&turns), x as f32 + 0.5, y as f32 + 0.5);
        let at = camera.on_screen(on_map, window.size()) - size / 2.0;
        let (left, top) = (px(at.x), px(at.y));
        if let Some((_, mut node)) = old.next() {
            if (node.left, node.top, node.width) != (left, top, px(size)) {
                (node.left, node.top) = (left, top);
                (node.width, node.height) = (px(size), px(size));
            }
            continue;
        }
        commands.spawn((
            Handle,
            Node {
                position_type: PositionType::Absolute,
                left,
                top,
                width: px(size),
                height: px(size),
                border: UiRect::all(px(4)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BorderColor::all(Color::WHITE),
            BackgroundColor(Color::srgba(0.1, 0.45, 1.0, 0.55)),
            // Under the buttons.
            GlobalZIndex(-1),
        ));
    }
    old.for_each(|(handle, _)| commands.entity(handle).despawn());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn town() -> Town {
        Town::new(crate::games().remove(0), 1).unwrap()
    }

    /// Fingers on tiles that are 32 pixels wide.
    fn at(finger: Tile) -> impl Fn(Tile) -> f32 {
        move |t| ((t.0 - finger.0) as f32).hypot((t.1 - finger.1) as f32) * 32.0
    }

    #[test]
    fn an_end_or_the_middle_is_taken_hold_of_and_moved() {
        let town = town();
        let road = Draft::new(&town, (10, 40), (20, 40));
        assert_eq!(road.grab(at((21, 40))), Some(Grab::Stop(1)), "a near miss");
        assert_eq!(road.grab(at((15, 40))), Some(Grab::After(0)));
        assert_eq!(road.grab(at((15, 44))), None);

        let longer = road.moved(&town, Grab::Stop(1), (24, 40));
        assert_eq!(longer.path.len(), 15);
        let bent = road.moved(&town, Grab::After(0), (15, 44));
        assert_eq!(bent.stops, [(10, 40), (15, 44), (20, 40)]);
        assert!(bent.path.contains(&(15, 44)));
        assert_eq!(bent.grab(at((15, 44))), Some(Grab::Stop(1)));
        let back = bent.moved(&town, Grab::Stop(1), (15, 40)).simple(&town);
        assert_eq!(back, road, "a bend put back is gone");
    }

    #[test]
    fn an_end_that_goes_back_along_the_road_makes_it_shorter() {
        let town = town();
        let road = Draft::through(&town, vec![(10, 40), (15, 40), (15, 47)]);
        let last = road.moved(&town, Grab::Stop(2), (12, 40));
        assert_eq!(last.path, [(10, 40), (11, 40), (12, 40)]);
        let first = road.moved(&town, Grab::Stop(0), (15, 45));
        assert_eq!(first.path, [(15, 45), (15, 46), (15, 47)]);
    }

    #[test]
    fn it_is_led_on_from_the_nearer_end() {
        let town = town();
        let dot = Draft::new(&town, (10, 40), (10, 40));
        assert_eq!(dot.path, [(10, 40)]);
        let road = dot.extended(&town, (14, 40)).unwrap();
        assert_eq!(road.path.len(), 5);
        assert_eq!(road.extended(&town, (12, 40)), None);
        assert_eq!(road.extended(&town, (8, 40)).unwrap().stops[0], (8, 40));
        let on = road.extended(&town, (16, 40)).unwrap().simple(&town);
        assert_eq!(on.stops, [(10, 40), (16, 40)]);
    }
}
