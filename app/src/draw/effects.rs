//! Cosmetic time and events belong to the view, never the simulation or its RNG.
use super::{Thing, View, World};
use crate::play::Play;
use bevy::prelude::*;
use sim::town::{Cover, Town};
use std::collections::HashMap;

const LIFE: f32 = 1.25;
const LIMIT: usize = 24;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Change {
    Construction,
    Upgrade,
}

#[derive(Clone, Copy)]
struct State {
    level: usize,
    complete: bool,
}

impl State {
    fn change(self, old: Option<Self>) -> Option<Change> {
        match old {
            None => Some(Change::Construction),
            Some(old) if self.complete && !old.complete => Some(Change::Construction),
            Some(old) if self.complete && self.level > old.level => Some(Change::Upgrade),
            _ => None,
        }
    }
}

#[derive(Resource, Default)]
pub(super) struct Effects {
    previous: HashMap<u32, State>,
    bursts: HashMap<u32, (Change, f32)>,
    places: Vec<(i32, i32, bool, f32)>,
    ticks: Option<u64>,
    count: usize,
    seconds: f32,
    reduced: bool,
}

impl Effects {
    pub(super) fn update(&mut self, town: &Town, play: &Play, dt: f32) {
        self.reduced = play.reduced_motion;
        // A save or playtest can open on a mature town. Seed it silently.
        let first = self.ticks.is_none();
        if first {
            self.sample(town);
        }
        if !play.stands() {
            let dt = dt.min(0.1);
            self.seconds += dt;
            self.bursts.retain(|_, (_, age)| {
                *age += dt;
                *age < LIFE
            });
        }
        let count = town.buildings().count();
        if self.ticks == Some(town.ticks()) && self.count == count {
            return;
        }
        self.ticks = Some(town.ticks());
        self.count = count;
        self.previous.retain(|id, _| town.building(*id).is_some());
        self.bursts.retain(|id, _| town.building(*id).is_some());
        for (id, b) in town.buildings() {
            let state = State {
                level: b.level,
                complete: town.is_built(id),
            };
            let old = self.previous.insert(id, state);
            if !first
                && self.bursts.len() < LIMIT
                && let Some(change) = state.change(old)
            {
                self.bursts.insert(id, (change, 0.0));
            }
        }
    }

    // One candidate per four-tile square. Keep a bounded, evenly distributed
    // sample even on large maps. Never decorate imported ground textures.
    fn sample(&mut self, town: &Town) {
        let size = town.size();
        let stride = 4.max((size + 31) / 32);
        for y in (0..size).step_by(stride as usize) {
            for x in (0..size).step_by(stride as usize) {
                let seed =
                    (x as u32).wrapping_mul(0x9e3779b9) ^ (y as u32).wrapping_mul(0x85ebca6b);
                let n = (seed ^ (seed >> 16)).wrapping_mul(0x7feb352d);
                let x = x + (n & 255) as i32 % stride;
                let y = y + ((n >> 8) & 255) as i32 % stride;
                let Some(i) = town.terrain((x, y)) else {
                    continue;
                };
                let water = match town.rules().adventure.terrain[i].sprite.as_str() {
                    "water" => true,
                    "meadow" | "grass" | "wildflowers" if (n >> 12).is_multiple_of(4) => false,
                    _ => continue,
                };
                self.places.push((x, y, water, (n >> 16) as f32 / 65536.0));
            }
        }
    }

    pub(super) fn landscape(&self, world: &World, view: View, ball: usize, out: &mut Vec<Thing>) {
        let World::Game(town) = world else { return };
        if self.reduced {
            return;
        }
        for &(x, y, water, phase) in &self.places {
            let cycle = (phase + self.seconds * (0.15 + 0.08 * phase)).fract();
            if cycle > 0.48 || town.cover((x, y)) != Some(Cover::Empty) {
                continue;
            }
            let t = cycle / 0.48;
            let alpha = (t * std::f32::consts::PI).sin();
            let (u, v) = (x as f32 + 0.5, y as f32 + 0.5);
            let at = world.place(view, u, v);
            let depth = view.depth(u, v);
            let mut add = |delta: Vec2, size: Vec2, colour| {
                out.push(Thing {
                    depth,
                    front: [depth; 2],
                    centre: at + delta,
                    size,
                    index: ball,
                    colour,
                })
            };
            if water {
                let drift = Vec2::new(10.0 * t - 5.0, (t * 5.0).sin() * 1.8);
                let glint = Color::srgba(0.84, 1.0, 1.0, 0.85 * alpha);
                add(drift, Vec2::new(18.0 * alpha, 2.4), glint);
                add(
                    drift + Vec2::new(5.0, -3.0),
                    Vec2::new(9.0 * alpha, 1.6),
                    glint,
                );
            } else {
                // Sunlit seed heads lift and drift with the breeze.
                for j in 0..3 {
                    let w = j as f32;
                    let delta = Vec2::new(
                        25.0 * t - 12.0 + 5.0 * w,
                        15.0 * t + 4.0 * (t * 6.0 + w * 2.0).sin(),
                    );
                    add(
                        delta,
                        Vec2::new(4.5, 2.8),
                        Color::srgba(1.0, 0.91, 0.55, alpha * 0.85),
                    );
                }
            }
        }
    }

    pub(super) fn feedback(
        &self,
        id: u32,
        shape: &mut Thing,
        unmarked: bool,
        ball: usize,
        out: &mut Vec<Thing>,
    ) {
        let Some(&(change, age)) = self.bursts.get(&id) else {
            return;
        };
        let t = age / LIFE;
        let gold = change == Change::Upgrade;
        let strength = if self.reduced { 0.65 } else { 1.0 - t };
        if unmarked {
            let mut c = shape.colour.to_linear();
            c.red += strength * if gold { 0.68 } else { 0.26 };
            c.green += strength * if gold { 0.38 } else { 0.14 };
            shape.colour = c.into();
        }
        let mut add = |delta: Vec2, size: Vec2, colour| {
            out.push(Thing {
                depth: shape.depth + 0.05,
                front: shape.front.map(|d| d + 0.05),
                centre: shape.centre + delta,
                size,
                index: ball,
                colour,
            })
        };
        if gold {
            // A rising gold chevron. Reduced motion keeps it fixed above the roof.
            let y = shape.size.y * 0.5 + 7.0 + if self.reduced { 0.0 } else { 16.0 * t };
            for i in -4i32..=4 {
                add(
                    Vec2::new(i as f32 * 2.4, y - i.abs() as f32 * 1.8),
                    Vec2::splat(5.0),
                    Color::srgba(
                        1.0,
                        0.80,
                        0.23,
                        if self.reduced {
                            1.0
                        } else {
                            ((1.0 - t) * 1.5).min(1.0)
                        },
                    ),
                );
            }
        }
        if self.reduced {
            return;
        }
        for i in 0..12 {
            let x = i as f32 / 11.0 * 2.0 - 1.0;
            let ripple = (i as f32 * 7.5).sin();
            let offset = Vec2::new(
                x * shape.size.x * (0.34 + t * 0.16),
                -shape.size.y * 0.46 + x.abs() * shape.size.x * 0.18 + t * (16.0 + 8.0 * ripple),
            );
            let size = (9.0 + 10.0 * t + 4.0 * ripple) * if gold { 0.55 } else { 1.0 };
            add(
                offset,
                Vec2::new(size * 1.3, size),
                Color::srgba(0.96, 0.82, 0.57, 0.46 * (1.0 - t).powi(2)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story::Stage;

    #[test]
    fn a_settled_home_celebrates_its_first_upgrade_once() {
        let mut town = crate::new_town(crate::games().remove(0)).unwrap();
        crate::demo::run(&mut town, 150);
        let mut fx = Effects::default();
        let play = Play::default();
        fx.update(&town, &play, 0.05);
        for _ in 0..2400 {
            town.step();
            fx.update(&town, &play, 0.05);
            if let Some((&id, _)) = fx.bursts.iter().find(|(_, (c, _))| *c == Change::Upgrade) {
                let home = town.building(id).unwrap();
                assert!(town.kind(home).is_home() && home.level > 0);
                println!(
                    "Upgrade at tick {}, tile ({}, {})",
                    town.ticks(),
                    home.x,
                    home.y
                );
                town.step();
                fx.update(&town, &play, 0.05);
                assert!(fx.bursts[&id].1 > 0.0);
                return;
            }
        }
        panic!("no home improved");
    }

    #[test]
    fn construction_finishes_once_and_only_improvements_celebrate() {
        let site = State {
            level: 0,
            complete: false,
        };
        let house = State {
            level: 0,
            complete: true,
        };
        let cottage = State {
            level: 1,
            complete: true,
        };
        assert_eq!(site.change(None), Some(Change::Construction));
        assert_eq!(house.change(Some(site)), Some(Change::Construction));
        assert_eq!(house.change(Some(house)), None);
        assert_eq!(cottage.change(Some(house)), Some(Change::Upgrade));
        assert_eq!(house.change(Some(cottage)), None);
    }

    #[test]
    fn opening_a_town_is_quiet_and_a_story_freezes_the_clock() {
        let mut town = crate::new_town(crate::games().remove(0)).unwrap();
        crate::demo::run(&mut town, 150);
        let mut fx = Effects::default();
        let mut play = Play::default();
        fx.update(&town, &play, 0.05);
        assert!(!fx.previous.is_empty() && fx.bursts.is_empty());
        assert!(fx.places.iter().any(|p| p.2));
        let id = town.buildings().next().unwrap().0;
        fx.bursts.insert(id, (Change::Upgrade, 0.0));
        let start = fx.seconds;
        play.stages.push(Stage::Briefing);
        fx.update(&town, &play, 0.1);
        play.stages.clear();
        play.paused = true;
        fx.update(&town, &play, 0.1);
        assert_eq!(fx.seconds, start);
        assert_eq!(fx.bursts[&id].1, 0.0);
        play.paused = false;
        for _ in 0..14 {
            fx.update(&town, &play, 0.1);
        }
        assert!(fx.bursts.is_empty());
    }

    #[test]
    fn reduced_motion_keeps_a_stationary_upgrade_marker_without_dust() {
        let mut fx = Effects::default();
        let mut play = Play::default();
        play.reduced_motion = true;
        let town = crate::new_town(crate::games().remove(0)).unwrap();
        fx.update(&town, &play, 0.01);
        let mut out = Vec::new();
        fx.landscape(
            &World::Game(town),
            View {
                turns: 0,
                map_size: 64.0,
            },
            0,
            &mut out,
        );
        assert!(out.is_empty());
        let mut shape = Thing {
            depth: 1.0,
            front: [1.0; 2],
            centre: Vec2::ZERO,
            size: Vec2::splat(32.0),
            index: 0,
            colour: Color::WHITE,
        };
        fx.bursts.insert(1, (Change::Construction, 0.0));
        fx.feedback(1, &mut shape, true, 0, &mut out);
        assert!(out.is_empty());
        for t in [0.0, 0.9] {
            fx.bursts.insert(1, (Change::Upgrade, t));
            fx.feedback(1, &mut shape, true, 0, &mut out);
        }
        assert_eq!(out.len(), 18);
        assert!(
            out[..9]
                .iter()
                .zip(&out[9..])
                .all(|(a, b)| a.centre == b.centre)
        );
    }
}
