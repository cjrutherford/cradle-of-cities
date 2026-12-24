//! Rows and pages longer than their room. They follow the finger or the wheel,
//! and fade out at an end where there is more.

use bevy::ecs::system::SystemParam;
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use bevy::ui::CalculatedClip;
use bevy::window::PrimaryWindow;

use super::PANEL;
use crate::play::{Solid, TAP_SLOP};

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scrolls {
    Across,
    Down,
}

/// Shown while there is more at one end of a row or page.
#[derive(Component)]
pub struct Fade {
    of: Entity,
    at_end: bool,
}

/// Goes on for a moment after the finger is lifted.
#[derive(Resource, Default)]
pub struct Fling(Option<(Entity, f32)>);

/// The wheel is over something that scrolls, and must not zoom the map.
#[derive(Resource, Default)]
pub struct Wheel(pub bool);

pub fn plugin(app: &mut App) {
    app.init_resource::<Fling>()
        .init_resource::<Wheel>()
        .add_systems(Update, (wheel, glide).before(crate::Look))
        .add_systems(Update, show_fades);
}

/// A row that scrolls sideways when it is too long.
pub fn strip(
    parent: &mut ChildSpawnerCommands,
    marks: impl Bundle,
    justify: JustifyContent,
    fill: impl FnOnce(&mut ChildSpawnerCommands),
) {
    strip_on(parent, marks, justify, PANEL, fill);
}

/// The same, where it fades into another colour.
pub fn strip_on(
    parent: &mut ChildSpawnerCommands,
    marks: impl Bundle,
    justify: JustifyContent,
    under: Color,
    fill: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let inner = Node {
        column_gap: px(4),
        align_items: AlignItems::Center,
        justify_content: justify,
        flex_grow: 1.0,
        flex_shrink: 0.0,
        ..default()
    };
    scroller(parent, marks, Scrolls::Across, inner, under, fill);
}

/// The same, in what the others in a line leave.
pub fn rest(
    line: &mut ChildSpawnerCommands,
    marks: impl Bundle,
    fill: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let node = Node {
        flex_direction: FlexDirection::Column,
        flex_grow: 1.0,
        flex_basis: px(0),
        min_width: px(0),
        ..default()
    };
    line.spawn((node, marks)).with_children(|c| {
        strip(c, (), JustifyContent::FlexStart, fill);
    });
}

/// A column that scrolls when there is no room for all of it.
pub fn page(
    parent: &mut ChildSpawnerCommands,
    marks: impl Bundle,
    fill: impl FnOnce(&mut ChildSpawnerCommands),
) {
    page_on(parent, marks, PANEL, fill);
}

/// The same, where it fades into another colour.
pub fn page_on(
    parent: &mut ChildSpawnerCommands,
    marks: impl Bundle,
    under: Color,
    fill: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let inner = Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(8),
        flex_shrink: 0.0,
        ..default()
    };
    scroller(parent, marks, Scrolls::Down, inner, under, fill);
}

fn scroller(
    parent: &mut ChildSpawnerCommands,
    marks: impl Bundle,
    way: Scrolls,
    inner: Node,
    under: Color,
    fill: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let across = way == Scrolls::Across;
    let direction = match across {
        true => FlexDirection::Row,
        false => FlexDirection::Column,
    };
    let outer = Node {
        flex_direction: direction,
        min_width: px(0),
        min_height: px(0),
        max_width: percent(100),
        flex_shrink: if across { 0.0 } else { 1.0 },
        ..default()
    };
    parent.spawn((outer, marks)).with_children(|c| {
        let view = Node {
            flex_direction: direction,
            min_width: px(0),
            min_height: px(0),
            flex_grow: if across { 1.0 } else { 0.0 },
            overflow: match across {
                true => Overflow::scroll_x(),
                false => Overflow::scroll_y(),
            },
            ..default()
        };
        let mut view = c.spawn((way, Solid, view, ScrollPosition::default()));
        view.with_children(|c| {
            c.spawn(inner).with_children(fill);
        });
        let of = view.id();
        for at_end in [false, true] {
            c.spawn((Fade { of, at_end }, fade(across, at_end, under)));
        }
    });
}

fn fade(across: bool, at_end: bool, under: Color) -> impl Bundle {
    const LONG: f32 = 26.0;
    let end = if at_end { px(0) } else { auto() };
    let start = if at_end { auto() } else { px(0) };
    let node = match across {
        true => Node {
            left: start,
            right: end,
            top: px(0),
            bottom: px(0),
            width: px(LONG),
            ..default()
        },
        false => Node {
            top: start,
            bottom: end,
            left: px(0),
            right: px(0),
            height: px(LONG),
            ..default()
        },
    };
    let stops = vec![
        ColorStop::auto(under.with_alpha(0.0)),
        ColorStop::auto(under.with_alpha(1.0)),
    ];
    let gradient = match (across, at_end) {
        (true, true) => LinearGradient::to_right(stops),
        (true, false) => LinearGradient::to_left(stops),
        (false, true) => LinearGradient::to_bottom(stops),
        (false, false) => LinearGradient::to_top(stops),
    };
    (
        Node {
            position_type: PositionType::Absolute,
            display: Display::None,
            ..node
        },
        BackgroundGradient::from(gradient),
    )
}

/// How far a row or page can go.
fn most(way: Scrolls, node: &ComputedNode) -> f32 {
    let over = (node.content_size() - node.size()).max(Vec2::ZERO) * node.inverse_scale_factor();
    along(way, over)
}

fn along(way: Scrolls, v: Vec2) -> f32 {
    match way {
        Scrolls::Across => v.x,
        Scrolls::Down => v.y,
    }
}

/// Where a part of the interface is, and how much of it is not scrolled away.
pub type Seen = (
    &'static ComputedNode,
    &'static UiGlobalTransform,
    Option<&'static CalculatedClip>,
);

/// Everything that scrolls.
#[derive(SystemParam)]
pub struct Pages<'w, 's> {
    all: Query<'w, 's, (Entity, &'static Scrolls, Seen, &'static mut ScrollPosition)>,
    fling: ResMut<'w, Fling>,
}

impl Pages<'_, '_> {
    /// Those under a point in physical pixels that have somewhere to go.
    fn under(&self, point: Vec2) -> Vec<(Entity, Scrolls)> {
        let all = self.all.iter();
        all.filter(|(_, way, seen, _)| is_under(*seen, point) && most(**way, seen.0) > 0.0)
            .map(|(id, way, ..)| (id, *way))
            .collect()
    }

    /// Whether it moved.
    fn slide(&mut self, id: Entity, by: f32) -> bool {
        let Ok((_, way, (node, ..), mut position)) = self.all.get_mut(id) else {
            return false;
        };
        let before = along(*way, position.0);
        let after = (before + by).clamp(0.0, most(*way, node));
        if before == after {
            return false;
        }
        position.0 = match way {
            Scrolls::Across => Vec2::new(after, 0.0),
            Scrolls::Down => Vec2::new(0.0, after),
        };
        true
    }
}

/// Whether that part of it can be seen, and not only would be there.
pub fn is_under(
    (node, at, clip): (&ComputedNode, &UiGlobalTransform, Option<&CalculatedClip>),
    point: Vec2,
) -> bool {
    node.contains_point(*at, point) && clip.is_none_or(|c| c.contains_point(point))
}

/// A finger that came down on the interface.
#[derive(Debug, PartialEq)]
pub struct Press<A> {
    /// The button it would press. None once it moves.
    pub button: Option<(Entity, A)>,
    at: Vec2,
    last: Vec2,
    under: Vec<(Entity, Scrolls)>,
    /// Set once the finger has moved, with what scrolls, if anything does.
    moves: Option<Option<(Entity, Scrolls)>>,
    /// Pixels a second.
    speed: f32,
}

impl<A: Copy> Press<A> {
    pub fn new(button: Option<(Entity, A)>, at: Vec2, point: Vec2, pages: &mut Pages) -> Self {
        pages.fling.0 = None;
        Self::over(button, at, pages.under(point))
    }

    fn over(button: Option<(Entity, A)>, at: Vec2, under: Vec<(Entity, Scrolls)>) -> Self {
        Self {
            button,
            at,
            last: at,
            under,
            moves: None,
            speed: 0.0,
        }
    }

    /// What scrolls, and how far. Which way is decided once, as it begins to move.
    fn moved(&mut self, at: Vec2, seconds: f32) -> Option<(Entity, f32)> {
        let far = at - self.at;
        let Some(moves) = self.moves else {
            if far.length() <= TAP_SLOP {
                return None;
            }
            self.button = None;
            let way = match far.x.abs() > far.y.abs() {
                true => Scrolls::Across,
                false => Scrolls::Down,
            };
            self.moves = Some(self.under.iter().find(|u| u.1 == way).copied());
            self.last = at;
            return None;
        };
        let (id, way) = moves?;
        let by = along(way, self.last - at);
        self.last = at;
        if seconds > 0.0 {
            self.speed = self.speed.lerp(by / seconds, 0.35);
        }
        Some((id, by))
    }

    pub fn follow(&mut self, at: Vec2, seconds: f32, pages: &mut Pages) {
        if let Some((id, by)) = self.moved(at, seconds) {
            pages.slide(id, by);
        }
    }

    /// What was pressed, if the finger did not move.
    pub fn end(self, pages: &mut Pages) -> Option<A> {
        if let Some(Some((id, _))) = self.moves
            && self.speed.abs() > 80.0
        {
            pages.fling.0 = Some((id, self.speed));
        }
        self.button.map(|b| b.1)
    }
}

fn glide(mut pages: Pages, time: Res<Time<Real>>) {
    let Some((id, speed)) = pages.fling.0 else {
        return;
    };
    let seconds = time.delta_secs();
    let on = pages.slide(id, speed * seconds) && speed.abs() > 20.0;
    pages.fling.0 = on.then_some((id, speed * (-4.0 * seconds).exp()));
}

fn wheel(
    mut pages: Pages,
    mut taken: ResMut<Wheel>,
    scroll: Res<AccumulatedMouseScroll>,
    window: Single<&Window, With<PrimaryWindow>>,
    solid: Query<Seen, With<Solid>>,
) {
    taken.0 = false;
    if scroll.delta == Vec2::ZERO {
        return;
    }
    let Some(point) = window.physical_cursor_position() else {
        return;
    };
    taken.0 = solid.iter().any(|seen| is_under(seen, point));
    let by = match scroll.unit {
        MouseScrollUnit::Line => scroll.delta * 48.0,
        MouseScrollUnit::Pixel => scroll.delta,
    };
    let under = pages.under(point);
    // A plain wheel moves a row as well, but the page around it first.
    let find = |way: Scrolls| under.iter().find(|u| u.1 == way).map(|u| u.0);
    let (across, down) = (find(Scrolls::Across), find(Scrolls::Down));
    if let Some(id) = down {
        pages.slide(id, -by.y);
    }
    if let Some(id) = across {
        let by = if down.is_none() { by.x + by.y } else { by.x };
        pages.slide(id, -by);
    }
}

fn show_fades(
    mut fades: Query<(&Fade, &mut Node)>,
    mut all: Query<(&Scrolls, &ComputedNode, &mut ScrollPosition)>,
) {
    for (fade, mut node) in &mut fades {
        let Ok((way, view, mut position)) = all.get_mut(fade.of) else {
            continue;
        };
        // A page opens at its top, and may have become shorter.
        let (now, most) = (along(*way, position.0), most(*way, view));
        if view.size() == Vec2::ZERO {
            if *way == Scrolls::Down && now != 0.0 {
                position.0 = Vec2::ZERO;
            }
        } else if now > most {
            position.0 = position.0.min(Vec2::splat(most));
        }
        let more = match fade.at_end {
            true => now < most - 1.0,
            false => now > 1.0,
        };
        let display = if more { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press() -> (Press<u8>, Entity, Entity) {
        let id = |i| Entity::from_raw_u32(i).unwrap();
        let (row, page) = (id(1), id(2));
        let under = vec![(row, Scrolls::Across), (page, Scrolls::Down)];
        let press = Press::over(Some((id(3), 7)), Vec2::splat(100.0), under);
        (press, row, page)
    }

    #[test]
    fn a_finger_that_trembles_still_presses() {
        let (mut p, ..) = press();
        assert_eq!(p.moved(Vec2::new(104.0, 97.0), 0.02), None);
        assert_eq!(p.moved(Vec2::new(98.0, 103.0), 0.02), None);
        assert_eq!(p.button.map(|b| b.1), Some(7));
    }

    #[test]
    fn dragging_scrolls_what_goes_that_way_and_presses_nothing() {
        let (mut p, row, page) = press();
        assert_eq!(p.moved(Vec2::new(85.0, 98.0), 0.02), None);
        assert_eq!(p.button, None);
        assert_eq!(p.moved(Vec2::new(65.0, 90.0), 0.02), Some((row, 20.0)));
        // It stays with the row, also when the finger goes elsewhere.
        assert_eq!(p.moved(Vec2::new(65.0, 20.0), 0.02), Some((row, 0.0)));
        assert!(p.speed > 0.0);

        let (mut p, ..) = press();
        p.moved(Vec2::new(100.0, 120.0), 0.02);
        let to = Vec2::new(100.0, 150.0);
        assert_eq!(p.moved(to, 0.02), Some((page, -30.0)));
    }

    #[test]
    fn a_drag_with_nothing_to_scroll_does_nothing_even_when_it_comes_back() {
        let (mut p, ..) = press();
        p.under.clear();
        for x in [120.0, 140.0, 100.0] {
            assert_eq!(p.moved(Vec2::new(x, 100.0), 0.02), None);
        }
        assert_eq!(p.button, None);
    }
}
