//! How spells look: what each leaves in the world, the marks it puts on enemies, and the bursts of
//! reactions, perfect dodges and shots sent back. The rules are in `spell.rs` of the simulation.
//!
//! Everything that stays is made of pieces that live as long as what they show: they arrive fast
//! and a little too far, say on the ground how wide they reach, and leave by sinking or closing.

use crate::{
    camera::Orbit,
    effects::{Chip, Chips, ring, shades, streak},
    hero::Hero,
    hud::above,
    look::Ink,
    magic::{self, Shines},
    meshing::mesh_of,
    seeds::seed_shape,
    shatter::Crumbs,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{PI, TAU};
use sylva_sim::{
    Body, Place, Player, SimSystems,
    arms::{Seed, Seeds},
    fight::{Fighter, Side, Vitals},
    foe::Foe,
    gale::BLADE_HALF,
    spells::{cinders::CINDER, double::Double, meteor::METEOR, updraft::UPDRAFT_HIGH},
    spell::{Dodged, FIRE, FAN_HALF, Field, GUST, Kind, LOTUS, Reacted, Reaction, Returned, SPLINTERED, STUCK, Spelled, WHIRL},
};
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel, noise::hash};

pub struct SpellsPlugin;

impl Plugin for SpellsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, carve)
            .add_systems(Update, (appear, mark, cast_off, react, dodged, returned, statues).after(SimSystems))
            .add_systems(PostUpdate, (animate, glow).before(TransformSystems::Propagate));
    }
}

/// Seconds a piece takes to arrive, and to leave.
const ARRIVES: f32 = 0.22;
const LEAVES: f32 = 0.35;
/// How high the fire seed starts to fall.
const FALLS_FROM: f32 = 4.2;

#[derive(Resource)]
struct Shapes {
    arches: Vec<Handle<Mesh>>,
    petal: Handle<Mesh>,
    /// Strokes of wind, from the narrowest, then the same on fire.
    wind: [Vec<Handle<Mesh>>; 2],
    leaves: Vec<Handle<Mesh>>,
    coil: Handle<Mesh>,
    seed: Handle<Mesh>,
    stuck: Handle<Mesh>,
    rock: Handle<Mesh>,
    statue: Handle<Mesh>,
}

fn one(model: VoxelModel, pivot: Vec3, voxel: f32) -> Assembly {
    let mut out = Assembly::default();
    out.push(Part::new(model, pivot, Vec3::ZERO, Quat::IDENTITY, voxel));
    out
}

/// A thorny stem that leaves the ground and dives back into it. Crossing others, it makes a wall.
fn arch(salt: i32) -> Assembly {
    let (long, high) = (20, 12);
    let mut model = VoxelModel::new(long, high + 3, 9);
    let mut put = |p: IVec3, mat: Mat| {
        if p.cmpge(IVec3::ZERO).all() && p.cmplt(IVec3::new(long, high + 3, 9)).all() {
            model.set(p, mat);
        }
    };
    for i in 0..=80 {
        let u = i as f32 / 80.0;
        let lean = (u * 7.0 + salt as f32).sin() * 1.8;
        let top = high as f32 - 1.0 - 2.0 * hash(salt, 1, 3);
        let at = Vec3::new(1.0 + u * (long - 3) as f32, (u * PI).sin() * top + (u * 19.0).sin() * 0.6, 4.0 + lean);
        let p = at.round().as_ivec3();
        let mat = if hash(i / 6, salt, 5) > 0.7 { Mat::Earth } else { Mat::Bark };
        for dot in [IVec3::ZERO, IVec3::X, IVec3::Y, IVec3::Z] {
            put(p + dot, mat);
        }
        if i % 8 == 4 {
            // A thorn, and it shines: what hurts says so.
            let out = [IVec3::Y, IVec3::Z, IVec3::NEG_Z, IVec3::X][(hash(i, salt, 7) * 4.0) as usize % 4];
            put(p + out * 2, Mat::Sprout);
            put(p + out * 3, Mat::Sprout);
        }
        if i == 26 {
            for k in 0..9 {
                let leaf = IVec3::new(k % 3 - 1, k / 3 % 2, k / 3 - 1);
                put(p + leaf + IVec3::Y, if k % 4 == 0 { Mat::LeafMid } else { Mat::LeafDark });
            }
        }
    }
    one(model, Vec3::new(long as f32 / 2.0, 0.0, 4.5), 0.075)
}

/// A petal of a great lotus, lying from its root towards +z, cupped and with its tip raised.
fn petal() -> Assembly {
    let model = VoxelModel::from_fn(IVec3::new(11, 7, 18), |p| {
        let along = p.z as f32 / 17.0;
        let wide = (along.powf(0.75) * PI).sin().max(0.08) * 5.2;
        let side = (p.x as f32 - 5.0).abs();
        let cup = (side / 5.0).powi(2) * 2.0 + along.powi(3) * 4.0;
        (side < wide && (p.y as f32 - cup).abs() < 0.75).then(|| match () {
            _ if along < 0.18 => Mat::Sprout,
            _ if side > wide - 1.3 || along > 0.85 => Mat::Flower,
            _ if side < 0.5 => Mat::Glow,
            _ => Mat::Petal,
        })
    });
    one(model, Vec3::new(5.5, 0.0, 0.0), 0.062)
}

/// A third of a circle of wind, thick and bright at its head, a thread at its tail.
fn stroke(radius: f32, burning: bool) -> Assembly {
    const VOXEL: f32 = 0.075;
    let r = radius / VOXEL;
    let half = r as i32 + 3;
    let model = VoxelModel::from_fn(IVec3::new(half * 2 + 1, 2, half * 2 + 1), |p| {
        let at = Vec2::new((p.x - half) as f32, (p.z - half) as f32);
        let turn = at.y.atan2(at.x).rem_euclid(TAU);
        let along = turn / 2.2;
        let wide = 0.45 + 1.5 * along * along;
        (along < 1.0 && (at.length() - r).abs() < wide && (p.y == 0 || along > 0.6)).then(|| match () {
            _ if along > 0.82 => Mat::Flower,
            _ if !burning => Mat::Gale,
            _ if along > 0.4 => Mat::Glow,
            _ => Mat::Flame,
        })
    });
    one(model, Vec3::new(half as f32 + 0.5, 1.0, half as f32 + 0.5), VOXEL)
}

fn leaf(mat: Mat) -> Assembly {
    let model = VoxelModel::from_fn(IVec3::new(5, 1, 3), |p| ((p.x - 2).abs() + (p.z - 1).abs() * 2 <= 2).then_some(mat));
    one(model, Vec3::new(2.5, 0.5, 1.5), 0.085)
}

/// A thorny vine wound round whoever bleeds.
fn coil() -> Assembly {
    let model = VoxelModel::from_fn(IVec3::new(17, 11, 17), |p| {
        let at = Vec2::new((p.x - 8) as f32, (p.z - 8) as f32);
        let turn = at.y.atan2(at.x);
        let y = p.y as f32;
        let ring = at.length();
        // Two turns that cross.
        let height = |way: f32| 4.0 + (turn * way).sin() * 3.0;
        let on = (ring - 6.0).abs() < 0.8 && ((y - height(1.0)).abs() < 0.8 || (y - height(-2.0) - 2.0).abs() < 0.8);
        let thorn = (ring - 7.4).abs() < 0.7 && (y - height(1.0)).abs() < 0.6 && (turn * 4.0).sin() > 0.86;
        if thorn { Some(Mat::Sprout) } else { on.then_some(if hash(p.x, p.y, p.z) > 0.7 { Mat::LeafDark } else { Mat::BarkDark }) }
    });
    one(model, Vec3::new(8.5, 0.0, 8.5), 0.065)
}

/// The rock of a meteor: dark, with fire in its cracks.
fn rock() -> Assembly {
    let model = VoxelModel::from_fn(IVec3::splat(15), |p| {
        let at = (p - IVec3::splat(7)).as_vec3();
        let rough = hash(p.x / 3, p.y / 3, p.z / 3) * 1.8;
        (at.length() < 6.0 + rough).then(|| match () {
            _ if hash(p.x + 2 * p.y, p.z, p.y / 2) > 0.86 => Mat::Glow,
            _ if at.y < -3.0 => Mat::Flame,
            _ => Mat::BarkDark,
        })
    });
    one(model, Vec3::splat(7.5), 0.16)
}

/// The wanderer in ice, as a double is: the hat and its sapling, the scarf, the cloak and the staff.
fn statue() -> Assembly {
    let model = VoxelModel::from_fn(IVec3::new(29, 52, 23), |p| {
        let (x, y, z) = (p.x as f32 - 14.0, p.y as f32, p.z as f32 - 11.0);
        let round = Vec2::new(x, z).length();
        let ice = Some(match hash((p.x + p.y) / 4, (p.z + p.y / 2) / 3, 5) {
            dice if dice > 0.82 => Mat::Flower,
            dice if dice > 0.55 => Mat::Cloud,
            _ => Mat::Ice,
        });
        match () {
            // A block of ice round the feet.
            _ if y < 3.0 => (x.abs() < 8.0 - y && z.abs() < 7.0 - y).then_some(Mat::Ice),
            // Legs.
            _ if y < 16.0 => ((x.abs() - 3.0).abs() < 2.0 && z.abs() < 2.0).then_some(Mat::Ice),
            // Body, broader at the shoulders, with the cloak that falls behind.
            _ if y < 30.0 => {
                let body = x.abs() < 4.5 + (y - 16.0) * 0.14 && z.abs() < 3.0;
                let cloak = z > 2.0 && z < 4.5 + (30.0 - y) * 0.22 && x.abs() < 6.0 + (30.0 - y) * 0.15 && y > 9.0 + hash(p.x, 3, 1) * 4.0;
                let arms = (x.abs() - 7.0).abs() < 1.2 && z.abs() < 1.6 && y > 18.0;
                (body || cloak || arms).then_some(ice?)
            }
            // The scarf, up to the nose.
            _ if y < 33.0 => (round < 4.6).then_some(Mat::Flower),
            _ if y < 36.0 => (round < 3.6).then_some(ice?),
            // The brim of the hat and its crown of bark plates.
            _ if y < 38.0 => (round < 9.5 - (y - 36.0) * 2.0).then_some(if round > 7.5 { Mat::Flower } else { Mat::Ice }),
            _ if y < 43.0 => (round < 5.0 - (y - 38.0) * 0.7).then_some(ice?),
            // The sapling, bent by the wind.
            _ => {
                let lean = (y - 43.0) * 0.6;
                let stem = y < 49.0 && (x - lean).abs() < 0.8 && z.abs() < 0.8;
                let leaves = y >= 46.0 && (x - lean).abs() < 3.0 - (y - 46.0) * 0.4 && z.abs() < 1.5 && (p.x + p.y) % 2 == 0;
                (stem || leaves).then_some(Mat::Flower)
            }
        }
    });
    one(model, Vec3::new(14.5, 0.0, 11.5), 0.042)
}

/// Stands the statues where their bodies are, and lets them grow out of the ground.
fn statues(
    mut commands: Commands,
    time: Res<Time>,
    shapes: Res<Shapes>,
    ink: Res<Ink>,
    mut doubles: Query<(Entity, &Body, Option<&mut Grown>, Option<&mut Transform>), With<Double>>,
) {
    for (double, body, grown, drawn) in &mut doubles {
        let (Some(mut grown), Some(mut drawn)) = (grown, drawn) else {
            let at = Transform::from_translation(body.at).with_scale(Vec3::splat(0.001));
            commands.entity(double).insert((Grown(0.0), Mesh3d(shapes.statue.clone()), MeshMaterial3d(ink.0.clone()), at));
            continue;
        };
        grown.0 += time.delta_secs();
        let t = (grown.0 / ARRIVES).min(1.0);
        let over = 1.0 + 2.7 * (t - 1.0).powi(3) + 1.7 * (t - 1.0).powi(2);
        *drawn = Transform::from_translation(body.at).with_rotation(Quat::from_rotation_y(body.yaw)).with_scale(Vec3::new(1.0, over.max(0.001), 1.0));
    }
}

/// Seconds since a statue rose.
#[derive(Component)]
struct Grown(f32);

fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mut cut = |shape: Assembly| meshes.add(mesh_of(&shape));
    commands.insert_resource(Shapes {
        arches: (0..3).map(|i| cut(arch(i * 5 + 1))).collect(),
        petal: cut(petal()),
        wind: [false, true].map(|burning| [0.55, 1.0, 1.55, 2.1].into_iter().map(|radius| cut(stroke(radius, burning))).collect()),
        leaves: [Mat::LeafLight, Mat::Ochre, Mat::LeafMid].into_iter().map(|mat| cut(leaf(mat))).collect(),
        coil: cut(coil()),
        seed: cut(seed_shape(Seed::Ember, 0.065)),
        stuck: cut(seed_shape(Seed::Ember, 0.036)),
        rock: cut(rock()),
        statue: cut(statue()),
    });
}

/// What a spell left on someone.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sign {
    Frozen,
    Bleeding,
    Lotus,
    Seed,
    Open,
    Stunned,
    /// The lotus on a knight's shield.
    Warded,
    /// Put to sleep by a flower, or only slowed by it.
    Asleep,
    Drowsy,
    /// A skin of petals, and a blow that will be stopped.
    Skin,
    Stops,
    /// What spells and skills wrap a hero in: bark, the cold, a moment unseen, a full punching bag.
    Bark,
    Cold,
    Unseen,
    Stored,
    /// A fire carried by the wind, and the eye of the storm about a hero.
    Blaze,
    Eye,
}

impl Sign {
    const ALL: [Sign; 16] = [Sign::Frozen, Sign::Bleeding, Sign::Lotus, Sign::Seed, Sign::Open, Sign::Warded, Sign::Asleep, Sign::Drowsy, Sign::Skin, Sign::Stops, Sign::Bark, Sign::Cold, Sign::Unseen, Sign::Stored, Sign::Blaze, Sign::Eye];

    /// Those a friend can wear: the rest is only shown on enemies.
    fn on_heroes(self) -> bool {
        matches!(self, Sign::Warded | Sign::Skin | Sign::Stops | Sign::Bark | Sign::Cold | Sign::Unseen | Sign::Stored | Sign::Eye)
    }

    fn holds(self, fighter: &Fighter) -> bool {
        let marks = &fighter.marks;
        match self {
            Sign::Frozen => marks.frozen > 0.0,
            Sign::Bleeding => marks.bleeding > 0.0,
            Sign::Lotus => marks.lotus > 0.0,
            Sign::Seed => marks.seed.is_some(),
            Sign::Open => marks.open > 0.0,
            Sign::Stunned => fighter.flinch > 0.0,
            Sign::Warded => fighter.shield.ward > 0.0,
            Sign::Asleep => marks.asleep > 0.0 || marks.dozy > 0.0,
            Sign::Drowsy => marks.drowsy > 0.0,
            Sign::Skin => fighter.boons.skin > 0.0,
            // The daggers' bark stops a blow too, and already shows its bark.
            Sign::Stops => fighter.boons.stops > 0.0 && fighter.boons.skin_of_bark == 0.0,
            Sign::Bark => fighter.boons.skin_of_bark > 0.0,
            Sign::Cold => fighter.boons.cold_skin > 0.0,
            Sign::Unseen => fighter.boons.unseen > 0.0,
            Sign::Stored => fighter.boons.stored >= 20.0,
            Sign::Blaze => marks.blaze > 0.0,
            Sign::Eye => fighter.boons.eye > 0.0,
        }
    }
}

/// The signs that are drawn on someone, one bit for each.
#[derive(Component, Default)]
struct Marked(u16);

/// What a piece lives as long as.
#[derive(Clone, Copy)]
enum Of {
    Field(Entity),
    On(Entity, Sign),
}

/// How a piece arrives, moves and leaves, from where it rests.
#[derive(Clone, Copy)]
enum How {
    /// Out of the ground, past its height, and back into it.
    Shoot,
    /// Swells past its size, and shrinks away.
    Pop,
    /// Flat on the ground, there at once.
    Lay,
    /// A petal: from upright to open.
    Open,
    /// Turns round its middle, so far from it, so high, so fast.
    Turn { radius: f32, height: f32, phase: f32, speed: f32 },
    /// Climbs from the ground again and again.
    Climb { far: f32, speed: f32, phase: f32 },
    /// Falls from this high onto its place.
    Fall(f32),
    /// A hailstone: it falls again and again.
    Stone { speed: f32, phase: f32 },
    /// A petal of a bud: shut until the flower opens.
    Unfold,
    /// Flies over to another place, in an arc, one a little behind the other.
    Arc { way: Vec3, lag: f32 },
    /// A ring that closes on its middle while the seed falls.
    Close { radius: f32, turn: f32 },
}

#[derive(Component)]
struct Piece {
    of: Of,
    /// Seconds since it came, those it waited before, and since what it shows is over.
    age: f32,
    delay: f32,
    gone: f32,
    how: How,
    rest: Transform,
    /// Where the field was, for those that move.
    from: Vec3,
}

/// Puts pieces in the world, all of them the same way.
struct Builder<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    ink: &'a Ink,
    chips: &'a Chips,
    of: Of,
    from: Vec3,
}

impl Builder<'_, '_, '_> {
    fn add(&mut self, mesh: Mesh3d, how: How, delay: f32, rest: Transform) {
        let hidden = rest.with_scale(Vec3::splat(0.001));
        let piece = Piece { of: self.of, age: 0.0, delay, gone: 0.0, how, rest, from: self.from };
        self.commands.spawn((piece, mesh, MeshMaterial3d(self.ink.0.clone()), hidden, NotShadowCaster));
    }

    fn shape(&mut self, mesh: &Handle<Mesh>, how: How, delay: f32, rest: Transform) {
        self.add(Mesh3d(mesh.clone()), how, delay, rest);
    }

    /// One voxel stretched to this size.
    fn chip(&mut self, mat: Mat, size: Vec3, how: How, delay: f32, at: Vec3, turn: Quat) {
        self.add(self.chips.of(mat), how, delay, Transform::from_translation(at).with_rotation(turn).with_scale(size));
    }

    /// Dashes on the ground that say how far something reaches. They are there at once.
    #[allow(clippy::too_many_arguments)]
    fn circle(&mut self, place: &Place, at: Vec3, radius: f32, count: usize, mat: Mat, wide: f32) {
        let long = TAU * radius / count as f32 * 0.66;
        for i in 0..count {
            let turn = i as f32 * TAU / count as f32;
            let p = at + Vec3::new(turn.cos(), 0.0, turn.sin()) * radius;
            let p = p.with_y(place.0.floor(p.x, p.z, at.y + 0.5) + 0.03);
            self.chip(mat, Vec3::new(wide, 0.045, long), How::Lay, i as f32 * 0.002, p, Quat::from_rotation_y(-turn));
        }
    }
}

fn floor(place: &Place, x: f32, z: f32, y: f32) -> Vec3 {
    Vec3::new(x, place.0.floor(x, z, y + 0.6), z)
}

/// Builds what a new field shows.
#[allow(clippy::too_many_arguments)]
fn appear(
    mut commands: Commands,
    new: Query<(Entity, &Field), Added<Field>>,
    place: Res<Place>,
    shapes: Res<Shapes>,
    spikes: Res<magic::Shapes>,
    ink: Res<Ink>,
    chips: Res<Chips>,
    mut orbit: ResMut<Orbit>,
    mut count: Local<i32>,
) {
    for (entity, field) in &new {
        *count = (*count + 1) % 1000;
        let salt = *count * 31;
        let at = field.at;
        if field.kind == Kind::Embers {
            // Every seed of fire that bursts, fallen or stuck on someone.
            fire_burst(&mut commands, &chips, &ink, at, salt);
            orbit.shake = orbit.shake.max(0.7);
        }
        if field.kind == Kind::Gust {
            gust(&mut commands, &chips, &ink, at, field.half.max(GUST), salt);
            orbit.shake = orbit.shake.max(0.6);
        }
        let mut b = Builder { commands: &mut commands, ink: &ink, chips: &chips, of: Of::Field(entity), from: field.at };
        match field.kind {
            Kind::Prison => {
                let prison = field.half;
                b.circle(&place, at, prison, 30, Mat::Ice, 0.16);
                b.circle(&place, at, prison * 0.72, 18, Mat::Flower, 0.07);
                // Crystals in a ring, leaning out, with room between them to see who is caught.
                const SHARDS: i32 = 17;
                for i in 0..SHARDS {
                    let dice = |k: i32| hash(i, k, salt);
                    let turn = i as f32 * TAU / SHARDS as f32 + dice(1) * 0.15;
                    let out = Vec3::new(turn.cos(), 0.0, turn.sin());
                    let p = at + out * (prison - 0.15 - dice(2) * 0.2);
                    let p = floor(&place, p.x, p.z, at.y) - Vec3::Y * 0.06;
                    let lean = Quat::from_rotation_arc(Vec3::Y, (Vec3::Y + out * (0.3 + dice(3) * 0.3)).normalize());
                    let high = if i % 2 == 0 { 0.85 } else { 0.5 } + dice(4) * 0.2;
                    let rest = Transform::from_translation(p).with_rotation(lean).with_scale(Vec3::new(0.75, high, 0.75));
                    b.shape(&spikes.ice[i as usize % 3], How::Shoot, dice(5) * 0.07, rest);
                }
                // Frost that hangs in the air.
                for i in 0..14 {
                    let dice = |k: i32| hash(i, k, salt + 3);
                    let how = How::Climb { far: 1.4, speed: 0.25 + dice(1) * 0.3, phase: dice(2) };
                    let p = at + Vec3::new(dice(3) - 0.5, 0.0, dice(4) - 0.5) * prison * 1.6;
                    b.chip(Mat::Flower, Vec3::splat(0.04), how, 0.1, p, Quat::from_rotation_z(0.8));
                }
            }
            Kind::Brambles => {
                let way = Vec3::new(field.way.x, 0.0, field.way.y);
                let across = Vec3::Y.cross(way);
                let many = ((field.half * 2.0 / 0.62).ceil() as i32).max(2);
                for i in 0..=many {
                    let dice = |k: i32| hash(i, k, salt);
                    let along = -field.half + field.half * 2.0 * i as f32 / many as f32;
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    let p = at + way * along + across * side * 0.13;
                    let p = floor(&place, p.x, p.z, at.y);
                    // Crossing each other, one way then the other, as one weaves.
                    let turn = (-way.z).atan2(way.x) + side * (0.45 + dice(1) * 0.2);
                    let rest = Transform::from_translation(p - Vec3::Y * 0.08).with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::new(0.9, 0.75 + dice(2) * 0.4, 0.9));
                    b.shape(&shapes.arches[(i % 3) as usize], How::Shoot, i as f32 * 0.035, rest);
                    // The line itself, at once.
                    let p = floor(&place, at.x + way.x * along, at.z + way.z * along, at.y) + Vec3::Y * 0.02;
                    b.chip(Mat::LeafDark, Vec3::new(0.4, 0.04, 0.55), How::Lay, 0.0, p, Quat::from_rotation_y((-way.z).atan2(way.x)));
                }
            }
            Kind::Lotus => {
                let wide = field.half / LOTUS;
                b.circle(&place, at, field.half, 28, Mat::Petal, 0.12);
                for (count, far, size, wait, up) in [(11, 1.15, 1.0, 0.0, 0.0), (7, 0.45, 0.62, 0.1, 0.4)] {
                    for i in 0..count {
                        let turn = i as f32 * TAU / count as f32 + far;
                        let out = Vec3::new(turn.sin(), 0.0, turn.cos());
                        let p = at + out * far * wide;
                        let rest = Transform::from_translation(floor(&place, p.x, p.z, at.y) + Vec3::Y * 0.02).with_rotation(Quat::from_rotation_y(turn) * Quat::from_rotation_x(-up)).with_scale(Vec3::splat(size * wide));
                        b.shape(&shapes.petal, How::Open, wait + i as f32 * 0.012, rest);
                    }
                }
                for i in 0..16 {
                    let dice = |k: i32| hash(i, k, salt);
                    let how = How::Climb { far: 1.6, speed: 0.3 + dice(1) * 0.3, phase: dice(2) };
                    let turn = dice(3) * TAU;
                    let p = at + Vec3::new(turn.cos(), 0.1, turn.sin()) * (0.3 + dice(4) * 1.9);
                    let mat = [Mat::Petal, Mat::Glow, Mat::Flower][i as usize % 3];
                    b.chip(mat, Vec3::splat(0.05), how, dice(5) * 0.3, p, Quat::from_rotation_z(0.8));
                }
            }
            Kind::FireSeed => {
                b.circle(&place, at, FIRE, 30, Mat::Flame, 0.24);
                b.circle(&place, at, FIRE * 0.45, 14, Mat::Glow, 0.16);
                for i in 0..20 {
                    let turn = i as f32 * TAU / 20.0;
                    b.chip(Mat::Glow, Vec3::new(0.14, 0.06, 0.55), How::Close { radius: FIRE, turn }, 0.0, at + Vec3::Y * 0.07, Quat::IDENTITY);
                }
                b.shape(&shapes.seed, How::Fall(FALLS_FROM), 0.0, Transform::from_translation(at + Vec3::Y * 0.5));
                // Its tail.
                for i in 0..6 {
                    let size = 0.34 - i as f32 * 0.045;
                    let mat = if i < 2 { Mat::Glow } else { Mat::Flame };
                    let rest = at + Vec3::Y * (1.1 + i as f32 * 0.42);
                    b.chip(mat, Vec3::new(size, 0.4, size), How::Fall(FALLS_FROM), 0.0, rest, Quat::IDENTITY);
                }
            }
            Kind::Embers => {
                for i in 0..44 {
                    let dice = |k: i32| hash(i, k, salt);
                    let turn = dice(1) * TAU;
                    let p = at + Vec3::new(turn.cos(), 0.0, turn.sin()) * (dice(2).sqrt() * FIRE * 0.85);
                    let p = floor(&place, p.x, p.z, at.y);
                    // Scorched flecks, with small flames among them.
                    if i % 3 == 0 {
                        b.chip(Mat::BarkDark, Vec3::new(0.45, 0.03, 0.3), How::Lay, 0.0, p + Vec3::Y * 0.015, Quat::from_rotation_y(turn));
                    } else {
                        let how = How::Climb { far: 0.45 + dice(3) * 0.4, speed: 0.9 + dice(4), phase: dice(5) };
                        let mat = if i % 3 == 1 { Mat::Flame } else { Mat::Glow };
                        b.chip(mat, Vec3::new(0.11, 0.24, 0.11), how, dice(6) * 0.2, p, Quat::from_rotation_y(turn));
                    }
                }
            }
            Kind::Whirlwind => {
                let fire = field.burning as usize;
                b.circle(&place, at, WHIRL, 24, if field.burning { Mat::Flame } else { Mat::Gale }, 0.1);
                for i in 0..11 {
                    let size = (i * 3 / 10) as usize;
                    let how = How::Turn { radius: 0.0, height: 0.15 + i as f32 * 0.24, phase: i as f32 * 2.4, speed: 11.0 - i as f32 * 0.35 };
                    b.shape(&shapes.wind[fire][size.min(3)], how, i as f32 * 0.012, Transform::from_translation(at));
                }
                for i in 0..24 {
                    let dice = |k: i32| hash(i, k, salt);
                    let height = 0.15 + dice(1) * 2.4;
                    let how = How::Turn { radius: 0.45 + height * 0.65 + dice(2) * 0.35, height, phase: dice(3) * TAU, speed: 6.0 + dice(4) * 4.0 };
                    let rest = Transform::from_translation(at).with_rotation(Quat::from_euler(EulerRot::XYZ, dice(5) * 2.0, 0.0, dice(6) * 2.0));
                    if field.burning {
                        b.chip(if i % 2 == 0 { Mat::Flame } else { Mat::Glow }, Vec3::splat(0.09), how, 0.05, at, rest.rotation);
                    } else {
                        b.shape(&shapes.leaves[i as usize % 3], how, 0.05, rest);
                    }
                }
            }
            Kind::Gust => {}
            Kind::Petals => {
                let way = Vec3::new(field.way.x, field.half, field.way.y);
                for i in 0..14 {
                    let dice = |k: i32| hash(i, k, salt);
                    let from = at + Vec3::new(dice(1) - 0.5, 0.9 + dice(2) * 0.5, dice(3) - 0.5) * Vec3::new(0.7, 1.0, 0.7);
                    let mat = [Mat::Petal, Mat::Petal, Mat::Flower, Mat::Glow][i as usize % 4];
                    b.chip(mat, Vec3::new(0.11, 0.04, 0.18), How::Arc { way, lag: dice(4) * 0.3 }, 0.0, from, Quat::from_rotation_y(dice(5) * TAU));
                }
            }
            Kind::Bud => {
                b.circle(&place, at, field.half, 24, Mat::Petal, 0.1);
                for i in 0..7 {
                    let turn = i as f32 * TAU / 7.0;
                    let rest = Transform::from_translation(floor(&place, at.x, at.z, at.y) + Vec3::Y * 0.05).with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(0.8));
                    b.shape(&shapes.petal, How::Unfold, i as f32 * 0.02, rest);
                }
                // The closed bud in the middle, tall enough to be seen among their legs.
                let foot = floor(&place, at.x, at.z, at.y);
                for (mat, size, high) in [(Mat::Sprout, Vec3::new(0.7, 0.24, 0.7), 0.12), (Mat::Petal, Vec3::new(0.95, 0.55, 0.95), 0.5), (Mat::Petal, Vec3::new(0.66, 0.45, 0.66), 0.98), (Mat::Flower, Vec3::new(0.32, 0.35, 0.32), 1.35)] {
                    b.chip(mat, size, How::Lay, 0.0, foot + Vec3::Y * high, Quat::from_rotation_y(0.6));
                }
                for i in 0..10 {
                    let dice = |k: i32| hash(i, k, salt);
                    let how = How::Climb { far: 1.0, speed: 0.4 + dice(1) * 0.3, phase: dice(2) };
                    let p = at + Vec3::new(dice(3) - 0.5, 0.2, dice(4) - 0.5) * 1.4;
                    b.chip(Mat::Glow, Vec3::splat(0.05), how, dice(5) * 0.3, p, Quat::from_rotation_z(0.8));
                }
            }
            Kind::Cinders => {
                for i in 0..11 {
                    let dice = |k: i32| hash(i, k, salt);
                    let turn = dice(1) * TAU;
                    let p = at + Vec3::new(turn.cos(), 0.0, turn.sin()) * (dice(2).sqrt() * CINDER);
                    let p = floor(&place, p.x, p.z, at.y);
                    if i % 3 == 0 {
                        // Small and broken: wide flat ones read as paper.
                        b.chip(Mat::BarkDark, Vec3::new(0.28, 0.04, 0.2), How::Lay, 0.0, p + Vec3::Y * 0.02, Quat::from_rotation_y(turn));
                        b.chip(Mat::BarkDark, Vec3::new(0.14, 0.05, 0.14), How::Lay, 0.0, p + Vec3::new(0.24, 0.025, -0.16), Quat::from_rotation_y(turn * 2.0));
                    } else {
                        let how = How::Climb { far: 0.35 + dice(3) * 0.5, speed: 1.0 + dice(4), phase: dice(5) };
                        let mat = if i % 3 == 1 { Mat::Flame } else { Mat::Glow };
                        b.chip(mat, Vec3::new(0.12, 0.28, 0.12), how, dice(6) * 0.15, p, Quat::from_rotation_y(turn));
                    }
                }
            }
            Kind::Meteor => {
                const HIGH: f32 = 14.0;
                let ground = floor(&place, at.x, at.z, at.y);
                b.circle(&place, at, METEOR, 44, Mat::Flame, 0.3);
                b.circle(&place, at, METEOR * 0.5, 22, Mat::Glow, 0.2);
                for i in 0..28 {
                    let turn = i as f32 * TAU / 28.0;
                    b.chip(Mat::Glow, Vec3::new(0.18, 0.07, 0.7), How::Close { radius: METEOR, turn }, 0.0, ground + Vec3::Y * 0.07, Quat::IDENTITY);
                }
                b.shape(&shapes.rock, How::Fall(HIGH), 0.0, Transform::from_translation(ground + Vec3::Y * 0.9));
                for i in 0..9 {
                    let size = 1.3 - i as f32 * 0.12;
                    let mat = if i < 3 { Mat::Glow } else { Mat::Flame };
                    let rest = ground + Vec3::Y * (2.0 + i as f32 * 0.7);
                    b.chip(mat, Vec3::new(size, 0.7, size), How::Fall(HIGH), 0.0, rest, Quat::IDENTITY);
                }
            }
            Kind::Spark => {
                b.chip(Mat::Glow, Vec3::splat(0.2), How::Climb { far: 0.3, speed: 3.0, phase: 0.2 }, 0.0, at + Vec3::Y * 0.3, Quat::from_rotation_z(0.8));
                for i in 0..6 {
                    let turn = i as f32 * TAU / 6.0;
                    let p = at + Vec3::new(turn.cos(), 0.0, turn.sin()) * 0.6;
                    b.chip(Mat::Flame, Vec3::new(0.3, 0.04, 0.1), How::Lay, 0.0, floor(&place, p.x, p.z, at.y) + Vec3::Y * 0.03, Quat::from_rotation_y(-turn));
                }
            }
            Kind::Ice => {
                b.circle(&place, at, field.half, 26, Mat::Ice, 0.1);
                // A sheet of flat plates, thick enough to read and thin enough to walk on.
                let plates = (field.half * field.half * 6.0) as i32;
                for i in 0..plates {
                    let dice = |k: i32| hash(i, k, salt);
                    let turn = i as f32 * 2.4;
                    let p = at + Vec3::new(turn.cos(), 0.0, turn.sin()) * ((i as f32 + 0.5) / plates as f32).sqrt() * (field.half - 0.2);
                    let p = floor(&place, p.x, p.z, at.y) + Vec3::Y * (0.012 + dice(1) * 0.015);
                    let mat = if i % 5 == 0 { Mat::Flower } else { Mat::Ice };
                    b.chip(mat, Vec3::new(0.16 + dice(2) * 0.3, 0.02, 0.12 + dice(3) * 0.2), How::Lay, dice(4) * 0.12, p, Quat::from_rotation_y(dice(5) * TAU));
                }
            }
            Kind::Hail => {
                let ahead = Vec3::new(field.way.x, 0.0, field.way.y).normalize_or(Vec3::NEG_Z);
                if field.burning {
                    // A fan has two sides and an arc.
                    for side in [-1.0, 1.0] {
                        let out = Quat::from_rotation_y(side * FAN_HALF) * ahead;
                        for step in 1..9 {
                            let p = at + out * field.half * step as f32 / 8.5;
                            let p = floor(&place, p.x, p.z, at.y) + Vec3::Y * 0.03;
                            b.chip(Mat::Ice, Vec3::new(0.1, 0.045, 0.4), How::Lay, 0.0, p, Quat::from_rotation_arc(Vec3::Z, out));
                        }
                    }
                } else {
                    b.circle(&place, at, field.half, 26, Mat::Ice, 0.12);
                }
                let stones = if field.burning { 56 } else { 48 };
                for i in 0..stones {
                    let dice = |k: i32| hash(i, k, salt);
                    let far = dice(1).sqrt() * (field.half - 0.2);
                    let out = if field.burning {
                        Quat::from_rotation_y((dice(2) - 0.5) * 2.0 * FAN_HALF) * ahead
                    } else {
                        Quat::from_rotation_y(dice(2) * TAU) * ahead
                    };
                    let p = at + out * far;
                    let p = floor(&place, p.x, p.z, at.y);
                    let how = How::Stone { speed: 1.6 + dice(3) * 0.8, phase: dice(4) };
                    let mat = if i % 3 == 0 { Mat::Flower } else { Mat::Ice };
                    b.chip(mat, Vec3::new(0.11, 0.2, 0.11), how, dice(5) * 0.2, p, Quat::from_rotation_y(0.7));
                }
            }
            Kind::Grasp => {
                // Roots that run in along the ground from all round.
                for i in 0..11 {
                    let turn = i as f32 * TAU / 11.0 + hash(i, 1, salt) * 0.4;
                    let out = Vec3::new(turn.cos(), 0.0, turn.sin());
                    let side = Vec3::new(-out.z, 0.0, out.x);
                    for step in 0..14 {
                        let far = field.half * (1.0 - step as f32 / 16.0);
                        let p = at + out * far + side * (step as f32 * 0.9 + i as f32).sin() * 0.22;
                        let p = floor(&place, p.x, p.z, at.y) + Vec3::Y * (0.04 + (step as f32 * 1.4).sin().abs() * 0.08);
                        let thick = 0.07 + step as f32 * 0.008;
                        let mat = if step % 3 == 0 { Mat::BarkDark } else { Mat::Bark };
                        let way = Quat::from_rotation_y(-turn + PI / 2.0 + (step as f32 * 0.9 + i as f32).cos() * 0.5);
                        b.chip(mat, Vec3::new(thick, thick, far * 0.1 + 0.22), How::Shoot, step as f32 * 0.012, p, way);
                        if step % 5 == 3 {
                            b.chip(Mat::Sprout, Vec3::new(0.07, 0.16, 0.07), How::Shoot, step as f32 * 0.012, p + Vec3::Y * 0.12, Quat::from_rotation_z(0.5));
                        }
                    }
                }
            }
            Kind::Caught => {
                // Tendrils that climb round whoever was caught.
                for i in 0..5 {
                    for step in 0..8 {
                        let turn = i as f32 * TAU / 5.0 + step as f32 * 0.32;
                        let out = Vec3::new(turn.cos(), 0.0, turn.sin());
                        let radius = 0.62 - step as f32 * 0.03;
                        let p = at + out * radius + Vec3::Y * (step as f32 * 0.13);
                        let thick = 0.13 - step as f32 * 0.009;
                        let mat = if step == 7 { Mat::Sprout } else if step % 3 == 1 { Mat::BarkDark } else { Mat::Bark };
                        b.chip(mat, Vec3::new(thick, 0.19, thick), How::Shoot, step as f32 * 0.02, p, Quat::from_rotation_arc(Vec3::Y, (Vec3::Y * 2.0 + Vec3::new(-out.z, 0.0, out.x)).normalize()));
                    }
                }
            }
            Kind::Shards => {
                ring(b.commands, b.chips, b.ink, &[Mat::Flower, Mat::Ice], at + Vec3::Y * 0.3, Vec3::Y, 30, field.half * 4.5, 0.8, 0.34);
                for i in 0..40 {
                    let dice = |k: i32| hash(i, k, salt);
                    let turn = i as f32 * 2.4;
                    let out = Vec3::new(turn.cos(), dice(1) * 1.2 - 0.2, turn.sin());
                    let mat = if i % 3 == 0 { Mat::Flower } else { Mat::Ice };
                    let size = Vec3::new(0.09, 0.09, 0.2 + dice(3) * 0.35);
                    fling(b.commands, b.chips, b.ink, mat, at + Vec3::Y * (0.3 + dice(4) * 1.4) + out * 0.2, out * (4.0 + dice(2) * 5.0) + Vec3::Y * 2.0, 13.0, 0.6, size);
                }
                b.circle(&place, at, field.half, 26, Mat::Ice, 0.14);
            }
            Kind::Zero => {
                ring(b.commands, b.chips, b.ink, &[Mat::Flower, Mat::Ice], at + Vec3::Y * 0.35, Vec3::Y, 44, field.half * 4.5, 0.9, 0.36);
                ring(b.commands, b.chips, b.ink, &[Mat::Ice], at + Vec3::Y * 1.0, Vec3::Y, 28, field.half * 3.5, 0.7, 0.3);
                b.circle(&place, at, field.half, 34, Mat::Ice, 0.14);
            }
            Kind::Thud => {
                ring(b.commands, b.chips, b.ink, &[Mat::Sprout, Mat::Bark, Mat::BarkDark], at + Vec3::Y * 0.3, Vec3::Y, 36, field.half * 4.5, 1.0, 0.34);
                for i in 0..26 {
                    let turn = i as f32 * TAU / 26.0;
                    let out = Vec3::new(turn.cos(), 0.0, turn.sin());
                    let foot = floor(&place, at.x + out.x * field.half * 0.6, at.z + out.z * field.half * 0.6, at.y);
                    let lean = Quat::from_rotation_arc(Vec3::Y, (Vec3::Y + out).normalize());
                    b.chip(if i % 2 == 0 { Mat::Sprout } else { Mat::Bark }, Vec3::new(0.12, 0.7, 0.12), How::Shoot, (i % 4) as f32 * 0.02, foot, lean);
                }
                b.circle(&place, at, field.half, 30, Mat::Sprout, 0.12);
            }
            Kind::Updraft => {
                let ground = floor(&place, at.x, at.z, at.y);
                b.circle(&place, at, field.half, 20, Mat::Gale, 0.12);
                // Strokes of wind that wind their way up, wide apart enough to see through.
                for i in 0..10 {
                    let how = How::Turn { radius: 0.0, height: 0.2 + i as f32 * 0.85, phase: i as f32 * 2.4, speed: 6.0 - i as f32 * 0.25 };
                    let size = if i % 3 == 0 { 2 } else { 1 };
                    b.shape(&shapes.wind[0][size], how, i as f32 * 0.03, Transform::from_translation(ground));
                }
                // Motes and leaves that climb, which say which way it goes.
                for i in 0..30 {
                    let dice = |k: i32| hash(i, k, salt);
                    let turn = dice(1) * TAU;
                    let p = ground + Vec3::new(turn.cos(), 0.0, turn.sin()) * (dice(2).sqrt() * field.half);
                    let how = How::Climb { far: 4.0 + dice(3) * UPDRAFT_HIGH * 0.55, speed: 0.55 + dice(4) * 0.5, phase: dice(5) };
                    let mat = [Mat::Flower, Mat::Gale, Mat::LeafLight][i as usize % 3];
                    b.chip(mat, Vec3::new(0.06, 0.4, 0.06), how, dice(6) * 0.4, p, Quat::from_rotation_y(turn));
                }
            }
            Kind::Stepped => {
                // Lines of wind left along the way that was crossed.
                let way = Vec3::new(field.way.x, 0.0, field.way.y);
                let long = way.length();
                let along = Quat::from_rotation_arc(Vec3::Z, way.normalize_or(Vec3::Z));
                let across = Vec3::Y.cross(way.normalize_or(Vec3::Z));
                for i in 0..(long * 3.0) as i32 {
                    let dice = |k: i32| hash(i, k, salt);
                    let p = at + way * dice(1) + across * (dice(2) - 0.5) * 0.9 + Vec3::Y * (0.2 + dice(3) * 1.5);
                    let mat = if i % 3 == 0 { Mat::Flower } else { Mat::Gale };
                    b.chip(mat, Vec3::new(0.04, 0.04, 0.4 + dice(4) * 0.7), How::Pop, dice(1) * 0.12, p, along);
                }
            }
            Kind::Blade => {
                // A crescent of wind that flies ahead.
                let ahead = Vec3::new(field.way.x, 0.0, field.way.y).normalize_or(Vec3::NEG_Z);
                let across = Vec3::Y.cross(ahead);
                for i in 0..23 {
                    let side = i as f32 / 22.0 * 2.0 - 1.0;
                    let from = at + across * side * BLADE_HALF + ahead * (0.9 - side * side * 0.8) + Vec3::Y * 0.9;
                    let how = How::Arc { way: ahead * (field.half - 1.0), lag: 0.0 };
                    let thick = (1.0 - side.abs() * 0.7) * 0.22;
                    for (mat, back, size) in [(Mat::Flower, 0.0, thick), (Mat::Gale, 0.3, thick * 1.2)] {
                        b.chip(mat, Vec3::new(0.16, size, size), how, 0.0, from - ahead * back, Quat::from_rotation_arc(Vec3::X, across));
                    }
                }
            }
            Kind::Fan => {
                // Ice that runs out in rays, each shard a little after the one before it.
                let ahead = Vec3::new(field.way.x, 0.0, field.way.y).normalize_or(Vec3::NEG_Z);
                for ray in 0..7 {
                    let turn = (ray as f32 / 6.0 - 0.5) * 2.0 * FAN_HALF * 0.92;
                    let out = Quat::from_rotation_y(turn) * ahead;
                    for step in 0..6 {
                        let dice = |k: i32| hash(ray * 7 + step, k, salt);
                        let far = 0.9 + (step as f32 + dice(1) * 0.7) / 6.0 * (field.half - 0.9);
                        let p = at + out * far;
                        let p = floor(&place, p.x, p.z, at.y) - Vec3::Y * 0.06;
                        let lean = Quat::from_rotation_arc(Vec3::Y, (Vec3::Y + out * (0.5 + dice(2) * 0.4)).normalize());
                        let high = 0.3 + far / field.half * 0.35 + dice(3) * 0.15;
                        let rest = Transform::from_translation(p).with_rotation(lean).with_scale(Vec3::new(0.65, high, 0.65));
                        b.shape(&spikes.ice[(ray + step) as usize % 3], How::Shoot, far * 0.035, rest);
                    }
                }
            }
        }
    }
}

/// A great burst of fire: a flat flash, rings and tongues.
fn fire_burst(commands: &mut Commands, chips: &Chips, ink: &Ink, at: Vec3, salt: i32) {
    ring(commands, chips, ink, &[Mat::Flower, Mat::Glow, Mat::Flame], at + Vec3::Y * 0.3, Vec3::Y, 36, 14.0, 1.0, 0.3);
    ring(commands, chips, ink, &[Mat::Flame, Mat::Glow], at + Vec3::Y * 1.1, Vec3::Y, 22, 8.0, 0.6, 0.34);
    for i in 0..22 {
        let dice = |k: i32| hash(i, k, salt + 7);
        let turn = i as f32 * 2.4;
        let far = dice(1).sqrt() * FIRE * 0.7;
        let foot = at + Vec3::new(turn.cos() * far, 0.0, turn.sin() * far);
        let high = 0.6 + dice(2) * 1.6 * (1.2 - far / FIRE);
        let mat = [Mat::Flame, Mat::Glow, Mat::Flame, Mat::Flower][i as usize % 4];
        streak(commands, chips, ink, mat, foot, foot + Vec3::Y * high, 0.1 + dice(3) * 0.08, 0.3 + dice(4) * 0.3);
        fling(commands, chips, ink, mat, foot + Vec3::Y * high, Vec3::new(turn.cos() * 2.0, 3.0 + dice(5) * 3.0, turn.sin() * 2.0), 9.0, 0.5 + dice(6) * 0.4, Vec3::splat(0.09));
    }
}

/// The wind of a dive: rings that run out along the ground, with dust.
fn gust(commands: &mut Commands, chips: &Chips, ink: &Ink, at: Vec3, far: f32, salt: i32) {
    ring(commands, chips, ink, &[Mat::Flower, Mat::Gale], at + Vec3::Y * 0.2, Vec3::Y, 30, 11.0, 0.8, 0.34);
    ring(commands, chips, ink, &[Mat::Gale], at + Vec3::Y * 0.7, Vec3::Y, 18, 7.0, 0.5, 0.3);
    for i in 0..28 {
        let dice = |k: i32| hash(i, k, salt + 11);
        let turn = i as f32 * TAU / 28.0;
        let out = Vec3::new(turn.cos(), 0.0, turn.sin());
        let mat = [Mat::Path, Mat::Gale, Mat::Flower, Mat::Earth][i as usize % 4];
        let speed = out * (far * 2.0 + dice(1) * 3.0) + Vec3::Y * (1.0 + dice(2) * 3.0);
        fling(commands, chips, ink, mat, at + out * 0.5 + Vec3::Y * 0.1, speed, 10.0, 0.5 + dice(3) * 0.3, Vec3::splat(0.07 + dice(4) * 0.09));
    }
}

/// A loose piece, long along the way it flies.
#[allow(clippy::too_many_arguments)]
fn fling(commands: &mut Commands, chips: &Chips, ink: &Ink, mat: Mat, at: Vec3, speed: Vec3, weight: f32, life: f32, size: Vec3) {
    let turn = Quat::from_rotation_arc(Vec3::Z, speed.normalize_or(Vec3::Z));
    commands.spawn((
        Chip { speed, weight, life, size, floor: at.y - 1.4, ..default() },
        chips.of(mat),
        MeshMaterial3d(ink.0.clone()),
        Transform::from_translation(at).with_rotation(turn).with_scale(size),
        NotShadowCaster,
    ));
}

/// Draws the signs that spells left on enemies.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn mark(
    mut commands: Commands,
    mut fighters: Query<(Entity, &Fighter, &Vitals, Option<&Foe>, Option<&mut Marked>), With<Body>>,
    shapes: Res<Shapes>,
    spikes: Res<magic::Shapes>,
    ink: Res<Ink>,
    chips: Res<Chips>,
) {
    for (who, fighter, vitals, foe, marked) in &mut fighters {
        let Some(mut marked) = marked else {
            commands.entity(who).insert(Marked::default());
            continue;
        };
        let (high, large) = foe.map_or((2.25, 1.0), |foe| above(foe.0));
        for (bit, sign) in Sign::ALL.into_iter().enumerate() {
            // A hero wears only the lotus of their own shield.
            let shows = (fighter.side == Side::Foes || sign.on_heroes()) && sign.holds(fighter) && !vitals.is_down();
            let shown = marked.0 & 1 << bit != 0;
            if shows == shown {
                continue;
            }
            marked.0 ^= 1 << bit;
            if !shows {
                continue;
            }
            let mut b = Builder { commands: &mut commands, ink: &ink, chips: &chips, of: Of::On(who, sign), from: Vec3::ZERO };
            // All of it is placed from the feet of whom it is on, who looks towards -z.
            match sign {
                Sign::Blaze => {
                    for i in 0..9 {
                        let turn = i as f32 * 2.4;
                        let at = Vec3::new(turn.cos(), 0.0, turn.sin()) * 0.34 * large + Vec3::Y * (0.2 + (i % 4) as f32 * 0.3) * large;
                        let how = How::Climb { far: 0.6, speed: 1.3 + (i % 3) as f32 * 0.3, phase: i as f32 / 9.0 };
                        let mat = if i % 2 == 0 { Mat::Flame } else { Mat::Glow };
                        b.chip(mat, Vec3::new(0.09, 0.2, 0.09), how, 0.0, at, Quat::from_rotation_y(turn));
                    }
                }
                Sign::Eye => {
                    // Wisps that circle wide and low, so that the hero stays clear.
                    for i in 0..6 {
                        let how = How::Turn { radius: 0.85, height: 0.25 + (i % 2) as f32 * 0.35, phase: i as f32 * TAU / 6.0, speed: 5.0 };
                        b.chip(Mat::Gale, Vec3::new(0.05, 0.05, 0.34), how, 0.0, Vec3::ZERO, Quat::IDENTITY);
                    }
                }
                Sign::Frozen => {
                    // A crust round the feet, and a few crystals up the body: the face stays clear.
                    for i in 0..11 {
                        let dice = |k: i32| hash(i, k, 41);
                        let turn = i as f32 * TAU / 11.0;
                        let out = Vec3::new(turn.cos(), 0.0, turn.sin());
                        let lean = Quat::from_rotation_arc(Vec3::Y, (Vec3::Y + out * (0.25 + dice(1) * 0.5)).normalize());
                        let size = 0.3 + dice(2) * 0.3;
                        let rest = Transform::from_translation(out * 0.42 * large - Vec3::Y * 0.05).with_rotation(lean).with_scale(Vec3::new(0.9, size, 0.9) * large);
                        b.shape(&spikes.ice[i as usize % 3], How::Shoot, dice(3) * 0.08, rest);
                    }
                    for i in 0..5 {
                        let dice = |k: i32| hash(i, k, 43);
                        let turn = 0.4 + i as f32 * 1.4;
                        let out = Vec3::new(turn.cos(), 0.0, turn.sin());
                        let lean = Quat::from_rotation_arc(Vec3::Y, (out + Vec3::Y * (0.3 + dice(1))).normalize());
                        let rest = Transform::from_translation((out * 0.24 + Vec3::Y * (0.55 + dice(2) * 0.8)) * large).with_rotation(lean).with_scale(Vec3::new(0.5, 0.32, 0.5) * large);
                        b.shape(&spikes.ice[i as usize % 3], How::Pop, 0.05 + dice(3) * 0.08, rest);
                    }
                }
                Sign::Bleeding => {
                    for (height, turn, size) in [(0.12, 0.0, 1.05), (0.75, 2.0, 0.85)] {
                        let rest = Transform::from_translation(Vec3::Y * height * large).with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(size * large));
                        b.shape(&shapes.coil, How::Pop, height * 0.1, rest);
                    }
                }
                Sign::Lotus => {
                    // On the back, and one above the head so that it is seen from anywhere.
                    let back = Transform::from_translation(Vec3::new(0.0, high - 0.65, 0.5 * large)).with_rotation(Quat::from_rotation_x(0.6)).with_scale(Vec3::splat(2.2 * large));
                    b.shape(&spikes.flower, How::Pop, 0.0, back);
                    for i in 0..6 {
                        let turn = i as f32 * TAU / 6.0;
                        let rest = Transform::from_translation(Vec3::Y * (high - 0.1)).with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(0.55 * large));
                        b.shape(&shapes.petal, How::Turn { radius: 0.0, height: 0.0, phase: turn, speed: 1.6 }, 0.0, rest);
                    }
                }
                Sign::Seed => {
                    let rest = Transform::from_translation(Vec3::new(0.0, high + 0.05, 0.3 * large)).with_scale(Vec3::splat(large));
                    b.shape(&shapes.stuck, How::Pop, 0.0, rest);
                    for i in 0..10 {
                        let turn = i as f32 * TAU / 10.0;
                        b.chip(Mat::Flame, Vec3::new(0.1, 0.06, 0.3) * large, How::Turn { radius: 0.75 * large, height: 0.06, phase: turn, speed: 1.2 }, 0.0, Vec3::ZERO, Quat::IDENTITY);
                    }
                }
                Sign::Open => {
                    for i in 0..3 {
                        let how = How::Turn { radius: 0.42 * large, height: high - 0.2, phase: i as f32 * TAU / 3.0, speed: 5.0 };
                        b.chip(Mat::Flower, Vec3::splat(0.11 * large), how, 0.0, Vec3::ZERO, Quat::from_rotation_z(0.8));
                    }
                }
                Sign::Stunned => {}
                Sign::Asleep => {
                    // Three letters of sleep that climb from the head, larger as they go.
                    for i in 0..3 {
                        let how = How::Climb { far: 0.7, speed: 0.45, phase: i as f32 / 3.0 };
                        let size = (0.07 + i as f32 * 0.025) * large;
                        let at = Vec3::new(0.12 + i as f32 * 0.1, high - 0.1, 0.0) * large;
                        for (dx, dy, turn) in [(0.0, 1.0, 0.0), (0.0, -1.0, 0.0), (0.0, 0.0, 0.78)] {
                            let long = if turn == 0.0 { 2.4 } else { 2.8 };
                            let part = Vec3::new(size * long, size * 0.6, size * 0.6);
                            b.chip(Mat::Flower, part, how, 0.0, at + Vec3::new(dx, dy, 0.0) * size, Quat::from_rotation_z(turn));
                        }
                    }
                }
                Sign::Drowsy => {
                    for i in 0..7 {
                        let turn = i as f32 * TAU / 7.0;
                        let how = How::Turn { radius: 0.36 * large, height: high - 0.45 + (i % 3) as f32 * 0.12, phase: turn, speed: 1.1 };
                        let mat = if i % 2 == 0 { Mat::Glow } else { Mat::Petal };
                        b.chip(mat, Vec3::splat(0.06 * large), how, 0.0, Vec3::ZERO, Quat::from_rotation_z(0.8));
                    }
                }
                Sign::Bark => {
                    // Plates of bark that go slowly round, in two rows that leave the face clear.
                    for i in 0..10 {
                        let turn = i as f32 * TAU / 10.0;
                        let (height, mat) = if i % 2 == 0 { (0.55, Mat::Bark) } else { (1.05, Mat::BarkDark) };
                        let how = How::Turn { radius: 0.6, height, phase: turn, speed: 0.5 };
                        b.chip(mat, Vec3::new(0.11, 0.56, 0.3), how, i as f32 * 0.015, Vec3::ZERO, Quat::IDENTITY);
                        b.chip(Mat::Sprout, Vec3::new(0.12, 0.07, 0.07), how, i as f32 * 0.015, Vec3::Y * 0.22, Quat::IDENTITY);
                    }
                }
                Sign::Cold => {
                    for i in 0..6 {
                        let turn = i as f32 * TAU / 6.0;
                        let how = How::Turn { radius: 0.5, height: 1.0 + (i % 3) as f32 * 0.22, phase: turn, speed: 1.3 };
                        b.chip(if i % 2 == 0 { Mat::Ice } else { Mat::Flower }, Vec3::splat(0.075), how, 0.0, Vec3::ZERO, Quat::from_euler(EulerRot::XYZ, 0.8, 0.0, 0.8));
                    }
                }
                Sign::Unseen => {
                    // A veil of frost that turns fast about the hero.
                    for i in 0..22 {
                        let turn = i as f32 * 2.4;
                        let how = How::Turn { radius: 0.55, height: 0.1 + i as f32 * 0.09, phase: turn, speed: 6.0 };
                        let mat = [Mat::Ice, Mat::Flower, Mat::Cloud][i % 3];
                        b.chip(mat, Vec3::new(0.05, 0.05, 0.42), how, i as f32 * 0.004, Vec3::ZERO, Quat::from_rotation_y(PI / 2.0));
                    }
                }
                Sign::Stored => {
                    for i in 0..7 {
                        let turn = i as f32 * TAU / 7.0;
                        let how = How::Turn { radius: 0.62, height: 0.35, phase: turn, speed: -1.2 };
                        b.chip(Mat::Sprout, Vec3::new(0.26, 0.08, 0.08), how, 0.0, Vec3::ZERO, Quat::from_rotation_z(0.5));
                    }
                }
                Sign::Skin => {
                    for i in 0..8 {
                        let turn = i as f32 * TAU / 8.0;
                        let rest = Transform::from_scale(Vec3::splat(0.42));
                        let how = How::Turn { radius: 0.42, height: 0.55 + (i % 2) as f32 * 0.55, phase: turn, speed: 0.7 };
                        b.shape(&shapes.petal, how, i as f32 * 0.02, rest);
                    }
                }
                Sign::Stops => {
                    for i in 0..3 {
                        let turn = i as f32 * TAU / 3.0;
                        let rest = Transform::from_scale(Vec3::splat(0.6)).with_rotation(Quat::from_rotation_x(-1.3));
                        b.shape(&shapes.petal, How::Turn { radius: 0.6, height: 0.8, phase: turn, speed: 2.6 }, 0.0, rest);
                    }
                }
                Sign::Warded => {
                    // Petals that go round at the waist, so that all sides read as covered.
                    for i in 0..9 {
                        let turn = i as f32 * TAU / 9.0;
                        let rest = Transform::from_scale(Vec3::splat(0.75));
                        b.shape(&shapes.petal, How::Turn { radius: 0.85, height: 0.75, phase: turn, speed: 1.4 }, i as f32 * 0.03, rest);
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn animate(
    mut commands: Commands,
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    fields: Query<&Field>,
    people: Query<(&Fighter, &Body, &Vitals, &Transform), Without<Piece>>,
    mut pieces: Query<(Entity, &mut Piece, &mut Transform)>,
) {
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    for (entity, mut piece, mut drawn) in &mut pieces {
        piece.age += dt;
        // Where it is anchored, and what of the field it follows.
        let (anchor, field, alive) = match piece.of {
            Of::Field(of) => {
                let field = fields.get(of).ok().copied();
                (None, field, field.is_some())
            }
            Of::On(who, sign) => match people.get(who) {
                Ok((fighter, body, vitals, root)) => {
                    let at = Transform::from_translation(root.translation).with_rotation(Quat::from_rotation_y(body.yaw));
                    (Some(at), None, sign.holds(fighter) && !vitals.is_down())
                }
                Err(_) => {
                    commands.entity(entity).despawn();
                    continue;
                }
            },
        };
        // A sign that left does not come back: a new one is drawn.
        if !alive || piece.gone > 0.0 {
            piece.gone += dt;
        }
        // The seed is there one moment, and burst the next.
        let sudden = matches!(piece.how, How::Fall(_) | How::Close { .. } | How::Arc { .. });
        if piece.gone >= LEAVES || sudden && !alive {
            commands.entity(entity).despawn();
            continue;
        }
        let age = piece.age - piece.delay;
        if age < 0.0 {
            continue;
        }
        let t_in = (age / ARRIVES).min(1.0);
        // Past its size, then back.
        let over = 1.0 + 2.7 * (t_in - 1.0).powi(3) + 1.7 * (t_in - 1.0).powi(2);
        let left = 1.0 - (piece.gone / LEAVES).powi(2);
        let rest = piece.rest;
        let mut now = rest;
        match piece.how {
            How::Shoot => {
                now.scale = rest.scale * Vec3::new(0.5 + 0.5 * t_in, over, 0.5 + 0.5 * t_in) * Vec3::new(1.0, left, 1.0);
                now.translation.y -= (1.0 - left) * 0.25;
            }
            How::Pop => now.scale = rest.scale * over * left,
            How::Stone { speed, phase } => {
                let down = (age * speed + phase).fract();
                // Fast at the end, and flat for an instant where it lands.
                let hits = ((down - 0.85) / 0.15).clamp(0.0, 1.0);
                now.translation.y += 3.6 * (1.0 - (down / 0.85).min(1.0).powi(2)) + 0.1;
                now.scale = rest.scale * Vec3::new(1.0 + hits * 1.6, 1.0 - hits * 0.8, 1.0 + hits * 1.6) * left * t_in;
            }
            How::Lay => {
                let in_fast = (age / 0.06).min(1.0);
                now.scale = rest.scale * Vec3::new(left, 1.0, in_fast * (0.4 + 0.6 * left));
            }
            How::Open => {
                // A lotus that has given much is smaller.
                let full = field.map_or(0.0, |field| field.full().clamp(0.0, 1.0));
                let open = (age / 0.5).min(1.0);
                let open = 1.0 + 2.7 * (open - 1.0).powi(3) + 1.7 * (open - 1.0).powi(2);
                let breath = (age * 2.2).sin() * 0.04;
                let closing = piece.gone / LEAVES;
                let raised = 1.5 - (0.95 - breath) * open * (1.0 - closing);
                now.rotation = rest.rotation * Quat::from_rotation_x(-raised);
                let size = if alive { 0.7 + 0.3 * full } else { 0.7 };
                now.scale = rest.scale * size * (0.3 + 0.7 * t_in) * left;
            }
            How::Turn { radius, height, phase, speed } => {
                let turn = phase + t * speed;
                let spread = (0.25 + 0.75 * over) * (1.0 + (1.0 - left) * 0.8);
                let at = Vec3::new(turn.cos() * radius, height, turn.sin() * radius) * Vec3::new(spread, 1.0, spread);
                now.translation = rest.translation + at;
                // A stroke of wind has its head ahead of its tail.
                now.rotation = Quat::from_rotation_y(-turn) * rest.rotation;
                now.scale = rest.scale * Vec3::new(spread, 1.0, spread) * t_in.max(0.05) * left;
            }
            How::Climb { far, speed, phase } => {
                let up = (age * speed + phase).fract();
                now.translation.y += up * far;
                now.translation.x += (t * 1.7 + phase * TAU).sin() * 0.08;
                now.rotation = rest.rotation * Quat::from_rotation_y(age * 3.0);
                now.scale = rest.scale * (up * PI).sin().max(0.05) * left * t_in;
            }
            How::Fall(high) => {
                let Some(field) = field else { continue };
                let fallen = ((field.age + fixed.overstep_fraction() / 60.0) / field.lasts.max(0.01)).clamp(0.0, 1.0);
                now.translation.y += high * (1.0 - fallen * fallen);
                now.translation += field.at - piece.from;
                now.rotation = Quat::from_rotation_y(t * if high > FALLS_FROM { 1.5 } else { 9.0 });
            }
            How::Unfold => {
                let shut = field.map_or(1.0, |field| (field.age / field.lasts.max(0.01)).clamp(0.0, 1.0));
                // It swells shut, then throws itself open.
                let open = ((shut - 0.85) / 0.15).clamp(0.0, 1.0).max((piece.gone / 0.12).min(1.0));
                let breath = (age * 6.0).sin() * 0.05;
                now.rotation = rest.rotation * Quat::from_rotation_x(-(1.45 + breath - 1.3 * open));
                now.scale = rest.scale * (0.35 + 0.65 * shut + open * 0.6) * t_in * left;
            }
            How::Arc { way, lag } => {
                let Some(field) = field else { continue };
                let k = ((field.age / field.lasts.max(0.01) - lag) / 0.7).clamp(0.0, 1.0);
                now.translation += way * k + Vec3::Y * (k * PI).sin() * 1.4;
                now.rotation = rest.rotation * Quat::from_rotation_x(age * 9.0);
                now.scale = rest.scale * (k * PI).sin().max(0.15);
            }
            How::Close { radius, turn } => {
                let Some(field) = field else { continue };
                let fallen = (field.age / field.lasts.max(0.01)).clamp(0.0, 1.0);
                let far = radius * (1.0 - fallen * 0.92);
                now.translation += field.at - piece.from;
                now.translation += Vec3::new(turn.cos(), 0.0, turn.sin()) * far;
                now.rotation = Quat::from_rotation_y(-turn);
                now.scale.z *= 1.0 - fallen * 0.6;
            }
        }
        // What belongs to a field that follows someone goes with it.
        if !matches!(piece.how, How::Fall(_) | How::Close { .. })
            && let Some(field) = field.filter(|field| field.on.is_some())
        {
            now.translation += field.at - piece.from;
        }
        // A seed that is about to burst beats faster and faster.
        if let Of::On(who, Sign::Seed) = piece.of
            && matches!(piece.how, How::Pop)
            && let Ok((fighter, ..)) = people.get(who)
            && let Some(stuck) = fighter.marks.seed
        {
            let near = 1.0 - (stuck.left / STUCK).clamp(0.0, 1.0);
            now.scale *= 1.0 + (age * (5.0 + near * 14.0)).sin().max(0.0) * 0.35;
        }
        if let Some(anchor) = anchor {
            now = anchor * now;
        }
        now.scale = now.scale.max(Vec3::splat(0.001));
        *drawn = now;
    }
}

/// A light that a burst throws, and that dies out.
#[derive(Component)]
struct Flash {
    reach: f32,
    age: f32,
}

fn flash(commands: &mut Commands, at: Vec3, reach: f32) {
    commands.spawn((Flash { reach, age: 0.0 }, Shines(reach), Transform::from_translation(at)));
}

fn glow(mut commands: Commands, time: Res<Time>, mut flashes: Query<(Entity, &mut Flash, &mut Shines)>) {
    for (entity, mut flash, mut shines) in &mut flashes {
        flash.age += time.delta_secs();
        let left = 1.0 - flash.age / 0.35;
        if left <= 0.0 {
            commands.entity(entity).despawn();
        }
        shines.0 = flash.reach * left.max(0.0);
    }
}

fn only(seed: Seed) -> Seeds {
    let mut seeds = Seeds::default();
    seeds.toggle(seed);
    seeds
}

/// Light rises round whoever lets a spell go, in the colour of its seed.
fn cast_off(mut commands: Commands, mut news: MessageReader<Spelled>, casters: Query<&Body>, chips: Res<Chips>, ink: Res<Ink>) {
    for spelled in news.read() {
        let Ok(body) = casters.get(spelled.by) else { continue };
        let shades = shades(only(spelled.seed));
        ring(&mut commands, &chips, &ink, &shades, body.at + Vec3::Y * 0.12, Vec3::Y, 16, 4.0, 0.35, 0.28);
        for i in 0..10 {
            let turn = i as f32 * TAU / 10.0;
            let foot = body.at + Vec3::new(turn.cos(), 0.1, turn.sin()) * 0.55;
            streak(&mut commands, &chips, &ink, shades[i % shades.len()], foot, foot + Vec3::Y * (0.5 + (i % 3) as f32 * 0.25), 0.05, 0.24);
        }
        flash(&mut commands, body.at + Vec3::Y * 1.4, 3.5);
    }
}

/// A star of white light: long rays that stay an instant.
fn star(commands: &mut Commands, chips: &Chips, ink: &Ink, at: Vec3, mat: Mat, long: f32) {
    for i in 0..9 {
        let turn = i as f32 * 2.4;
        let way = Vec3::new(turn.cos(), ((i % 3) as f32 - 1.0) * 0.8 + 0.2, turn.sin()).normalize();
        let size = long * if i % 2 == 0 { 1.0 } else { 0.6 };
        streak(commands, chips, ink, Mat::Flower, at + way * 0.15, at + way * size, 0.13, 0.16);
        streak(commands, chips, ink, mat, at + way * size * 0.5, at + way * size * 1.35, 0.07, 0.24);
    }
}

/// Reactions are the loudest thing in a fight, each with a shape of its own.
#[allow(clippy::too_many_arguments)]
fn react(
    me: Res<crate::Me>,
    mut commands: Commands,
    mut news: MessageReader<Reacted>,
    players: Query<&Player>,
    place: Res<Place>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut orbit: ResMut<Orbit>,
    fields: Query<(Entity, &Field)>,
    shapes: Res<Shapes>,
    pieces: Query<(Entity, &Piece)>,
    mut count: Local<i32>,
) {
    for reacted in news.read() {
        *count = (*count + 1) % 1000;
        let salt = *count * 17;
        let at = reacted.at;
        let mine = players.get(reacted.by) == Ok(&me.0);
        orbit.shake = orbit.shake.max(if mine { 1.3 } else { 0.5 });
        flash(&mut commands, at + Vec3::Y * 0.4, 7.0);
        let dice = |i: i32, k: i32| hash(i, k, salt);
        match reacted.kind {
            // Ice bursts into long splinters that fly and fall.
            Reaction::Shatter => {
                star(&mut commands, &chips, &ink, at, Mat::Ice, 1.7);
                for i in 0..34 {
                    let turn = i as f32 * 2.4;
                    let out = Vec3::new(turn.cos(), dice(i, 1) * 1.4 - 0.2, turn.sin());
                    let speed = out * (4.0 + dice(i, 2) * 5.0) + Vec3::Y * 2.0;
                    let mat = if i % 3 == 0 { Mat::Flower } else { Mat::Ice };
                    let size = Vec3::new(0.07, 0.07, 0.2 + dice(i, 3) * 0.35);
                    fling(&mut commands, &chips, &ink, mat, at + out * 0.2, speed, 13.0, 0.55 + dice(i, 4) * 0.4, size);
                }
                ring(&mut commands, &chips, &ink, &[Mat::Ice, Mat::Flower], at - Vec3::Y * 0.85, Vec3::Y, 30, SPLINTERED * 4.5, 0.9, 0.34);
            }
            // What was left to bleed goes up in one column of fire.
            Reaction::Ignite => {
                star(&mut commands, &chips, &ink, at, Mat::Flame, 1.3);
                let foot = at - Vec3::Y;
                for i in 0..34 {
                    let turn = i as f32 * 2.4;
                    let out = Vec3::new(turn.cos(), 0.0, turn.sin()) * (0.15 + dice(i, 1) * 0.45);
                    let from = foot + out + Vec3::Y * dice(i, 2) * 0.8;
                    let mat = [Mat::Flame, Mat::Glow, Mat::Flame, Mat::Flower][i as usize % 4];
                    streak(&mut commands, &chips, &ink, mat, from, from + Vec3::Y * (0.6 + dice(i, 3) * 1.1), 0.07 + dice(i, 4) * 0.07, 0.3 + dice(i, 5) * 0.3);
                    fling(&mut commands, &chips, &ink, mat, from, out * 2.0 + Vec3::Y * (3.0 + dice(i, 6) * 4.0), 2.0, 0.6, Vec3::splat(0.08));
                }
                for height in [0.1, 2.4] {
                    ring(&mut commands, &chips, &ink, &[Mat::Flame, Mat::Glow], foot + Vec3::Y * height, Vec3::Y, 20, 6.0, 0.55, 0.34);
                }
            }
            // The wind takes the fire: a wide ring, and flames that wind up.
            Reaction::Firestorm => {
                ring(&mut commands, &chips, &ink, &[Mat::Flower, Mat::Glow, Mat::Flame], at + Vec3::Y * 0.4, Vec3::Y, 40, 13.0, 1.2, 0.36);
                for i in 0..48 {
                    let up = i as f32 / 48.0;
                    let turn = i as f32 * 0.55;
                    let radius = 0.6 + up * 2.0;
                    let from = at + Vec3::new(turn.cos() * radius, up * 3.6, turn.sin() * radius);
                    let way = Vec3::new(-turn.sin(), 0.35, turn.cos());
                    let mat = [Mat::Flame, Mat::Glow, Mat::Flame][i as usize % 3];
                    streak(&mut commands, &chips, &ink, mat, from, from + way * 0.8, 0.16, 0.3 + up * 0.35);
                }
                // The whirlwind that caught fire is built again in its new colours.
                for (entity, field) in &fields {
                    if field.kind == Kind::Whirlwind && field.at.distance(at) < 0.5 {
                        for (piece, shown) in &pieces {
                            if matches!(shown.of, Of::Field(of) if of == entity) {
                                commands.entity(piece).despawn();
                            }
                        }
                        let mut b = Builder { commands: &mut commands, ink: &ink, chips: &chips, of: Of::Field(entity), from: field.at };
                        blaze(&mut b, &place, &shapes, field.at, salt);
                    }
                }
            }
            // Thrown into something: a white blow, stones, and dust along the ground.
            Reaction::Slam => {
                star(&mut commands, &chips, &ink, at, Mat::Glow, 1.5);
                let foot = at - Vec3::Y * 0.9;
                ring(&mut commands, &chips, &ink, &[Mat::Path, Mat::Flower], foot, Vec3::Y, 24, 7.0, 0.6, 0.4);
                for i in 0..22 {
                    let turn = i as f32 * TAU / 22.0;
                    let speed = Vec3::new(turn.cos(), 0.0, turn.sin()) * (2.0 + dice(i, 1) * 3.0) + Vec3::Y * (2.0 + dice(i, 2) * 4.0);
                    let mat = [Mat::Rock, Mat::Path, Mat::Earth, Mat::Flower][i as usize % 4];
                    fling(&mut commands, &chips, &ink, mat, foot + Vec3::Y * 0.1, speed, 14.0, 0.6 + dice(i, 3) * 0.3, Vec3::splat(0.08 + dice(i, 4) * 0.13));
                }
                if let Some(victim) = reacted.victim {
                    let mut b = Builder { commands: &mut commands, ink: &ink, chips: &chips, of: Of::On(victim, Sign::Stunned), from: Vec3::ZERO };
                    for i in 0..5 {
                        let how = How::Turn { radius: 0.5, height: 1.9, phase: i as f32 * TAU / 5.0, speed: 6.0 };
                        let mat = if i % 2 == 0 { Mat::Glow } else { Mat::Flower };
                        b.chip(mat, Vec3::splat(0.13), how, 0.05, Vec3::ZERO, Quat::from_rotation_z(0.8));
                    }
                }
            }
        }
    }
}

/// The pieces of a whirlwind on fire.
fn blaze(b: &mut Builder, place: &Place, shapes: &Shapes, at: Vec3, salt: i32) {
    b.circle(place, at, WHIRL, 24, Mat::Flame, 0.14);
    for i in 0..11 {
        let size = (i * 3 / 10) as usize;
        let how = How::Turn { radius: 0.0, height: 0.15 + i as f32 * 0.25, phase: i as f32 * 2.4, speed: 12.0 - i as f32 * 0.35 };
        b.shape(&shapes.wind[1][size.min(3)], how, i as f32 * 0.008, Transform::from_translation(at));
    }
    for i in 0..30 {
        let dice = |k: i32| hash(i, k, salt);
        let height = 0.1 + dice(1) * 2.9;
        let how = How::Turn { radius: 0.4 + height * 0.65 + dice(2) * 0.4, height, phase: dice(3) * TAU, speed: 7.0 + dice(4) * 5.0 };
        let mat = [Mat::Flame, Mat::Glow, Mat::Flame][i as usize % 3];
        b.chip(mat, Vec3::new(0.08, 0.16, 0.08), how, 0.0, at, Quat::from_rotation_z(dice(5) - 0.5));
    }
}

/// A perfect dodge leaves an image of the hero where the blow went through, in a bright ring.
fn dodged(
    mut commands: Commands,
    mut news: MessageReader<Dodged>,
    heroes: Query<(&Body, &Children), With<Hero>>,
    limbs: Query<(&Crumbs, &GlobalTransform)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
) {
    for dodge in news.read() {
        let Ok((body, children)) = heroes.get(dodge.by) else { continue };
        // Where they were a moment ago.
        let behind = -body.velocity.with_y(0.0) * 0.09;
        for child in children.iter() {
            let Ok((crumbs, limb)) = limbs.get(child) else { continue };
            let limb = limb.compute_transform();
            // The weapon that is put away.
            if limb.scale.x < 0.1 {
                continue;
            }
            for (i, (at, size)) in crumbs.pieces().enumerate().step_by(4) {
                let at = limb.transform_point(at) + behind;
                let size = Vec3::splat(size * limb.scale.x * 1.35);
                let mat = if i % 3 == 0 { Mat::Ice } else { Mat::Flower };
                fling(&mut commands, &chips, &ink, mat, at, Vec3::Y * 0.25, -0.1, 0.55, size);
            }
        }
        let chest = body.at + Vec3::Y * 1.0;
        ring(&mut commands, &chips, &ink, &[Mat::Flower, Mat::Glow], chest, Vec3::Y, 30, 7.5, 0.55, 0.3);
        ring(&mut commands, &chips, &ink, &[Mat::Flower], body.at + Vec3::Y * 0.1, Vec3::Y, 24, 4.0, 0.4, 0.4);
        flash(&mut commands, chest, 4.5);
    }
}

fn returned(me: Res<crate::Me>, mut commands: Commands, mut news: MessageReader<Returned>, mut orbit: ResMut<Orbit>, players: Query<&Player>, chips: Res<Chips>, ink: Res<Ink>, bodies: Query<&Body>) {
    for back in news.read() {
        let towards = bodies.get(back.whom).map_or(Vec3::Z, |body| (body.at + Vec3::Y - back.at).normalize_or(Vec3::Z));
        ring(&mut commands, &chips, &ink, &[Mat::Flower, Mat::Glow], back.at, towards, 20, 6.5, 0.5, 0.28);
        star(&mut commands, &chips, &ink, back.at, Mat::Glow, 0.9);
        flash(&mut commands, back.at, 5.0);
        if players.get(back.by) == Ok(&me.0) {
            orbit.shake = orbit.shake.max(0.5);
        }
    }
}
