//! The giant nest of the giant roots: a woven bowl as wide as a house, held over the ground by an
//! arch of roots. One walks up and round a root to its rim and down among the eggs, or climbs
//! inside a hollow root that comes up through the floor of the bowl.
//!
//! In its frame `u` runs across and `v` from the way in to the back. A place or its mirror by the
//! seed. Angles round the nest are counted from the way in (0) towards +u.

use crate::character::Character;
use crate::kit::{Builder, snap};
use crate::noise::{Rng, hash};
use crate::places::{Design, Great, Post, Stuff};
use crate::site::Dweller;
use crate::terrain::Terrain;
use crate::voxel::Mat;
use glam::{Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

pub(crate) const DESIGN: Design = Design {
    character: Character::GiantRoots,
    name: "Giant nest",
    short: "nest",
    says: ["Something rare lies in the nest. Not every egg is an egg.", "The great egg is broken."],
    sign: [".........", "....#....", "#..###..#", "#.#####.#", "##.###.##", "#########", ".ooooooo.", "..ooooo..", "........."],
    inks: [Mat::Flower, Mat::Bark],
    clearing: 9.0,
    room,
    quarters: false,
    raise,
    posts,
    keeper: Some(Dweller::Boulder),
    levels: &[],
    sheer: None,
    drops: false,
    rugged: crate::places::RUGGED,
    crown: None,
    over: None,
    gaps: false,
    seen_from: 62.0,
    mouth: None,
    views: &[("nest-road", -0.06, 8.0), ("nest-gate", -0.02, 8.0), ("nest-ramp", -0.28, 8.0), ("nest-bowl", -0.45, 9.0), ("nest-keeper", -0.3, 9.0), ("nest-hidden", -0.08, 8.0), ("nest-high", -0.72, 52.0), ("nest-night", -0.1, 8.0)],
    spot,
};

/// Height of the floor of the bowl over the highest ground, and its radius within the rim.
pub const FLOOR: f32 = 6.0;
pub const BOWL: f32 = 8.0;
/// The rim: how far out its middle runs, how wide it is, and how high over the floor.
const RIM: f32 = 9.0;
const RIM_WIDE: f32 = 1.4;
const RIM_HIGH: f32 = 2.25;
/// The ramp up: how far out it runs, how wide, where it starts and where it leaves the outside.
const ROUND: f32 = 11.6;
const RAMP: f32 = 1.5;
const FROM: f32 = -PI / 2.0;
const TO: f32 = PI * 0.56;
/// The hidden way: half the width of its passage, and where its stair comes out.
const PASSAGE: f32 = 0.6;
const OUT: f32 = 3.0;
/// Where the great egg waits.
const KEEP: Vec2 = Vec2::new(-1.0, 0.5);
/// The roots that hold the nest reach the ground this far out, behind its middle.
const ARCH: (f32, f32) = (18.5, 5.0);

/// The eggs that are only eggs, and those that only look like it.
const EGGS: [(f32, f32, f32); 5] = [(-5.6, 0.8, 1.0), (1.4, -5.4, 0.9), (3.2, -1.3, 0.8), (-2.4, 3.6, 0.95), (6.0, 4.0, 0.75)];
pub const SLEEPERS: [(f32, f32); 4] = [(-4.6, -3.4), (3.6, -4.2), (-4.4, 4.4), (3.4, 4.6)];

fn side(seed: u32) -> f32 {
    if hash(seed as i32, 7, 5) < 0.5 { -1.0 } else { 1.0 }
}

fn room(_: u32) -> (Vec2, Vec2) {
    (vec2(20.0, 20.0), vec2(19.0, 18.0))
}

/// The point at this angle round the nest and this far from its middle.
fn about(angle: f32, far: f32) -> Vec2 {
    vec2(angle.sin(), -angle.cos()) * far
}

/// A disc of the nest, laid row by row so that the passage of the hidden way can be left open
/// through it from `open` to the back.
fn disc(it: &mut Builder, stuff: Stuff, radius: f32, bottom: f32, top: f32, open: Option<f32>) {
    let mut v = -radius;
    while v < radius {
        let next = (v + 0.5).min(radius);
        let middle = (v + next) / 2.0;
        let half = snap((radius * radius - middle * middle).max(0.0).sqrt());
        match open.filter(|from| middle > *from) {
            Some(_) => {
                for way in [-1.0, 1.0] {
                    it.block(stuff, (way * PASSAGE, way * half.max(PASSAGE)), (v, next), bottom, top);
                }
            }
            None => it.block(stuff, (-half, half), (v, next), bottom, top),
        }
        v = next;
    }
}

/// A root or a branch along a curve, round and thinner towards its end.
fn limb(it: &mut Builder, stuff: Stuff, points: [Vec3; 4], (thick, thin): (f32, f32)) {
    let [a, b, c, d] = points;
    let at = |t: f32| {
        let s = 1.0 - t;
        a * s * s * s + b * 3.0 * s * s * t + c * 3.0 * s * t * t + d * t * t * t
    };
    let long = (0..16).map(|i| at(i as f32 / 16.0).distance(at((i + 1) as f32 / 16.0))).sum::<f32>();
    let count = (long / (thin * 0.55)).ceil() as i32;
    for i in 0..=count {
        let t = i as f32 / count as f32;
        let (p, wide) = (at(t), thick + (thin - thick) * t);
        it.round(stuff, (p.x, p.z), wide, p.y - wide * 0.9, p.y + wide * 0.9);
    }
}

/// An egg that stands on the floor of the bowl.
fn egg(it: &mut Builder, at: (f32, f32), wide: f32) {
    // Wide low down, drawn in thin courses so that it comes to a soft point.
    let tall = 2.6 * wide;
    let courses = (tall / 0.25).ceil() as i32;
    for i in 0..courses {
        let up = (i as f32 + 0.5) / courses as f32;
        let lean = (up - 0.4) / if up < 0.4 { 0.5 } else { 0.62 };
        let share = (1.0 - lean * lean).max(0.0).sqrt().max(0.3);
        it.round(Stuff::Egg, at, wide * share, FLOOR + i as f32 * 0.25, FLOOR + (i + 1) as f32 * 0.25);
    }
}

/// A twig that sticks out: drawn only, a line of small cubes.
fn twig(it: &mut Builder, stuff: Stuff, from: Vec3, to: Vec3, wide: f32) {
    let count = (from.distance(to) / (wide * 0.8)).ceil() as i32;
    for i in 0..=count {
        let p = from.lerp(to, i as f32 / count as f32);
        let half = wide / 2.0;
        it.block(stuff, (snap(p.x - half), snap(p.x - half) + wide), (snap(p.z - half), snap(p.z - half) + wide), snap(p.y), snap(p.y) + wide);
    }
}

fn raise(terrain: &Terrain, great: &mut Great) {
    let s = side(great.seed);
    let mut rng = Rng::new(great.seed + 23);
    let mut it = Builder::new(terrain, great, s);

    // The passage of the hidden way: up from the ground at the back, under the bowl and through
    // its floor. Walls and a roof make a hollow root of it.
    let back = BOWL + RIM_WIDE + 6.0;
    let ground = it.ground(0.0, back).min(it.ground(0.0, back - 2.0));
    let steps = ((FLOOR - ground) * 2.0).ceil().max(2.0) as i32;
    let run = ((back - OUT) / steps as f32).clamp(0.5, 0.75);
    let foot = OUT + run * steps as f32;
    for i in 0..steps {
        let (v, high) = (foot - run * (i + 1) as f32, (FLOOR - 0.5 * (steps - 1 - i) as f32).min(FLOOR));
        it.stands(Stuff::Root, (-PASSAGE, PASSAGE), (v, v + run), high);
        // Its walls go up to what bears the nest, or close over it where there is room.
        let outside = v > BOWL + RIM_WIDE;
        let top = if outside { high + 3.1 } else { (high + 3.1).min(FLOOR) };
        for way in [-1.0, 1.0] {
            it.stands(Stuff::Root, (way * PASSAGE, way * (PASSAGE + 0.9)), (v, v + run), top);
        }
        if outside || high + 2.3 < FLOOR - 1.0 {
            it.block(Stuff::Root, (-PASSAGE, PASSAGE), (v, v + run), high + 2.3, top);
        }
        // A round back to it, seen from outside.
        if outside {
            it.block(Stuff::Root, (-PASSAGE - 0.3, PASSAGE + 0.3), (v, v + run), top, top + 0.5);
        }
    }
    // Knotted roots at its mouth, and a light left burning in it.
    for way in [-1.0, 1.0] {
        let u = way * (PASSAGE + 1.5);
        it.rock(Stuff::Root, (u, foot - 0.5), 1.0, ground + 2.5);
        it.rock(Stuff::Root, (u + way * 1.3, foot + 0.4), 0.75, ground + 1.0);
    }
    it.block(Stuff::Lamp, (-PASSAGE, -PASSAGE + 0.25), (foot - 2.0, foot - 1.5), ground + 1.9, ground + 2.4);

    // The body of the nest, wider as it rises, open where the passage runs under it.
    let slot = Some(OUT);
    disc(&mut it, Stuff::Weave, BOWL - 3.0, FLOOR - 3.25, FLOOR - 2.25, slot);
    disc(&mut it, Stuff::Weave, BOWL - 0.5, FLOOR - 2.25, FLOOR - 1.0, slot);
    disc(&mut it, Stuff::Bedding, BOWL + RIM_WIDE * 0.6, FLOOR - 1.0, FLOOR, slot);

    // The rim: lumps of woven branches of uneven height, open where one comes down into it.
    let gap = TO;
    let count = 46;
    for i in 0..count {
        let angle = i as f32 / count as f32 * TAU - PI;
        let off = (angle - gap + PI).rem_euclid(TAU) - PI;
        if off.abs() < 0.34 {
            continue;
        }
        // Not over the slot that the hidden way comes up in.
        let far = RIM + rng.range(-0.25, 0.3);
        let p = about(angle, far);
        let high = RIM_HIGH + rng.range(-0.55, 0.55);
        // Behind, the hidden way climbs under it.
        let under = if p.x.abs() < PASSAGE + 2.2 && p.y > 0.0 { 0.0 } else { 1.0 };
        it.round(Stuff::Weave, (p.x, p.y), RIM_WIDE * rng.range(0.85, 1.1), FLOOR - under, FLOOR + snap(high));
        let out = about(angle, far + rng.range(0.3, 0.7));
        it.round(Stuff::Weave, (out.x, out.y), rng.range(0.6, 1.0), FLOOR - rng.range(0.9, 2.0) * under, FLOOR + snap(high * rng.range(0.3, 0.7)));
    }
    // Long branches woven round, sticking out past one another, and dry straw.
    for i in 0..70 {
        let angle = rng.range(-PI, PI);
        let off = (angle - gap + PI).rem_euclid(TAU) - PI;
        if off.abs() < 0.32 {
            continue;
        }
        let far = RIM + rng.range(0.2, 1.1);
        let turn = if rng.index(2) == 0 { 1.0 } else { -1.0 };
        let from = about(angle, far - 0.2);
        let to = about(angle + turn * rng.range(0.25, 0.55), far + rng.range(0.5, 1.9));
        let low = FLOOR + rng.range(-1.8, RIM_HIGH);
        let high = low + rng.range(-0.7, 1.4);
        let stuff = if i % 3 == 0 { Stuff::Straw } else { Stuff::Twig };
        twig(&mut it, stuff, vec3(from.x, low, from.y), vec3(to.x, high, to.y), if i % 3 == 0 { 0.25 } else { 0.5 });
    }
    // And some that stand up out of it.
    for _ in 0..34 {
        let angle = rng.range(-PI, PI);
        if ((angle - gap + PI).rem_euclid(TAU) - PI).abs() < 0.4 {
            continue;
        }
        let p = about(angle, RIM + rng.range(-0.3, 0.7));
        let tip = p + about(angle, 1.0) * rng.range(0.2, 1.4) + Vec2::from_angle(rng.angle()) * 0.4;
        let low = FLOOR + RIM_HIGH - 0.6;
        let stuff = if rng.index(3) == 0 { Stuff::Straw } else { Stuff::Twig };
        twig(&mut it, stuff, vec3(p.x, low, p.y), vec3(tip.x, low + rng.range(0.9, 2.2), tip.y), 0.25);
    }
    // Straw that hangs from under it.
    for _ in 0..40 {
        let p = about(rng.range(-PI, PI), rng.range(2.0, RIM));
        if p.x.abs() < 2.0 && p.y > 0.0 {
            continue;
        }
        let top = FLOOR - if p.length() > BOWL { 1.0 } else if p.length() > BOWL - 3.0 { 2.25 } else { 3.25 };
        twig(&mut it, Stuff::Straw, vec3(p.x, top, p.y), vec3(p.x + rng.range(-0.3, 0.3), top - rng.range(0.6, 2.2), p.y + rng.range(-0.3, 0.3)), 0.25);
    }
    // Feathers and fluff strewn on the floor, too low to stand in the way of anything.
    for _ in 0..34 {
        let p = about(rng.range(-PI, PI), rng.range(1.0, BOWL - 1.0));
        if p.x.abs() < PASSAGE + 0.4 && p.y > OUT - 1.0 {
            continue;
        }
        let to = p + Vec2::from_angle(rng.angle()) * rng.range(0.5, 1.3);
        let stuff = if rng.index(3) == 0 { Stuff::Fluff } else { Stuff::Twig };
        twig(&mut it, stuff, vec3(p.x, FLOOR, p.y), vec3(to.x, FLOOR, to.y), 0.25);
    }

    // The eggs.
    for (u, v, wide) in EGGS {
        egg(&mut it, (u, v), wide);
    }

    // The two great roots of the arch, from the ground up over the trees and down to the rim.
    for way in [-1.0, 1.0] {
        let (far, v) = (ARCH.0 * way, ARCH.1);
        let low = it.ground(far, v) - 1.0;
        let tip = way * (RIM * RIM - v * v).sqrt();
        let apex = FLOOR + 13.0 + if way * s > 0.0 { 1.5 } else { 0.0 };
        limb(&mut it, Stuff::Root, [vec3(far, low, v), vec3(far + way * 0.5, apex, v + 0.5), vec3(tip + way * 3.0, apex + 1.0, v - 0.5), vec3(tip, FLOOR + 1.5, v)], (2.0, 0.9));
        // Smaller roots that fork off its foot and into the ground.
        for (du, dv) in [(way * 1.6, 3.0), (way * 1.8, -2.8), (-way * 2.4, 2.4)] {
            let end = vec2(far + du, v + dv);
            let down = it.ground(end.x, end.y) - 0.5;
            limb(&mut it, Stuff::Root, [vec3(far, low + 4.0, v), vec3(far + du * 0.5, low + 4.0, v + dv * 0.5), vec3(end.x, low + 3.0, end.y), vec3(end.x, down, end.y)], (1.0, 0.45));
        }
        // Green heads where the roots climb highest.
        for (along, rise, wide) in [(0.6, apex - 0.6, 3.6), (0.45, apex + 1.0, 2.6), (0.8, apex - 1.8, 2.4)] {
            let u = tip + (far - tip) * along;
            let at = (u + rng.range(-1.0, 1.0), v + rng.range(-1.5, 1.5));
            it.round(Stuff::Leaf, at, wide, rise, rise + 0.9);
            it.round(Stuff::Leaf, (at.0 + 0.5, at.1), wide * 0.68, rise + 0.9, rise + 1.7);
            it.round(Stuff::Leaf, (at.0 - 0.4, at.1 + 0.3), wide * 0.35, rise + 1.7, rise + 2.2);
        }
    }
    // Lesser roots that shore it up from below.
    for angle in [2.3f32, -2.45, 0.75, -0.3] {
        let (out, under) = (about(angle, 13.0), about(angle, BOWL - 3.5));
        // Where the ramp passes low, the shore stays short.
        let low_ramp = angle < 0.0 && angle > FROM;
        if low_ramp {
            continue;
        }
        let ground = it.ground(out.x, out.y) - 0.5;
        limb(&mut it, Stuff::Root, [vec3(out.x, ground, out.y), vec3(out.x * 0.78, ground + 2.5, out.y * 0.78), vec3(under.x, FLOOR - 4.5, under.y), vec3(under.x, FLOOR - 2.5, under.y)], (1.0, 0.7));
    }

    // The ramp up: a root that winds from the ground round to the rim.
    let start = about(FROM, ROUND);
    let low = it.ground(start.x, start.y).max(it.ground(start.x, start.y - 1.0));
    let rim = FLOOR + 2.0;
    let pieces = 64;
    for i in 0..=pieces {
        let t = i as f32 / pieces as f32;
        let angle = FROM + (TO - FROM) * t;
        let p = about(angle, ROUND);
        let high = snap((low + 0.25 + (rim - low - 0.25) * t).max(it.ground(p.x, p.y) + 0.1));
        it.round(Stuff::Ramp, (p.x, p.y), RAMP, high - 1.1, high);
        // Its twigs and buds, along the outer edge.
        if i % 5 == 2 {
            let from = about(angle, ROUND + RAMP - 0.3);
            let to = about(angle + 0.08, ROUND + RAMP + rng.range(0.4, 1.2));
            twig(&mut it, Stuff::Twig, vec3(from.x, high - 0.75, from.y), vec3(to.x, high - rng.range(0.2, 1.4), to.y), 0.25);
        }
        // Shores under it, one every few steps, to the ground.
        if i % 14 == 9 && high > low + 2.0 {
            let foot = about(angle, ROUND + 1.6);
            let under = it.ground(foot.x, foot.y) - 0.5;
            limb(&mut it, Stuff::Root, [vec3(foot.x, under, foot.y), vec3(foot.x, under + 1.5, foot.y), vec3(p.x, high - 2.6, p.y), vec3(p.x, high - 0.8, p.y)], (0.8, 0.45));
        }
    }
    // Its end, across the gap in the rim, and the way down among the eggs.
    let top = about(TO, RIM - 0.25);
    let in_dir = -about(TO, 1.0);
    let lane = |it: &mut Builder, from: f32, to: f32, high: f32| {
        let n = ((from - to) / 0.4).ceil().max(1.0) as i32;
        for k in 0..=n {
            let p = about(TO, from + (to - from) * k as f32 / n as f32);
            it.round(Stuff::Ramp, (p.x, p.y), 1.25, high - 1.1, high);
        }
    };
    lane(&mut it, ROUND, RIM - 0.5, rim);
    for k in 0..4 {
        let high = rim - 0.5 * (k + 1) as f32;
        let p = top + in_dir * (0.75 + k as f32 * 0.8);
        it.round(Stuff::Ramp, (p.x, p.y), 1.2, FLOOR - 0.5, high);
    }
    // The two ways in, point by point, and where the great egg waits.
    let foot_of_steps = top + in_dir * 4.4;
    let mut way = vec![it.stand(start.x, start.y - 2.5), it.stand(start.x, start.y - 0.75)];
    for i in 1..=14 {
        let t = i as f32 / 14.0;
        let angle = FROM + (TO - FROM) * t;
        let p = about(angle, ROUND);
        let high = (low + 0.25 + (rim - low - 0.25) * t).max(it.ground(p.x, p.y) + 0.1);
        way.push(it.point(p.x, p.y, high));
    }
    way.push(it.point(top.x, top.y, rim));
    way.push(it.point(foot_of_steps.x, foot_of_steps.y, FLOOR));
    let hidden = vec![it.outside(0.0, foot + 2.0), it.outside(0.0, foot + 0.25), it.point(0.0, OUT + 1.0, FLOOR), it.point(0.0, OUT - 1.0, FLOOR)];
    let keep = it.point(KEEP.x, KEEP.y, FLOOR);
    (it.great.way, it.great.hidden, it.great.keep) = (way, hidden, keep);
}

/// On the way round, at its foot, and the eggs that sleep.
fn posts(great: &Great, rng: &mut Rng) -> Vec<Vec<Post>> {
    let s = side(great.seed);
    let at = |p: Vec2| vec2(p.x * s, p.y);
    let on = |angle: f32| (at(about(angle, ROUND)), Some(Dweller::Hollow));
    let jolt = |rng: &mut Rng| vec2(rng.range(-0.5, 0.5), rng.range(-0.5, 0.5));
    vec![
        vec![(at(vec2(-ROUND - 3.0, -8.0) + jolt(rng)), Some(Dweller::Hollow)), (at(vec2(-ROUND, -10.5) + jolt(rng)), Some(Dweller::Boulder))],
        vec![on(-0.55), on(0.35)],
        SLEEPERS.iter().map(|(u, v)| (at(vec2(*u, *v)), Some(Dweller::Boulder))).collect(),
    ]
}

fn spot(great: &Great, what: &str) -> Option<(Vec3, Vec3)> {
    let (way, keep) = (&great.way, great.keep);
    let n = way.len();
    Some(match what {
        "ramp" => (way[6], way[10]),
        "bowl" => (way[n - 2], keep),
        "keeper" => (way[n - 1], keep),
        _ => return None,
    })
}
