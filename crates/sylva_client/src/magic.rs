//! How magic looks: seeds of light in flight, roots that break the ground, frost, blossom, and
//! the light all of it throws around.

use crate::{
    effects::{Chip, Chips, Edge, shades},
    hero::{Hero, Limb},
    look::{Ink, MAX_FLASHES, flashes},
    meshing::mesh_of,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;
use sylva_sim::{
    Body, Place, SimSystems,
    arms::{Arms, Attack, Seed, Seeds},
    fight::{Fighter, Side},
    magic::{Fizzled, Roots, Shot},
};
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel, noise::hash};

pub struct MagicPlugin;

impl Plugin for MagicPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, carve)
            .add_systems(Update, (dress_staff, dress_shots, move_shots, sprout, grow, fizzle, cold).after(SimSystems))
            .add_systems(PostUpdate, (gather, light).chain().before(TransformSystems::Propagate));
    }
}

/// Distance between two spikes of a line of roots.
const SPACING: f32 = 0.42;

#[derive(Resource)]
struct Shapes {
    root: Vec<Handle<Mesh>>,
    ice: Vec<Handle<Mesh>>,
    burnt: Vec<Handle<Mesh>>,
    flower: Handle<Mesh>,
}

/// `tip` is what glows at its end: the colour of who called it.
fn spike(salt: i32, icy: bool, tip: Mat) -> Assembly {
    let model = VoxelModel::from_fn(IVec3::new(9, 22, 9), |p| {
        let y = p.y as f32 / 22.0;
        // Roots twist, ice is straight.
        let bend = if icy { Vec2::ZERO } else { Vec2::new((y * 5.0 + salt as f32).sin(), (y * 4.0).cos() - 1.0) * 1.5 };
        let at = Vec2::new(p.x as f32 - 4.0, p.z as f32 - 4.0) - bend * y;
        let wide = if icy { (3.3 - y * 1.0) * (1.0 - y).powf(0.6) + 0.5 } else { 3.0 * (1.0 - y * 0.85) };
        let r = if icy { at.abs().element_sum() * 0.8 } else { at.length() };
        (r < wide).then(|| match hash(p.x, p.y / 4, p.z + salt) {
            _ if icy => if hash(p.x, p.y / 6, salt) > 0.6 { Mat::Flower } else { Mat::Ice },
            _ if y > 0.82 => tip,
            v if v > 0.75 => Mat::Moss,
            v if v < 0.3 => Mat::Bark,
            _ => Mat::BarkDark,
        })
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::new(4.5, 0.0, 4.5), Vec3::ZERO, Quat::IDENTITY, 0.06));
    out
}

fn flower() -> Assembly {
    let model = VoxelModel::from_fn(IVec3::new(9, 9, 9), |p| {
        let (x, z) = (p.x as f32 - 4.0, p.z as f32 - 4.0);
        let r = x.hypot(z);
        let cup = 5.0 + r * 0.6;
        let petal = (z.atan2(x) * 2.5).cos().abs() * 2.2 + 2.4;
        match p.y {
            0..=4 => (r < 0.6).then_some(Mat::LeafMid),
            _ if r < 1.2 && p.y < 7 => Some(Mat::Ochre),
            _ => (r < petal && (p.y as f32 - cup).abs() < 0.8).then_some(if r > 3.0 { Mat::Flower } else { Mat::Petal }),
        }
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::new(4.5, 0.0, 4.5), Vec3::ZERO, Quat::IDENTITY, 0.045));
    out
}

fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(Shapes {
        root: (0..3).map(|i| meshes.add(mesh_of(&spike(i, false, Mat::Sprout)))).collect(),
        ice: (0..3).map(|i| meshes.add(mesh_of(&spike(i, true, Mat::Ice)))).collect(),
        burnt: (0..3).map(|i| meshes.add(mesh_of(&spike(i, false, Mat::Ember)))).collect(),
        flower: meshes.add(mesh_of(&flower())),
    });
}

/// Turns round the crook of the staff, one for each seed planted in it.
#[derive(Component)]
struct Mote {
    seed: Seed,
    owner: Entity,
}

pub fn shade(seed: Seed) -> Mat {
    match seed {
        Seed::Frost => Mat::Ice,
        Seed::Thorn => Mat::Sprout,
        Seed::Bloom => Mat::Petal,
    }
}

fn dress_staff(
    mut commands: Commands,
    time: Res<Time>,
    limbs: Query<(Entity, &Limb, &ChildOf), Added<Limb>>,
    heroes: Query<&Arms, With<Hero>>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut motes: Query<(&Mote, &mut Transform)>,
) {
    for (limb, kind, owner) in &limbs {
        if matches!(kind, Limb::Staff) {
            for seed in Seed::ALL {
                commands.spawn((
                    Mote { seed, owner: owner.parent() },
                    chips.of(shade(seed)),
                    MeshMaterial3d(ink.0.clone()),
                    Transform::from_scale(Vec3::ZERO),
                    NotShadowCaster,
                    ChildOf(limb),
                ));
            }
        }
    }
    let t = time.elapsed_secs();
    for (mote, mut drawn) in &mut motes {
        let planted = heroes.get(mote.owner).is_ok_and(|arms| arms.seeds.has(mote.seed));
        let angle = t * 2.2 + mote.seed as i32 as f32 * TAU / 3.0;
        // The seed's place in the crook, in the staff's own space.
        drawn.translation = Vec3::new(0.16, 1.2, 0.0) + Vec3::new(angle.cos() * 0.26, (t * 1.7 + angle).sin() * 0.1, angle.sin() * 0.26);
        drawn.rotation = Quat::from_euler(EulerRot::XYZ, t * 2.0, angle, 0.0);
        let size = if planted { 0.075 } else { 0.0 };
        let eased = drawn.scale.x + (size - drawn.scale.x) * (1.0 - (-10.0 * time.delta_secs()).exp());
        drawn.scale = Vec3::splat(eased);
    }
}

/// A light, bright or not, that magic throws around it. Reach in metres.
#[derive(Component)]
pub struct Shines(pub f32);

/// Threats burn red, whatever they throw.
fn light_of(side: Side, seeds: Seeds) -> Vec<Mat> {
    if side == Side::Foes { vec![Mat::Ember, Mat::Cinnabar] } else { shades(seeds) }
}

fn dress_shots(mut commands: Commands, new: Query<(Entity, &Shot), Added<Shot>>, chips: Res<Chips>, ink: Res<Ink>) {
    for (entity, shot) in &new {
        let great = shot.attack == Attack::GreatBolt;
        let size = if great { 0.24 } else if shot.side == Side::Foes { 0.19 } else { 0.14 } * if shot.seeds.has(Seed::Thorn) { 0.8 } else { 1.0 };
        let shades = light_of(shot.side, shot.seeds);
        commands
            .entity(entity)
            .insert((Transform::from_translation(shot.at), Visibility::default(), Shines(if great { 4.5 } else { 3.0 })))
            .with_children(|shot| seed_of_light(shot, &shades, size, &chips, &ink));
    }
}

/// A bright heart in a shell of crossed blocks.
fn seed_of_light(parent: &mut ChildSpawnerCommands, shades: &[Mat], size: f32, chips: &Chips, ink: &Ink) {
    for (i, long) in [Vec3::new(1.0, 1.0, 1.7), Vec3::new(1.45, 0.7, 0.9), Vec3::new(0.7, 1.45, 0.9)].into_iter().enumerate() {
        parent.spawn((
            chips.of(shades[i % shades.len()]),
            MeshMaterial3d(ink.0.clone()),
            Transform::from_scale(long * size),
            NotShadowCaster,
        ));
    }
}

fn spark(at: Vec3, speed: Vec3, weight: f32, life: f32, size: f32) -> (Chip, Transform, NotShadowCaster) {
    let size = Vec3::splat(size);
    (Chip { speed, weight, life, size, floor: f32::MIN, ..default() }, Transform::from_translation(at).with_scale(size), NotShadowCaster)
}

fn move_shots(
    mut commands: Commands,
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    mut shots: Query<(&Shot, &mut Transform)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut count: Local<i32>,
) {
    for (shot, mut drawn) in &mut shots {
        let last = drawn.translation;
        drawn.translation = shot.before.lerp(shot.at, fixed.overstep_fraction());
        drawn.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, shot.way) * Quat::from_rotation_z(time.elapsed_secs() * 14.0);
        let shades = light_of(shot.side, shot.seeds);
        let size = if shot.attack == Attack::GreatBolt { 0.13 } else { 0.08 };
        for i in 0..2 {
            *count = (*count + 1) % 100_000;
            let dice = |salt: i32| hash(*count, salt, 23) - 0.5;
            let at = last.lerp(drawn.translation, i as f32 * 0.5) + Vec3::new(dice(1), dice(2), dice(3)) * size * 1.6;
            let drift = Vec3::new(dice(4), dice(5) + 0.3, dice(6)) * 0.9 + shot.way * 2.0;
            let mat = shades[*count as usize % shades.len()];
            commands.spawn((spark(at, drift, 0.6, 0.3 + dice(7) * 0.2, size * (1.0 + dice(8))), chips.of(mat), MeshMaterial3d(ink.0.clone())));
        }
    }
}

/// One piece of a line of roots: it bursts out, stands, and goes back.
#[derive(Component)]
struct Spike {
    age: f32,
    life: f32,
    size: f32,
    flower: bool,
}

/// How many spikes of a line are out.
#[derive(Component)]
struct Opened(i32);

fn sprout(
    mut commands: Commands,
    mut lines: Query<(Entity, &Roots, Option<&mut Opened>)>,
    place: Res<Place>,
    shapes: Res<Shapes>,
    chips: Res<Chips>,
    ink: Res<Ink>,
) {
    for (entity, line, opened) in &mut lines {
        let mut done = opened.as_ref().map_or(0, |opened| opened.0);
        let icy = line.seeds.has(Seed::Frost);
        let salt = (line.from.x * 31.0 + line.from.z * 17.0 + line.way.x * 77.0) as i32;
        while (done + 1) as f32 * SPACING < line.reached {
            done += 1;
            let dice = |which: i32| hash(done, salt, which);
            let along = done as f32 * SPACING;
            let side = (dice(1) - 0.5) * 0.7;
            let flat = line.from.xz() + line.way * (along + 0.3) + line.way.perp() * side;
            let ground = Vec3::new(flat.x, place.0.floor(flat.x, flat.y, line.from.y), flat.y);
            // Taller towards the end, and leaning the way they run.
            let size = (0.45 + 0.55 * along / line.length) * (0.8 + dice(2) * 0.45) * if icy { 1.0 } else { 1.35 };
            let out = Vec3::new(line.way.x, 0.0, line.way.y);
            let lean = Quat::from_rotation_arc(Vec3::Y, (Vec3::Y + out * (0.35 + dice(3) * 0.4) + out.cross(Vec3::Y) * (dice(4) - 0.5) * 0.9).normalize());
            let turn = lean * Quat::from_rotation_y(dice(5) * TAU);
            let mut spawn = |mesh: &Handle<Mesh>, at: Vec3, turn: Quat, size: f32, life: f32, flower: bool| {
                commands.spawn((
                    Spike { age: 0.0, life, size, flower },
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(ink.0.clone()),
                    Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::splat(0.001)),
                ));
            };
            let foe = line.side == Side::Foes;
            let kinds = if foe { &shapes.burnt } else if icy { &shapes.ice } else { &shapes.root };
            let stays = if icy { 1.5 } else { 0.75 } + dice(6) * 0.35;
            spawn(&kinds[done as usize % 3], ground - Vec3::Y * 0.08, turn, size, stays, false);
            if done % 2 == 0 {
                let beside = ground + line.way.perp().extend(0.0).xzy() * (dice(7) - 0.5).signum() * 0.35;
                spawn(&kinds[(done as usize + 1) % 3], beside - Vec3::Y * 0.1, turn * Quat::from_rotation_x(0.35), size * 0.55, stays * 0.9, false);
            }
            if line.seeds.has(Seed::Bloom) {
                for k in 0..2 {
                    let around = Vec2::from_angle(dice(8 + k) * TAU) * (0.3 + dice(10 + k) * 0.6);
                    let (x, z) = (ground.x + around.x, ground.z + around.y);
                    let at = Vec3::new(x, place.0.floor(x, z, ground.y), z);
                    let life = (line.lasts() - line.age - dice(12 + k) * 0.6).max(0.5);
                    spawn(&shapes.flower, at, Quat::from_rotation_y(dice(14 + k) * TAU) * Quat::from_rotation_x(0.2), 0.7 + dice(16 + k) * 0.6, life, true);
                }
            }
            // Earth thrown up.
            for k in 0..5 {
                let speed = Vec3::new(dice(20 + k) - 0.5, 0.9 + dice(30 + k), dice(40 + k) - 0.5) * 3.2;
                let mat = [Mat::Earth, Mat::Moss, if foe { Mat::Ember } else if icy { Mat::Ice } else { Mat::Sprout }][k as usize % 3];
                let (mut chip, at, plain) = spark(ground + Vec3::Y * 0.1, speed, 12.0, 0.55, 0.05 + dice(50 + k) * 0.06);
                chip.floor = ground.y;
                commands.spawn((chip, at, plain, chips.of(mat), MeshMaterial3d(ink.0.clone())));
            }
        }
        match opened {
            Some(mut opened) => {
                opened.0 = done;
            }
            None => {
                commands.entity(entity).insert(Opened(done));
            }
        }
    }
}

fn grow(mut commands: Commands, time: Res<Time>, mut spikes: Query<(Entity, &mut Spike, &mut Transform)>) {
    for (entity, mut spike, mut drawn) in &mut spikes {
        spike.age += time.delta_secs();
        let (rise, fall) = if spike.flower { (0.45, 0.5) } else { (0.11, 0.3) };
        if spike.age > spike.life + fall {
            commands.entity(entity).despawn();
            continue;
        }
        // Shoots past its height, then settles.
        let t = (spike.age / rise).min(2.0);
        let up = if t < 1.0 { t * (2.0 - t) * 1.18 } else { 1.0 + 0.18 * (2.0 - t).powi(2) };
        let down = ((spike.age - spike.life) / fall).clamp(0.0, 1.0);
        let left = 1.0 - down * down;
        let wide = spike.size * if spike.flower { up * left } else { 0.6 + 0.4 * left };
        drawn.scale = Vec3::new(wide, spike.size * (up * left).max(0.001), wide);
    }
}

fn fizzle(mut commands: Commands, mut news: MessageReader<Fizzled>, chips: Res<Chips>, ink: Res<Ink>) {
    for end in news.read() {
        let shades = light_of(end.side, end.seeds);
        for i in 0..10 {
            let dice = |salt: i32| hash(i, salt, (end.at.x * 50.0) as i32) - 0.5;
            let speed = Vec3::new(dice(1), dice(2), dice(3)) * 4.0;
            commands.spawn((spark(end.at, speed, 2.0, 0.4 + dice(4) * 0.2, 0.06), chips.of(shades[i as usize % shades.len()]), MeshMaterial3d(ink.0.clone())));
        }
    }
}

/// Flakes fall off whoever is cold.
fn cold(
    mut commands: Commands,
    time: Res<Time>,
    bodies: Query<(&Body, &Fighter)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut wait: Local<f32>,
    mut count: Local<i32>,
) {
    *wait += time.delta_secs();
    if *wait < 0.045 {
        return;
    }
    *wait = 0.0;
    for (body, _) in bodies.iter().filter(|(_, fighter)| fighter.chill > 0.0) {
        *count = (*count + 1) % 100_000;
        let dice = |salt: i32| hash(*count, salt, 71);
        let around = Vec2::from_angle(dice(1) * TAU) * 0.5;
        let at = body.at + Vec3::new(around.x, 0.3 + dice(2) * 1.4, around.y);
        let mat = if *count % 3 == 0 { Mat::Flower } else { Mat::Ice };
        commands.spawn((spark(at, Vec3::NEG_Y * 0.4, 0.8, 0.7, 0.07 + dice(3) * 0.06), chips.of(mat), MeshMaterial3d(ink.0.clone())));
    }
}

/// Light runs into the staff while a cast is prepared.
fn gather(
    mut commands: Commands,
    time: Res<Time>,
    casters: Query<(Entity, &Fighter, &Edge, &Arms), With<Hero>>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut orbs: Query<(Entity, &Orb, &mut Transform, &mut Shines)>,
    mut count: Local<i32>,
) {
    for (caster, fighter, edge, arms) in &casters {
        let winding = fighter.winding_up().then_some(fighter.swing).flatten().filter(|attack| !attack.is_swing());
        let orb = orbs.iter_mut().find(|(_, orb, ..)| orb.0 == caster);
        let Some(attack) = winding else {
            if let Some((entity, ..)) = orb {
                commands.entity(entity).despawn();
            }
            continue;
        };
        let shades = shades(arms.seeds);
        let ready = fighter.since / attack.blow().windup;
        let size = 0.1 + ready * 0.08 + fighter.charge * 0.24 + (time.elapsed_secs() * 40.0).sin() * 0.015 * (1.0 + fighter.charge);
        if let Some((_, _, mut drawn, mut shines)) = orb {
            drawn.translation = edge.at;
            drawn.rotate_local(Quat::from_scaled_axis(Vec3::new(5.0, 9.0, 3.0) * time.delta_secs()));
            drawn.scale = Vec3::splat(size);
            shines.0 = 2.5 + fighter.charge * 4.0;
        } else {
            commands
                .spawn((Orb(caster), Shines(2.5), Transform::from_translation(edge.at).with_scale(Vec3::splat(size)), Visibility::default()))
                .with_children(|orb| seed_of_light(orb, &shades, 0.8, &chips, &ink));
        }
        *count = (*count + 1) % 100_000;
        let dice = |salt: i32| hash(*count, salt, 37) - 0.5;
        let out = Vec3::new(dice(1), dice(2), dice(3)).normalize_or(Vec3::Y) * (0.5 + fighter.charge * 0.5);
        let mat = shades[*count as usize % shades.len()];
        commands.spawn((spark(edge.at + out, out / -0.22, 0.0, 0.2, 0.05), chips.of(mat), MeshMaterial3d(ink.0.clone())));
    }
}

/// The light held at the tip of a staff.
#[derive(Component)]
struct Orb(Entity);

/// The closest lights to the camera colour what is around them.
fn light(
    lights: Query<(&Transform, &Shines)>,
    lines: Query<&Roots>,
    camera: Single<(&Transform, &mut DistanceFog), With<Camera3d>>,
) {
    let (camera, mut fog) = camera.into_inner();
    let mut all: Vec<Vec4> = lights.iter().map(|(at, shines)| at.translation.extend(shines.0)).collect();
    for line in &lines {
        let front = line.from + Vec3::new(line.way.x, 0.0, line.way.y) * line.reached + Vec3::Y * 0.7;
        let left = 1.0 - (line.age / 0.9).min(1.0);
        if left > 0.0 {
            all.push(front.extend(4.0 * left));
        }
    }
    all.sort_by(|a, b| {
        let away = |v: &Vec4| v.truncate().distance_squared(camera.translation);
        away(a).total_cmp(&away(b))
    });
    all.resize(MAX_FLASHES, Vec4::ZERO);
    *fog = flashes([all[0], all[1], all[2]]);
}
