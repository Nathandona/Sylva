//! The sunken temple of the land of lakes: a garden of stone on a plinth, with two roofless halls
//! half under water. The water of each hall stands low or high, lily pads float on it, and a
//! stone wheel turns one into the other. What the pads do is a rule of the game (`sylva_sim`); this
//! module says where everything is.
//!
//! In its frame `u` runs across and `v` from the way in to the back. Every height is over the bed
//! of the halls. The first hall teaches the wheel. In the second the prize is on a balcony behind a
//! wall whose round gate is under water when the water is high.

use crate::character::Character;
use crate::kit::Builder;
use crate::noise::{Rng, hash};
use crate::places::{Design, Great, Post, Stuff};
use crate::terrain::Terrain;
use crate::voxel::Mat;
use glam::{Vec2, Vec3, vec2, vec3};

pub(crate) const DESIGN: Design = Design {
    character: Character::Lakes,
    name: "Sunken temple",
    short: "temple",
    says: ["Something rare lies beyond the water. The wheels raise it and lower it.", "What it kept has been found."],
    sign: ["..#####..", ".##...##.", "##.....##", "##.....##", "##.....##", ".##...##.", "..#####..", "ooooooooo", ".ooooooo."],
    inks: [Mat::Path, Mat::Water],
    clearing: 1.5,
    room,
    quarters: true,
    raise,
    posts,
    keeper: None,
    // Nobody climbs its walls.
    levels: &[],
    sheer: Some(UPPER + 0.1),
    drops: false,
    rugged: crate::places::RUGGED,
    crown: None,
    over: None,
    gaps: false,
    seen_from: 60.0,
    mouth: None,
    views: &[("temple-road", -0.1, 7.0), ("temple-gate", -0.12, 8.0), ("temple-first-low", -0.66, 8.0), ("temple-first-high", -0.66, 8.0), ("temple-second-low", -0.5, 9.0), ("temple-second-high", -0.5, 9.0), ("temple-trap", -0.5, 9.0), ("temple-gate-clear", -0.5, 9.0), ("temple-balcony", -0.7, 6.0), ("temple-high", -0.85, 52.0), ("temple-night", -0.45, 9.0)],
    spot,
};

/// The two levels of the water, and how far over it a pad is stood on.
pub const LOW: f32 = 1.0;
pub const HIGH: f32 = 3.5;
pub const PAD: f32 = 0.25;
/// The floor one comes in on is as high as a pad on high water, and the stone walks as low as one
/// on low water.
pub const UPPER: f32 = HIGH + PAD;
pub const WALKS: f32 = LOW + PAD;
/// Side of the square of water a pad takes.
pub const CELL: f32 = 4.0;
/// The walls are low enough for the eye to pass over them, and high enough not to be jumped. The
/// round gate at the way in is tall and its keystone has fallen, so that the eye passes through it,
/// and the door between the halls is wide and has no arch for the same reason.
const WALL: f32 = UPPER + 2.0;
/// The half width of the round gate under the water, and how high its sides stand before it turns.
const MOON: (f32, f32) = (2.0, 1.5);
const FRAME: f32 = UPPER + 3.25;
const GATE: f32 = UPPER + 5.0;

/// One hall: its water, where a pad can lie, and what turns the water. Another hall is only another
/// of these.
#[derive(Clone, Debug)]
pub struct Hall {
    /// The water, between two corners.
    pub min: Vec2,
    pub max: Vec2,
    /// The middle of each square a pad can lie on.
    pub cells: Vec<Vec2>,
    /// Squares a blow moves a pad between, both ways. The flag: through a gate that high water
    /// covers.
    pub links: Vec<(u8, u8, bool)>,
    /// Where the pad lies at the start.
    pub start: u8,
    /// The posts of its wheels.
    pub wheels: Vec<Vec2>,
    /// The floor to be reached, between two corners.
    pub goal: (Vec2, Vec2),
}

/// The ground the temple takes, before its stairs are known.
fn room(_: u32) -> (Vec2, Vec2) {
    (vec2(13.0, 17.0), vec2(13.0, 16.0))
}

/// The side the hidden way lies on: a temple or its mirror.
fn side(seed: u32) -> f32 {
    if hash(seed as i32, 7, 5) < 0.5 { -1.0 } else { 1.0 }
}

/// What only the temple is built with.
trait Sunken {
    fn water_gate(&mut self, middle: f32, v: (f32, f32), top: f32);
    fn moon_ring(&mut self, v: (f32, f32), foot: f32);
    fn colonnade(&mut self, way: f32);
}

impl Sunken for Builder<'_> {
    /// The round gate in the wall across the second hall: a half circle over its sides, `MOON.1`
    /// over the bed at `middle`, so that high water covers it to the crown. A ring of another
    /// stone follows it on both faces and stands out of the water, with a lamp at its top.
    fn water_gate(&mut self, middle: f32, v: (f32, f32), top: f32) {
        let (radius, spring) = MOON;
        let outer = radius + 1.25;
        for i in 0..26 {
            let u = (middle - outer + i as f32 * 0.25, middle - outer + (i + 1) as f32 * 0.25);
            // Short of the door of the walk.
            if u.0 >= 4.75 {
                break;
            }
            let off = (u.0 + u.1) / 2.0 - middle;
            let rise = |r: f32| (off.abs() < r).then(|| spring + (r * r - off * off).sqrt());
            let open = rise(radius);
            if let Some(open) = open {
                self.block(Stuff::Arch, u, v, open, top);
            }
            let Some(edge) = rise(outer) else { continue };
            let foot = open.unwrap_or(0.0);
            for face in [(v.0 - 0.25, v.0), (v.1, v.1 + 0.25)] {
                self.block(Stuff::Ring, u, face, foot, edge);
            }
        }
        let crown = spring + outer;
        for face in [(v.0 - 0.5, v.0), (v.1, v.1 + 0.5)] {
            self.block(Stuff::Lamp, (middle - 0.25, middle + 0.25), face, crown - 0.25, crown + 0.25);
        }
    }

    /// The great ring of stone that stands behind the balcony, seen from the road and from the
    /// halls: what one comes for waits in front of it.
    fn moon_ring(&mut self, v: (f32, f32), foot: f32) {
        let (inner, outer, middle) = (3.25, 4.5, UPPER + 4.5);
        for i in 0..36 {
            let u = (-outer + i as f32 * 0.25, -outer + (i + 1) as f32 * 0.25);
            let off = (u.0 + u.1) / 2.0;
            let half = |r: f32| if off.abs() < r { (r * r - off * off).sqrt() } else { 0.0 };
            let (out, within) = (half(outer), half(inner));
            if within == 0.0 {
                self.block(Stuff::Moon, u, v, (middle - out).max(foot), middle + out);
                continue;
            }
            self.block(Stuff::Moon, u, v, middle + within, middle + out);
            if middle - within > foot {
                self.block(Stuff::Moon, u, v, (middle - out).max(foot), middle - within);
            }
        }
    }

    /// Old pillars along each terrace, some broken, with what is left of the roof they carried.
    /// None is low enough to be a step up to a wall.
    fn colonnade(&mut self, way: f32) {
        const TALL: f32 = 4.5;
        let heights = [TALL, TALL, TALL, 0.25, TALL, 2.75];
        let at = [-12.5, -8.5, -4.75, 1.0, 5.0, 9.0];
        for (i, (v, tall)) in at.into_iter().zip(heights).enumerate() {
            // The two sides did not fall alike.
            let tall = if way > 0.0 { heights[(i + 2) % heights.len()] } else { tall };
            self.pillar((way * 9.0, v), UPPER, tall, TALL);
        }
        // A beam from one pillar to the next where both stand, and a slab of roof left on two.
        let lintel = (way * 9.0 - 0.45, way * 9.0 + 0.45);
        for (from, to) in if way > 0.0 { [(-4.75, 1.0), (5.0, 9.0)] } else { [(-12.5, -8.5), (-8.5, -4.75)] } {
            self.block(Stuff::Garden, lintel, (from, to), UPPER + TALL + 0.35, UPPER + TALL + 0.85);
        }
        let (from, to) = if way > 0.0 { (6.0, 8.5) } else { (-11.5, -9.0) };
        self.block(Stuff::Roof, (way * 6.25, way * 10.0), (from, to), UPPER + TALL + 0.85, UPPER + TALL + 1.15);
        self.block(Stuff::Roof, (way * 7.5, way * 10.0), (from + 0.5, to - 0.5), UPPER + TALL + 1.15, UPPER + TALL + 1.45);
    }
}

/// Puts up the blocks, over ground that runs from `low` to `high`.
fn raise(terrain: &Terrain, great: &mut Great) {
    let s = side(great.seed);
    // The bed of the halls lies at the highest ground, which `at` is: nothing is dug.
    let mut it = Builder::new(terrain, great, s);

    it.stands(Stuff::Court, (-13.0, 13.0), (-15.5, 14.0), 0.0);
    // The long walls of the halls, with a door to each terrace and the crack of the hidden way.
    for way in [-1.0, 1.0] {
        let u = (way * 6.0, way * 7.5);
        let doors: &[(f32, f32)] = if way > 0.0 { &[(-13.5, -11.75), (-3.0, -1.5)] } else { &[(-13.5, -11.75)] };
        it.wall(Stuff::Garden, false, u, (-15.5, 14.0), doors, Some(UPPER), WALL);
        // The terraces: a garden on each side, as high as the way in.
        it.stands(Stuff::Terrace, (way * 7.5, way * 13.0), (-15.5, 14.0), UPPER);
        for v in [-15.0, -7.0, 1.0, 13.0] {
            it.block(Stuff::Garden, (way * 12.25, way * 13.0), (v - 0.5, v + 0.5), UPPER, UPPER + 0.75);
        }
    }

    // The front wall and its round gate.
    it.stands(Stuff::Garden, (-6.0, -2.25), (-15.5, -14.0), WALL);
    it.stands(Stuff::Garden, (2.25, 6.0), (-15.5, -14.0), WALL);
    it.stands(Stuff::Garden, (-2.25, 2.25), (-15.5, -14.0), UPPER);
    for way in [-1.0, 1.0] {
        it.stands(Stuff::Garden, (way * 2.25, way * 3.25), (-15.5, -14.0), GATE + 0.5);
    }
    it.arch(0.0, (-15.5, -14.0), 2.25, GATE, GATE + 0.5, true);

    // Each hall: a floor to come in on, with steps down its left side to the stone at the water.
    for (from, edge) in [(-14.0, -11.0), (-4.0, -1.0)] {
        it.stands(Stuff::Garden, (-4.0, 6.0), (from, edge), UPPER);
        it.stands(Stuff::Garden, (-6.0, -4.0), (from, edge - 2.5), UPPER);
        for i in 0..5 {
            let v = edge - 2.5 + i as f32 * 0.5;
            it.stands(Stuff::Step, (-6.0, -4.0), (v, v + 0.5), UPPER - 0.5 * (i + 1) as f32);
        }
        it.stands(Stuff::Walk, (-6.0, 6.0), (edge, edge + 1.5), WALKS);
    }

    // Between the halls: the sill of the door, and the door.
    it.stands(Stuff::Garden, (-6.0, -3.25), (-5.5, -4.0), WALL);
    it.stands(Stuff::Garden, (3.25, 6.0), (-5.5, -4.0), WALL);
    it.stands(Stuff::Garden, (-3.25, 3.25), (-5.5, -4.0), UPPER);
    for way in [-1.0, 1.0] {
        it.stands(Stuff::Garden, (way * 3.25, way * 4.0), (-5.5, -4.0), FRAME);
    }

    // The second hall: a stone walk along each side, and the wall across its water with the round
    // gate on the far side of the middle from the steps.
    for way in [-1.0, 1.0] {
        it.stands(Stuff::Walk, (way * 4.0, way * 6.0), (0.5, 9.5), WALKS);
        // The door of the walk through the wall.
        it.block(Stuff::Arch, (way * 4.75, way * 6.0), (4.5, 5.5), WALKS + 2.0, WALL);
    }
    it.stands(Stuff::Garden, (-4.75, 0.0), (4.5, 5.5), WALL);
    it.stands(Stuff::Garden, (4.0, 4.75), (4.5, 5.5), WALL);
    it.water_gate(2.0, (4.5, 5.5), WALL);

    // The balcony, which juts over the water with nothing under it to climb, and the back wall.
    it.block(Stuff::Balcony, (-6.0, 6.0), (9.5, 12.5), UPPER - 0.5, UPPER);
    it.stands(Stuff::Garden, (-6.0, 6.0), (12.5, 14.0), WALL);

    it.moon_ring((13.0, 13.75), WALL);
    for way in [-1.0, 1.0] {
        it.colonnade(way);
        // Stone ribs hold the terraces, and creepers hang between them.
        for v in [-13.5, -9.5, -5.5, 2.5, 6.5, 10.5] {
            it.stands(Stuff::Garden, (way * 13.0, way * 13.5), (v - 0.5, v + 0.5), UPPER - 0.5);
        }
        let salt = it.great.seed as i32 + way as i32;
        it.creepers(false, (way * 13.0, way * 13.25), -15.0, -3.5, UPPER, salt);
        it.creepers(false, (way * 13.0, way * 13.25), 0.0, 13.5, UPPER, salt + 7);
        // And down the walls inside, well over the water lines.
        it.creepers(false, (way * 5.75, way * 6.0), -13.0, -6.0, WALL - 0.25, salt + 13);
        it.creepers(false, (way * 5.75, way * 6.0), 6.0, 9.0, WALL - 0.25, salt + 17);
        let salt = salt + 23;
        it.creepers(true, (-15.75, -15.5), if way > 0.0 { 4.0 } else { -12.0 }, if way > 0.0 { 12.0 } else { -4.0 }, UPPER, salt);
    }

    // The wheels, each to a side of where its pad lies, so that neither hides the other.
    let posts = [vec2(3.2, -9.9), vec2(-4.25, 0.1), vec2(0.0, 9.9)];
    for post in posts {
        it.round(Stuff::Post, (post.x, post.y), 0.35, 0.0, UPPER + 0.75);
    }

    // The garden: stone lanterns, and small round trees on the terraces.
    for u in [-3.5, 3.5] {
        let v = -16.75;
        let foot = it.ground(u, v);
        it.lantern((u, v), foot, 1.0, 1.75, [0.4, 0.3, 0.6]);
    }
    for at in [(-12.0, -11.0), (-12.0, 4.0), (12.0, -11.0), (12.0, 9.0)] {
        it.lantern(at, UPPER, 0.0, 1.25, [0.35, 0.25, 0.5]);
    }
    let trees = [(-10.25, -13.0), (-10.0, -2.0), (-10.5, 10.0), (10.5, -8.0), (10.0, 3.5), (10.25, 12.0)];
    for (i, at) in trees.into_iter().enumerate() {
        let tall = 2.5 + hash(it.great.seed as i32, i as i32, 11) * 1.5;
        it.tree(at, UPPER, tall);
    }

    // Up to the gate, and up the side to the crack. How long the stairs are depends on the ground,
    // and so does the room the temple takes.
    let front = it.descent(UPPER, -15.5, (-2.25, 2.25), false, -1.0);
    let flank = it.descent(UPPER, 13.0, (-3.25, -1.25), true, 1.0);
    // Cheeks of stone beside the great stair, with a lantern where it starts.
    for way in [-1.0, 1.0] {
        let u = (way * 2.25, way * 3.0);
        let mut at = -15.5;
        for i in 0.. {
            if at <= front {
                break;
            }
            let top = UPPER - 0.5 * (2 * (i / 2)) as f32;
            it.stands(Stuff::Garden, u, (at - 1.0, at), top + 0.25);
            at -= 1.0;
        }
        let foot = it.ground(way * 2.6, front - 0.5);
        it.block(Stuff::Garden, u, (front - 1.0, front), foot - 1.0, foot + 1.75);
        it.block(Stuff::Lamp, (way * 2.35, way * 2.9), (front - 0.85, front - 0.15), foot + 1.75, foot + 2.25);
        it.block(Stuff::Garden, (way * 2.15, way * 3.1), (front - 1.1, front + 0.1), foot + 2.25, foot + 2.5);
    }
    it.great.half = it.great.blocks.iter().fold(vec2(13.0, 17.0), |half, block| half.max(block.min.abs()).max(block.max.abs()));

    let way = vec![it.outside(0.0, front - 1.5), it.point(0.0, -14.75, UPPER), it.point(0.0, -12.5, UPPER)];
    let hidden = vec![it.outside(flank + 1.5, -2.25), it.point(12.0, -2.25, UPPER), it.point(6.75, -2.25, UPPER), it.point(2.0, -2.25, UPPER)];
    let keep = it.point(0.0, 11.0, UPPER);

    // The squares of the water are mirrored with the rest.
    let at = |u: f32, v: f32| vec2(s * u, v);
    let rect = |u: (f32, f32), v: (f32, f32)| (at(u.0, v.0).min(at(u.1, v.1)), at(u.0, v.0).max(at(u.1, v.1)));
    let (min, max) = rect((-6.0, 6.0), (-13.5, -5.5));
    let first = Hall {
        min,
        max,
        cells: vec![at(-4.0, -7.5), at(0.0, -7.5), at(4.0, -7.5)],
        links: vec![(0, 1, false), (1, 2, false)],
        start: 1,
        wheels: vec![at(posts[0].x, posts[0].y)],
        goal: rect((-4.0, 6.0), (-4.0, -1.0)),
    };
    let (min, max) = rect((-6.0, 6.0), (-3.5, 12.5));
    let second = Hall {
        min,
        max,
        cells: vec![at(-2.0, 2.5), at(2.0, 2.5), at(-2.0, 7.5), at(2.0, 7.5)],
        links: vec![(0, 1, false), (2, 3, false), (1, 3, true)],
        start: 0,
        wheels: vec![at(posts[1].x, posts[1].y), at(posts[2].x, posts[2].y)],
        goal: rect((-6.0, 6.0), (9.6, 12.5)),
    };
    (it.great.way, it.great.hidden, it.great.keep) = (way, hidden, keep);
    it.great.halls = vec![first, second];
}

/// Where the enemies of the temple stand, few and all outside: before the gate and on a terrace.
fn posts(great: &Great, _: &mut Rng) -> Vec<Vec<Post>> {
    let s = side(great.seed);
    [[vec2(-s * 4.0, -19.5), vec2(s * 4.5, -20.0)], [vec2(-s * 10.0, -6.0), vec2(-s * 10.0, 7.0)]].map(|band| band.map(|at| (at, None)).to_vec()).to_vec()
}

/// What one sees of it from where one stands on the way through, for `--capture`: most of it from
/// inside, on a floor the water never reaches.
fn spot(great: &Great, what: &str) -> Option<(Vec3, Vec3)> {
    let on = |u: f32, v: f32| {
        let p = great.world(vec2(u, v));
        vec3(p.x, great.at.y + UPPER, p.y)
    };
    Some(match what {
        "first-low" | "first-high" | "night" => (on(0.0, -12.0), on(0.0, -5.0)),
        "second-low" | "second-high" => (on(0.0, -2.0), on(0.0, 5.0)),
        "trap" => (on(1.0, -2.0), on(-1.0, 5.0)),
        "gate-clear" => (on(-1.0, -2.0), on(1.0, 5.0)),
        "balcony" => (great.keep, on(0.0, 0.0)),
        _ => return None,
    })
}
