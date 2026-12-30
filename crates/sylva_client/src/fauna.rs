//! Life that asks for nothing: deer and hares that flee, magpies that take off, butterflies by
//! day. Nobody fights them, so they are not part of the rules: each player sees their own.

use crate::{
    hollow::{joint, moved, one, piece},
    look::Ink,
    meshing::mesh_of,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{PI, TAU};
use sylva_sim::{Body, Place, Player, SimSystems, hours::Clock};
use sylva_worldgen::{first_tree::AVENUE_END, Assembly, FindKind, Mat, World, noise::hash, terrain::WATER_LEVEL};

pub struct FaunaPlugin;

impl Plugin for FaunaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Dice>().init_resource::<Tame>().add_systems(Startup, carve).add_systems(Update, (come, live, flutter).chain().after(SimSystems));
    }
}

/// Where they appear, in metres from the hero, and where they are forgotten.
const NEAR: f32 = 38.0;
const FAR: f32 = 62.0;
const GONE: f32 = 84.0;
const BUTTERFLIES: i32 = 14;
/// How large they are, of the size they are cut in.
const SMALL: f32 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    Deer,
    Hare,
    Magpie,
}

impl Kind {
    /// Groups at the same time, and how many there are in one, at least and at most.
    fn groups(self) -> (usize, i32, i32) {
        match self {
            Kind::Deer => (2, 2, 3),
            Kind::Hare => (2, 1, 2),
            Kind::Magpie => (2, 3, 6),
        }
    }

    /// Metres at which it notices someone who walks. Twice as far when they run.
    fn wary(self) -> f32 {
        match self {
            Kind::Deer => 11.0,
            Kind::Hare => 7.0,
            Kind::Magpie => 6.0,
        }
    }

    fn speed(self) -> f32 {
        match self {
            Kind::Deer => 10.5,
            Kind::Hare => 9.0,
            Kind::Magpie => 8.0,
        }
    }
}

/// For pictures: they come close and fear nobody.
#[derive(Resource, Default)]
pub struct Tame(pub bool);

/// Throws that never come back the same way. They decide nothing that matters.
#[derive(Resource, Default)]
struct Dice(i32);

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 = (self.0 + 1) % 1_000_000;
        hash(self.0, 5, 77)
    }

    fn range(&mut self, least: f32, most: f32) -> f32 {
        least + (most - least) * self.roll()
    }
}

#[derive(Component)]
struct Animal {
    kind: Kind,
    herd: u32,
    at: Vec3,
    yaw: f32,
    wanted: f32,
    pace: f32,
    stride: f32,
    /// Seconds until it does something else, and whether it walks until then.
    wait: f32,
    walks: bool,
    /// Seconds it still runs.
    fear: f32,
    /// How high it flies, and how fast it rises.
    high: f32,
    /// How low its head is, 0 to 1.
    grazes: f32,
    size: f32,
}

#[derive(Component, Clone, Copy, PartialEq)]
enum Limb {
    Trunk,
    Head,
    /// Side, then front (-1) or back (1).
    Leg(f32, f32),
    Wing(f32),
}

#[derive(Resource)]
struct Shapes(Vec<(Kind, Limb, Vec3, Handle<Mesh>)>);

#[derive(Component)]
struct Butterfly {
    which: i32,
    at: Vec3,
    goal: Vec3,
    wait: f32,
}

#[derive(Component)]
struct Flap(f32);

fn deer() -> Vec<(Limb, Vec3, Assembly)> {
    let mut trunk = Assembly::default();
    trunk.push(piece([9, 11, 23], [4.5, 5.0, 11.5], Quat::IDENTITY, |p| {
        let q = (p.as_vec3() - Vec3::new(4.0, 5.0, 11.0)) / Vec3::new(4.4, 5.0 - (p.z as f32 - 11.0).abs() * 0.05, 11.6);
        (q.length_squared() + q.z.powi(6) * 0.3 < 1.0).then(|| match () {
            _ if q.y < -0.45 => Mat::Path,
            // The spots of a sika.
            _ if q.y > -0.1 && hash(p.x / 2, p.y / 2, p.z / 2) > 0.86 => Mat::Flower,
            _ if q.y > 0.75 => Mat::BarkDark,
            _ => Mat::Earth,
        })
    }));
    trunk.push(moved(piece([5, 7, 3], [2.5, 6.0, 1.0], Quat::from_rotation_x(-0.35), |p| Some(if p.z == 2 { Mat::Flower } else { Mat::BarkDark })), 0.0, 0.16, 0.55));
    let mut head = Assembly::default();
    head.push(piece([6, 15, 7], [3.0, 1.0, 3.5], Quat::from_rotation_x(-0.42), |p| {
        let wide = 2.9 - p.y as f32 * 0.06;
        let q = Vec2::new(p.x as f32 - 2.5, (p.z as f32 - 3.0) * 0.85);
        (q.length() < wide).then_some(if p.z < 2 { Mat::Path } else { Mat::Earth })
    }));
    head.push(moved(piece([6, 6, 11], [3.0, 3.0, 8.0], Quat::from_rotation_x(-0.12), |p| {
        let far = (10 - p.z) as f32 / 10.0;
        let q = Vec2::new(p.x as f32 - 2.5, p.y as f32 - 2.5 + far * 0.6);
        (q.length() < 3.0 - far * 1.1).then_some(match () {
            _ if p.z == 0 => Mat::Ink,
            _ if p.z == 6 && p.y == 3 && q.x.abs() > 1.6 => Mat::Ink,
            _ if p.y < 2 => Mat::Path,
            _ => Mat::Earth,
        })
    }), 0.0, 0.66, -0.3));
    for side in [-1.0f32, 1.0] {
        head.push(moved(piece([6, 3, 2], [3.0, 1.0, 1.0], Quat::from_rotation_z(side * 0.5), |_| Some(Mat::Earth)), side * 0.22, 0.78, -0.24));
        // Antlers, with two points each.
        head.push(moved(piece([2, 12, 2], [1.0, 0.0, 1.0], Quat::from_euler(EulerRot::XYZ, 0.3, 0.0, -side * 0.4), |_| Some(Mat::BarkDark)), side * 0.08, 0.8, -0.22));
        head.push(moved(piece([2, 7, 2], [1.0, 0.0, 1.0], Quat::from_euler(EulerRot::XYZ, -0.7, 0.0, -side * 0.4), |p| Some(if p.y > 5 { Mat::Path } else { Mat::BarkDark })), side * 0.18, 1.02, -0.16));
    }
    let leg = |front: bool| one(piece([4, 18, 4], [2.0, 17.0, 2.0], Quat::IDENTITY, move |p| {
        let wide = if p.y > 11 { 2.1 } else { 1.1 };
        (Vec2::new(p.x as f32 - 1.5, p.z as f32 - 1.5).length() < wide + 0.1).then_some(match p.y {
            0..=1 => Mat::Ink,
            2..=6 => if front { Mat::Path } else { Mat::Earth },
            _ => Mat::Earth,
        })
    }));
    let mut out = vec![(Limb::Trunk, Vec3::Y * 1.0, trunk), (Limb::Head, Vec3::new(0.0, 1.12, -0.46), head)];
    for (side, end) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        out.push((Limb::Leg(side, end), Vec3::new(side * 0.13, 0.86, end * 0.38), leg(end < 0.0)));
    }
    out
}

fn hare() -> Vec<(Limb, Vec3, Assembly)> {
    let mut trunk = Assembly::default();
    trunk.push(piece([7, 8, 11], [3.5, 0.0, 5.5], Quat::IDENTITY, |p| {
        let q = (p.as_vec3() - Vec3::new(3.0, 3.6, 5.6)) / Vec3::new(3.4, 3.9, 5.6);
        (q.length() < 1.0).then_some(if q.y < -0.5 { Mat::Flower } else if hash(p.x, p.y / 2, p.z / 2) > 0.7 { Mat::Path } else { Mat::Earth })
    }));
    trunk.push(moved(piece([3, 3, 3], [1.5; 3], Quat::IDENTITY, |_| Some(Mat::Flower)), 0.0, 0.16, 0.29));
    let mut head = Assembly::default();
    head.push(piece([5, 5, 6], [2.5, 1.0, 5.0], Quat::IDENTITY, |p| {
        let q = (p.as_vec3() - Vec3::new(2.0, 2.0, 3.0)) / Vec3::new(2.6, 2.6, 3.2);
        (q.length() < 1.0).then_some(if p.y == 3 && p.z == 2 && (p.x == 0 || p.x == 4) { Mat::Ink } else if p.y == 0 || p.z == 0 { Mat::Flower } else { Mat::Earth })
    }));
    for side in [-1.0f32, 1.0] {
        head.push(moved(piece([2, 8, 1], [1.0, 0.0, 0.5], Quat::from_euler(EulerRot::XYZ, 0.35, 0.0, -side * 0.16), |p| Some(if p.y > 6 { Mat::Ink } else { Mat::Path })), side * 0.06, 0.17, -0.08));
    }
    let foot = |long: i32| one(piece([2, 4, long], [1.0, 3.0, long as f32 - 1.5], Quat::IDENTITY, |p| Some(if p.y == 0 { Mat::Flower } else { Mat::Earth }).filter(|_| p.y > 0 || p.z < 5)));
    let mut out = vec![(Limb::Trunk, Vec3::Y * 0.1, trunk), (Limb::Head, Vec3::new(0.0, 0.34, -0.2), head)];
    for side in [-1.0, 1.0] {
        out.push((Limb::Leg(side, -1.0), Vec3::new(side * 0.09, 0.17, -0.17), foot(3)));
        out.push((Limb::Leg(side, 1.0), Vec3::new(side * 0.13, 0.17, 0.2), foot(6)));
    }
    out
}

fn magpie() -> Vec<(Limb, Vec3, Assembly)> {
    let mut trunk = Assembly::default();
    trunk.push(piece([6, 6, 10], [3.0, 3.0, 5.0], Quat::from_rotation_x(0.2), |p| {
        let q = (p.as_vec3() - Vec3::new(2.5, 2.5, 4.5)) / Vec3::new(2.9, 2.8, 5.2);
        (q.length() < 1.0).then_some(if q.y < 0.1 && q.z > -0.35 { Mat::Flower } else { Mat::Ink })
    }));
    // The long tail shines blue.
    trunk.push(moved(piece([3, 1, 11], [1.5, 0.5, 0.0], Quat::from_rotation_x(0.1), |p| Some(if p.x == 1 || p.z > 8 { Mat::Cloth } else { Mat::Ink })), 0.0, 0.0, 0.2));
    let mut head = Assembly::default();
    head.push(piece([4, 4, 4], [2.0, 1.0, 3.0], Quat::IDENTITY, |p| ((p.as_vec3() - 1.5).length() < 2.3).then_some(if p.y == 2 && p.z == 0 && p.x % 3 == 0 { Mat::Ochre } else { Mat::Ink })));
    head.push(moved(piece([1, 1, 3], [0.5, 0.5, 3.0], Quat::IDENTITY, |_| Some(Mat::BarkDark)), 0.0, 0.06, -0.15));
    let wing = |side: f32| one(piece([9, 1, 6], [if side < 0.0 { 9.0 } else { 0.0 }, 0.5, 2.5], Quat::IDENTITY, move |p| {
        let far = if side < 0.0 { 8 - p.x } else { p.x };
        (p.z < 6 - far / 3 && p.z >= far / 4).then_some(match far {
            0..=2 => Mat::Flower,
            _ if p.z > 3 => Mat::Cloth,
            _ => Mat::Ink,
        })
    }));
    let leg = || one(piece([1, 3, 1], [0.5, 3.0, 0.5], Quat::IDENTITY, |_| Some(Mat::BarkDark)));
    vec![
        (Limb::Trunk, Vec3::Y * 0.24, trunk),
        (Limb::Head, Vec3::new(0.0, 0.33, -0.2), head),
        (Limb::Wing(-1.0), Vec3::new(-0.1, 0.31, -0.02), wing(-1.0)),
        (Limb::Wing(1.0), Vec3::new(0.1, 0.31, -0.02), wing(1.0)),
        (Limb::Leg(-1.0, 1.0), Vec3::new(-0.06, 0.14, 0.02), leg()),
        (Limb::Leg(1.0, 1.0), Vec3::new(0.06, 0.14, 0.02), leg()),
    ]
}

fn carve(mut commands: Commands, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    let all = [(Kind::Deer, deer()), (Kind::Hare, hare()), (Kind::Magpie, magpie())];
    commands.insert_resource(Shapes(all.into_iter().flat_map(|(kind, parts)| parts.into_iter().map(move |(limb, at, shape)| (kind, limb, at, shape))).map(|(kind, limb, at, shape)| (kind, limb, at, meshes.add(mesh_of(&shape)))).collect()));
    // Two wings each, that beat around the middle.
    let wing = |mat: Mat, side: f32| mesh_of(&one(piece([4, 1, 5], [if side < 0.0 { 4.0 } else { 0.0 }, 0.5, 2.5], Quat::IDENTITY, move |p| {
        let far = if side < 0.0 { 3 - p.x } else { p.x };
        (!(far == 3 && (p.z == 2 || p.z == 4))).then_some(if far == 3 || p.z == 0 { Mat::Ink } else { mat })
    })));
    let wings = [Mat::Ochre, Mat::Flower, Mat::ClothLight].map(|mat| [-1.0, 1.0].map(|side| meshes.add(wing(mat, side))));
    for which in 0..BUTTERFLIES {
        commands.spawn((Butterfly { which, at: Vec3::ZERO, goal: Vec3::ZERO, wait: 0.0 }, Transform::from_scale(Vec3::ZERO), Visibility::default())).with_children(|on| {
            for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
                on.spawn((Flap(side), Mesh3d(wings[which as usize % 3][i].clone()), MeshMaterial3d(ink.0.clone()), Transform::default(), NotShadowCaster));
            }
        });
    }
}

/// The Gardener lets nothing stir from the avenue of the First Tree inward.
fn stilled(world: &World, p: Vec2) -> bool {
    p.distance(world.terrain.last().tree) < AVENUE_END
}

/// Dry and open ground, away from roads and from what is worth a visit.
fn suits(world: &World, p: Vec2, room: f32) -> bool {
    let shape = world.terrain.shape(p.x, p.y);
    let at = Vec3::new(p.x, shape.height, p.y);
    shape.height > WATER_LEVEL + 0.3 && shape.clouds < 0.4 && shape.river > 5.5 && shape.road > 2.5 && shape.bare < 0.4 && !world.blocked(p, room) && !stilled(world, p)
        && world.around(at).finds.iter().all(|find| !matches!(find.kind, FindKind::Camp | FindKind::Caravan | FindKind::Shrine) || find.at.distance(at) > 16.0)
}

/// Ground it can run on.
fn open(world: &World, p: Vec2, from: f32) -> bool {
    let high = world.terrain.surface(p.x, p.y);
    high > WATER_LEVEL && (high - from).abs() < 1.6 && !world.blocked(p, 0.35)
}

/// A new group comes now and then, out of sight or far enough not to be noticed.
#[allow(clippy::too_many_arguments)]
fn come(
    me: Res<crate::Me>,
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    clock: Res<Clock>,
    heroes: Query<(&Player, &Body)>,
    animals: Query<&Animal>,
    shapes: Res<Shapes>,
    ink: Res<Ink>,
    mut dice: ResMut<Dice>,
    mut wait: Local<f32>,
    mut herds: Local<u32>,
    tame: Res<Tame>,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 0.35;
    let Some((_, body)) = heroes.iter().find(|(player, _)| **player == me.0) else { return };
    if crate::roots::below(body.at) {
        return;
    }
    // No deer in the canyon or in the hollow: there is nothing for them to graze.
    let land = place.0.terrain.shape(body.at.x, body.at.z);
    let here = if land.canyon > 0.5 || land.hollow > 0.5 { [Kind::Hare, Kind::Hare, Kind::Magpie] } else { [Kind::Deer, Kind::Hare, Kind::Magpie] };
    let kind = here[(dice.roll() * 3.0) as usize % 3];
    let (most, least, many) = kind.groups();
    let mut known: Vec<u32> = animals.iter().filter(|animal| animal.kind == kind).map(|animal| animal.herd).collect();
    known.sort_unstable();
    known.dedup();
    // Birds sleep at night.
    if known.len() >= most || kind == Kind::Magpie && clock.dark() > 0.6 {
        return;
    }
    let middle = body.at.xz() + Vec2::from_angle(dice.range(0.0, TAU)) * if tame.0 { dice.range(4.0, 9.0) } else { dice.range(NEAR, FAR) };
    if !suits(&place.0, middle, 1.5) {
        return;
    }
    *herds += 1;
    let count = dice.range(least as f32, many as f32 + 0.99) as i32;
    for _ in 0..count {
        let p = middle + Vec2::from_angle(dice.range(0.0, TAU)) * dice.range(0.8, 3.4);
        if !suits(&place.0, p, 0.6) {
            continue;
        }
        let (yaw, size) = (dice.range(0.0, TAU), dice.range(0.82, 1.08));
        let at = Vec3::new(p.x, place.0.terrain.surface(p.x, p.y), p.y);
        let animal = Animal { kind, herd: *herds, at, yaw, wanted: yaw, pace: 0.0, stride: dice.range(0.0, TAU), wait: dice.range(0.5, 4.0), walks: false, fear: 0.0, high: 0.0, grazes: 1.0, size };
        commands.spawn((animal, Transform::from_translation(at).with_scale(Vec3::ZERO), Visibility::default())).with_children(|on| {
            for (_, limb, at, mesh) in shapes.0.iter().filter(|(other, ..)| *other == kind) {
                on.spawn((*limb, Mesh3d(mesh.clone()), MeshMaterial3d(ink.0.clone()), Transform::from_translation(*at)));
            }
        });
    }
}

#[allow(clippy::type_complexity)]
fn live(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    heroes: Query<&Body, With<Player>>,
    mut animals: Query<(Entity, &mut Animal, &mut Transform, &Children)>,
    mut limbs: Query<(&Limb, &mut Transform), Without<Animal>>,
    shapes: Res<Shapes>,
    mut dice: ResMut<Dice>,
    tame: Res<Tame>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs().min(0.05));
    if dt == 0.0 {
        return;
    }
    // One of them that sees something warns the others.
    let mut alarms: Vec<(u32, Vec2)> = Vec::new();
    for (_, animal, ..) in &animals {
        let seen = heroes.iter().find(|body| {
            let hurried = Vec2::new(body.velocity.x, body.velocity.z).length() > 4.5;
            !tame.0 && body.at.distance(animal.at) < animal.kind.wary() * if hurried { 1.9 } else { 1.0 }
        });
        if let Some(body) = seen {
            alarms.push((animal.herd, body.at.xz()));
        }
    }
    for (entity, mut animal, mut drawn, children) in &mut animals {
        let near = heroes.iter().map(|body| body.at.distance(animal.at)).fold(f32::MAX, f32::min);
        if near > GONE || animal.high > 34.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let at = animal.at.xz();
        let flies = animal.kind == Kind::Magpie && animal.fear > 0.0;
        if let Some((_, from)) = alarms.iter().find(|(herd, _)| *herd == animal.herd) {
            if animal.fear <= 0.0 {
                let away = (at - *from).normalize_or(Vec2::X);
                animal.wanted = (-away.x).atan2(-away.y) + dice.range(-0.5, 0.5);
            }
            // A bird that has left does not come back.
            animal.fear = if animal.kind == Kind::Magpie { 99.0 } else { dice.range(2.6, 4.2) };
        }
        animal.fear = (animal.fear - dt).max(0.0);
        animal.wait -= dt;
        let flees = animal.fear > 0.0;
        if !flees && animal.wait < 0.0 {
            animal.walks = !animal.walks && dice.roll() < 0.6;
            animal.wait = if animal.walks { dice.range(1.0, 2.6) } else { dice.range(2.0, 6.5) };
            animal.wanted = animal.yaw + dice.range(-1.4, 1.4);
        }
        let speed = match animal.kind {
            _ if flees => animal.kind.speed(),
            _ if !animal.walks => 0.0,
            Kind::Deer => 0.9,
            Kind::Hare => 1.3,
            Kind::Magpie => 0.7,
        };
        animal.pace += (speed - animal.pace) * (1.0 - (-5.0 * dt).exp());
        let gap = (animal.wanted - animal.yaw + PI).rem_euclid(TAU) - PI;
        animal.yaw += gap * (1.0 - (if flees { -9.0 } else { -2.5 } * dt).exp());
        let way = |yaw: f32| Vec2::new(-yaw.sin(), -yaw.cos());
        let next = at + way(animal.yaw) * animal.pace * dt;
        if flies {
            animal.high += dt * (2.0 + animal.high * 0.45).min(6.5);
            (animal.at.x, animal.at.z) = (next.x, next.y);
        } else if animal.pace > 0.05 {
            // Looks ahead, and turns to the first way that is free.
            let ahead = |yaw: f32| at + way(yaw) * (0.7 + animal.pace * 0.25);
            if !open(&place.0, ahead(animal.yaw), animal.at.y) {
                let free = [0.5f32, -0.5, 1.0, -1.0, 1.6, -1.6, 2.4, -2.4].into_iter().find(|turn| open(&place.0, ahead(animal.yaw + turn), animal.at.y));
                animal.wanted = animal.yaw + free.unwrap_or(PI);
            }
            if open(&place.0, next, animal.at.y) {
                (animal.at.x, animal.at.z) = (next.x, next.y);
            }
        }
        let ground = place.0.terrain.surface(animal.at.x, animal.at.z);
        animal.at.y += (ground - animal.at.y) * (1.0 - (-14.0 * dt).exp());
        animal.stride += animal.pace * dt * match animal.kind {
            Kind::Deer => if flees { 1.25 } else { 3.6 },
            Kind::Hare => if flees { 1.9 } else { 5.0 },
            Kind::Magpie => 7.0,
        };
        animal.grazes += ((!flees && !animal.walks) as i32 as f32 - animal.grazes) * (1.0 - (-3.0 * dt).exp());

        // Bounds: up in the middle of each stride, nose up on the way up and down on the way down.
        let run = (animal.pace / animal.kind.speed()).clamp(0.0, 1.0);
        let beat = animal.stride.sin();
        let leaps = if animal.kind == Kind::Magpie { 0.0 } else { run };
        let bound = match animal.kind {
            Kind::Deer => 0.62 * leaps,
            Kind::Hare => 0.12 * (animal.pace > 0.2) as i32 as f32 + 0.3 * leaps,
            Kind::Magpie => if flies { 0.0 } else { 0.08 * (animal.pace > 0.2) as i32 as f32 },
        } * beat.max(0.0);
        let pitch = animal.stride.cos() * 0.26 * leaps + if flies { 0.35 } else { 0.0 };
        let grown = drawn.scale.x + (animal.size - drawn.scale.x) * (1.0 - (-4.0 * dt).exp());
        *drawn = Transform::from_translation(animal.at + Vec3::Y * (bound + animal.high)).with_rotation(Quat::from_rotation_y(animal.yaw) * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(-gap.clamp(-0.6, 0.6) * 0.35 * run)).with_scale(Vec3::splat(grown));

        let chews = (t * 7.0 + animal.stride).sin() * 0.04;
        // Looks up from time to time.
        let alert = ((t * 0.45 + animal.size * 40.0).sin() > 0.55) as i32 as f32;
        for child in children.iter() {
            let Ok((limb, mut part)) = limbs.get_mut(child) else { continue };
            let Some((_, _, rest, _)) = shapes.0.iter().find(|(kind, other, ..)| *kind == animal.kind && other == limb) else { continue };
            let eased = |part: &Transform, wanted: Quat| part.rotation.slerp(wanted, 1.0 - (-11.0 * dt).exp());
            *part = match limb {
                Limb::Trunk => joint(*rest, Quat::IDENTITY),
                Limb::Head => {
                    let down = animal.grazes * (1.0 - alert);
                    let low = match animal.kind {
                        Kind::Deer => -2.1,
                        Kind::Hare => -0.3,
                        Kind::Magpie => -0.9 * ((t * 5.0 + animal.size * 90.0).sin() > 0.2) as i32 as f32,
                    };
                    let turn = Quat::from_rotation_y(alert * animal.grazes * (t * 0.8 + animal.size * 9.0).sin() * 0.7) * Quat::from_rotation_x(low * down + chews * animal.grazes - 0.35 * leaps);
                    joint(*rest, eased(&part, turn))
                }
                Limb::Leg(side, end) => {
                    let angle = if leaps > 0.35 {
                        // Together at a run: gathered under it, then flung out.
                        (animal.stride.cos() * -end + side * 0.12) * 0.95 - end * 0.1
                    } else {
                        (animal.stride + if side * end > 0.0 { 0.0 } else { PI }).sin() * 0.42 * (animal.pace / 0.9).min(1.0)
                    };
                    joint(*rest, eased(&part, Quat::from_rotation_x(if animal.kind == Kind::Magpie && flies { 1.2 } else { angle })))
                }
                Limb::Wing(side) => {
                    let beats = (t * 21.0 + animal.size * 50.0).sin();
                    let wanted = if flies { Quat::from_rotation_z(side * (0.15 + beats * 0.95)) } else { Quat::from_euler(EulerRot::YXZ, side * -1.25, 0.0, side * -0.95) };
                    joint(*rest, if flies { wanted } else { eased(&part, wanted) })
                }
            };
        }
    }
}

/// Butterflies go from one place to the next around the hero, by day and in dry weather.
fn flutter(
    me: Res<crate::Me>,
    time: Res<Time>,
    place: Res<Place>,
    clock: Res<Clock>,
    heroes: Query<(&Player, &Body)>,
    mut all: Query<(&mut Butterfly, &mut Transform, &Children)>,
    mut flaps: Query<(&Flap, &mut Transform), Without<Butterfly>>,
    mut dice: ResMut<Dice>,
) {
    let Some((_, body)) = heroes.iter().find(|(player, _)| **player == me.0) else { return };
    let (t, dt) = (time.elapsed_secs(), time.delta_secs().min(0.05));
    let out = clock.dark() < 0.35 && clock.rain(place.0.terrain.seed, place.0.terrain.region(body.at.xz())) < 0.2;
    for (mut one, mut drawn, children) in &mut all {
        if one.at.distance(body.at) > 26.0 {
            let p = body.at.xz() + Vec2::from_angle(dice.range(0.0, TAU)) * dice.range(5.0, 22.0);
            let shape = place.0.terrain.shape(p.x, p.y);
            if shape.height < WATER_LEVEL || shape.clouds > 0.5 || stilled(&place.0, p) {
                drawn.scale = Vec3::ZERO;
                continue;
            }
            one.at = Vec3::new(p.x, shape.height + dice.range(0.6, 1.4), p.y);
            (one.goal, one.wait) = (one.at, 0.0);
            drawn.scale = Vec3::ZERO;
        }
        one.wait -= dt;
        if one.wait < 0.0 || one.at.distance(one.goal) < 0.25 {
            let p = one.at.xz() + Vec2::from_angle(dice.range(0.0, TAU)) * dice.range(1.0, 4.0);
            one.goal = Vec3::new(p.x, place.0.terrain.surface(p.x, p.y).max(WATER_LEVEL) + dice.range(0.35, 1.7), p.y);
            one.wait = dice.range(1.5, 4.0);
        }
        let i = one.which as f32;
        let way = (one.goal - one.at).normalize_or_zero();
        // Never in a straight line.
        let stray = Vec3::new((t * 3.1 + i * 2.0).sin(), (t * 6.3 + i).sin() * 0.9, (t * 2.7 + i * 5.0).cos()) * 0.75;
        one.at += (way * 1.1 + stray) * dt;
        let size = drawn.scale.x + (if out { SMALL } else { 0.0 } - drawn.scale.x) * (1.0 - (-3.0 * dt).exp());
        let heading = way + stray * 0.5;
        *drawn = Transform::from_translation(one.at).with_rotation(Quat::from_rotation_y((-heading.x).atan2(-heading.z))).with_scale(Vec3::splat(if size < 0.01 { 0.0 } else { size }));
        for child in children.iter() {
            if let Ok((flap, mut wing)) = flaps.get_mut(child) {
                wing.rotation = Quat::from_rotation_z(flap.0 * (0.35 + (t * 17.0 + i * 3.0).sin() * 0.85));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    /// One of each, five metres from a hero who stands on open ground.
    fn meet(kind: Kind) -> (App, Entity, f32) {
        let mut app = App::new();
        app.insert_resource(crate::Me(Player(0)));
        let world = World::new(7);
        let from = (0..400).map(|i| world.home().spawn.xz() + Vec2::from_angle(i as f32 * 2.4) * (4.0 + i as f32 * 0.07)).find(|p| suits(&world, *p, 1.0)).expect("some open ground");
        let on = |p: Vec2| Vec3::new(p.x, world.terrain.surface(p.x, p.y), p.y);
        let (at, hero) = (on(from), on(from + Vec2::X * 5.0));
        app.add_plugins(bevy::time::TimePlugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
            .insert_resource(Shapes(Vec::new()))
            .insert_resource(Place(world))
            .init_resource::<Dice>()
            .init_resource::<Tame>()
            .add_systems(Update, live);
        app.world_mut().spawn((Player(0), Body::new(hero)));
        let animal = Animal { kind, herd: 1, at, yaw: 0.0, wanted: 0.0, pace: 0.0, stride: 0.0, wait: 1.0, walks: false, fear: 0.0, high: 0.0, grazes: 1.0, size: 1.0 };
        let entity = app.world_mut().spawn((animal, Transform::default())).id();
        app.world_mut().spawn(ChildOf(entity));
        (0..60 * 3).for_each(|_| app.update());
        let far = app.world().get::<Animal>(entity).map_or(f32::MAX, |animal| animal.at.distance(hero));
        (app, entity, far)
    }

    #[test]
    fn deer_and_hares_run_away() {
        for kind in [Kind::Deer, Kind::Hare] {
            let (.., far) = meet(kind);
            assert!(far > 11.0, "{kind:?} is still {far} m away");
        }
    }

    #[test]
    fn birds_take_off_and_are_gone() {
        let (mut app, bird, _) = meet(Kind::Magpie);
        assert!(app.world().get::<Animal>(bird).is_none_or(|animal| animal.high > 5.0));
        (0..60 * 9).for_each(|_| app.update());
        assert!(app.world().get_entity(bird).is_err());
    }
}
