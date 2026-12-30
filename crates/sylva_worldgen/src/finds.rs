//! Places worth a detour between two heart-trees. Each region has a few, most of them close enough
//! to a road to be seen from it. What they do is in `finds.rs` of the simulation.

use crate::noise::{Rng, hash};
use crate::site::Site;
use crate::terrain::HOME;
use crate::woods::Solid;
use glam::{Vec2, Vec3, vec2, vec3};
use std::{f32::consts::TAU, ops::Range};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum FindKind {
    /// Enemies around a fire, and the chest they keep shut.
    Camp,
    /// Four gourds of stone around a chest, to be lit in one go.
    Lanterns,
    /// Water that heals.
    Spring,
    /// A carved stone that knows where everything is.
    Waystone,
    /// A cart on its side, its porters behind it and those who stopped it (`detours.rs`).
    Caravan,
    /// An old watchtower with a chest at its top (`tower.rs`).
    Tower,
    /// Where the prints of a huge beast leave a road (`tracks.rs`). Its chest is on its back.
    Tracks,
    /// A ring of stones around a figure that holds a chest, under a curse (`shrine.rs`).
    Shrine,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Find {
    pub kind: FindKind,
    pub at: Vec3,
    pub yaw: f32,
    /// Where the lanterns stand, or the stakes of a camp.
    pub marks: Vec<Vec3>,
    /// Which chest of the site is locked by it, and which enemies keep it.
    pub chest: Option<usize>,
    pub lairs: Range<usize>,
}

impl FindKind {
    /// Free and flat ground it needs around it, in metres, and how much that ground may rise.
    fn room(self) -> (f32, f32) {
        match self {
            FindKind::Camp => (5.6, 1.0),
            FindKind::Lanterns => (2.4, 0.8),
            FindKind::Spring => (3.4, 0.55),
            FindKind::Waystone => (2.8, 0.8),
            FindKind::Caravan | FindKind::Tower => (6.0, 1.0),
            FindKind::Tracks => (3.0, 1.0),
            FindKind::Shrine => (crate::shrine::RING, 1.0),
        }
    }
}

/// How far the lanterns stand from their chest: too far to light all of them at a walk.
const RING: f32 = 9.5;
/// Metres between two places, and between a place and a chest that is hidden.
const APART: f32 = 72.0;
const HIDDEN: f32 = 34.0;

impl Site {
    /// Adds the places of this region, from `least` to `most` metres from the heart-tree, away from
    /// whatever is there already. Returns what they have that is solid.
    pub(crate) fn lay_finds(&mut self, rng: &mut Rng, trees: &[Solid], good: &dyn Fn(Vec2) -> bool, least: f32, most: f32) -> Vec<Solid> {
        use FindKind::*;
        let heart = vec2(self.heart_tree.x, self.heart_tree.z);
        let roads = self.terrain.along_roads(self.id, 9.0);
        let mut solids = Vec::new();
        for kind in [Camp, Spring, Waystone, Lanterns, Camp, Spring] {
            let (room, rise) = kind.room();
            for attempt in 0..420 {
                // Seen from a road, as long as there is room for it there.
                let p = if attempt < 220 && !roads.is_empty() {
                    roads[rng.index(roads.len())].0 + Vec2::from_angle(rng.angle()) * rng.range(room + 5.0, 30.0)
                } else {
                    heart + Vec2::from_angle(rng.angle()) * rng.range(least, most)
                };
                let from_heart = p.distance(heart);
                if from_heart < least || from_heart > most || self.terrain.region(p) != self.id {
                    continue;
                }
                let flat = |at: Vec3| vec2(at.x, at.z);
                let far = |mut all: &mut dyn Iterator<Item = Vec3>, gap: f32| Iterator::all(&mut all, |at| flat(at).distance(p) > gap);
                if !far(&mut self.finds.iter().map(|find| find.at), APART) || !far(&mut self.chests.iter().map(|(at, _)| *at), HIDDEN) || !far(&mut self.lairs.iter().map(|(_, at)| *at), room + 9.0) {
                    continue;
                }
                let free = |p: Vec2, room: f32| trees.iter().all(|tree| tree.at.distance(p) > tree.reach(p) + room);
                if self.terrain.shape(p.x, p.y).road < room + 2.5 || !good(p) || !free(p, room) || !self.level(p, room, rise) {
                    continue;
                }
                let yaw = rng.angle();
                let marks: Vec<Vec2> = match kind {
                    Camp => (0..9).map(|i| p + Vec2::from_angle(yaw + (i as f32 + 1.4) * TAU / 11.0) * (room - 0.5)).collect(),
                    Lanterns => {
                        let around = |i: i32, off: f32| p + Vec2::from_angle(yaw + i as f32 * TAU / 4.0 + off) * RING;
                        // Each one looks for a free place on the ring.
                        let spot = |i: i32| (0..9).map(|k| around(i, [0.0, 0.12, -0.12, 0.24, -0.24, 0.36, -0.36, 0.48, -0.48][k])).find(|q| free(*q, 0.9) && good(*q));
                        let spots: Vec<Vec2> = (0..4).filter_map(spot).collect();
                        if spots.len() < 4 {
                            continue;
                        }
                        spots
                    }
                    _ => Vec::new(),
                };
                let first = self.lairs.len();
                if kind == Camp {
                    let folk = self.terrain.character_at(p).folk();
                    let count = if self.id == HOME { 3 } else { 4 + rng.index(2) };
                    for i in 0..count {
                        let at = p + Vec2::from_angle(yaw + (i as f32 + rng.range(0.0, 0.6)) * TAU / count as f32) * rng.range(2.4, 3.8);
                        self.lairs.push((folk[rng.index(folk.len())], self.ground(at)));
                    }
                    solids.extend(marks.iter().map(|at| Solid::round(*at, 0.3)));
                }
                let chest = matches!(kind, Camp | Lanterns).then_some(self.chests.len());
                if chest.is_some() {
                    // Behind the fire, as seen from the way in.
                    let back = if kind == Camp { Vec2::from_angle(yaw + 6.4 * TAU / 11.0) * (room - 2.0) } else { Vec2::ZERO };
                    let at = p + back;
                    // It looks at whoever comes in: a yaw of 0 looks towards -z.
                    let facing = if kind == Camp { back.x.atan2(back.y) } else { yaw };
                    self.chests.push((self.ground(at), facing));
                    solids.push(Solid::round(at, 0.5));
                }
                if kind == Camp {
                    solids.push(Solid::round(p, 0.75));
                }
                if kind == Waystone {
                    solids.push(Solid::round(p, 0.95));
                }
                if kind == Lanterns {
                    solids.extend(marks.iter().map(|at| Solid::round(*at, 0.38)));
                }
                let marks = marks.into_iter().map(|at| self.ground(at)).collect();
                self.finds.push(Find { kind, at: self.ground(p), yaw, marks, chest, lairs: first..self.lairs.len() });
                break;
            }
        }
        solids
    }

    fn ground(&self, p: Vec2) -> Vec3 {
        vec3(p.x, self.terrain.surface(p.x, p.y), p.y)
    }

    /// Where the ground answers to a planted seed: one spot beside each of those who live here, for
    /// that is where fights are, then some more all over the region.
    pub(crate) fn lay_sprouts(&mut self, trees: &[Solid], good: &dyn Fn(Vec2) -> bool) {
        let mut rng = Rng::new((hash(self.id.x, self.terrain.seed + 602, self.id.y) * 16_000_000.0) as u32 + 1);
        let flat = |at: Vec3| vec2(at.x, at.z);
        let heart = flat(self.heart_tree);
        let homes: Vec<Vec2> = self.lairs.iter().map(|(_, at)| flat(*at)).collect();
        let kept: Vec<(Vec2, f32)> = [(self.heart_tree, 6.5), (self.spawn, 4.5), (self.rest, 4.0)]
            .into_iter()
            .chain(self.chests.iter().map(|(at, _)| (*at, 3.0)))
            .chain(self.finds.iter().map(|find| (find.at, find.kind.room().0 + 2.0)))
            .map(|(at, room)| (flat(at), room))
            .collect();
        for i in 0..homes.len() + 26 {
            for _ in 0..12 {
                let (from, least, most) = homes.get(i).map_or((heart, 12.0, 190.0), |home| (*home, 3.2, 8.0));
                let p = from + Vec2::from_angle(rng.angle()) * rng.range(least, most);
                let free = trees.iter().all(|tree| tree.at.distance(p) > tree.reach(p) + 1.5) && kept.iter().all(|(at, room)| at.distance(p) > *room);
                if !free || self.terrain.region(p) != self.id || self.terrain.shape(p.x, p.y).road < 3.4 || !good(p) || !self.level(p, 1.4, 0.7) {
                    continue;
                }
                if self.sprouts.iter().any(|other| flat(*other).distance(p) < 7.0) {
                    continue;
                }
                self.sprouts.push(self.ground(p));
                break;
            }
        }
    }

    pub(crate) fn level(&self, p: Vec2, room: f32, rise: f32) -> bool {
        let middle = self.terrain.height(p.x, p.y);
        (0..16).all(|i| {
            let q = p + Vec2::from_angle(i as f32 * TAU / 8.0) * room * if i < 8 { 0.5 } else { 0.95 };
            (self.terrain.height(q.x, q.y) - middle).abs() < rise
        })
    }

    /// The place that keeps this chest shut, if there is one.
    pub fn keeper(&self, chest: usize) -> Option<&Find> {
        self.finds.iter().find(|find| find.chest == Some(chest))
    }
}
