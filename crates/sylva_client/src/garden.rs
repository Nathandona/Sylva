//! What closes and dresses the dry garden at the foot of the First Tree: the buttress roots that
//! arch over it and meet the trunk, pruned pines on its ledge, scholar's rocks on its islands and
//! along its wall, gourd lights round its rim, and the roots that shut its stair while its keeper
//! stands. The ground itself (the bowl, the raked gravel, the water) is `first_tree.rs` of the
//! world.

use crate::{
    firsttree::{limb, pad, put},
    look::Ink,
    meshing::{Strokes, standing},
    stream::Landmark,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;
use sylva_sim::{Body, Place, Player, SimSystems, fight::Vitals, gardener::Gardener};
use sylva_worldgen::{
    Assembly, Mat, Terrain,
    first_tree::{ARENA, ARENA_AT, DOOR_AT, GARDEN, ISLANDS, LEDGE, Last, STAIR_HALF, SUNK, TRUNK},
    noise::hash,
};

pub struct GardenPlugin;

impl Plugin for GardenPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (raise, shut).chain().after(SimSystems));
    }
}

/// The dressing of the garden.
#[derive(Component)]
struct Dressed;

/// The roots across the stair, and how far they have risen.
#[derive(Component)]
struct Door(f32);

/// Where the gravel of this garden lies.
struct Ground {
    floor: f32,
    middle: Vec2,
}

impl Ground {
    fn of(terrain: &Terrain) -> Ground {
        let last = terrain.last();
        let level = terrain.surface(last.tree.x, last.tree.y);
        Ground { floor: level - SUNK, middle: last.arena() }
    }

    /// A point so far from the middle of the garden, this way, this high above the gravel.
    fn at(&self, way: Vec2, far: f32, high: f32) -> Vec3 {
        let p = self.middle + way * far;
        Vec3::new(p.x, self.floor + high, p.y)
    }
}

/// The buttresses are old and silvered, so that what stands before them is seen.
fn wood(p: IVec3, salt: i32) -> Mat {
    match hash((p.x + p.z) / 3, p.y / 16, salt) {
        v if v > 0.84 => Mat::Rock,
        v if v < 0.07 => Mat::MossDark,
        v if v < 0.42 => Mat::Earth,
        v if v < 0.55 => Mat::BarkDark,
        _ => Mat::RockDark,
    }
}

fn dead(p: IVec3, salt: i32) -> Mat {
    if hash(p.x, p.y / 4, p.z + salt) > 0.55 { Mat::Rock } else { Mat::RockDark }
}

fn stone(p: IVec3, salt: i32) -> Mat {
    match hash((p.x + p.z) / 3 + salt, p.y / 6, salt) {
        v if v > 0.9 => Mat::Rock,
        v if v < 0.08 => Mat::MossDark,
        v if v < 0.3 => Mat::Ink,
        _ => Mat::RockDark,
    }
}

/// A great root that comes up behind the wall, arches over the ledge and reaches for the trunk.
fn buttress(terrain: &Terrain, ground: &Ground, last: &Last, i: usize, angle: f32) -> Assembly {
    let mut out = Assembly::default();
    let salt = i as i32 * 13 + 300;
    let dice = |n: i32| hash(salt, n, 91);
    let way = Vec2::from_angle(angle);
    // Towards the trunk they grow taller, and lean to meet it.
    let near = ((-way).dot(last.axis) * 0.5 + 0.5).powi(2);
    let tall = 12.5 + near * 8.0 + dice(1) * 2.5;
    // All of it stands outside the ring the camera keeps to, and only bends in high overhead.
    let foot = {
        let p = ground.middle + way * (ARENA + 4.5);
        Vec3::new(p.x, terrain.surface(p.x, p.y) - 1.0, p.y)
    };
    let lean = way.perp() * (dice(2) - 0.5) * 5.0;
    let knee = ground.at((way * (ARENA + 3.0) + lean).normalize(), ARENA + 3.4, tall * 0.55);
    let crown = ground.at(way, ARENA + 1.6, tall);
    let thick = 1.35 + near * 0.7 + dice(3) * 0.4;
    // Those behind it meet the trunk. The others only lean over the garden.
    let inward = Vec3::new(-way.x, 0.0, -way.y);
    let reach = if near > 0.55 {
        let trunk = Vec3::new(last.tree.x, ground.floor + tall + 5.0, last.tree.y);
        crown + (trunk - crown).normalize() * 9.0 + Vec3::Y * 0.6
    } else {
        crown + inward * (4.0 + dice(6) * 2.0) + Vec3::Y * (1.5 + dice(7) * 2.0)
    };
    // Two that wind about one another the whole way up, never straight.
    let side = Vec3::new(way.perp().x, 0.0, way.perp().y);
    let path = |t: f32| {
        let straight = if t < 0.5 { foot.lerp(knee, t * 2.0) } else { knee.lerp(crown, t * 2.0 - 1.0) };
        straight - inward * (t * std::f32::consts::PI).sin() * 0.8
    };
    const STEPS: i32 = 7;
    for strand in 0..2 {
        let at = |t: f32| {
            let turn = t * (7.0 + dice(5) * 3.0) + strand as f32 * std::f32::consts::PI;
            path(t) + (side * turn.cos() + inward * turn.sin() * 0.5) * thick * (0.75 - t * 0.35)
        };
        for k in 0..STEPS {
            let (from, to) = (k as f32 / STEPS as f32, (k + 1) as f32 / STEPS as f32);
            let wide = |t: f32| thick * (if strand == 0 { 1.05 } else { 0.7 }) * (1.0 - t * 0.55) + (1.0 - t * 3.0).max(0.0) * 0.8;
            limb(&mut out, at(from), at(to) + (at(to) - at(from)).normalize() * 0.3, wide(from), wide(to), 0.42, salt + strand * 2 + k % 2, wood);
        }
    }
    limb(&mut out, crown, reach, thick * 0.66, 0.18, 0.35, salt + 9, wood);
    // Roots that hang from the arch, short of anyone's head.
    for k in 0..3 {
        let from = knee.lerp(crown, 0.45 + k as f32 * 0.22);
        let long = 1.6 + dice(10 + k) * 3.2;
        limb(&mut out, from, from - Vec3::Y * long, 0.16, 0.05, 0.14, salt + 5 + k, dead);
    }
    if i % 3 == 1 {
        pad(&mut out, crown + Vec3::Y * 1.1, 3.4, 1.4, 0.34, salt);
    }
    out
}

/// A low web of roots between two buttresses, so that the wall has no hole.
fn weave(ground: &Ground, i: usize, from: f32, to: f32) -> Assembly {
    let mut out = Assembly::default();
    let salt = i as i32 * 7 + 500;
    let at = |a: f32, far: f32, high: f32| ground.at(Vec2::from_angle(a), far + 1.6, high);
    let middle = (from + to) / 2.0;
    let lift = |k: i32| 3.0 + hash(salt, k, 92) * 3.5;
    for (k, (a, b)) in [(from, to), (to, from)].into_iter().enumerate() {
        let k = k as i32;
        let bend = at(middle, ARENA + 1.4, lift(k) + 1.0);
        limb(&mut out, at(a, ARENA + 1.6, LEDGE - 0.6), bend, 0.85, 0.55, 0.4, salt + k, wood);
        limb(&mut out, bend, at(b, ARENA + 1.6, lift(k + 4) * 1.4), 0.55, 0.2, 0.4, salt + k + 2, wood);
    }
    out
}

/// A pine clipped into a few flat clouds, on the ledge.
fn pine(at: Vec3, inward: Vec3, salt: i32) -> Assembly {
    let mut out = Assembly::default();
    let dice = |n: i32| hash(salt, n, 93);
    let side = inward.cross(Vec3::Y);
    let knee = at + Vec3::Y * (1.4 + dice(1) * 0.8) + side * (dice(2) - 0.5) * 1.8;
    let top = at + Vec3::Y * (3.0 + dice(3) * 1.2) - side * (dice(4) - 0.5) * 1.4;
    limb(&mut out, at - Vec3::Y * 0.3, knee, 0.42, 0.3, 0.17, salt, wood);
    limb(&mut out, knee, top, 0.3, 0.14, 0.17, salt + 1, wood);
    let arm = knee + inward * 0.5 + side * (dice(5) - 0.5) * 3.2 + Vec3::Y * 0.4;
    limb(&mut out, knee, arm, 0.17, 0.09, 0.14, salt + 2, wood);
    pad(&mut out, top + Vec3::Y * 0.35, 1.35, 0.65, 0.2, salt + 3);
    pad(&mut out, arm + Vec3::Y * 0.25, 0.95, 0.45, 0.2, salt + 4);
    out
}

/// A scholar's rock: a twisted dark stone, narrow at the foot, with holes through it.
fn rock(out: &mut Assembly, foot: Vec3, tall: f32, wide: f32, salt: i32) {
    const GRAIN: f32 = 0.16;
    let (w, h) = ((wide * 2.6 / GRAIN) as i32, (tall / GRAIN) as i32);
    let middle = w as f32 / 2.0;
    put(out, [w, h, w], [middle, 0.0, middle], foot, Quat::from_rotation_y(salt as f32), GRAIN, |p| {
        let t = p.y as f32 / h as f32;
        let q = Vec2::new(p.x as f32 + 0.5 - middle, p.z as f32 + 0.5 - middle) * GRAIN;
        let lean = Vec2::new((t * 4.0 + salt as f32).sin(), (t * 3.0 + salt as f32).cos()) * wide * 0.28;
        // Waisted, swelling towards the top, then broken off.
        let girth = wide * (0.55 + 0.45 * (t * 2.2 - 0.4).sin().abs()) * if t > 0.85 { 0.6 } else { 1.0 };
        let around = (q - lean).to_angle();
        let ragged = 1.0 + (around * 3.0 + t * 9.0).sin() * 0.22 + (around * 7.0 - t * 17.0).cos() * 0.1;
        let hole = ((p.x as f32 * 0.9 + p.y as f32 * 0.7).sin() + (p.z as f32 * 0.8 - p.y as f32 * 0.9).sin() + (p.x as f32 * 0.6 + p.z as f32).cos()) > 1.9;
        ((q - lean).length() < girth * ragged && !(hole && t > 0.15)).then(|| stone(p, salt))
    });
}

/// A gourd of light on a short stem.
fn light(out: &mut Assembly, at: Vec3) {
    put(out, [3, 5, 3], [1.5, 0.0, 1.5], at, Quat::IDENTITY, 0.12, |_| Some(Mat::RockDark));
    put(out, [7, 6, 7], [3.5, 0.0, 3.5], at + Vec3::Y * 0.55, Quat::from_rotation_y(0.7), 0.12, |p| {
        let q = p.as_vec3() + 0.5 - Vec3::new(3.5, 3.0, 3.5);
        (q.length() < 3.4).then_some(if p.y == 2 || p.y == 3 { Mat::Glow } else { Mat::Ochre })
    });
    put(out, [3, 4, 3], [1.5, 0.0, 1.5], at + Vec3::Y * 1.2, Quat::from_rotation_y(0.2), 0.12, |p| Some(if p.y == 3 { Mat::BarkDark } else { Mat::Ochre }));
}

/// Everything that stands around and in the garden.
fn dressing(terrain: &Terrain) -> Vec<Assembly> {
    let last = terrain.last();
    let ground = Ground::of(terrain);
    let out = last.axis.to_angle();
    let mut shapes = Vec::new();
    // Buttresses all round, but not across the way in.
    const COUNT: usize = 15;
    let gap = 0.27;
    let around: Vec<f32> = (0..COUNT).map(|i| out + gap + (TAU - gap * 2.0) * i as f32 / (COUNT - 1) as f32).collect();
    for (i, angle) in around.iter().enumerate() {
        shapes.push(buttress(terrain, &ground, &last, i, *angle));
    }
    for (i, pair) in around.windows(2).enumerate() {
        shapes.push(weave(&ground, i, pair[0], pair[1]));
    }
    // Pines on the ledge, between the roots.
    for (i, pair) in around.windows(2).enumerate().filter(|(i, _)| i % 2 == 0) {
        let way = Vec2::from_angle((pair[0] + pair[1]) / 2.0);
        let inward = Vec3::new(-way.x, 0.0, -way.y);
        shapes.push(pine(ground.at(way, ARENA + 0.2, LEDGE), inward, 600 + i as i32 * 5));
    }
    // Rocks in the islands and by the water, and lights round the rim.
    let mut rocks = Assembly::default();
    for (i, (_, _, radius)) in ISLANDS.iter().enumerate() {
        let at = last.island(i);
        let foot = Vec3::new(at.x, ground.floor + 0.6, at.y);
        rock(&mut rocks, foot, 1.7 + radius * 0.45, radius * 0.34, i as i32 + 3);
        rock(&mut rocks, foot + Vec3::new(radius * 0.22, 0.0, radius * -0.18), 1.6, radius * 0.22, i as i32 + 11);
    }
    for (i, pair) in around.windows(2).enumerate().filter(|(i, _)| i % 2 == 1) {
        let way = Vec2::from_angle((pair[0] + pair[1]) / 2.0);
        rock(&mut rocks, ground.at(way, ARENA - 0.4, LEDGE - 0.4), 2.6 + hash(i as i32, 4, 94) * 2.0, 0.9, i as i32 + 20);
    }
    shapes.push(rocks);
    let mut lights = Assembly::default();
    for i in 0..18 {
        let way = Vec2::from_angle(out + TAU * (i as f32 + 0.5) / 18.0);
        let at = ground.middle + way * (GARDEN + 0.4);
        if last.measure(at).1.abs() < STAIR_HALF + 1.5 && last.measure(at).0 > ARENA_AT {
            continue;
        }
        light(&mut lights, ground.at(way, GARDEN + 0.4, LEDGE));
    }
    shapes.push(lights);
    // More roots under the trunk, where the bowl has been dug from beneath it.
    let mut under = Assembly::default();
    let side = last.axis.perp();
    for i in 0..9 {
        let share = i as f32 / 8.0 - 0.5;
        let way = (last.axis + side * share * 2.4).normalize();
        let from = last.tree + way * TRUNK * 0.55;
        let to = last.tree + way * (TRUNK + 1.2 + hash(i, 5, 95) * 2.0) + side * (hash(i, 6, 95) - 0.5) * 2.0;
        let top = Vec3::new(from.x, ground.floor + SUNK + 3.5, from.y);
        let foot = Vec3::new(to.x, terrain.surface(to.x, to.y) - 0.8, to.y);
        let knee = top.lerp(foot, 0.5) + Vec3::new(way.x, 0.0, way.y) * 1.8 + Vec3::Y * 0.8;
        limb(&mut under, top, knee, 1.5, 1.05, 0.45, 700 + i, wood);
        limb(&mut under, knee, foot, 1.05, 0.3, 0.45, 720 + i, wood);
    }
    shapes.push(under);
    shapes
}

/// The roots that cross the stair, about the line where it is shut. Low, so that the camera,
/// which often stands behind them, looks over.
fn door(terrain: &Terrain) -> (Assembly, Vec3) {
    let last = terrain.last();
    let at = last.at(DOOR_AT, 0.0);
    let foot = Vec3::new(at.x, terrain.surface(at.x, at.y) - 0.2, at.y);
    let side = Vec3::new(-last.axis.y, 0.0, last.axis.x);
    let on = Vec3::new(last.axis.x, 0.0, last.axis.y);
    let mut out = Assembly::default();
    for i in 0..10 {
        let from = if i % 2 == 0 { -1.0 } else { 1.0 };
        let dice = |n: i32| hash(i, n, 96);
        let start = side * from * (STAIR_HALF + 0.4 - (i / 2) as f32 * 1.3) + on * (dice(1) - 0.5) * 0.7;
        let end = start - side * from * (2.0 + dice(2) * 1.6) + Vec3::Y * (0.2 + dice(3) * 0.8);
        let knee = start.lerp(end, 0.45) + Vec3::Y * (0.8 + dice(4) * 0.8);
        limb(&mut out, start, knee, 0.34, 0.24, 0.17, 800 + i, wood);
        limb(&mut out, knee, end, 0.24, 0.08, 0.17, 820 + i, wood);
    }
    (out, foot)
}

fn raise(mut commands: Commands, place: Res<Place>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>, standing_already: Query<(), With<Dressed>>) {
    if !standing_already.is_empty() {
        return;
    }
    let terrain = place.0.terrain;
    for shape in dressing(&terrain) {
        let builder = standing(&shape, Strokes::Short);
        // No shadows of their own: they stand high and would darken the whole garden.
        commands.spawn((Dressed, Mesh3d(meshes.add(builder.build())), MeshMaterial3d(ink.0.clone()), Transform::default(), Landmark, NotShadowCaster));
    }
    let (shape, foot) = door(&terrain);
    let mesh = meshes.add(standing(&shape, Strokes::Short).build());
    commands.spawn((Door(0.0), Mesh3d(mesh), MeshMaterial3d(ink.0.clone()), Transform::from_translation(foot).with_scale(Vec3::ZERO), Landmark));
}

/// The roots rise over the stair while its keeper stands, and draw back for whoever comes.
fn shut(
    time: Res<Time>,
    place: Res<Place>,
    keepers: Query<&Vitals, With<Gardener>>,
    heroes: Query<&Body, With<Player>>,
    mut doors: Query<(&mut Door, &mut Transform)>,
) {
    let last = place.0.terrain.last();
    let fighting = keepers.iter().any(|vitals| !vitals.is_down());
    let coming = heroes.iter().any(|body| {
        let (out, aside) = last.measure(body.at.xz());
        (DOOR_AT - 0.3..DOOR_AT + 7.0).contains(&out) && aside.abs() < GARDEN
    });
    let wanted = if fighting && !coming { 1.0 } else { 0.0 };
    for (mut door, mut drawn) in &mut doors {
        door.0 += (wanted - door.0).clamp(-time.delta_secs() * 2.0, time.delta_secs() * 0.8);
        let size = if door.0 < 0.01 { Vec3::ZERO } else { Vec3::new(1.0, door.0, 1.0) };
        if drawn.scale != size {
            drawn.scale = size;
        }
    }
}
