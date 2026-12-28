//! What a blow looks like when it lands: chips, scraps, a shaken camera, and the wake of a weapon.

use crate::{camera::Orbit, look::Ink, meshing::mesh_of};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;
use sylva_sim::{
    Player, SimSystems,
    arms::{Arms, Attack, Seed, Seeds},
    fight::{Fighter, Side, Struck},
    shield::{Guarded, Stopped},
    foe::Foe,
    magic::Burst,
    wild::Fell,
};
use sylva_worldgen::{terrain::CLOUD_LEVEL, Assembly, Dweller, Mat, Part, VoxelModel, noise::hash};

pub struct EffectsPlugin;

impl Plugin for EffectsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, prepare)
            .add_systems(Update, ((burst, blast, puff).after(SimSystems), fly))
            .add_systems(PostUpdate, trail);
    }
}

/// The part of a weapon that leaves a wake: its tip, and a point closer to the hand.
#[derive(Component, Default)]
pub struct Edge {
    pub at: Vec3,
    pub inner: Vec3,
    pub cuts: bool,
    /// The blade in the other hand: tip, inner point, and whether it cuts.
    pub second: Option<(Vec3, Vec3, bool)>,
    last: [Option<(Vec3, Vec3)>; 2],
}

#[derive(Component, Default)]
pub struct Chip {
    pub speed: Vec3,
    pub weight: f32,
    pub age: f32,
    pub life: f32,
    pub size: Vec3,
    pub floor: f32,
}

/// Colours of the light that seeds give to magic.
pub fn shades(seeds: Seeds) -> Vec<Mat> {
    let mut out = vec![Mat::Glow, Mat::Sprout];
    if seeds.has(Seed::Frost) {
        out = vec![Mat::Ice, Mat::Flower];
    }
    if seeds.has(Seed::Thorn) {
        out.push(Mat::LeafMid);
    }
    if seeds.has(Seed::Bloom) {
        out.push(Mat::Petal);
    }
    if seeds.has(Seed::Ember) {
        out.push(Mat::Flame);
    }
    if seeds.has(Seed::Gale) {
        out.push(Mat::Gale);
    }
    out
}

/// One voxel of each material that flies around.
#[derive(Resource)]
pub struct Chips(Vec<Handle<Mesh>>);

impl Chips {
    pub fn of(&self, mat: Mat) -> Mesh3d {
        Mesh3d(self.0[mat as usize - 1].clone())
    }
}

/// A thread of light between two points. It thins out where it is.
pub fn streak(commands: &mut Commands, chips: &Chips, ink: &Ink, mat: Mat, from: Vec3, to: Vec3, wide: f32, life: f32) {
    let long = from.distance(to);
    if long < 0.001 {
        return;
    }
    let size = Vec3::new(wide, wide, long * 1.12);
    commands.spawn((
        Chip { life, size, floor: f32::MIN, ..default() },
        chips.of(mat),
        MeshMaterial3d(ink.0.clone()),
        Transform::from_translation((from + to) / 2.0).with_rotation(Quat::from_rotation_arc(Vec3::Z, (to - from) / long)).with_scale(size),
        NotShadowCaster,
    ));
}

/// A loose voxel. Weight 0 keeps its direction.
pub fn spark(commands: &mut Commands, chips: &Chips, ink: &Ink, mat: Mat, at: Vec3, speed: Vec3, weight: f32, life: f32, size: f32) {
    let size = Vec3::splat(size);
    commands.spawn((
        Chip { speed, weight, life, size, floor: f32::MIN, ..default() },
        chips.of(mat),
        MeshMaterial3d(ink.0.clone()),
        Transform::from_translation(at).with_scale(size),
        NotShadowCaster,
    ));
}

/// Splinters of light that fly apart in a circle around `axis`, each one `long` metres.
#[allow(clippy::too_many_arguments)]
pub fn ring(commands: &mut Commands, chips: &Chips, ink: &Ink, mats: &[Mat], at: Vec3, axis: Vec3, count: usize, speed: f32, long: f32, life: f32) {
    let flat = Quat::from_rotation_arc(Vec3::Y, axis);
    for i in 0..count {
        let out = flat * Quat::from_rotation_y(i as f32 * TAU / count as f32) * Vec3::Z;
        // Every other one is shorter and slower.
        let share = if i % 2 == 0 { 1.0 } else { 0.62 };
        let size = Vec3::new(0.04, 0.04, long * share);
        commands.spawn((
            Chip { speed: out * speed * share, life, size, floor: f32::MIN, ..default() },
            chips.of(mats[i % mats.len()]),
            MeshMaterial3d(ink.0.clone()),
            Transform::from_translation(at + out * long * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Z, out)).with_scale(size),
            NotShadowCaster,
        ));
    }
}

/// One voxel, a metre wide, around its middle.
fn voxel(mat: Mat) -> Mesh {
    let mut model = VoxelModel::new(1, 1, 1);
    model.fill([0; 3], [1; 3], mat);
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::splat(0.5), Vec3::ZERO, Quat::IDENTITY, 1.0));
    mesh_of(&out)
}

fn prepare(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(Chips(Mat::ALL.map(|mat| meshes.add(voxel(mat))).into()));
}

fn burst(
    me: Res<crate::Me>,
    mut commands: Commands,
    mut news: MessageReader<Struck>,
    fighters: Query<(&Fighter, Option<&Player>, Option<&Foe>)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut orbit: ResMut<Orbit>,
    mut count: Local<i32>,
    mut guarded: MessageReader<Guarded>,
) {
    // Sparks off the shield: a few for a block, a burst for a parry, splinters for a guard that gives.
    for stop in guarded.read() {
        let Ok((_, player, _)) = fighters.get(stop.by) else { continue };
        let (amount, shake, mats) = match stop.how {
            Stopped::Block => (7, 0.3, [Mat::Cinnabar, Mat::Ochre, Mat::BarkDark]),
            Stopped::Parry => (26, 0.55, [Mat::Flower, Mat::Ochre, Mat::Flame]),
            Stopped::Broke => (18, 1.0, [Mat::Cinnabar, Mat::BarkDark, Mat::Ink]),
        };
        if player == Some(&me.0) {
            orbit.shake = orbit.shake.max(shake);
        }
        for i in 0..amount {
            *count = (*count + 1) % 100_000;
            let dice = |salt: i32| hash(*count, salt, 93) - 0.5;
            let speed = Vec3::new(dice(1), dice(2) + 0.25, dice(3)).normalize_or_zero() * if stop.how == Stopped::Parry { 7.0 } else { 4.0 };
            let size = Vec3::splat(0.04 + (dice(4) + 0.5) * 0.04);
            commands.spawn((
                Chip { speed, weight: 9.0, age: 0.0, life: 0.25 + (dice(5) + 0.5) * 0.25, size, floor: stop.at.y - 1.05 },
                chips.of(mats[i % mats.len()]),
                MeshMaterial3d(ink.0.clone()),
                Transform::from_translation(stop.at).with_scale(size),
                NotShadowCaster,
            ));
        }
    }
    for hit in news.read() {
        // Stopped by a shield: already shown above.
        if hit.attack == Attack::Warded {
            continue;
        }
        let Ok((victim, wounded, kind)) = fighters.get(hit.victim) else { continue };
        let struck_by_me = fighters.get(hit.by).is_ok_and(|(_, player, _)| player == Some(&me.0));
        let strong = hit.attack.blow().breaks || hit.deadly;
        if wounded == Some(&me.0) {
            orbit.shake = 1.0;
        } else if struck_by_me {
            orbit.shake = orbit.shake.max(if strong { 0.8 } else if hit.behind { 0.5 } else if hit.attack.blow().staggers { 0.35 } else { 0.12 });
        }
        let mats = match kind.map(|foe| foe.0) {
            Some(Dweller::Thistle) => [Mat::LeafMid, Mat::LeafDark, Mat::Flower, Mat::LeafLight],
            Some(Dweller::Boulder) => [Mat::Rock, Mat::RockDark, Mat::Moss, Mat::Ember],
            Some(Dweller::Crane) => [Mat::Flower, Mat::ClothLight, Mat::Cinnabar, Mat::Ember],
            Some(Dweller::Ram) => [Mat::Cloud, Mat::Cloud, Mat::RockDark, Mat::Ember],
            Some(Dweller::Bell) => [Mat::Ochre, Mat::MossDark, Mat::BarkDark, Mat::Ember],
            Some(Dweller::Lion) => [Mat::Rock, Mat::RockDark, Mat::MossDark, Mat::Ember],
            Some(Dweller::Scorpion) => [Mat::Ink, Mat::BarkDark, Mat::RockDark, Mat::Ember],
            Some(Dweller::Lizard) => [Mat::LeafDark, Mat::Ink, Mat::Ochre, Mat::Ember],
            Some(Dweller::Whirl) => [Mat::BarkDark, Mat::Ochre, Mat::Ember, Mat::Ember],
            Some(Dweller::Mantis) => [Mat::BarkDark, Mat::Rock, Mat::Flower, Mat::Ember],
            Some(_) => [Mat::Bark, Mat::BarkDark, Mat::Moss, Mat::Ember],
            None => [Mat::Cinnabar, Mat::Cloth, Mat::Cinnabar, Mat::Flower],
        };
        let towards = Vec3::new(hit.towards.x, 0.0, hit.towards.y);
        let throw = |commands: &mut Commands, mat: Mat, speed: Vec3, weight: f32, life: f32, size: Vec3, turn: Quat| {
            commands.spawn((
                Chip { speed, weight, age: 0.0, life, size, floor: hit.at.y - 1.05 },
                chips.of(mat),
                MeshMaterial3d(ink.0.clone()),
                Transform::from_translation(hit.at).with_rotation(turn).with_scale(size),
                NotShadowCaster,
            ));
        };
        let amount = if hit.deadly { 34 } else if strong { 22 } else { 12 };
        for i in 0..amount {
            *count = (*count + 1) % 100_000;
            let dice = |salt: i32| hash(*count, salt, 91);
            let around = Vec3::new(dice(1) - 0.5, dice(2) * 0.9 - 0.15, dice(3) - 0.5) * 2.0;
            let speed = towards * (1.5 + dice(4) * 3.5) + around * 2.4;
            let size = Vec3::splat(0.035 + dice(5) * 0.06);
            throw(&mut commands, mats[i % 4], speed, 12.0, 0.45 + dice(6) * 0.5, size, Quat::from_euler(EulerRot::XYZ, dice(7) * TAU, dice(8) * TAU, 0.0));
        }
        // Magic leaves its own light behind.
        if victim.side == Side::Foes {
            let shades = shades(hit.seeds);
            for i in 0..if strong { 18 } else { 9 } {
                *count = (*count + 1) % 100_000;
                let dice = |salt: i32| hash(*count, salt, 57) - 0.5;
                let speed = Vec3::new(dice(1), dice(2) + 0.2, dice(3)) * 7.0 + towards * 1.5;
                throw(&mut commands, shades[i % shades.len()], speed, 3.0, 0.35 + dice(4) * 0.3, Vec3::splat(0.07 + dice(5) * 0.05), Quat::IDENTITY);
            }
        }
        if victim.side == Side::Foes {
            let shade = shades(hit.seeds)[0];
            ring(&mut commands, &chips, &ink, &[Mat::Flower, shade], hit.at, towards, if strong { 16 } else { 10 }, if strong { 6.5 } else { 4.5 }, if strong { 0.4 } else { 0.24 }, 0.2);
        }
        // In the back: two long cuts that cross, and a wider ring.
        if hit.behind {
            let shade = shades(hit.seeds)[0];
            let across = Vec3::Y.cross(towards).normalize_or(Vec3::X);
            let at = hit.at - towards * 0.25;
            for side in [-1.0, 1.0] {
                let way = (across * side + Vec3::Y * 0.75).normalize();
                streak(&mut commands, &chips, &ink, Mat::Flower, at - way * 1.05, at + way * 1.05, 0.13, 0.2);
                streak(&mut commands, &chips, &ink, shade, at - way * 1.4, at + way * 1.4, 0.05, 0.3);
            }
            ring(&mut commands, &chips, &ink, &[shade, Mat::Flower], at, towards, 18, 8.0, 0.45, 0.24);
        }
        // A short star where it landed.
        for i in 0..7 {
            let turn = Quat::from_rotation_arc(Vec3::Z, towards) * Quat::from_rotation_z(i as f32 * TAU / 7.0 + *count as f32);
            let long = if strong { 0.5 } else { 0.32 };
            throw(&mut commands, Mat::Flower, turn * Vec3::Y * 5.0, 0.0, 0.11, Vec3::new(0.035, long, 0.035), turn);
        }
    }
}

/// An ember seed lets its fire out: a low ring, tongues that rise, and sparks that fall.
fn blast(mut commands: Commands, mut news: MessageReader<Burst>, chips: Res<Chips>, ink: Res<Ink>, mut orbit: ResMut<Orbit>, mut count: Local<i32>) {
    for burst in news.read() {
        let at = burst.at + Vec3::Y * 0.7;
        let large = if burst.strong { 1.0 } else { 0.7 };
        orbit.shake = orbit.shake.max(0.3 * large);
        ring(&mut commands, &chips, &ink, &[Mat::Flower, Mat::Flame], at, Vec3::Y, 24, 9.5 * large, 0.7 * large, 0.32);
        ring(&mut commands, &chips, &ink, &[Mat::Flame, Mat::Glow], burst.at + Vec3::Y * 0.12, Vec3::Y, 28, 7.5, 0.5, 0.38);
        for i in 0..(16.0 * large) as i32 {
            *count = (*count + 1) % 100_000;
            let dice = |salt: i32| hash(*count, salt, 19);
            let around = Vec2::from_angle(i as f32 * 2.4 + dice(1));
            let out = Vec3::new(around.x, 0.5 + dice(2) * 1.5, around.y).normalize();
            let far = 0.7 + dice(3) * 0.9;
            // Short thick tongues in the middle, white first.
            let mat = [Mat::Flower, Mat::Flame, Mat::Glow, Mat::Flame][i as usize % 4];
            streak(&mut commands, &chips, &ink, mat, at + out * 0.15, at + out * far * large, 0.24 * large, 0.24 + dice(4) * 0.16);
            let speed = out * (4.0 + dice(5) * 4.0);
            spark(&mut commands, &chips, &ink, if i % 3 == 0 { Mat::Glow } else { Mat::Flame }, at + out * 0.3, speed, 9.0, 0.45 + dice(6) * 0.5, 0.06 + dice(7) * 0.07);
        }
    }
}

/// The clouds close over whoever falls in them.
fn puff(mut commands: Commands, mut news: MessageReader<Fell>, chips: Res<Chips>, ink: Res<Ink>) {
    for fell in news.read() {
        let at = fell.at.with_y(CLOUD_LEVEL + 0.4);
        for i in 0..26 {
            let dice = |salt: i32| hash(i, salt, 31);
            let out = Quat::from_rotation_y(i as f32 * 2.4) * Vec3::Z;
            let speed = out * (1.0 + 2.6 * dice(1)) + Vec3::Y * (1.5 + 4.0 * dice(2));
            let mat = if i % 3 == 0 { Mat::Gale } else { Mat::Cloud };
            spark(&mut commands, &chips, &ink, mat, at + out * 0.5 * dice(3), speed, 4.0, 0.8 + 0.7 * dice(4), 0.16 + 0.3 * dice(5));
        }
    }
}

fn trail(mut commands: Commands, chips: Res<Chips>, ink: Res<Ink>, mut edges: Query<(&mut Edge, &Fighter, &Transform, Option<&Arms>)>) {
    for (mut edge, fighter, body, arms) in &mut edges {
        let blades = [Some((edge.at, edge.inner, edge.cuts)), edge.second];
        // Too fast for an arc: a dash leaves straight lines.
        let straight = fighter.swing == Some(Attack::Dash);
        for (which, blade) in blades.into_iter().enumerate() {
            let Some((tip, inner, cuts)) = blade else {
                edge.last[which] = None;
                continue;
            };
            let now = (tip, inner);
            let last = edge.last[which].replace(now).unwrap_or(now);
            if !cuts {
                continue;
            }
            // A crescent: bright and thick at the tip, thinner and shorter-lived towards the hand.
            let shades = shades(arms.map_or(Seeds::default(), |arms| arms.seeds));
            let (first, second) = (shades[0], shades[shades.len() - 1]);
            let mats = if fighter.side == Side::Heroes { [Mat::Flower, first, first, second, second] } else { [Mat::Ember; 5] };
            for (band, mat) in mats.into_iter().enumerate() {
                let in_by = band as f32 / 4.0;
                let (from, to) = (last.0.lerp(last.1, in_by), now.0.lerp(now.1, in_by));
                let wide = 0.075 - in_by * 0.045;
                // A weapon turns around the shoulders, so its wake is round however few frames there are.
                let pivot = body.translation + Vec3::Y * 1.1;
                let (start, end) = (from - pivot, to - pivot);
                let sweep = Quat::from_rotation_arc(start.normalize_or(Vec3::Z), end.normalize_or(Vec3::Z));
                let on_arc = |t: f32| {
                    if straight {
                        return from.lerp(to, t);
                    }
                    let long = start.length() + (end.length() - start.length()) * t;
                    pivot + Quat::IDENTITY.slerp(sweep, t) * start.normalize_or(Vec3::Z) * long
                };
                let pieces = (start.distance(end) / 0.1).ceil().min(24.0) as i32;
                for i in 0..pieces {
                    let t = (i as f32 + 0.5) / pieces as f32;
                    let (a, b) = (on_arc(i as f32 / pieces as f32), on_arc((i + 1) as f32 / pieces as f32));
                    let turn = Quat::from_rotation_arc(Vec3::Z, (b - a).normalize_or(Vec3::Z));
                    let size = Vec3::new(wide, wide, a.distance(b) * 1.05);
                    commands.spawn((
                        // The oldest part of the wake goes first.
                        Chip { speed: Vec3::ZERO, weight: 0.0, age: 0.02 * (1.0 - t), life: 0.24 - in_by * 0.12, size, floor: f32::MIN },
                        chips.of(mat),
                        MeshMaterial3d(ink.0.clone()),
                        Transform::from_translation((a + b) / 2.0).with_rotation(turn).with_scale(size),
                        NotShadowCaster,
                    ));
                }
            }
        }
    }
}

fn fly(mut commands: Commands, time: Res<Time>, mut chips: Query<(Entity, &mut Chip, &mut Transform)>) {
    let dt = time.delta_secs();
    for (entity, mut chip, mut drawn) in &mut chips {
        chip.age += dt;
        if chip.age > chip.life {
            commands.entity(entity).despawn();
            continue;
        }
        chip.speed.y -= chip.weight * dt;
        drawn.translation += chip.speed * dt;
        if chip.weight > 0.0 {
            drawn.rotate_x(dt * 9.0);
            if drawn.translation.y < chip.floor && chip.speed.y < 0.0 {
                chip.speed *= Vec3::new(0.5, -0.35, 0.5);
            }
        }
        let left = 1.0 - (chip.age / chip.life).powi(2);
        drawn.scale = if chip.weight > 0.0 { chip.size * left } else { chip.size * Vec3::new(left, left, 1.0) };
    }
}
