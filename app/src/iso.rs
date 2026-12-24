//! Isometric projection, shared by drawing and picking.
//!
//! World units are tiles. On screen +x runs down-right and +y runs down-left,
//! before the view is turned.

use bevy::math::Vec2;

pub const TILE_W: f32 = 64.0;
pub const TILE_H: f32 = 32.0;

/// Which way the map is turned, in quarter turns.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub turns: u8,
    pub map_size: f32,
}

impl View {
    /// World position to view position: the same map, turned about its centre.
    pub fn turn(self, x: f32, y: f32) -> (f32, f32) {
        let s = self.map_size;
        match self.turns % 4 {
            0 => (x, y),
            1 => (s - y, x),
            2 => (s - x, s - y),
            _ => (y, s - x),
        }
    }

    pub fn project(self, x: f32, y: f32) -> Vec2 {
        let (x, y) = self.turn(x, y);
        Vec2::new((x - y) * TILE_W / 2.0, -(x + y) * TILE_H / 2.0)
    }

    /// The world position drawn at `p`: the reverse of `project`.
    pub fn unproject(self, p: Vec2) -> (f32, f32) {
        let (a, b) = (p.x / (TILE_W / 2.0), -p.y / (TILE_H / 2.0));
        let (x, y) = ((a + b) / 2.0, (b - a) / 2.0);
        let back = View {
            turns: (4 - self.turns % 4) % 4,
            ..self
        };
        back.turn(x, y)
    }

    /// The step on the map that is `(x, y)` tiles on screen: +x down-right and
    /// +y down-left, however the view is turned.
    pub fn step(self, step: (i32, i32)) -> (i32, i32) {
        (0..self.turns % 4).fold(step, |(x, y), _| (y, -x))
    }

    /// Sort key from the centre of a footprint; larger is nearer the viewer.
    ///
    /// This is exact for square footprints that do not overlap, whatever their
    /// sizes. Oblong footprints would break it, so content must not allow them
    /// (or must split them into squares).
    pub fn depth(self, cx: f32, cy: f32) -> f32 {
        let (x, y) = self.turn(cx, cy);
        x + y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: f32 = 32.0;

    #[test]
    fn unproject_reverses_project_in_every_turn() {
        for turns in 0..4 {
            let view = View { turns, map_size: S };
            let (x, y) = view.unproject(view.project(5.25, 20.5));
            assert!((x - 5.25).abs() < 1e-3 && (y - 20.5).abs() < 1e-3);
        }
    }

    /// Square footprint in view space: (min x, min y, max x, max y).
    fn footprint(view: View, x: f32, y: f32, n: f32) -> (f32, f32, f32, f32) {
        let (a, b) = (view.turn(x, y), view.turn(x + n, y + n));
        (a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1))
    }

    /// Slide a small footprint all around a building, and check that whenever
    /// the two share screen columns, the nearer one gets the larger key.
    #[test]
    fn depth_is_right_all_around_every_building_size_in_every_rotation() {
        let mut compared = 0;
        for turns in 0..4 {
            let view = View { turns, map_size: S };
            for big in [1.0, 2.0, 3.0, 4.0, 6.0] {
                let (bx, by) = (12.0, 12.0);
                // 0.25 is a walker; the others are neighbouring buildings.
                for small in [0.25, 1.0, 2.0, 4.0] {
                    for i in 0..96 {
                        for j in 0..96 {
                            let (x, y) = (4.0 + i as f32 / 4.0, 4.0 + j as f32 / 4.0);
                            let b = footprint(view, bx, by, big);
                            let w = footprint(view, x, y, small);
                            let behind = w.2 <= b.0 || w.3 <= b.1;
                            let in_front = w.0 >= b.2 || w.1 >= b.3;
                            // Screen x is (x - y); no shared columns, no occlusion.
                            let columns = w.0 - w.3 < b.2 - b.1 && w.2 - w.1 > b.0 - b.3;
                            if !(behind || in_front) || !columns {
                                continue;
                            }
                            assert!(behind != in_front);
                            let dw = view.depth(x + small / 2.0, y + small / 2.0);
                            let db = view.depth(bx + big / 2.0, by + big / 2.0);
                            assert_eq!(
                                dw > db,
                                in_front,
                                "turns {turns}, {small} at {x},{y} against {big}"
                            );
                            compared += 1;
                        }
                    }
                }
            }
        }
        assert!(compared > 10_000, "only {compared} cases compared");
    }

    #[test]
    fn a_step_on_screen_goes_the_same_way_in_every_turn() {
        for turns in 0..4 {
            let view = View { turns, map_size: S };
            let (x, y) = view.step((1, 0));
            let moved = view.project(5.0 + x as f32, 9.0 + y as f32) - view.project(5.0, 9.0);
            assert_eq!(moved, Vec2::new(TILE_W, -TILE_H) / 2.0);
        }
    }

    #[test]
    fn four_turns_come_back_round() {
        let at = |turns| View { turns, map_size: S }.project(3.0, 9.0);
        assert_eq!(at(0), at(4));
        assert_ne!(at(0), at(1));
    }
}
