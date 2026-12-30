//! The broken bridge of the windy isles: a great old stone bridge from the land out over the sea
//! of clouds, broken in two places, with a tower on a rock of its own at its far end. It spans
//! nothing: no mound, no ground under it, so it says itself what bears it (`bears`).
//!
//! In its frame `u` runs across and `v` from the land to the tower. A place or its mirror by the
//! seed. The way: a gate, a first gap for a jump and a short glide, a broken pier under bell
//! frames, a gap too wide to glide over without the column of rising air in it, and the last deck.
//! The hidden way goes down beside the first deck and along the piers, to come up behind the
//! bells. From the far side of the second gap a rope bridge can be let down, for good.

use crate::character::Character;
use crate::drafts::Draft;
use crate::kit::Builder;
use crate::noise::{Rng, hash};
use crate::places::{Design, Great, Post, Stuff};
use crate::site::Dweller;
use crate::terrain::{CLOUD_LEVEL, RegionId, Terrain};
use crate::voxel::Mat;
use glam::{Vec2, Vec3, Vec3Swizzles, vec2, vec3};

pub(crate) const DESIGN: Design = Design {
    character: Character::WindyIsles,
    name: "Broken bridge",
    short: "bridge",
    says: ["Something rare was left across the broken bridge.", "The great ram is beaten."],
    sign: [".........", "....#....", "...###...", "....o....", "##.....##", "###...###", "#########", ".#..#..#.", ".#..#..#."],
    inks: [Mat::Rock, Mat::LeafMid],
    clearing: 3.0,
    room,
    quarters: false,
    raise,
    posts,
    keeper: Some(Dweller::Ram),
    levels: &[],
    sheer: None,
    drops: true,
    rugged: 6.0,
    crown: None,
    over: Some(bears),
    gaps: true,
    seen_from: 45.0,
    mouth: None,
    views: &[
        ("bridge-road", -0.05, 9.0),
        ("bridge-gate", -0.16, 9.0),
        ("bridge-gap", -0.34, 10.0),
        ("bridge-pier", -0.24, 9.0),
        ("bridge-column", -0.3, 8.0),
        ("bridge-keeper", -0.24, 9.0),
        ("bridge-post", -0.32, 6.0),
        ("bridge-rope", -0.26, 11.0),
        ("bridge-under", -0.08, 11.0),
        ("bridge-side", -0.22, 40.0),
        ("bridge-high", -0.75, 62.0),
        ("bridge-night", -0.12, 10.0),
    ],
    spot,
};

/// Where the deck begins on the land, the gate, the two gaps, the last deck and the tower, along
/// `v`. The land end reaches a little further back, on the ground.
const LAND: f32 = -61.0;
const DECK: f32 = -53.0;
const GATE: f32 = -50.0;
pub const FIRST_GAP: (f32, f32) = (-28.0, -21.5);
pub const SECOND_GAP: (f32, f32) = (0.0, 32.0);
/// Where the last deck ends, at the foot of the tower, and the middle of the tower.
const END: f32 = 50.0;
const TOWER: f32 = 56.0;
/// The last deck stands this much higher than the rest, and is this wide: the ram's ground.
pub const RISES: f32 = 1.0;
pub const LAST_HALF: f32 = 4.5;
/// Half the width of the other decks.
const HALF: f32 = 3.0;
/// The rope bridge: half its width, and how far it hangs in the middle.
const ROPE_HALF: f32 = 1.3;
pub const SAG: f32 = 2.0;
/// The post it is let down from, across and along, and how near it one must be.
const POST: (f32, f32) = (-3.0, 33.5);
pub const POST_REACH: f32 = 2.0;
/// The column of rising air in the second gap: its radius, and how far over the deck it lets go.
pub const COLUMN: f32 = 5.5;
const COLUMN_TOP: f32 = 11.0;
/// How far under the deck the ledge of the hidden way runs.
const UNDER: f32 = 5.0;
/// Its piers go down into the clouds.
const FOOT: f32 = CLOUD_LEVEL - 5.0;

fn side(seed: u32) -> f32 {
    if hash(seed as i32, 7, 5) < 0.5 { -1.0 } else { 1.0 }
}

fn room(_: u32) -> (Vec2, Vec2) {
    (vec2(10.0, 63.0), vec2(8.0, 63.0))
}

/// Whether this can stand: ground at its land end, then nothing but clouds, no island hanging low
/// over it and no great column of air beside it. Says the foot of its piers and the height of its
/// deck.
pub(crate) fn bears(terrain: &Terrain, great: &Great, id: RegionId) -> Option<(f32, f32)> {
    let heart = terrain.heart(id);
    let at = |u: f32, v: f32| great.world(vec2(u, v));
    // Most places are refused over the void, which is quick to see.
    let void = |p: Vec2| {
        let shape = terrain.shape(p.x, p.y);
        shape.clouds > 0.6 && shape.height < CLOUD_LEVEL - 4.0
    };
    if [-38.0, -10.0, 16.0, 56.0].into_iter().any(|v| !void(at(0.0, v))) || heart.distance(great.at.xz()) < 55.0 {
        return None;
    }
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for i in 0..=3 {
        let v = LAND + 1.0 + i as f32 * 2.0;
        for u in [-3.5, 0.0, 3.5] {
            let p = at(u, v);
            let shape = terrain.shape(p.x, p.y);
            if terrain.region(p) != id || shape.road < 2.0 || shape.river < 6.0 || shape.height < CLOUD_LEVEL + 5.0 {
                return None;
            }
            (low, high) = (low.min(shape.height), high.max(shape.height));
        }
    }
    let deck = (high * 2.0).ceil() / 2.0;
    if high - low > DESIGN.rugged || !(CLOUD_LEVEL + 8.0..CLOUD_LEVEL + 50.0).contains(&deck) {
        return None;
    }
    // Between the land and the void, anything that stays under the deck.
    let mut v = DECK + 1.0;
    while v < -39.0 {
        if [-5.0, 0.0, 5.0].into_iter().any(|u| {
            let p = at(u, v);
            terrain.surface(p.x, p.y) > deck - 0.25
        }) {
            return None;
        }
        v += 2.5;
    }
    let mut v = -39.0;
    while v <= 63.0 {
        if [-8.0, 0.0, 8.0].into_iter().any(|u| !void(at(u, v))) {
            return None;
        }
        v += 4.0;
    }
    // Nothing hangs in the way, and the great draft by the heart-tree stays clear of it.
    let near = [id, id + glam::ivec2(1, 0), id - glam::ivec2(1, 0), id + glam::ivec2(0, 1), id - glam::ivec2(0, 1)];
    let hangs = near.into_iter().flat_map(|id| terrain.isles(id)).any(|isle| {
        let (middle, reach) = isle.bounds();
        great.covers(middle, reach + 4.0) && isle.top - isle.deep < deck + 18.0
    });
    let beside = terrain.drafts(id).iter().any(|draft| great.covers(draft.at.xz(), draft.radius + 4.0));
    (!hangs && !beside && terrain.landmark(id).is_none_or(|sight| !great.covers(sight.at.xz(), 12.0))).then_some((FOOT, deck))
}

/// Bottom and top of the rope bridge over a point, once it is let down: what is stood on there and
/// what is drawn come from here.
pub fn rope(great: &Great, x: f32, z: f32) -> Option<(f32, f32)> {
    let q = great.local(vec2(x, z));
    let (from, to) = SECOND_GAP;
    if q.x.abs() > ROPE_HALF || !(from - 0.25..to + 0.25).contains(&q.y) {
        return None;
    }
    let top = rope_height(great, q.y);
    Some((top - 0.25, top))
}

/// The height of its planks along `v`, sagging in the middle. It does not swing.
pub fn rope_height(great: &Great, v: f32) -> f32 {
    let (from, to) = SECOND_GAP;
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    great.at.y + RISES * t - SAG * 4.0 * t * (1.0 - t)
}

/// The two ends of the rope bridge and half its width, in the frame of the place.
pub fn rope_span() -> (f32, f32, f32) {
    (SECOND_GAP.0, SECOND_GAP.1, ROPE_HALF)
}

/// Where the post stands, in the world.
pub fn post(great: &Great) -> Vec3 {
    let p = great.world(vec2(POST.0 * side(great.seed), POST.1));
    vec3(p.x, great.at.y + RISES, p.y)
}

/// The middle of the last deck: the ground of the ram.
pub fn middle(great: &Great) -> Vec3 {
    great.keep
}

/// Whether a point lies over the last deck, so much inside its edges.
pub fn on_last(great: &Great, p: Vec2, inside: f32) -> bool {
    let q = great.local(p);
    q.x.abs() < LAST_HALF - inside && q.y > SECOND_GAP.1 + inside && q.y < END - inside
}

/// The closest point of the last deck to `p`, so much inside its edges.
pub fn kept_on_last(great: &Great, p: Vec2, inside: f32) -> Vec2 {
    let q = great.local(p);
    great.world(vec2(q.x.clamp(-(LAST_HALF - inside), LAST_HALF - inside), q.y.clamp(SECOND_GAP.1 + inside, END - inside)))
}

/// A box between heights over the deck, or a round, written shorter.
fn slab(it: &mut Builder, stuff: Stuff, u: (f32, f32), v: (f32, f32), bottom: f32, top: f32) {
    it.block(stuff, u, v, bottom, top);
}

/// A deck from `from` to `to`, at `level`, with its cornice, its broken ends left jagged.
fn deck(it: &mut Builder, rng: &mut Rng, half: f32, from: f32, to: f32, level: f32, broken: (bool, bool)) {
    let mut u = -half;
    while u < half {
        let wide = 0.75f32.min(half - u);
        // The middle keeps the full length: the gaps are as wide as they are said to be.
        let torn = |rng: &mut Rng| if (u + wide / 2.0).abs() < 1.6 { 0.0 } else { (rng.range(0.0, 1.6) * 4.0).round() / 4.0 };
        let a = from + if broken.0 { torn(rng) } else { 0.0 };
        let b = to - if broken.1 { torn(rng) } else { 0.0 };
        slab(it, Stuff::Paved, (u, u + wide), (a, b), level - 1.0, level);
        u += wide;
    }
    for way in [-1.0, 1.0] {
        let (a, b) = (from + if broken.0 { 1.0 } else { 0.0 }, to - if broken.1 { 1.0 } else { 0.0 });
        slab(it, Stuff::Span, (way * (half - 0.25), way * (half + 0.25)), (a, b), level - 1.5, level - 0.75);
    }
}

/// The stumps of a parapet: drawn only, so that the edge is open to whoever jumps or is thrown.
fn parapet(it: &mut Builder, rng: &mut Rng, half: f32, from: f32, to: f32, level: f32) {
    for way in [-1.0, 1.0] {
        let mut v = from + 0.5;
        while v < to - 0.75 {
            let tall = match rng.index(6) {
                0 => 0.0,
                1 => 0.35,
                _ => 0.75,
            };
            let u = (way * (half - 0.25), way * (half + 0.25));
            if tall > 0.0 {
                slab(it, Stuff::Baluster, u, (v, v + 0.5), level, level + tall);
            }
            // A rail that has held, here and there.
            if tall > 0.5 && rng.index(3) > 0 && v + 2.5 < to {
                slab(it, Stuff::Baluster, u, (v, v + 2.5), level + 0.75, level + 1.0);
            }
            v += 2.0;
        }
    }
}

/// A pier of stone down into the clouds, wider at its head, with haunches under the deck along
/// `v`. `half` across and along.
fn pier(it: &mut Builder, rng: &mut Rng, v: f32, half: (f32, f32), level: f32) {
    let foot = it.great.low - it.great.at.y;
    let under = level - 1.0;
    slab(it, Stuff::Span, (-half.0, half.0), (v - half.1, v + half.1), foot, under - 1.5);
    // Its head, in two courses that step out.
    slab(it, Stuff::Span, (-half.0 - 0.25, half.0 + 0.25), (v - half.1 - 0.5, v + half.1 + 0.5), under - 1.5, under - 0.75);
    slab(it, Stuff::Span, (-half.0, half.0), (v - half.1 - 1.25, v + half.1 + 1.25), under - 0.75, under);
    // A plinth that shows through the clouds, and stones that have left its faces.
    let clouds = CLOUD_LEVEL - it.great.at.y;
    slab(it, Stuff::Span, (-half.0 - 0.75, half.0 + 0.75), (v - half.1 - 0.75, v + half.1 + 0.75), foot, clouds + 1.0);
    for _ in 0..7 {
        let (way, high) = (if rng.index(2) == 0 { -1.0 } else { 1.0 }, rng.range(clouds + 2.0, under - 3.0));
        let along = v + rng.range(-half.1, half.1 - 1.0);
        slab(it, Stuff::Chip, (way * half.0, way * (half.0 + 0.25)), (along, along + rng.range(0.5, 1.25)), high, high + 0.5);
    }
    // Ivy of the isles on its head.
    for way in [-1.0, 1.0] {
        it.creepers(false, (way * (half.0 + 0.25), way * (half.0 + 0.5)), v - half.1, v + half.1, level - 1.75, (v * 4.0) as i32 + way as i32);
    }
}

/// Arches that are left under the deck between two piers, from the head of each.
fn haunches(it: &mut Builder, from: f32, way: f32, reach: f32, level: f32) {
    let mut far = 0.0;
    while far < reach {
        let deep = ((reach - far) / reach).powi(2) * 2.0;
        let (a, b) = (from + way * far, from + way * (far + 0.5));
        slab(it, Stuff::Span, (-1.75, 1.75), (a, b), level - 1.0 - (deep * 4.0).round() / 4.0, level - 1.0);
        far += 0.5;
    }
}

/// Stones that fell and hang where they broke: drawn only.
fn rubble(it: &mut Builder, rng: &mut Rng, v: f32, level: f32) {
    for _ in 0..9 {
        let (u, along) = (rng.range(-3.0, 2.0), v + rng.range(-1.0, 1.0));
        let low = level - rng.range(1.0, 7.0);
        let wide = rng.range(0.25, 1.0);
        slab(it, Stuff::Chip, (u, u + wide), (along, along + wide * 0.75), low, low + wide * 0.75);
    }
}

/// A roof of teal tiles that steps in, on a box of `half` round (u, v), from `foot`.
fn roof(it: &mut Builder, (u, v): (f32, f32), half: (f32, f32), foot: f32, courses: i32) {
    for i in 0..courses {
        let k = i as f32;
        let (w, d) = (half.0 - k * 0.6, half.1 - k * 0.6);
        if w <= 0.0 || d <= 0.0 {
            break;
        }
        slab(it, Stuff::Tile, (u - w, u + w), (v - d, v + d), foot + k * 0.5, foot + (k + 1.0) * 0.5);
    }
}

/// The gate: two pairs of posts of rose timber, the beams they carry and a tiled roof.
fn gate(it: &mut Builder, v: f32) {
    for way in [-1.0, 1.0] {
        for dv in [-1.25, 1.25] {
            let u = way * 3.25;
            it.round(Stuff::Span, (u, v + dv), 0.75, -1.5, 0.5);
            slab(it, Stuff::Wood, (u - 0.35, u + 0.35), (v + dv - 0.35, v + dv + 0.35), 0.5, 5.25);
        }
        slab(it, Stuff::Wood, (way * 2.9, way * 3.6), (v - 1.25, v + 1.25), 3.75, 4.25);
    }
    for dv in [-1.25, 1.25] {
        slab(it, Stuff::Wood, (-4.0, 4.0), (v + dv - 0.25, v + dv + 0.25), 4.5, 5.0);
    }
    slab(it, Stuff::Wood, (-4.5, 4.5), (v - 0.3, v + 0.3), 5.25, 5.75);
    roof(it, (0.0, v), (4.75, 2.25), 5.75, 4);
    for way in [-1.0, 1.0] {
        // The corners lift, and a bell hangs from each.
        slab(it, Stuff::Tile, (way * 4.25, way * 5.25), (v - 2.25, v + 2.25), 6.25, 6.5);
        for dv in [-2.0, 1.75] {
            slab(it, Stuff::Pole, (way * 4.75, way * 5.0), (v + dv, v + dv + 0.25), 4.75, 5.75);
            slab(it, Stuff::Gilt, (way * 4.5, way * 5.25), (v + dv - 0.25, v + dv + 0.5), 4.25, 4.75);
        }
    }
}

/// A frame of timber across the deck, with the great bells that are left on it.
fn frame(it: &mut Builder, rng: &mut Rng, v: f32) {
    for way in [-1.0, 1.0] {
        // No deeper than the deck: the hidden stairs pass under.
        it.round(Stuff::Span, (way * 3.5, v), 0.8, -1.0, 0.75);
        slab(it, Stuff::Wood, (way * 3.2, way * 3.8), (v - 0.3, v + 0.3), 0.75, 6.0);
        // A brace.
        for k in 0..4 {
            let out = 3.2 - 0.3 * k as f32;
            slab(it, Stuff::Wood, (way * (out - 0.4), way * out), (v - 0.2, v + 0.2), 4.5 + 0.3 * k as f32, 5.0 + 0.3 * k as f32);
        }
    }
    slab(it, Stuff::Wood, (-4.5, 4.5), (v - 0.35, v + 0.35), 6.0, 6.6);
    roof(it, (0.0, v), (5.0, 0.9), 6.6, 2);
    for u in [-2.2, 1.4] {
        if rng.index(3) == 0 {
            // The chain only, its bell gone.
            slab(it, Stuff::Pole, (u, u + 0.25), (v - 0.1, v + 0.15), 4.75, 6.0);
            continue;
        }
        slab(it, Stuff::Pole, (u + 0.25, u + 0.5), (v - 0.1, v + 0.15), 5.25, 6.0);
        slab(it, Stuff::Gilt, (u + 0.1, u + 0.65), (v - 0.3, v + 0.3), 5.0, 5.25);
        slab(it, Stuff::Gilt, (u - 0.05, u + 0.8), (v - 0.45, v + 0.45), 4.5, 5.0);
        slab(it, Stuff::Gilt, (u - 0.25, u + 1.0), (v - 0.6, v + 0.6), 4.25, 4.5);
    }
}

/// The rock of its own that carries the tower: flat on top and narrowing downwards in ledges,
/// banded as the isles are.
fn rock(it: &mut Builder, rng: &mut Rng, level: f32) {
    let top = level - 0.25;
    for (from, to, wide) in [(0.0, 3.0, 8.0), (3.0, 6.0, 6.75), (6.0, 9.5, 5.0), (9.5, 13.0, 3.25), (13.0, 17.0, 1.75)] {
        it.round(Stuff::Crag, (0.0, TOWER + 0.5), wide, top - to, top - from);
        // Lumps round each ledge, so that no two sides are alike.
        for i in 0..7 {
            let angle = i as f32 * 0.9 + rng.range(0.0, 0.6);
            let (u, v) = (angle.sin() * wide * 0.85, TOWER + 0.5 + angle.cos() * wide * 0.85);
            let size = rng.range(1.0, 2.0).min(wide * 0.6);
            // Nothing of it reaches into the last deck.
            if v - size < END - 2.0 {
                continue;
            }
            it.round(Stuff::Crag, (u.clamp(-8.0, 8.0), v), size, top - to - rng.range(0.0, 2.0), top - from - rng.range(0.0, 0.5));
        }
    }
    for i in 0..11 {
        let angle = i as f32 * 0.57;
        let (u, v) = (angle.sin() * 6.0, TOWER + 0.5 + angle.cos() * 5.5);
        if v > END + 1.0 {
            slab(it, Stuff::Leaf, (u, u + 0.25), (v, v + 0.25), top - rng.range(2.0, 7.0), top - 0.5);
        }
    }
}

/// The tower at the end: pale stone, a door that is shut, windows that are lit, and two roofs of
/// teal tiles.
fn tower(it: &mut Builder, level: f32) {
    let v = TOWER;
    let (w, d) = (3.5, 3.25);
    slab(it, Stuff::Span, (-w - 0.5, w + 0.5), (v - d - 0.5, v + d + 0.5), level - 0.25, level + 0.75);
    slab(it, Stuff::Span, (-w, w), (v - d, v + d), level, level + 10.0);
    // The door, its posts and its lintel.
    let face = (v - d - 0.25, v - d);
    slab(it, Stuff::Pole, (-1.1, 1.1), face, level, level + 3.25);
    for way in [-1.0, 1.0] {
        slab(it, Stuff::Wood, (way * 1.1, way * 1.6), (face.0 - 0.25, face.1), level, level + 3.5);
        it.lantern((way * 2.6, v - d - 1.5), level, 0.0, 1.0, [0.25, 0.35, 0.5]);
    }
    slab(it, Stuff::Wood, (-2.0, 2.0), (face.0 - 0.25, face.1), level + 3.25, level + 3.75);
    // Windows on every side.
    for high in [5.5, 8.0] {
        for u in [-2.25, 1.5] {
            slab(it, Stuff::Lamp, (u, u + 0.75), (v - d - 0.25, v - d), level + high, level + high + 1.0);
            slab(it, Stuff::Wood, (u - 0.25, u + 1.0), (v - d - 0.5, v - d), level + high - 0.25, level + high);
        }
        for way in [-1.0, 1.0] {
            slab(it, Stuff::Lamp, (way * w, way * (w + 0.25)), (v - 0.5, v + 0.5), level + high, level + high + 1.0);
        }
    }
    // A band, the low roof, the lantern storey and the high roof.
    slab(it, Stuff::Wood, (-w - 0.25, w + 0.25), (v - d - 0.25, v + d + 0.25), level + 10.0, level + 10.5);
    roof(it, (0.0, v), (w + 1.25, d + 1.25), level + 10.5, 3);
    slab(it, Stuff::Span, (-2.0, 2.0), (v - 1.75, v + 1.75), level + 12.0, level + 14.5);
    for u in [-1.25, 0.5] {
        slab(it, Stuff::Lamp, (u, u + 0.75), (v - 2.0, v - 1.75), level + 12.5, level + 13.75);
    }
    roof(it, (0.0, v), (3.25, 3.0), level + 14.5, 5);
    slab(it, Stuff::Gilt, (-0.25, 0.25), (v - 0.25, v + 0.25), level + 17.0, level + 18.5);
}

fn raise(terrain: &Terrain, great: &mut Great) {
    let s = side(great.seed);
    let mut rng = Rng::new(great.seed + 29);
    let deck_at = great.at.y;
    let mut it = Builder::new(terrain, great, s);
    let it = &mut it;

    // The land end: a stair from the ground where it lies lower, and two footings of the gate.
    it.descent(0.0, DECK, (-HALF, HALF), false, -1.0);
    for way in [-1.0, 1.0] {
        it.rock(Stuff::Span, (way * 3.6, DECK + 0.5), 1.0, 0.5);
    }

    // The first deck, over the edge of the land, and its pier.
    deck(it, &mut rng, HALF, DECK, FIRST_GAP.0, 0.0, (false, true));
    parapet(it, &mut rng, HALF, DECK + 6.0, FIRST_GAP.0 - 1.0, 0.0);
    pier(it, &mut rng, -32.0, (1.75, 1.75), 0.0);
    haunches(it, -33.75, -1.0, 8.0, 0.0);
    rubble(it, &mut rng, FIRST_GAP.0 + 0.5, 0.0);
    gate(it, GATE);

    // The broken pier and its frames of bells.
    deck(it, &mut rng, HALF, FIRST_GAP.1, SECOND_GAP.0, 0.0, (true, true));
    parapet(it, &mut rng, HALF, FIRST_GAP.1 + 1.5, SECOND_GAP.0 - 5.0, 0.0);
    pier(it, &mut rng, -9.5, (2.0, 3.0), 0.0);
    haunches(it, -13.75, -1.0, 4.5, 0.0);
    haunches(it, -5.25, 1.0, 4.5, 0.0);
    frame(it, &mut rng, -14.0);
    frame(it, &mut rng, -4.5);
    rubble(it, &mut rng, FIRST_GAP.1 - 0.5, 0.0);
    rubble(it, &mut rng, SECOND_GAP.0 + 0.5, 0.0);

    // The last deck, wider and higher, the tower and its rock.
    deck(it, &mut rng, LAST_HALF, SECOND_GAP.1, END + 1.0, RISES, (true, false));
    parapet(it, &mut rng, LAST_HALF, SECOND_GAP.1 + 4.0, END - 0.5, RISES);
    pier(it, &mut rng, 37.0, (2.5, 2.0), RISES);
    haunches(it, 39.0, 1.0, 9.0, RISES);
    rubble(it, &mut rng, SECOND_GAP.1 - 0.5, RISES);
    rock(it, &mut rng, RISES);
    tower(it, RISES);
    for way in [-1.0, 1.0] {
        it.tree((way * 6.0, TOWER), RISES - 0.25, 2.0);
    }

    // The post of the rope bridge, on the far side, with its two stakes at the edge.
    let (pu, pv) = POST;
    slab(it, Stuff::Wood, (pu - 0.2, pu + 0.2), (pv - 0.2, pv + 0.2), RISES, RISES + 1.75);
    slab(it, Stuff::Gilt, (pu - 0.3, pu + 0.3), (pv - 0.3, pv + 0.3), RISES + 1.5, RISES + 1.75);
    for (v, level) in [(SECOND_GAP.0 - 0.5, 0.0), (SECOND_GAP.1 + 0.5, RISES)] {
        for way in [-1.0, 1.0] {
            it.round(Stuff::Wood, (way * (ROPE_HALF + 0.3), v), 0.25, level, level + 1.25);
        }
    }

    // The hidden way: from the side of the first deck down steps to a ledge along the piers,
    // over fallen stones under the first gap, and up behind the bells.
    slab(it, Stuff::Paved, (HALF, 5.5), (-42.0, -39.0), -0.75, 0.0);
    for i in 0..10 {
        let v = -39.0 + i as f32 * 0.9;
        let top = -0.5 * (i + 1) as f32;
        slab(it, Stuff::Step, (3.0, 5.25), (v, v + 0.9), top - 0.75, top);
    }
    let ledge = -UNDER;
    let run = |it: &mut Builder, from: f32, to: f32| {
        slab(it, Stuff::Paved, (2.0, 4.75), (from, to), ledge - 0.75, ledge);
        slab(it, Stuff::Span, (2.25, 3.0), (from, to), ledge - 1.25, ledge - 0.75);
    };
    run(it, -30.0, FIRST_GAP.0);
    run(it, -19.0, -12.0);
    // A great stone of the fallen arch that has caught in the middle of the first gap: a hop to it
    // and a hop from it, walking or running.
    slab(it, Stuff::Paved, (2.0, 4.75), (-25.5, -22.0), ledge - 1.0, ledge);
    slab(it, Stuff::Span, (2.5, 4.25), (-25.0, -22.5), ledge - 2.25, ledge - 1.0);
    slab(it, Stuff::Span, (2.75, 4.0), (-24.5, -23.25), ledge - 3.5, ledge - 2.25);
    // Struts that hold the ledge to the piers.
    for v in [-32.0, -9.5] {
        for k in 0..5 {
            let out = 1.75 + 0.5 * k as f32;
            slab(it, Stuff::Span, (out, out + 0.5), (v - 0.5, v + 0.5), ledge - 3.75 + 0.5 * k as f32, ledge - 1.25);
        }
    }
    for i in 0..10 {
        // Outside the feet of the frame of bells that stands over them.
        let v = -12.0 + i as f32 * 0.9;
        let top = ledge + 0.5 * (i + 1) as f32;
        slab(it, Stuff::Step, (4.25, 6.5), (v, v + 0.9), top - 0.75, top);
    }
    slab(it, Stuff::Paved, (HALF, 6.5), (-3.0, -1.0), -0.75, 0.0);
    // A light left burning where it begins and where it ends.
    for (u, v, high) in [(5.25, -38.75, 0.0), (6.25, -1.25, 0.0)] {
        it.lantern((u, v), high, 0.75, 0.75, [0.15, 0.25, 0.35]);
    }

    let way = vec![it.outside(0.0, LAND), it.point(0.0, DECK + 1.0, 0.0), it.point(0.0, FIRST_GAP.0 - 1.0, 0.0), it.point(0.0, FIRST_GAP.1 + 1.0, 0.0), it.point(0.0, SECOND_GAP.0 - 1.0, 0.0), it.point(0.0, SECOND_GAP.1 + 1.5, RISES), it.point(0.0, 37.0, RISES)];
    let hidden = vec![
        way[0],
        it.point(0.0, -41.0, 0.0),
        it.point(4.2, -40.5, 0.0),
        it.point(4.0, -30.5, ledge),
        it.point(3.4, -28.5, ledge),
        it.point(3.4, -23.5, ledge),
        it.point(3.4, -17.0, ledge),
        it.point(4.0, -13.0, ledge),
        it.point(5.4, -11.5, ledge),
        it.point(5.4, -2.0, 0.0),
        it.point(0.0, -2.0, 0.0),
    ];
    let keep = it.point(0.0, 41.0, RISES);
    let column = it.point(0.0, (SECOND_GAP.0 + SECOND_GAP.1) / 2.0, 0.0);
    (it.great.way, it.great.hidden, it.great.keep) = (way, hidden, keep);
    it.great.drafts = vec![Draft { at: vec3(column.x, CLOUD_LEVEL - 2.0, column.z), radius: COLUMN, top: deck_at + COLUMN_TOP }];
}

/// Paper cranes over the first deck, bells with their gusts on the broken pier. The last deck is
/// the ram's alone.
fn posts(great: &Great, rng: &mut Rng) -> Vec<Vec<Post>> {
    let s = side(great.seed);
    let mut at = |u: f32, v: f32, who| (vec2(u * s, v) + vec2(rng.range(-0.3, 0.3), rng.range(-0.3, 0.3)), Some(who));
    vec![
        vec![at(-1.5, -36.0, Dweller::Crane), at(1.5, -33.0, Dweller::Crane)],
        vec![at(-1.5, -11.0, Dweller::Bell), at(1.5, -8.0, Dweller::Bell)],
        vec![at(0.0, -2.0, Dweller::Crane)],
    ]
}

fn spot(great: &Great, what: &str) -> Option<(Vec3, Vec3)> {
    let s = side(great.seed);
    let level = |v: f32| if v >= SECOND_GAP.1 { RISES } else { 0.0 };
    let at = |u: f32, v: f32, down: f32| {
        let p = great.world(vec2(u * s, v));
        vec3(p.x, great.at.y + level(v) - down, p.y)
    };
    Some(match what {
        "gate" => (at(1.0, DECK - 3.0, 0.0), at(0.0, FIRST_GAP.0, 0.0)),
        "night" => (at(1.0, -44.0, 0.0), at(0.0, FIRST_GAP.0, 0.0)),
        "gap" => (at(1.5, FIRST_GAP.0 - 1.0, 0.0), at(-6.0, -14.0, 0.0)),
        "pier" => (at(1.5, FIRST_GAP.1 + 1.0, 0.0), at(0.0, -5.0, 0.0)),
        // From just beside the deck, so that whoever keeps the pier does not stand in the way.
        "column" => (at(1.0, SECOND_GAP.0 - 0.8, 0.0), at(-12.0, 16.0, 0.0)),
        "keeper" => (at(1.0, SECOND_GAP.1 + 1.5, 0.0), great.keep),
        // In reach of the post, so that its words show.
        "post" => (at(POST.0 + 1.3, POST.1 + 0.8, 0.0), at(POST.0 - 1.0, POST.1 - 3.0, 0.0)),
        "rope" => (at(1.2, SECOND_GAP.0 - 2.5, 0.0), at(0.0, 26.0, 0.0)),
        // From beside, out over the clouds.
        "under" => (at(3.4, -23.5, UNDER), at(-12.0, -14.0, UNDER)),
        "side" => (at(-12.0, -8.0, 0.0), at(20.0, 8.0, 0.0)),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::places::GreatKind;
    use crate::site::Site;
    use crate::terrain::HOME;

    /// The first region of the windy isles from the start, for each of so many worlds.
    fn regions(seeds: i32) -> impl Iterator<Item = (Terrain, RegionId)> {
        (0..seeds).filter_map(|seed| {
            let terrain = Terrain { seed };
            let mut ids: Vec<RegionId> = (-4..=4)
                .flat_map(|x| (-4..=4).map(move |y| RegionId::new(x, y)))
                .filter(|id| *id != HOME && *id != terrain.first_tree() && terrain.character(*id) == Some(Character::WindyIsles))
                .collect();
            ids.sort_by_key(|id| (id.abs().max_element(), id.x, id.y));
            ids.first().map(|id| (terrain, *id))
        })
    }

    #[test]
    fn the_bridges_are_found_over_the_void_and_nothing_of_what_was_there_moves() {
        let (mut all, mut placed) = (0, 0);
        for (terrain, id) in regions(100) {
            all += 1;
            let Some(great) = terrain.great(id) else { continue };
            assert_eq!(great.kind, GreatKind::Bridge);
            placed += 1;
            let site = Site::new(terrain, id);
            let old = &site.lairs[..great.garrison.start];
            let others = site.chests.iter().map(|(at, _)| *at).chain(old.iter().map(|(_, at)| *at)).chain(site.finds.iter().map(|find| find.at)).chain([site.spawn, site.rest]);
            for at in others {
                assert!(!great.crowds(at.xz(), 1.0), "seed {}, {id}: the bridge stands on what was there at {at}", terrain.seed);
            }
            assert_eq!(great.garrison.len(), 5, "seed {}, {id}", terrain.seed);
            // Under both gaps and under the last deck there is nothing to land on.
            for v in [-23.0, 16.0, 40.0] {
                let p = great.world(vec2(0.0, v));
                assert!(terrain.surface(p.x, p.y) < CLOUD_LEVEL - 3.0, "seed {}, {id}: ground under {v}", terrain.seed);
            }
            assert!(great.drafts.len() == 1 && site.drafts.contains(&great.drafts[0]), "seed {}, {id}", terrain.seed);
        }
        println!("{placed} of {all} windy isles regions have a bridge");
        assert!(placed * 100 >= all * 60, "only {placed} of {all}");
    }
}
