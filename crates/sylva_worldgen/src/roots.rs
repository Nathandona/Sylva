//! The rooms of the Roots, under the First Tree. A room is a pure function of the number of its run
//! and of its depth. They lie together on a patch of the world far from everything, so that nothing
//! of the land is ever seen from them, or met: `World` answers from the room that is laid there.
//!
//! All places here are told from the middle of the room, and heights from its floor. `z` grows
//! towards the way in, so a room is crossed towards `-z`.

use crate::drafts::Draft;
use crate::laws::Laws;
use crate::noise::{Rng, hash, smoothstep};
use crate::woods::Solid;
use glam::{Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

/// Where the middle of every room lies in the world, and the height of its floor. Sixteen
/// kilometres away nobody walks, and numbers are still fine to a millimetre.
pub const ORIGIN: Vec2 = Vec2::new(-16384.0, 16384.0);
pub const BASE: f32 = 64.0;
/// How far from the middle that patch reaches: nothing of the land is built or stands there.
pub const REACH: f32 = 160.0;
/// How high a wall is, and how deep a chasm, compared to the floor.
pub const WALL: f32 = 9.0;
pub const PIT: f32 = -14.0;
/// How deep the water of a flooded hall is, and how high each ledge of a shaft stands over the last.
pub const WATER: f32 = -0.45;
pub const LEDGE: f32 = 1.0;
/// Every fifth room is that of a guardian.
pub const GUARDIAN_EVERY: u32 = 5;

/// Whether a point of the world lies on the patch of the rooms.
pub fn within(p: Vec2) -> bool {
    (p - ORIGIN).abs().max_element() < REACH
}

/// A place of a room in the world, at this height above its floor.
pub fn at(local: Vec2, high: f32) -> Vec3 {
    vec3(ORIGIN.x + local.x, BASE + high, ORIGIN.y + local.y)
}

/// The shapes of rooms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    /// A round den with a mound in its middle, among clutches of pale eggs.
    Nest,
    /// A hall under still water, with islands of root.
    Flood,
    /// A tall round shaft whose ledges climb around it.
    Shaft,
    /// Two shores and the bridges of root between them, over a chasm.
    Bridge,
    /// Islands over the dark, crossed on the glider with the air that rises between them.
    Hollow,
    /// The round hall of a guardian, with its pillars.
    Hall,
}

impl Shape {
    pub const ALL: [Shape; 6] = [Shape::Nest, Shape::Flood, Shape::Shaft, Shape::Bridge, Shape::Hollow, Shape::Hall];
    /// Those of rooms without a guardian.
    const USUAL: [Shape; 5] = [Shape::Nest, Shape::Flood, Shape::Shaft, Shape::Bridge, Shape::Hollow];

    /// The shape of the room of a run at a depth, never that of the room before it. The first is
    /// always one without a chasm, to set out from.
    pub fn of(number: u32, depth: u32) -> Shape {
        if depth.is_multiple_of(GUARDIAN_EVERY) && depth > 0 {
            return Shape::Hall;
        }
        let mut last = None;
        let mut shape = Shape::Nest;
        for deep in 1..=depth.max(1) {
            if deep.is_multiple_of(GUARDIAN_EVERY) {
                continue;
            }
            let open: Vec<Shape> = Self::USUAL.into_iter().filter(|shape| Some(*shape) != last && (deep > 1 || matches!(shape, Shape::Nest | Shape::Flood))).collect();
            shape = open[(hash(number as i32, deep as i32, 401) * open.len() as f32) as usize % open.len()];
            last = Some(shape);
        }
        shape
    }
}

/// A round piece of floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Disc {
    pub at: Vec2,
    pub radius: f32,
    pub high: f32,
}

/// One room.
#[derive(Clone, Debug)]
pub struct Room {
    pub shape: Shape,
    /// What its rough edges and its dressing are drawn from.
    pub salt: u32,
    /// Islands, mounds and shores.
    pub discs: Vec<Disc>,
    /// The middle of each bridge of roots, from the near shore to the far one.
    pub bridges: Vec<Vec<Vec2>>,
    /// What stands and cannot be walked through, told as in the world.
    pub solids: Vec<Solid>,
    /// Where the air rises, told as in the world.
    pub drafts: Vec<Draft>,
    /// What holds in this room, as in a far land. The rules say which.
    pub laws: Laws,
}

/// Half the width of a bridge.
const PLANK: f32 = 1.5;
const NEST: f32 = 15.0;
const HALL: f32 = 17.0;
const SHAFT: f32 = 13.0;
const HOLLOW: f32 = 19.0;
/// Half the sides of the flooded hall and of the hall of bridges.
const FLOOD: Vec2 = Vec2::new(11.0, 16.0);
const CHASM: Vec2 = Vec2::new(12.0, 19.0);
/// Radius of the heart of a shaft, inside its ledges, and how many ledges there are.
const PLATEAU: f32 = 5.0;
const LEDGES: i32 = 8;

impl Room {
    pub fn new(number: u32, depth: u32) -> Room {
        Room::shaped(Shape::of(number, depth), number.wrapping_mul(2_654_435_761).wrapping_add(depth.wrapping_mul(7919)))
    }

    pub fn shaped(shape: Shape, salt: u32) -> Room {
        let mut rng = Rng::new(salt);
        let mut room = Room { shape, salt, discs: Vec::new(), bridges: Vec::new(), solids: Vec::new(), drafts: Vec::new(), laws: Laws::default() };
        let disc = |x: f32, z: f32, radius: f32, high: f32| Disc { at: vec2(x, z), radius, high };
        let solid = |p: Vec2, radius: f32| Solid::round(p + ORIGIN, radius);
        match shape {
            Shape::Nest => {
                room.discs = vec![disc(0.0, 0.0, 5.0, 0.5), disc(0.0, 0.0, 3.0, 1.0)];
                let turn = rng.angle();
                for i in 0..5 {
                    let angle = turn + i as f32 / 5.0 * TAU + rng.range(-0.3, 0.3);
                    let p = Vec2::from_angle(angle) * rng.range(8.5, 11.5);
                    // Never in the way in.
                    if p.distance(room.entry()) > 4.0 {
                        room.solids.push(solid(p, rng.range(0.8, 1.2)));
                    }
                }
            }
            Shape::Flood => {
                room.discs = vec![disc(0.0, 13.0, 3.6, 0.0), disc(0.0, -12.0, 3.6, 0.0)];
                let side = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
                for (i, z) in [7.0, 1.0, -5.0].into_iter().enumerate() {
                    let x = side * if i % 2 == 0 { 1.0 } else { -1.0 } * rng.range(3.0, 6.0);
                    room.discs.push(disc(x, z + rng.range(-1.0, 1.0), rng.range(2.2, 3.2), 0.0));
                }
                room.discs.push(disc(-side * 7.0, 8.0, 2.0, 0.0));
                for z in [4.0, -8.0] {
                    room.solids.push(solid(vec2(-side * rng.range(5.0, 8.0), z), 0.9));
                }
            }
            Shape::Shaft => {}
            Shape::Bridge => {
                room.discs = vec![disc(0.0, 0.0, 4.2, 0.0)];
                let off = rng.range(2.5, 5.0);
                for side in [-1.0f32, 1.0] {
                    let mid = side * off;
                    let sway = rng.range(-1.5, 1.5);
                    room.bridges.push(vec![vec2(mid, 13.0), vec2(mid + sway, 7.0), vec2(side * 2.0, 2.0), vec2(side * 2.0, -2.0), vec2(mid - sway, -7.0), vec2(mid, -13.0)]);
                }
            }
            Shape::Hollow => {
                let side = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
                room.discs = vec![disc(0.0, 14.0, 4.6, 0.0), disc(-side * 6.0, 3.5, 3.8, 0.0), disc(side * 5.5, -5.0, 3.8, 0.0), disc(0.0, -14.5, 4.6, 1.0)];
                for pair in room.discs.windows(2) {
                    let (a, b) = (pair[0], pair[1]);
                    let way = (b.at - a.at).normalize();
                    let middle = (a.at + way * a.radius + b.at - way * b.radius) / 2.0;
                    let foot = at(middle, -5.0);
                    room.drafts.push(Draft { at: foot, radius: 2.6, top: BASE + 4.5 });
                }
            }
            Shape::Hall => {
                let turn = rng.angle();
                for i in 0..6 {
                    let p = Vec2::from_angle(turn + i as f32 / 6.0 * TAU) * 10.5;
                    if p.distance(room.entry()) > 4.5 {
                        room.solids.push(solid(p, 1.2));
                    }
                }
            }
        }
        room
    }

    /// Half the sides of the box the room fits in.
    pub fn half(&self) -> Vec2 {
        match self.shape {
            Shape::Nest => Vec2::splat(NEST),
            Shape::Hall => Vec2::splat(HALL),
            Shape::Shaft => Vec2::splat(SHAFT),
            Shape::Hollow => Vec2::splat(HOLLOW),
            Shape::Flood => FLOOD,
            Shape::Bridge => CHASM,
        }
    }

    /// Whether a point is inside its walls.
    pub fn inside(&self, p: Vec2) -> bool {
        match self.shape {
            Shape::Nest | Shape::Hall | Shape::Shaft | Shape::Hollow => p.length() < self.half().x,
            Shape::Flood | Shape::Bridge => {
                // Rounded corners, and walls that are never quite straight.
                let half = self.half() - Vec2::splat(3.0);
                let out = (p.abs() - half).max(Vec2::ZERO);
                out.length() < 3.0
            }
        }
    }

    /// The height of the floor at a point, compared to the floor of the room. Outside is wall.
    pub fn floor(&self, p: Vec2) -> f32 {
        if !self.inside(p) {
            return WALL;
        }
        let disc = self.discs.iter().filter(|disc| p.distance(disc.at) < disc.radius).map(|disc| disc.high).reduce(f32::max);
        match self.shape {
            Shape::Nest | Shape::Hall => disc.unwrap_or(0.0),
            Shape::Flood => disc.unwrap_or(WATER),
            Shape::Shaft => {
                if p.length() < PLATEAU {
                    return 0.0;
                }
                self.ledge(p)
            }
            Shape::Bridge => {
                if p.y.abs() > 12.0 {
                    return 0.0;
                }
                let bridged = self.bridges.iter().any(|bridge| bridge.windows(2).any(|pair| from_segment(p, pair[0], pair[1]) < PLANK));
                disc.unwrap_or(if bridged { 0.0 } else { PIT })
            }
            Shape::Hollow => disc.unwrap_or(PIT),
        }
    }

    /// The ledge of a shaft under a point: they climb one after the other around it, from the way in
    /// (+z) to the last, which is the widest.
    fn ledge(&self, p: Vec2) -> f32 {
        let turn = (p.x.atan2(p.y) / TAU).rem_euclid(1.0);
        // The first is the floor at the way in, on both sides of it.
        let step = ((turn * LEDGES as f32 + 0.5).floor() as i32).rem_euclid(LEDGES);
        step.min(LEDGES - 2) as f32 * LEDGE
    }

    /// Where heroes set out, and the way they look.
    pub fn entry(&self) -> Vec2 {
        match self.shape {
            Shape::Nest => vec2(0.0, NEST - 3.0),
            Shape::Flood => vec2(0.0, 13.0),
            Shape::Shaft => vec2(0.0, SHAFT - 3.0),
            Shape::Bridge => vec2(0.0, 16.0),
            Shape::Hollow => vec2(0.0, 15.0),
            Shape::Hall => vec2(0.0, HALL - 3.5),
        }
    }

    /// The far end, which some rooms ask to reach.
    pub fn goal(&self) -> Vec2 {
        match self.shape {
            Shape::Nest => vec2(0.0, 0.0),
            Shape::Flood => vec2(0.0, -12.0),
            // On the last ledge.
            Shape::Shaft => ledge_middle(LEDGES - 2),
            Shape::Bridge => vec2(0.0, -15.5),
            Shape::Hollow => vec2(0.0, -15.0),
            Shape::Hall => vec2(0.0, -6.0),
        }
    }

    /// The way from where one sets out to the far end, as points to walk through. For the bots, and
    /// for whoever wants to be shown.
    pub fn path(&self) -> Vec<Vec2> {
        match self.shape {
            Shape::Shaft => (0..LEDGES - 1).map(ledge_middle).collect(),
            Shape::Bridge => {
                let mut way = vec![self.entry()];
                way.extend(self.bridges.first().into_iter().flatten().copied());
                way.push(self.goal());
                way
            }
            Shape::Hollow => self.discs.iter().map(|disc| disc.at).collect(),
            _ => vec![self.entry(), self.goal()],
        }
    }

    /// Places to stand on, well inside and away from the way in, for whoever waits there. The same
    /// salt gives the same ones in the same order.
    pub fn places(&self, salt: u32, many: usize) -> Vec<Vec2> {
        let mut rng = Rng::new(self.salt ^ salt.wrapping_mul(40_503).wrapping_add(17));
        let half = self.half();
        let level = |p: Vec2| {
            let here = self.floor(p);
            here > WATER - 0.1 && here < WALL - 1.0 && [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().all(|way| (self.floor(p + way * 0.9) - here).abs() < 0.6)
        };
        let clear = |p: Vec2| self.solids.iter().all(|solid| !solid.touches(p + ORIGIN, 1.0));
        let mut found: Vec<Vec2> = Vec::new();
        for i in 0..4000 {
            if found.len() == many {
                break;
            }
            let p = vec2(rng.range(-half.x, half.x), rng.range(-half.y, half.y));
            // Closer together when room runs out.
            let apart = if i < 1500 { 3.0 } else if i < 3000 { 1.6 } else { 0.8 };
            if level(p) && clear(p) && p.distance(self.entry()) > 8.0 && found.iter().all(|other| other.distance(p) > apart) {
                found.push(p);
            }
        }
        while found.len() < many {
            found.push(self.goal());
        }
        found
    }

    /// How dim the light of its walls is at a place, 0 to 1: for who draws them.
    pub fn roughness(&self, p: Vec2) -> f32 {
        smoothstep(0.0, 1.0, hash((p.x * 1.7) as i32, self.salt as i32 & 0xffff, (p.y * 1.7) as i32))
    }
}

/// The middle of a ledge of a shaft.
fn ledge_middle(step: i32) -> Vec2 {
    let angle = step as f32 / LEDGES as f32 * TAU;
    vec2(angle.sin(), angle.cos()) * (PLATEAU + SHAFT) * 0.53
}

fn from_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let along = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    p.distance(a.lerp(b, along))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_number_gives_the_same_rooms() {
        for number in [1, 7, 4242] {
            for depth in 1..30 {
                let (a, b) = (Room::new(number, depth), Room::new(number, depth));
                assert_eq!((a.shape, &a.discs, &a.bridges), (b.shape, &b.discs, &b.bridges));
                assert_eq!(a.places(3, 6), b.places(3, 6));
                assert_eq!(a.shape == Shape::Hall, depth % GUARDIAN_EVERY == 0);
                assert!(depth < 2 || depth % 5 == 0 || depth % 5 == 1 || a.shape != Shape::of(number, depth - 1));
            }
        }
        let shapes: std::collections::HashSet<Shape> = (1..40).map(|depth| Shape::of(9, depth)).collect();
        assert_eq!(shapes.len(), Shape::ALL.len());
    }

    /// Where one sets out and where one has to go are floor, and every place is one to stand on.
    #[test]
    fn every_room_has_ground_where_it_is_needed() {
        for shape in Shape::ALL {
            for salt in 0..40 {
                let room = Room::shaped(shape, salt);
                for p in [room.entry(), room.goal()] {
                    assert!(room.floor(p) > WATER - 0.1 && room.floor(p) < WALL - 2.0, "{shape:?} {salt}: {p} at {}", room.floor(p));
                }
                for p in room.places(1, 8) {
                    assert!(room.floor(p) < WALL - 1.0 && room.floor(p) > PIT + 1.0, "{shape:?} {salt}: {p}");
                }
                assert_eq!(room.floor(vec2(40.0, 40.0)), WALL);
                // On the patch of the rooms, and nowhere else.
                assert!(within(at(room.half(), 0.0).truncate_y()));
            }
        }
    }

    /// A shaft is climbed one jump at a time, and a bridge is walked from shore to shore.
    #[test]
    fn a_shaft_climbs_and_a_bridge_holds() {
        for salt in 0..20 {
            let shaft = Room::shaped(Shape::Shaft, salt);
            let way = shaft.path();
            let mut feet = 0.0;
            for pair in way.windows(2) {
                for i in 0..=40 {
                    let here = shaft.floor(pair[0].lerp(pair[1], i as f32 / 40.0));
                    assert!(here - feet <= LEDGE + 0.01, "{salt}: {feet} to {here}");
                    feet = here;
                }
            }
            assert!(feet > 5.0);
            let bridge = Room::shaped(Shape::Bridge, salt);
            for pair in bridge.path().windows(2) {
                for i in 0..=60 {
                    let p = pair[0].lerp(pair[1], i as f32 / 60.0);
                    assert_eq!(bridge.floor(p), 0.0, "{salt}: a hole at {p}");
                }
            }
        }
    }

    trait Flat {
        fn truncate_y(self) -> Vec2;
    }

    impl Flat for Vec3 {
        fn truncate_y(self) -> Vec2 {
            vec2(self.x, self.z)
        }
    }
}
