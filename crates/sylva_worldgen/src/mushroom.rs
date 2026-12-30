//! The giant mushroom of the great caps: one mushroom far taller than the others, its stem hollow,
//! with floors of shelf fungus round the inside joined by soft caps that throw up whoever lands on
//! them. Out through the middle of the cap onto its top, where the light that was seen from afar
//! is not a lamp. A way round the back climbs small caps to a shelf and a crack halfway up.
//!
//! In its frame `u` runs across and `v` from the way in to the back. A place or its mirror by the
//! seed. Angles round the stem are counted from the way in (0) towards +u.

use crate::character::Character;
use crate::kit::{Builder, snap};
use crate::noise::{Rng, hash};
use crate::places::{Design, Great, Post, Soft, Stuff};
use crate::site::Dweller;
use crate::terrain::Terrain;
use glam::{Vec2, Vec3, vec2};
use std::f32::consts::{FRAC_PI_2, TAU};

pub(crate) const DESIGN: Design = Design {
    character: Character::Caps,
    name: "Giant mushroom",
    short: "mushroom",
    says: ["Something rare lives under the light. Not every lamp is a lamp.", "The great glimmer is out."],
    sign: ["....o....", "...ooo...", "..#####..", ".#######.", "#########", "#.#.#.#.#", "...###...", "...###...", "..#####.."],
    inks: [crate::voxel::Mat::LeafMid, crate::voxel::Mat::Sprout],
    clearing: 4.0,
    room,
    quarters: false,
    raise,
    posts,
    keeper: Some(Dweller::Glimmer),
    levels: &[FLOORS[1], FLOORS[2], FLOORS[3]],
    sheer: Some(2.0),
    drops: false,
    rugged: 5.0,
    crown: Some(TOP + 3.0),
    over: None,
    gaps: true,
    seen_from: 55.0,
    mouth: Some(3.0),
    views: &[
        ("mushroom-road", 0.3, 9.0),
        ("mushroom-gate", 0.16, 9.0),
        ("mushroom-inside", 0.7, 5.0),
        ("mushroom-soft", -0.42, 6.0),
        ("mushroom-floor", -0.3, 7.0),
        ("mushroom-top", -0.3, 11.0),
        ("mushroom-keeper", -0.16, 8.0),
        ("mushroom-hidden", 0.1, 9.0),
        ("mushroom-crack", -0.1, 8.0),
        ("mushroom-high", -0.6, 56.0),
        ("mushroom-night", 0.45, 9.0),
    ],
    spot,
};

/// The stem: the radius of its hollow, and of its outside.
pub const INNER: f32 = 6.0;
pub const OUTER: f32 = 7.25;
/// The floors, from the ground up, and the top of the dome, over the ground of the place.
pub const FLOORS: [f32; 5] = [0.0, 5.0, 10.0, 15.0, 20.0];
pub const TOP: f32 = 25.0;
/// The cap: how far it reaches, the underside of its middle, and the flat of its top.
pub const CAP: f32 = 17.0;
const UNDER: f32 = 23.6;
pub const FLAT: f32 = 8.0;
/// The hole in the middle of the cap: its middle, across and along, and its radius.
pub const HOLE: (f32, f32, f32) = (0.0, 1.0, 2.9);
/// How far a shelf keeps from the middle line, so that the way up stays open.
const EDGE: f32 = 0.4;
/// A soft cap: its radius, and how high it stands on its floor.
const SOFT: f32 = 1.2;
pub const SOFT_HIGH: f32 = 0.5;
/// The small caps of the hidden way: their radius, how far out they stand, how much higher each is
/// than the one before, and the shelf they lead to.
const BONNET: f32 = 1.5;
const ROUND: f32 = 10.2;
const RISE: f32 = 1.0;
const TURN: f32 = 0.235;
const LEDGE: f32 = 10.0;

fn side(seed: u32) -> f32 {
    if hash(seed as i32, 7, 5) < 0.5 { -1.0 } else { 1.0 }
}

fn room(_: u32) -> (Vec2, Vec2) {
    (vec2(18.0, 18.0), vec2(10.0, 10.0))
}

fn about(angle: f32, far: f32) -> Vec2 {
    vec2(angle.sin(), -angle.cos()) * far
}

/// Which side of the stem, across, floor `k` covers, before the mirror of the plan.
fn over(k: usize) -> f32 {
    if k % 2 == 1 { 1.0 } else { -1.0 }
}

/// Where the soft cap of each floor stands, and where it lands one on the next, both across and
/// along, before the mirror of the plan.
fn throws() -> [(Vec2, Vec2); 5] {
    [
        (vec2(-1.5, 2.4), vec2(2.2, 2.4)),
        (vec2(1.5, -2.4), vec2(-2.2, -2.4)),
        (vec2(-1.5, 2.4), vec2(2.2, 2.4)),
        (vec2(1.5, -2.4), vec2(-2.2, -2.4)),
        (vec2(-1.2, 2.0), vec2(-4.2, 2.0)),
    ]
}

/// A stretch of the row at `v`, without what is cut out of it.
fn lay(it: &mut Builder, stuff: Stuff, run: (f32, f32), v: (f32, f32), bottom: f32, top: f32, cut: Option<(f32, f32)>) {
    let mut put = |a: f32, b: f32| {
        if b - a > 0.01 {
            it.block(stuff, (a, b), v, bottom, top);
        }
    };
    match cut {
        Some((from, to)) if from < run.1 && to > run.0 => {
            put(run.0, from.min(run.1));
            put(to.max(run.0), run.1);
        }
        _ => put(run.0, run.1),
    }
}

/// A flat ring from `bottom` to `top`, laid row by row. `cut` says what of a row is left open.
fn ring(it: &mut Builder, stuff: Stuff, (inner, outer): (f32, f32), bottom: f32, top: f32, cut: impl Fn(f32) -> Option<(f32, f32)>) {
    let mut v = -outer;
    while v < outer - 0.01 {
        let next = (v + 0.5).min(outer);
        let middle: f32 = (v + next) / 2.0;
        let half = |radius: f32| snap((radius * radius - middle * middle).max(0.0).sqrt());
        let (out, within) = (half(outer), half(inner));
        if within <= 0.01 {
            lay(it, stuff, (-out, out), (v, next), bottom, top, cut(middle));
        } else {
            lay(it, stuff, (-out, -within), (v, next), bottom, top, cut(middle));
            lay(it, stuff, (within, out), (v, next), bottom, top, cut(middle));
        }
        v = next;
    }
}

/// The hole in the cap, as what it cuts from the row at `v`.
fn hole(v: f32) -> Option<(f32, f32)> {
    let (u, at, radius) = HOLE;
    let half = radius * radius - (v - at) * (v - at);
    (half > 0.0).then(|| (u - half.sqrt(), u + half.sqrt()))
}

/// The stem: a ring from the ground to the cap, flared at its foot and under its head, split at
/// the front and cracked on one side.
fn stem(it: &mut Builder) {
    // Bottom, top and outer radius of each course, and half the width of the split in front.
    let courses = [
        (0.0, 1.5, 9.25, 1.9),
        (1.5, 3.0, 8.25, 1.9),
        (3.0, 4.0, OUTER, 1.4),
        (4.0, 4.75, OUTER, 0.75),
        (4.75, LEDGE, OUTER, 0.0),
        (LEDGE, LEDGE + 3.0, OUTER, 0.0),
        (LEDGE + 3.0, 19.0, OUTER, 0.0),
        (19.0, 21.0, 8.25, 0.0),
        (21.0, UNDER, 9.25, 0.0),
    ];
    for (bottom, top, outer, split) in courses {
        // The crack: the side of the second floor, halfway up.
        let crack = bottom >= LEDGE && top <= LEDGE + 3.0;
        if split > 0.0 {
            ring(it, Stuff::Stipe, (INNER, outer), bottom, top, |v| (v < 0.0).then_some((-split, split)));
        } else if crack {
            ring(it, Stuff::Stipe, (INNER, outer), bottom, top, |v| (v.abs() < 1.0).then_some((-outer - 1.0, 0.0)));
        } else {
            ring(it, Stuff::Stipe, (INNER, outer), bottom, top, |_| None);
        }
    }
}

/// The great cap: rings that step down from a wide flat top, open in the middle.
fn cap(it: &mut Builder) {
    // Inner and outer radius, underside and top.
    let rings = [
        (0.0, FLAT, UNDER, TOP),
        (FLAT, 10.5, 23.1, TOP - 0.5),
        (10.5, 12.5, 22.3, TOP - 1.0),
        (12.5, 14.0, 21.3, TOP - 1.5),
        (14.0, 15.25, 20.3, TOP - 2.0),
        (15.25, 16.25, 19.4, TOP - 2.5),
        (16.25, CAP, 18.8, TOP - 3.0),
    ];
    for (inner, outer, bottom, top) in rings {
        ring(it, Stuff::Crown, (inner, outer), bottom, top, hole);
    }
    // Drops of light that hang from the rim.
    for i in 0..68 {
        let angle = i as f32 / 68.0 * TAU;
        let far = CAP - 0.4 - 0.9 * (i % 2) as f32;
        let p = about(angle, far);
        let long = 0.75 + hash(i, 3, 17) * 1.75;
        let (u, v) = (snap(p.x), snap(p.y));
        // From the underside of the ring they hang under.
        let from = if far > 16.25 { 18.8 } else { 19.4 };
        it.block(Stuff::Drip, (u - 0.125, u + 0.125), (v - 0.125, v + 0.125), from - long, from);
        it.block(Stuff::Drop, (u - 0.25, u + 0.25), (v - 0.25, v + 0.25), from - long - 0.5, from - long);
    }
}

/// What grows on the inside of the stem, only seen: little brackets of fungus, strings of light
/// under them, and clumps of small caps at the foot of the wall.
fn growths(it: &mut Builder) {
    for i in 0..46 {
        let dice = |k: i32| hash(i, k, 61);
        let angle = i as f32 * 2.4 + dice(1);
        let high = 2.6 + (i % 23) as f32 * 0.9 + dice(2);
        let p = about(angle, INNER - 0.1);
        let (u, v) = (snap(p.x), snap(p.y));
        // None where the split and the crack let one through.
        let through = u.abs() < 2.2 && v < 0.0 && high < 5.5 || u < 0.0 && v.abs() < 2.0 && (LEDGE - 1.0..LEDGE + 3.5).contains(&high);
        if through {
            continue;
        }
        let wide = 0.45 + dice(3) * 0.55;
        it.round(Stuff::Bracket, (u, v), wide, high, high + 0.25);
        let q = about(angle, INNER - 0.3 - wide * 0.5);
        if i % 3 == 0 {
            it.round(Stuff::Bracket, (snap(q.x), snap(q.y)), wide * 0.6, high - 0.5, high - 0.25);
        }
        if i % 4 == 1 {
            let (u, v) = (snap(q.x), snap(q.y));
            let long = 0.5 + dice(4) * 1.5;
            it.block(Stuff::Drip, (u - 0.125, u + 0.125), (v - 0.125, v + 0.125), high - long, high);
            it.block(Stuff::Drop, (u - 0.25, u + 0.25), (v - 0.25, v + 0.25), high - long - 0.25, high - long);
        }
    }
    for i in 0..14 {
        let dice = |k: i32| hash(i, k, 67);
        let angle = 0.7 + i as f32 / 14.0 * (TAU - 1.4);
        for k in 0..3 {
            let p = about(angle + (k as f32 - 1.0) * 0.09, INNER - 0.35 - 0.2 * dice(k));
            let (u, v) = (snap(p.x), snap(p.y));
            let tall = 0.25 + 0.25 * (dice(k + 5) * 3.0).floor();
            it.block(Stuff::Stalk, (u - 0.125, u + 0.125), (v - 0.125, v + 0.125), 0.0, tall);
            it.round(Stuff::Glowcap, (u, v), 0.25 + 0.15 * dice(k + 9), tall, tall + 0.25);
        }
    }
}

/// The shelf of floor `k`: half the round of the stem.
fn shelf(it: &mut Builder, k: usize) {
    let top = FLOORS[k];
    let reach = INNER + 0.25;
    let mut v = -reach;
    while v < reach - 0.01 {
        let next = (v + 0.5).min(reach);
        let middle: f32 = (v + next) / 2.0;
        let out = snap((reach * reach - middle * middle).max(0.0).sqrt());
        // Its lip comes and goes a little, as a fungus grows.
        let lip = EDGE + snap((middle * 1.7 + k as f32).sin().max(0.0) * 0.4);
        if out > lip {
            let run = if over(k) > 0.0 { (lip, out) } else { (-out, -lip) };
            it.block(Stuff::Shelving, run, (v, next), top - 0.6, top);
            // A second, shorter layer under it, so that it grows out of the wall.
            if out > lip + 2.0 {
                let run = if over(k) > 0.0 { (lip + 2.0, out) } else { (-out, -lip - 2.0) };
                it.block(Stuff::Shelving, run, (v, next), top - 1.1, top - 0.6);
            }
        }
        v = next;
    }
}

fn raise(terrain: &Terrain, great: &mut Great) {
    let s = side(great.seed);
    let mut softs = Vec::new();
    let mut it = Builder::new(terrain, great, s);

    // The floor of the stem and the foot it stands on.
    let low = it.great.low - it.great.at.y - 1.5;
    ring(&mut it, Stuff::Mould, (0.0, 9.25), low, 0.0, |_| None);
    stem(&mut it);
    // Steps up to the split.
    let reach = it.descent(0.0, -9.0, (-2.0, 2.0), false, -1.0);
    // Knotted roots each side of them.
    for way in [-1.0, 1.0] {
        for (du, dv, wide, high) in [(3.4, -8.8, 1.3, 1.6), (4.6, -8.2, 1.0, 0.9), (2.8, -10.4, 0.7, 0.6)] {
            let ground = it.ground(way * du, dv);
            it.rock(Stuff::Stipe, (way * du, dv), wide, (ground + high).min(high));
        }
    }
    for k in 1..FLOORS.len() {
        shelf(&mut it, k);
    }
    // The soft caps.
    for (k, (at, _)) in throws().into_iter().enumerate() {
        let top = FLOORS[k] + SOFT_HIGH;
        it.round(Stuff::Soft, (at.x, at.y), SOFT, FLOORS[k], top);
    }
    cap(&mut it);
    growths(&mut it);

    // The shelf outside, on the side of the second floor, and the small caps that climb to it.
    let out = -FRAC_PI_2;
    let mut v = -2.5;
    while v < 2.49 {
        let middle: f32 = v + 0.25;
        let far = 9.75 - middle * middle * 0.25;
        it.block(Stuff::Shelving, (-far, -INNER + 0.25), (v, v + 0.5), LEDGE - 0.6, LEDGE);
        v += 0.5;
    }
    let mut steps = Vec::new();
    for i in 1.. {
        let high = LEDGE - RISE * i as f32;
        let angle = out - 0.29 - TURN * (i - 1) as f32;
        let p = about(angle, ROUND);
        let ground = it.ground(p.x, p.y);
        if high < ground + 0.45 || i > 14 {
            break;
        }
        it.round(Stuff::Bonnet, (p.x, p.y), BONNET, high - 0.5, high);
        if high - 0.5 > ground {
            it.rock(Stuff::Stalk, (p.x, p.y), 0.45, high - 0.5);
        }
        steps.push((angle, high));
    }

    // The ways: to the first soft cap, then from floor to floor, and onto the top.
    let start = reach - 2.0;
    let mut way = vec![it.outside(0.0, start), it.point(0.0, -8.75, 0.0), it.point(0.0, -4.0, 0.0)];
    for (k, (at, to)) in throws().into_iter().enumerate() {
        let next = FLOORS.get(k + 1).copied().unwrap_or(TOP);
        way.push(it.point(at.x, at.y, FLOORS[k] + SOFT_HIGH));
        way.push(it.point(to.x, to.y, next));
        softs.push(Soft { at: it.point(at.x, at.y, FLOORS[k] + SOFT_HIGH), radius: SOFT, to: it.point(to.x, to.y, next) });
    }
    let keep = vec2(0.0, 6.5);
    let keep = it.point(keep.x, keep.y, TOP);

    let last = steps.last().map_or(out - 0.29, |(angle, _)| *angle);
    let mut hidden: Vec<Vec3> = [(0.55, 14.0), (0.42, 12.5), (0.3, 11.2)].into_iter().map(|(back, far)| {
        let p = about(last - back, far);
        it.outside(p.x, p.y)
    }).collect();
    for (angle, high) in steps.iter().rev() {
        let p = about(*angle, ROUND);
        hidden.push(it.point(p.x, p.y, *high));
    }
    hidden.push(it.point(-8.6, 0.0, LEDGE));
    hidden.push(it.point(-4.0, 0.0, LEDGE));
    // And on up as by the front, from the second floor.
    hidden.extend_from_slice(&way[3 + 2 * 2..]);

    (it.great.way, it.great.hidden, it.great.keep, it.great.softs) = (way, hidden, keep, softs);
}

/// The puffballs that wait on the floors, and those that guard the way in.
fn posts(great: &Great, rng: &mut Rng) -> Vec<Vec<Post>> {
    let s = side(great.seed);
    let mut at = |u: f32, v: f32| vec2(u * s + rng.range(-0.3, 0.3), v + rng.range(-0.3, 0.3));
    let puff = Some(Dweller::Puffball);
    vec![
        vec![(at(4.0, 0.6), puff)],
        vec![(at(-4.0, -0.6), puff)],
        vec![(at(3.8, 1.8), puff), (at(3.8, -0.6), puff)],
        vec![(at(-5.5, -12.5), puff), (at(5.0, -13.5), Some(Dweller::Shellcap)), (at(1.0, -15.0), Some(Dweller::Shellcap))],
    ]
}

/// Whether a point stands on the dome: over the cap, and no lower than its rim.
pub fn on_dome(great: &Great, p: Vec3) -> bool {
    great.local(vec2(p.x, p.z)).length() < CAP + 0.5 && p.y > great.at.y + TOP - 3.5
}

fn spot(great: &Great, what: &str) -> Option<(Vec3, Vec3)> {
    let s = side(great.seed);
    // A point of the plan in the world.
    let point = |u: f32, v: f32, y: f32| {
        let p = great.world(vec2(u * s, v));
        Vec3::new(p.x, great.at.y + y, p.y)
    };
    let soft = &great.softs;
    Some(match what {
        "gate" => (point(1.5, -18.0, 0.0), point(0.0, 0.0, 8.0)),
        "night" => (point(7.0, -38.0, 0.0), point(0.0, 0.0, 16.0)),
        "inside" => (point(0.4, -1.0, 0.0), point(-0.4, 5.0, 20.0)),
        "soft" => (point(3.2, 0.6, FLOORS[1]), soft.get(1)?.at),
        "floor" => (point(-1.6, 0.2, FLOORS[2]), point(-5.5, 1.5, FLOORS[2])),
        "top" => (point(-6.5, -5.5, TOP), point(1.0, 4.0, TOP)),
        "keeper" => (point(5.6, 3.0, TOP), point(1.5, 7.8, TOP)),
        "hidden" => (point(-20.0, 9.0, 0.0), point(-8.0, 2.0, 7.0)),
        "crack" => (point(-9.2, 1.6, LEDGE), point(-4.0, -0.5, LEDGE)),
        "high" => (great.way[0], point(0.0, 0.0, 14.0)),
        _ => return None,
    })
}
