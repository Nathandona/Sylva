//! The First Tree, from which every heart-tree grew, about six regions from the start. It stands on
//! ground of its own, whatever biome lies around, so nothing here depends on the list of biomes.
//! Its roots make the last place: an avenue, a sealed way in, three chambers and the arena under
//! the tree. What happens there is in `ending.rs` and `gardener.rs` of the simulation.
//!
//! Distances of the last place are measured along its axis, from the trunk towards the way in.

use crate::noise::{hash, smoothstep};
use crate::voxel::Mat;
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
/// The arena under the tree: how far out its middle is, and the radius of its walls of roots.
pub const ARENA_AT: f32 = 36.0;
pub const ARENA: f32 = 26.0;
/// The radius of the raked garden at its bottom, where one fights. Between it and the walls
/// runs a ledge nobody climbs, which leaves the camera its room.
pub const GARDEN: f32 = 18.5;
/// How far under the land the garden is sunk, and how high above it its ledge stands.
pub const SUNK: f32 = 5.0;
pub const LEDGE: f32 = 2.25;
/// The stone stair that leads down into it: from how far along the axis to how far, and half its
/// width. Each step is a metre deep and half a metre high.
pub const STAIR: (f32, f32) = (ARENA_AT + 15.0, ARENA_AT + 25.0);
pub const STAIR_HALF: f32 = DOOR + 0.5;
/// Where the roots close over the stair while the Gardener fights.
pub const DOOR_AT: f32 = ARENA_AT + 21.0;
/// The three chambers, in the order one goes through them, and their radius.
pub const CHAMBERS_AT: [f32; 3] = [120.0, 97.0, 74.0];
pub const CHAMBER: f32 = 11.0;
/// The roots that close the way in, the ground before them, and the end of the avenue.
pub const GATE_AT: f32 = 132.0;
pub const WAY_IN: f32 = 140.0;
pub const AVENUE_END: f32 = 189.0;
/// Where one plants: a bed of light under the trunk, at the back of the arena.
pub const BED: f32 = ARENA_AT - GARDEN + 2.0;
/// The avenue: where its two rows of pruned trees stand, how far to each side, and how far to
/// each side its clipped hedges run.
pub const ROWS: [f32; 6] = [146.0, 154.0, 162.0, 170.0, 178.0, 186.0];
pub const ROW_ASIDE: f32 = 9.0;
pub const HEDGE_ASIDE: f32 = 6.0;
pub const HEDGE_FROM_TO: (f32, f32) = (WAY_IN + 3.0, AVENUE_END);

/// The islands of moss in the raked gravel: how far out from the middle of the garden along the
/// axis, how far aside, and how wide. A dark stone stands on each.
pub const ISLANDS: [(f32, f32, f32); 5] = [(-9.0, -12.0, 2.4), (6.0, 13.0, 2.0), (-13.0, 7.0, 1.7), (11.0, -10.0, 1.9), (-2.0, -15.5, 1.4)];
/// Raked lines: metres from one to the next, and the share of it that is a furrow. Around an
/// island they are closer, and reach this far from it.
const RAKE_LINES: f32 = 1.25;
const FURROW: f32 = 0.34;
const ISLAND_LINES: f32 = 0.85;
const AROUND_ISLAND: f32 = 3.0;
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

    /// Where the middle of an island of the garden lies.
    pub fn island(&self, i: usize) -> Vec2 {
        let (out, aside, _) = ISLANDS[i];
        self.at(ARENA_AT + out, aside)
    }

    /// Whether this lies in the bowl of the garden or on the stair down to it.
    pub fn in_bowl(&self, p: Vec2) -> bool {
        let (out, aside) = self.measure(p);
        p.distance(self.arena()) < ARENA + 1.0 || aside.abs() < STAIR_HALF && (STAIR.0..STAIR.1).contains(&out)
    }

    /// How high the ground lies compared to the rest of the precinct, in metres: the garden is a
    /// bowl with a ledge around it, a stair leads down, and the islands of moss stand a little
    /// proud of the gravel. `rough` is what the ground does everywhere else.
    pub fn lie(&self, p: Vec2, rough: f32) -> f32 {
        let (out, aside) = self.measure(p);
        // The stair cuts through the ledge. Its steps are a metre deep.
        if aside.abs() < STAIR_HALF && out > STAIR.0 && out < CHAMBERS_AT[2] - CHAMBER + 2.0 {
            return -((STAIR.1 - out).max(0.0).floor() * SUNK / (STAIR.1 - STAIR.0)).min(SUNK);
        }
        let far = p.distance(self.arena());
        if far < GARDEN {
            let mound = (0..ISLANDS.len()).map(|i| (i, p.distance(self.island(i)))).find(|(i, far)| *far < ISLANDS[*i].2);
            // The middle of an island is the foot of a rock, too high to walk onto.
            let rise = mound.map_or(0.0, |(i, far)| match far / ISLANDS[i].2 {
                v if v < 0.2 => 1.75,
                v if v < 0.34 => 1.25,
                v if v < 0.42 => 0.75,
                _ => 0.25,
            });
            return rise - SUNK;
        }
        let ledge = LEDGE - SUNK;
        if far < ARENA + 0.5 { ledge } else { ledge + (rough - ledge) * smoothstep(ARENA + 0.5, ARENA + 3.0, far) }
    }

    /// What the ground of the garden is made of, if this is part of it: raked gravel in rings
    /// around its islands and around the middle, stone steps, and still water on the ledge.
    pub fn paved(&self, p: Vec2) -> Option<Mat> {
        let (out, aside) = self.measure(p);
        if aside.abs() < STAIR_HALF && (STAIR.0..STAIR.1 + 2.0).contains(&out) {
            let edge = (STAIR.1 - out).rem_euclid(1.0) > 0.7;
            return Some(if edge { Mat::RockDark } else { Mat::Rock });
        }
        let far = p.distance(self.arena());
        if far >= ARENA + 1.0 {
            return None;
        }
        // A rim of stone, a channel of still water, then moss up to the roots.
        if far >= GARDEN {
            return Some(match far - GARDEN {
                v if v < 0.75 => Mat::Rock,
                v if v < 3.0 => Mat::Water,
                v if v < 3.5 => Mat::RockDark,
                _ => Mat::MossDark,
            });
        }
        let mut lines = (far, RAKE_LINES);
        for i in 0..ISLANDS.len() {
            let off = p.distance(self.island(i)) - ISLANDS[i].2;
            if off < 0.0 {
                let core = p.distance(self.island(i)) / ISLANDS[i].2;
                return Some(match () {
                    _ if core < 0.3 => Mat::Ink,
                    _ if core < 0.42 => Mat::RockDark,
                    _ if off > -0.3 => Mat::MossDark,
                    _ => Mat::Moss,
                });
            }
            if off < AROUND_ISLAND {
                lines = (off, ISLAND_LINES);
            }
        }
        let furrow = (lines.0 / lines.1).rem_euclid(1.0) < FURROW;
        Some(if furrow { Mat::Cloud } else { Mat::Rock })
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
        let between = meet.iter().flat_map(|[a, b]| [-1.0, 1.0].into_iter().flat_map(move |side| [-1.1, 1.1].map(|along| self.at((a + b) / 2.0 + along, side * aside))));
        between.chain(self.stair_walls()).collect()
    }

    /// Roots on both sides of the stair, so that nobody steps from it onto the ledge.
    pub fn stair_walls(&self) -> Vec<Vec2> {
        let aside = STAIR_HALF + ROOT;
        [-1.0, 1.0].into_iter().flat_map(|side| (0..5).map(move |i| self.at(STAIR.0 + 3.0 + i as f32 * 1.8, side * aside))).collect()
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
        let beside = |i: i32| ground(last.at(WAY_IN - 3.0 + (i / 2) as f32 * 8.0, if i % 2 == 0 { -4.0 } else { 4.0 }));
        let around = |i: i32| ground(last.arena() + Vec2::from_angle(i as f32 / 8.0 * TAU + PI / 8.0) * (GARDEN - 2.0));
        let sprouts: Vec<Vec3> = (0..12).map(beside).chain((0..8).map(around)).collect();
        let lotuses = (0..8).step_by(2).map(around).chain((0..6).map(beside)).collect();
        let crystals = (0..14).map(|i| (ground(last.at(WAY_IN - 3.0 + (i / 2) as f32 * 7.0, if i % 2 == 0 { -13.0 } else { 13.0 })), 1.1 + (i % 3) as f32 * 0.3)).collect();
        site.heart_tree = bed;
        site.spawn = way_in;
        site.rest = rest;
        site.sprouts = sprouts;
        site.lotuses = lotuses;
        site.crystals = crystals;
        site.solids = last.walls().into_iter().map(|p| Solid::round(p, ROOT)).collect();
        site.solids.push(Solid::round(last.tree, TRUNK));
        // The trees and the hedges of the avenue.
        site.solids.extend(avenue_trees(&last).into_iter().map(|p| Solid::round(p, 1.0)));
        site.solids.extend(hedges(&last).into_iter().map(|p| Solid::round(p, 0.55)));
        site.gate = last.gate().into_iter().map(|p| Solid::round(p, 0.95)).collect();
        site
    }
}

/// The trees of the avenue, in two rows that lead in: each pair side by side, the one on the
/// left first, from the one nearest the way in.
pub fn avenue_trees(last: &Last) -> Vec<Vec2> {
    ROWS.iter().flat_map(|out| [-ROW_ASIDE, ROW_ASIDE].map(|aside| last.at(*out, aside))).collect()
}

/// The clipped hedges between the avenue and its trees: points a metre apart, broken where each
/// pair of trees stands.
pub fn hedges(last: &Last) -> Vec<Vec2> {
    let (from, to) = HEDGE_FROM_TO;
    (0..=(to - from) as i32)
        .map(|i| from + i as f32)
        .filter(|out| ROWS.iter().all(|row| (out - row).abs() > 1.2))
        .flat_map(|out| [-HEDGE_ASIDE, HEDGE_ASIDE].map(|aside| last.at(out, aside)))
        .collect()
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
                let flat = last.in_bowl(p) || p.distance(last.arena()) < ARENA + 3.0 || (land.surface(p.x, p.y) - level).abs() < 0.3;
                assert!(flat && shape.clouds == 0.0 && shape.canyon == 0.0, "seed {seed} at {p}");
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

    /// The garden is sunk, its stair can be walked, its ledge cannot be climbed even with a jump,
    /// and nothing solid stands between the garden and its walls, where the camera goes.
    #[test]
    fn the_garden_is_a_bowl_with_room_for_the_camera() {
        for seed in [1, 7, 42] {
            let land = Terrain { seed };
            let last = land.last();
            let level = land.surface(last.tree.x, last.tree.y);
            let height = |p: Vec2| land.surface(p.x, p.y);
            let floor = level - SUNK;
            assert!((height(last.arena()) - floor).abs() < 0.3, "seed {seed}");
            // Down the stair, never more than a step that can be walked.
            let mut feet = height(last.at(STAIR.1 + 2.0, 0.0));
            assert!((feet - level).abs() < 0.3, "seed {seed}: {feet}");
            for i in 0..=((STAIR.1 + 2.0 - ARENA_AT) * 8.0) as i32 {
                let here = height(last.at(STAIR.1 + 2.0 - i as f32 / 8.0, 0.0));
                assert!((here - feet).abs() <= 0.55, "seed {seed} at {i}: {feet} to {here}");
                feet = here;
            }
            assert!((feet - floor).abs() < 0.3);
            for i in 0..72 {
                let way = Vec2::from_angle(i as f32 / 72.0 * TAU);
                let ledge = last.arena() + way * (GARDEN + 0.4);
                if last.measure(ledge).1.abs() < STAIR_HALF + ROOT && last.measure(ledge).0 > ARENA_AT {
                    continue;
                }
                assert!(height(ledge) - floor > 1.9, "seed {seed}: the ledge at {ledge} is only {} high", height(ledge) - floor);
            }
            let posts = last.walls();
            for i in 0..2000 {
                let p = last.arena() + Vec2::from_angle(i as f32 * 2.399) * (i as f32 / 2000.0).sqrt() * (ARENA - ROOT - 0.2);
                let (out, aside) = last.measure(p);
                if aside.abs() < STAIR_HALF + 2.0 * ROOT && out > ARENA_AT {
                    continue;
                }
                assert!(posts.iter().all(|post| post.distance(p) > ROOT - 0.01) && p.distance(last.tree) > TRUNK, "seed {seed}: solid at {p}");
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
