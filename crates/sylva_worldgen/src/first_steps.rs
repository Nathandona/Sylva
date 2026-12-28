//! The way of a new hero: where a journey begins, and what is met one thing at a time on the road
//! from there to the first great tree. All of it follows the seed of the world.

use crate::noise::{Rng, hash};
use crate::site::Walked;
use crate::terrain::{HOME, Terrain, WATER_LEVEL};
use crate::woods::Solid;
use glam::{Vec2, Vec3, vec2};
use std::f32::consts::TAU;

/// What a step of the way teaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lesson {
    /// A lone hollow: how to strike.
    Hollow,
    /// A chest in plain sight, with the first seed.
    Chest,
    /// A boulder alone: how to roll.
    Boulder,
    /// A thistle and a rock: hide, or send the shot back.
    Thistle,
    Spring,
    /// Two together.
    Pair,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub lesson: Lesson,
    pub at: Vec3,
}

/// The seeds the first chest may hold.
pub const FIRST_SEEDS: usize = 3;
/// Which of them it holds in this world.
pub fn first_seed(seed: i32) -> usize {
    (hash(11, seed.wrapping_add(900), 5) * FIRST_SEEDS as f32) as usize % FIRST_SEEDS
}

/// The start lies this far from the first great tree, and at least this far along a road from where
/// the path of the glade begins, in metres.
const FROM_TREE: (f32, f32) = (111.0, 169.0);
const ALONG: (f32, f32) = (112.0, 220.0);
/// The first enemy stands this far along the way: nobody is met within 35 m of the start.
const FIRST: f32 = 38.0;
/// Metres of way from one lesson to the next, and what is left after the last one, before the tree.
const BETWEEN: (f32, f32) = (20.5, 34.0);
const LEFT: f32 = 40.0;
/// The same as the crow flies.
const APART: (f32, f32) = (19.0, 42.0);
/// The stalker stays this far from the way and from the tree.
const HUNTS: f32 = 80.0;
/// What a start is asked for, and then less and less of it where a wood, a slope, a river or a bend
/// of the road presses on every one.
struct Calm {
    /// Free metres around the start, how much the ground may rise there, and how far one sees.
    room: f32,
    rise: f32,
    view: i32,
    /// How close two lessons may come.
    near: f32,
    /// Metres of water there may be on the way. The roads of the first region follow its stream
    /// for long stretches, so a dry one is taken where there is one.
    wet: f32,
}

const fn calm(room: f32, rise: f32, view: i32, near: f32, wet: f32) -> Calm {
    Calm { room, rise, view, near, wet }
}

const CALM: [Calm; 5] = [
    calm(3.5, 1.3, 12, APART.0, 9.0),
    calm(1.5, 1.9, 8, APART.0, 9.0),
    calm(1.0, 3.0, 4, APART.0, 36.0),
    calm(1.0, 3.0, 4, APART.0, f32::MAX),
    calm(0.8, 4.0, 0, 10.0, f32::MAX),
];
/// Where the path of the glade leaves the roads, as `terrain.rs` has it.
const ROADS_END: Vec2 = vec2(0.0, 5.0);

/// A line on the ground, walked from its first point.
pub(crate) struct Line {
    points: Vec<Vec2>,
    walked: Vec<f32>,
}

impl Line {
    fn new(points: Vec<Vec2>) -> Self {
        let mut sum = 0.0;
        let walked = points.iter().enumerate().map(|(i, p)| {
            sum += if i == 0 { 0.0 } else { p.distance(points[i - 1]) };
            sum
        });
        Self { walked: walked.collect(), points }
    }

    fn long(&self) -> f32 {
        *self.walked.last().unwrap_or(&0.0)
    }

    /// Where one is after `s` metres, and which way one goes.
    pub(crate) fn at(&self, s: f32) -> (Vec2, Vec2) {
        let i = self.walked.partition_point(|walked| *walked < s).clamp(1, self.points.len() - 1);
        let (from, to) = (self.points[i - 1], self.points[i]);
        let share = (s - self.walked[i - 1]) / (self.walked[i] - self.walked[i - 1]).max(1e-3);
        (from.lerp(to, share.clamp(0.0, 1.0)), (to - from).normalize_or(Vec2::NEG_Y))
    }

    /// Metres from a point to the closest of the line.
    pub(crate) fn off(&self, p: Vec2) -> f32 {
        let pieces = self.points.windows(2).map(|ends| {
            let along = ends[1] - ends[0];
            let share = ((p - ends[0]).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
            p.distance_squared(ends[0] + along * share)
        });
        pieces.fold(f32::MAX, f32::min).sqrt()
    }
}

/// The way as it was found.
pub(crate) struct Way {
    pub start: Vec2,
    /// From the start to the great tree.
    pub line: Line,
    /// Where each lesson is, in the order one comes by them.
    pub steps: Vec<(Lesson, Vec2)>,
    /// The two of `Lesson::Pair`, and the rock beside the thistle.
    pub pair: [Vec2; 2],
    pub rock: Vec2,
    /// How the chest looks, towards the road.
    pub chest_yaw: f32,
}

struct Ground<'a> {
    terrain: &'a Terrain,
    solids: &'a [Solid],
    peaks: &'a [Solid],
    walked: &'a Walked,
}

impl Ground<'_> {
    fn free(&self, p: Vec2, room: f32) -> bool {
        self.solids.iter().all(|solid| solid.at.distance(p) > solid.reach(p) + room)
    }

    fn level(&self, p: Vec2, room: f32, rise: f32) -> bool {
        let middle = self.terrain.height(p.x, p.y);
        (0..8).all(|i| {
            let q = p + Vec2::from_angle(i as f32 * TAU / 8.0) * room;
            (self.terrain.height(q.x, q.y) - middle).abs() < rise
        })
    }

    /// Dry, reached on foot, and with `room` around it.
    fn good(&self, p: Vec2, room: f32) -> bool {
        let dry = || {
            let shape = self.terrain.shape(p.x, p.y);
            shape.bare < 0.15 && !shape.pool && shape.height > WATER_LEVEL + 0.25
        };
        self.walked.reaches(p) && self.free(p, room) && dry() && self.peaks.iter().all(|peak| !peak.touches(p, 4.0))
    }

    /// Metres of a line that are waded.
    fn wet(&self, line: &Line) -> f32 {
        (0..(line.long() / 3.0) as i32).filter(|i| {
            let p = line.at(*i as f32 * 3.0).0;
            self.terrain.surface(p.x, p.y) < WATER_LEVEL
        }).count() as f32 * 3.0
    }

    /// Calm ground with something to look at: flat, open around and open ahead.
    fn may_start(&self, p: Vec2, ahead: Vec2, &Calm { room, rise, view, .. }: &Calm) -> bool {
        let shape = self.terrain.shape(p.x, p.y);
        shape.clouds < 0.05
            && shape.canyon < 0.2
            && shape.hollow < 0.2
            && self.good(p, room)
            && shape.height > WATER_LEVEL + 0.35
            && self.level(p, 3.0, rise)
            && (1..=view).all(|far| {
                let q = p + ahead * far as f32;
                self.free(q, 0.5) && self.terrain.height(q.x, q.y) < shape.height + 2.0
            })
    }

    /// A spot for a lesson around `s` metres of the way, to one side of it.
    #[allow(clippy::too_many_arguments)]
    fn beside(&self, line: &Line, s: f32, sides: &[f32], room: f32, rise: f32, side: f32, fits: &dyn Fn(Vec2) -> bool) -> Option<(Vec2, Vec2)> {
        [0.0, -3.0, 3.0, -6.0, 6.0, 9.0, -9.0].into_iter().find_map(|shift| {
            let (on, way) = line.at(s + shift);
            sides.iter().flat_map(|out| [side, -side].map(|turn| on + way.perp() * turn * *out)).find(|p| self.good(*p, room) && self.level(*p, room.max(1.5), rise) && fits(*p)).map(|p| (p, on))
        })
    }

    /// The lessons along this line, no closer than `near` to each other. With `all`, only if
    /// there is room for every one of them.
    fn lessons(&self, start: Vec2, line: Line, near: f32, all: bool, rng: &mut Rng) -> Option<Way> {
        use Lesson::*;
        let spacing = (line.long() - FIRST - LEFT) / 5.0;
        if spacing < BETWEEN.0 && all {
            return None;
        }
        let spacing = spacing.clamp(BETWEEN.0, BETWEEN.1);
        let mut steps: Vec<(Lesson, Vec2)> = Vec::new();
        let (mut pair, mut rock, mut chest_yaw) = ([Vec2::ZERO; 2], Vec2::ZERO, 0.0);
        let side = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
        for (i, lesson) in [Hollow, Chest, Boulder, Thistle, Spring, Pair].into_iter().enumerate() {
            let s = FIRST + i as f32 * spacing;
            let last = steps.last().map(|(_, at)| *at);
            let apart = |p: Vec2| match last {
                Some(last) => (near..APART.1).contains(&last.distance(p)),
                None => p.distance(start) > 37.0,
            };
            let found = (|| Some(match lesson {
                Hollow => self.beside(&line, s, &[2.0, 3.5, 0.5, 5.0, 7.0], 1.0, 0.9, side, &apart)?.0,
                Chest => {
                    let (at, on) = self.beside(&line, s, &[4.0, 4.8, 3.4, 6.0], 1.2, 0.7, side, &apart)?;
                    let back = at - on;
                    chest_yaw = back.x.atan2(back.y);
                    at
                }
                Boulder => self.beside(&line, s, &[2.5, 3.5, 1.0, 5.0], 1.1, 0.9, -side, &apart)?.0,
                Thistle => {
                    // The rock stands between it and the road.
                    let cover = |p: Vec2, on: Vec2| p + (on - p).normalize_or_zero() * 3.4;
                    let on = |p: Vec2| (0..=40).map(|k| line.at(s - 20.0 + k as f32).0).min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).unwrap_or(p);
                    let fits = |p: Vec2| apart(p) && self.good(cover(p, on(p)), 1.2);
                    let at = self.beside(&line, s, &[7.0, 8.0, 6.0, 9.0], 1.0, 0.9, side, &fits)?.0;
                    rock = cover(at, on(at));
                    at
                }
                Spring => self.beside(&line, s, &[6.5, 8.0, 5.0, 10.0, 12.0, 15.0], 3.0, 0.75, -side, &apart)?.0,
                Pair => {
                    let two = |p: Vec2| {
                        let (_, way) = line.at(s);
                        [p - way * 1.6, p + way * 1.6]
                    };
                    let fits = |p: Vec2| apart(p) && two(p).into_iter().all(|q| self.good(q, 0.8));
                    let at = self.beside(&line, s, &[4.5, 5.5, 3.5, 7.0, 2.0, 9.0], 1.0, 0.9, side, &fits)?.0;
                    pair = two(at);
                    at
                }
            }))();
            match found {
                Some(at) => steps.push((lesson, at)),
                None if all => return None,
                None => {}
            }
        }
        Some(Way { start, line, steps, pair, rock, chest_yaw })
    }
}

/// The way of this world: one of many starts beside a road, the first that leaves room for every
/// lesson. `solids` is all that stands around the great tree.
pub(crate) fn find(terrain: &Terrain, heart: Vec2, solids: &[Solid], peaks: &[Solid], walked: &Walked) -> Way {
    let ground = Ground { terrain, solids, peaks, walked };
    let mut rng = Rng::new((hash(3, terrain.seed.wrapping_add(901), 8) * 16_000_000.0) as u32 + 1);
    // From the end of the roads to the great tree, by the path of the glade.
    let path: Vec<Vec2> = (0..=((ROADS_END.y - heart.y) / 3.0) as i32).map(|i| ROADS_END.y - i as f32 * 3.0).map(|z| vec2(terrain.path_x(z), z)).chain([heart]).collect();
    let points = terrain.along_roads(HOME, 3.0);
    // The roads come one after the other, each counted from its near end.
    let mut roads: Vec<Vec<Vec2>> = Vec::new();
    for (i, (p, walked)) in points.iter().enumerate() {
        if i == 0 || *walked <= points[i - 1].1 {
            roads.push(vec![]);
        }
        roads.last_mut().expect("just made").push(*p);
    }
    let mut starts: Vec<(usize, usize, f32)> = Vec::new();
    let mut lines: Vec<Line> = Vec::new();
    // The one that leaves from behind the tree goes to the clouds, and not this way.
    for road in roads.into_iter().filter(|road| road[0].distance(ROADS_END) < 8.0) {
        let line = Line::new(std::iter::once(ROADS_END).chain(road).collect());
        for (i, (p, along)) in line.points.iter().zip(&line.walked).enumerate() {
            if (ALONG.0..ALONG.1).contains(along) && (FROM_TREE.0..FROM_TREE.1).contains(&p.distance(heart)) {
                [0.0, 2.2, -2.2, 4.5, -4.5, 7.0, -7.0].into_iter().for_each(|out| starts.push((lines.len(), i, out)));
            }
        }
        lines.push(line);
    }
    for i in (1..starts.len()).rev() {
        starts.swap(i, rng.index(i + 1));
    }
    for calm in &CALM {
        for &(road, i, out) in &starts {
            let line = &lines[road];
            let on = line.points[i];
            let back = (line.points[i - 1] - on).normalize_or(Vec2::Y);
            let start = on + back.perp() * out;
            if !(FROM_TREE.0..FROM_TREE.1).contains(&start.distance(heart)) || !ground.may_start(start, back, calm) {
                continue;
            }
            let whole = Line::new(std::iter::once(start).chain(line.points[..i].iter().rev().copied()).chain(path.iter().copied().skip(1)).collect());
            if ground.wet(&whole) > calm.wet {
                continue;
            }
            if let Some(way) = ground.lessons(start, whole, calm.near, true, &mut rng) {
                return way;
            }
        }
    }
    // No road of this world has room for it all: the gate of the glade, with what fits.
    ground.lessons(ROADS_END, Line::new(path.clone()), 10.0, false, &mut rng).expect("nothing is required")
}

/// Where the stalker of the first region waits: well off every road, far from the way.
pub(crate) fn lair_of_the_stalker(terrain: &Terrain, heart: Vec2, way: &Line, good: &dyn Fn(Vec2) -> bool) -> Vec2 {
    let mut rng = Rng::new((hash(5, terrain.seed.wrapping_add(902), 2) * 16_000_000.0) as u32 + 1);
    let far = |p: Vec2| way.off(p) > HUNTS && p.distance(heart) > HUNTS && terrain.region(p) == HOME;
    let mut spot = |road: f32| (0..600).map(|_| heart + Vec2::from_angle(rng.angle()) * rng.range(HUNTS + 2.0, 200.0)).find(|p| far(*p) && terrain.shape(p.x, p.y).road > road && good(*p));
    // Further from the roads where there is ground for it.
    spot(16.0).or_else(|| spot(8.0)).expect("somewhere to hunt from")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Dweller, World};

    #[test]
    fn a_journey_starts_calm_and_learns_one_thing_at_a_time() {
        let mut starts = Vec::new();
        let (mut close, mut least, mut most) = (0, f32::MAX, 0.0f32);
        let mut wet = Vec::new();
        for seed in (0..200).map(|i| i * 4999 + 3) {
            let world = World::new(seed);
            let (terrain, home) = (world.terrain, world.home());
            let heart = vec2(home.heart_tree.x, home.heart_tree.z);
            let start = vec2(home.start.x, home.start.z);
            let shape = terrain.shape(start.x, start.y);
            assert!((FROM_TREE.0 - 3.0..FROM_TREE.1 + 3.0).contains(&start.distance(heart)), "seed {seed}: {}", start.distance(heart));
            assert!(shape.height > WATER_LEVEL + 0.3 && shape.river > 7.0 && shape.road < 10.0, "seed {seed}: {shape:?}");
            assert!(!world.blocked(start, 0.6), "seed {seed}: the hero starts inside something");
            for (who, at) in &home.lairs {
                assert!(at.distance(home.start) > 35.0, "seed {seed}: a {who:?} by the start");
            }
            // The same for everyone who plays this world.
            assert_eq!(World::new(seed).home().start, home.start);
            starts.push(start);

            use Lesson::*;
            let lessons: Vec<Lesson> = home.steps.iter().map(|step| step.lesson).collect();
            assert_eq!(lessons, [Hollow, Chest, Boulder, Thistle, Spring, Pair], "seed {seed}");
            let walked = Walked::from(&terrain, heart);
            let mut from = start;
            // Along the lessons, how much is waded.
            let steps: Vec<Vec2> = std::iter::once(start).chain(home.steps.iter().map(|step| vec2(step.at.x, step.at.z))).collect();
            wet.push(steps.windows(2).flat_map(|ends| (0..10).map(move |i| (ends[0].lerp(ends[1], i as f32 / 10.0), ends[0].distance(ends[1]) / 10.0))).filter(|(p, _)| terrain.surface(p.x, p.y) < WATER_LEVEL).map(|(_, long)| long).sum::<f32>());
            for step in &home.steps {
                let p = vec2(step.at.x, step.at.z);
                assert!(walked.reaches(p), "seed {seed}: {:?} is out of reach", step.lesson);
                assert!(terrain.surface(p.x, p.y) > WATER_LEVEL, "seed {seed}: {:?} in the water", step.lesson);
                if step.lesson != Hollow {
                    least = least.min(from.distance(p));
                    most = most.max(from.distance(p));
                    close += (from.distance(p) < APART.0 - 0.5) as u32;
                }
                from = p;
            }
            assert_eq!(home.chests[0].0, home.steps[1].at, "seed {seed}: the first chest is on the way");
            let spring = home.steps[4].at;
            assert!(home.finds.iter().any(|find| find.at == spring), "seed {seed}: the spring");
            // Packs, camps and the stalker leave the way alone.
            let at_step = |p: Vec3| home.steps.iter().any(|step| step.at.distance(p) < 3.0);
            let stalker = home.lairs.iter().find(|(who, _)| *who == Dweller::Stalker).expect("there is one").1;
            assert!(stalker.distance(home.heart_tree) > HUNTS - 2.0 && !at_step(stalker), "seed {seed}");
            assert!(home.steps.iter().all(|step| step.at.distance(stalker) > 60.0), "seed {seed}");
        }
        let far = starts.iter().filter(|p| p.distance(starts[0]) > 30.0).count();
        assert!(far > 100, "journeys start in the same place: {far}");
        // Where a road bends hard into the glade, two lessons may come closer than the rest.
        assert!(close <= 4 && least > 9.0 && most < APART.1 + 1.0, "{close} close, {least} to {most}");
        wet.sort_by(f32::total_cmp);
        assert!(wet[180] < 30.0, "too many ways are waded: {}", wet[180]);
        println!("waded: half of the ways under {} m, nine in ten under {} m, most {} m", wet[100], wet[180], wet[199]);
        println!("lessons {least} to {most} m apart, {close} closer than {}", APART.0);
    }

    #[test]
    fn the_first_seed_is_not_always_the_same() {
        let mut held = [0; FIRST_SEEDS];
        (0..300).for_each(|seed| held[first_seed(seed)] += 1);
        assert!(held.iter().all(|count| *count > 60), "{held:?}");
    }
}
