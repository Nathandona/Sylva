//! The First Tree, from which every heart-tree grew, about six regions from the start. It stands on
//! ground of its own, whatever biome lies around, so nothing here depends on the list of biomes.
//! Its roots make the last place: an avenue, a sealed way in, three chambers and the arena under
//! the tree. What happens there is in `ending.rs` and `gardener.rs` of the simulation.
//!
//! Distances of the last place are measured along its axis, from the trunk towards the way in.

use crate::noise::{hash, smoothstep};
use crate::site::Site;
use crate::terrain::{HOME, RegionId, Terrain};
use crate::woods::Solid;
use glam::{IVec2, Vec2, Vec3, vec3};
use std::f32::consts::{PI, TAU};

/// Regions between the start and the First Tree.
pub const FAR_AWAY: i32 = 6;
/// Radius of the trunk, and its height, in metres. About three times a heart-tree.
pub const TRUNK: f32 = 9.0;
pub const TALL: f32 = 90.0;
/// The arena under the tree: how far out its middle is, and its radius.
pub const ARENA_AT: f32 = 30.0;
pub const ARENA: f32 = 18.0;
/// The three chambers, in the order one goes through them, and their radius.
pub const CHAMBERS_AT: [f32; 3] = [106.0, 83.0, 60.0];
pub const CHAMBER: f32 = 11.0;
/// The roots that close the way in, the ground before them, and the end of the avenue.
pub const GATE_AT: f32 = 117.0;
pub const WAY_IN: f32 = 125.0;
pub const AVENUE_END: f32 = 176.0;
/// Where one plants: a bed of light under the trunk, at the back of the arena.
pub const BED: f32 = 14.5;
/// Half the width of an opening in the roots.
pub const DOOR: f32 = 3.2;
/// How thick the roots that make the walls are.
pub const ROOT: f32 = 1.25;
/// The ground is its own up to here, and turns into what lies around by the second.
pub const PRECINCT: f32 = 190.0;
const BLEND: f32 = 262.0;
/// Its ground stands at least this high, over the clouds.
pub const LEAST_HIGH: f32 = 21.0;

/// Where the last place lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Last {
    /// The middle of the trunk.
    pub tree: Vec2,
    /// From the trunk towards the way in, which faces the start.
    pub axis: Vec2,
}

impl Last {
    /// A point `out` metres along the axis and `aside` to one side.
    pub fn at(&self, out: f32, aside: f32) -> Vec2 {
        self.tree + self.axis * out + self.axis.perp() * aside
    }

    /// How far along the axis and how far to the side a point is.
    pub fn measure(&self, p: Vec2) -> (f32, f32) {
        let gap = p - self.tree;
        (gap.dot(self.axis), gap.dot(self.axis.perp()))
    }

    pub fn arena(&self) -> Vec2 {
        self.at(ARENA_AT, 0.0)
    }

    /// How much of its own ground is here, 0 to 1.
    pub fn hallowed(&self, p: Vec2) -> f32 {
        smoothstep(BLEND, PRECINCT, p.distance(self.tree))
    }

    /// Whether this is on the road that leads in, from the end of the avenue to the bed.
    pub fn avenue(&self, p: Vec2, ragged: f32) -> bool {
        let (out, aside) = self.measure(p);
        (BED..AVENUE_END).contains(&out) && aside.abs() + ragged < 2.2
    }

    /// The circles whose edges are walls of roots: middle, radius, and which sides are open (towards
    /// the trunk, towards the way in).
    pub fn rings(&self) -> [(Vec2, f32, [bool; 2]); 4] {
        let ring = |out: f32| (self.at(out, 0.0), CHAMBER, [true, true]);
        [(self.arena(), ARENA, [false, true]), ring(CHAMBERS_AT[0]), ring(CHAMBERS_AT[1]), ring(CHAMBERS_AT[2])]
    }

    /// Where the roots of the walls stand.
    pub fn walls(&self) -> Vec<Vec2> {
        let mut roots = Vec::new();
        for (middle, radius, [trunkward, outward]) in self.rings() {
            let count = (TAU * radius / (ROOT * 1.5)).ceil() as i32;
            for i in 0..count {
                let angle = (i as f32 + 0.5) / count as f32 * TAU;
                let off = Vec2::from_angle(angle);
                // Along the axis, then to the side of it.
                let (out, aside) = (off.x * radius, off.y * radius);
                let open = if out > 0.0 { outward } else { trunkward };
                if open && aside.abs() < DOOR + ROOT * 0.5 {
                    continue;
                }
                roots.push(middle + self.axis * out + self.axis.perp() * aside);
            }
        }
        roots.extend(self.passages());
        roots
    }

    /// Roots on both sides of the way from one circle to the next, or one could slip out between.
    pub fn passages(&self) -> Vec<Vec2> {
        let meet = [[CHAMBERS_AT[0] - CHAMBER, CHAMBERS_AT[1] + CHAMBER], [CHAMBERS_AT[1] - CHAMBER, CHAMBERS_AT[2] + CHAMBER], [CHAMBERS_AT[2] - CHAMBER, ARENA_AT + ARENA]];
        let aside = DOOR + ROOT;
        meet.iter().flat_map(|[a, b]| [-1.0, 1.0].into_iter().flat_map(move |side| [-1.1, 1.1].map(|along| self.at((a + b) / 2.0 + along, side * aside)))).collect()
    }

    /// The roots that close the way in until the seal is broken.
    pub fn gate(&self) -> Vec<Vec2> {
        (-2..=2).map(|i| self.at(GATE_AT, i as f32 * DOOR / 2.0)).collect()
    }
}

impl Terrain {
    /// The region of the First Tree: the seed of the world decides which way it lies.
    pub fn first_tree(&self) -> RegionId {
        let way = Vec2::from_angle(hash(11, self.seed + 900, 23) * TAU);
        let id = (way * FAR_AWAY as f32 / way.abs().max_element()).round().as_ivec2();
        id.clamp(IVec2::splat(-FAR_AWAY), IVec2::splat(FAR_AWAY))
    }

    pub fn last(&self) -> Last {
        let tree = self.heart(self.first_tree());
        Last { tree, axis: (self.heart(HOME) - tree).normalize_or(Vec2::Y) }
    }
}

impl Site {
    /// The last place: no spring, no chest and nobody at home. Who waits there depends on what the
    /// heroes have met, so the simulation brings them.
    pub(crate) fn first(mut site: Site) -> Site {
        let last = site.terrain.last();
        let ground = |p: Vec2| vec3(p.x, site.terrain.surface(p.x, p.y), p.y);
        let (bed, way_in, rest) = (ground(last.at(BED, 0.0)), ground(last.at(WAY_IN, 0.0)), ground(last.at(WAY_IN + 3.0, 6.0)));
        // Where a seed chosen at the end shows itself: beside the avenue and around the arena.
        let beside = |i: i32| ground(last.at(122.0 + (i / 2) as f32 * 8.0, if i % 2 == 0 { -7.5 } else { 7.5 }));
        let around = |i: i32| ground(last.arena() + Vec2::from_angle(i as f32 / 8.0 * TAU + PI / 8.0) * (ARENA - 3.5));
        let sprouts: Vec<Vec3> = (0..12).map(beside).chain((0..8).map(around)).collect();
        let lotuses = (0..8).step_by(2).map(around).chain((0..6).map(beside)).collect();
        let crystals = (0..14).map(|i| (ground(last.at(122.0 + (i / 2) as f32 * 7.0, if i % 2 == 0 { -10.0 } else { 10.0 })), 1.1 + (i % 3) as f32 * 0.3)).collect();
        site.heart_tree = bed;
        site.spawn = way_in;
        site.rest = rest;
        site.sprouts = sprouts;
        site.lotuses = lotuses;
        site.crystals = crystals;
        site.solids = last.walls().into_iter().map(|p| Solid::round(p, ROOT)).collect();
        site.solids.push(Solid::round(last.tree, TRUNK));
        // The pillars of the avenue.
        site.solids.extend(pillars(&last).into_iter().map(|p| Solid::round(p, 0.9)));
        site.gate = last.gate().into_iter().map(|p| Solid::round(p, 0.95)).collect();
        site
    }
}

/// Old stumps in two rows that lead in.
pub fn pillars(last: &Last) -> Vec<Vec2> {
    (0..10).map(|i| last.at(130.0 + (i / 2) as f32 * 10.0, if i % 2 == 0 { -5.5 } else { 5.5 })).collect()
}

/// Which quarter of the world the First Tree lies in, in words, as seen from a point.
pub fn bearing(from: Vec2, to: Vec2) -> &'static str {
    let gap = to - from;
    // North is -z.
    let turn = (gap.x.atan2(-gap.y) / TAU * 8.0).round() as i32;
    ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"][turn.rem_euclid(8) as usize]
}

/// A point of the last place, as the ground stands there.
pub fn ground_at(terrain: &Terrain, p: Vec2) -> Vec3 {
    vec3(p.x, terrain.surface(p.x, p.y), p.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{ivec2, vec2};
    use crate::terrain::{Biome, WATER_LEVEL};
    use crate::world::World;
    use std::cmp::Reverse;
    use std::collections::{BinaryHeap, HashSet, VecDeque};

    #[test]
    fn it_stands_six_regions_away_on_every_world() {
        let mut ways = HashSet::new();
        for seed in 0..300 {
            let land = Terrain { seed };
            let id = land.first_tree();
            assert_eq!(land.far(id), FAR_AWAY as u32, "seed {seed}");
            assert_eq!(land.biome(id), Biome::OldForest);
            let last = land.last();
            assert_eq!(land.region(last.arena()), id, "seed {seed}");
            assert_eq!(land.region(last.at(AVENUE_END, 0.0)), id, "seed {seed}");
            ways.insert(id);
        }
        assert!(ways.len() > 20, "only {} places for it", ways.len());
    }

    /// Its ground is flat, dry and above the clouds, whatever lies around.
    #[test]
    fn its_ground_is_its_own() {
        for seed in 0..40 {
            let land = Terrain { seed };
            let last = land.last();
            let level = land.surface(last.tree.x, last.tree.y);
            assert!(level >= LEAST_HIGH - 0.3, "seed {seed}: {level}");
            for i in 0..600 {
                let p = last.tree + Vec2::from_angle(i as f32 * 2.4) * (i as f32 / 600.0 * PRECINCT);
                let shape = land.shape(p.x, p.y);
                assert!((land.surface(p.x, p.y) - level).abs() < 0.3 && shape.clouds == 0.0 && shape.canyon == 0.0, "seed {seed} at {p}");
                assert!(land.trees((p / crate::woods::TILE).floor().as_ivec2()).iter().all(|tree| tree.at.distance(vec3(p.x, tree.at.y, p.y)) > 30.0 || last.hallowed(vec2(tree.at.x, tree.at.z)) < 0.5));
            }
        }
    }

    /// Whether one can walk in a straight line from one point to another.
    fn walks(land: &Terrain, a: Vec2, b: Vec2, feet: &mut f32) -> bool {
        let steps = (a.distance(b) / 0.25).ceil().max(1.0) as i32;
        (1..=steps).all(|i| {
            let p = a.lerp(b, i as f32 / steps as f32);
            let next = land.surface(p.x, p.y);
            let fits = next - *feet <= 0.55 && next > WATER_LEVEL - 1.0;
            *feet = next;
            fits
        })
    }

    /// One gets there on foot from the first heart-tree without a jump, never straying far from
    /// the roads.
    #[test]
    fn the_roads_lead_to_it_on_any_world() {
        const ASIDE: i32 = 40;
        for seed in [0, 1, 2, 3, 5, 7, 11, 19, 42, 101, 555, 9001] {
            let land = Terrain { seed };
            let way = land.way_to(land.first_tree(), 1.5);
            let end = way.iter().position(|p| p.distance(land.last().tree) < PRECINCT - 20.0).expect("the way comes close");
            let mut near = HashSet::new();
            for p in way[..=end].iter().step_by(4) {
                let at = p.floor().as_ivec2();
                for x in -ASIDE..=ASIDE {
                    near.extend((-ASIDE..=ASIDE).map(|y| at + ivec2(x, y)));
                }
            }
            let (start, goal) = (way[0].floor().as_ivec2(), way[end].floor().as_ivec2());
            let (mut seen, mut next) = (HashSet::from([start]), BinaryHeap::from([(Reverse(0), start.x, start.y)]));
            // The closest to the end first, so that little more than the road is walked.
            while let Some((_, x, y)) = next.pop() {
                let at = ivec2(x, y);
                if at == goal {
                    break;
                }
                for step in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
                    let to = at + step;
                    let mut feet = land.surface(at.x as f32 + 0.5, at.y as f32 + 0.5);
                    if near.contains(&to) && !seen.contains(&to) && walks(&land, at.as_vec2() + 0.5, to.as_vec2() + 0.5, &mut feet) {
                        seen.insert(to);
                        next.push((Reverse((to - goal).abs().element_sum()), to.x, to.y));
                    }
                }
            }
            let got = seen.iter().map(|at| at.as_vec2().distance(way[end])).fold(f32::MAX, f32::min);
            assert!(seen.contains(&goal), "seed {seed}: stopped {got} m short");
        }
    }

    /// From outside the precinct to the way in on foot, and no further while the gate is shut.
    #[test]
    fn the_way_in_is_reached_and_the_gate_holds() {
        for seed in [7, 42] {
            let mut world = World::new(seed);
            let last = world.terrain.last();
            let id = world.terrain.first_tree();
            let explore = |world: &mut World| {
                let start = last.at(150.0, 30.0);
                let cell = |p: Vec2| (p - last.tree).round().as_ivec2();
                let mut seen = HashSet::from([cell(start)]);
                let mut next = VecDeque::from([cell(start)]);
                // Everything that can be walked is laid out at once: following each step is slow.
                let ground: Vec<Vec2> = (-24..=24).flat_map(|x| (-24..=24).map(move |y| last.tree + ivec2(x, y).as_vec2() * 8.0)).collect();
                world.follow(&ground);
                while let Some(at) = next.pop_front() {
                    for way in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
                        let to = at + way;
                        let p = last.tree + to.as_vec2();
                        if to.abs().max_element() < 185 && !seen.contains(&to) && !world.blocked(p, 0.32) {
                            seen.insert(to);
                            next.push_back(to);
                        }
                    }
                }
                seen
            };
            let near = |seen: &HashSet<IVec2>, p: Vec2| seen.contains(&(p - last.tree).round().as_ivec2());
            let shut = explore(&mut world);
            assert!(near(&shut, last.at(WAY_IN, 0.0)), "seed {seed}: the way in is not reached");
            for out in [CHAMBERS_AT[0], CHAMBERS_AT[2], ARENA_AT] {
                assert!(!near(&shut, last.at(out, 0.0)), "seed {seed}: in at {out} past the shut gate");
            }
            world.open_gate(id);
            let open = explore(&mut world);
            for out in [CHAMBERS_AT[0], CHAMBERS_AT[1], CHAMBERS_AT[2], ARENA_AT, BED] {
                assert!(near(&open, last.at(out, 0.0)), "seed {seed}: {out} is out of reach");
            }
        }
    }

    #[test]
    fn the_last_place_has_no_spring() {
        let land = Terrain { seed: 7 };
        let site = Site::new(land, land.first_tree());
        assert!(site.finds.is_empty() && site.chests.is_empty() && site.lairs.is_empty());
        assert_eq!(bearing(Vec2::ZERO, vec2(0.0, -10.0)), "north");
        assert_eq!(bearing(Vec2::ZERO, vec2(10.0, 10.0)), "south-east");
    }
}
