//! What a planted seed changes on the screen: a wave that leaves the heart-tree and repaints the
//! world (colours are in the biome files, `ink.wesl` spreads them), ice or lotuses that come out
//! of the ground, and lights in the tree that take the colour of the seed.

use crate::{
    camera::Orbit,
    effects::{Chips, ring, spark, streak},
    hero::ramp,
    look::{Ink, look_of},
    magic::shade,
    meshing::mesh_of,
};
use bevy::prelude::*;
use std::f32::consts::TAU;
use sylva_sim::{
    Body, Place, Player, SimSystems,
    arms::{Arms, Seed},
    hours::Clock,
    loot::Luck,
    wear::Wear,
    region::{GROWS, LOTUS_REACH, Lotus, Planted, Regions},
};
use sylva_worldgen::{Assembly, HOME, Mat, RegionId, Part, VoxelModel, noise::hash, props};

pub struct GrownPlugin;

impl Plugin for GrownPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Wave>().init_resource::<Air>().add_systems(Update, (follow, breathe, raise, open, call, lamps).chain().after(SimSystems));
    }
}

/// The planting that is still spreading: where, and for how long.
#[derive(Resource, Default)]
pub struct Wave(Option<(RegionId, f32)>);

impl Wave {
    pub fn is_in(&self, region: RegionId) -> bool {
        self.0.is_some_and(|(id, _)| id == region)
    }

    /// How far it has come, in metres.
    fn reach(&self) -> f32 {
        match self.0 {
            // By then only mountains are left, too far to be seen changing.
            Some((_, age)) if age < 7.0 => 0.5 + age * 7.0 + age * age * 4.0,
            _ => 1.0e6,
        }
    }
}

/// Sky, light and mist, on their way from one look to another (see `look_of` in `look.rs`).
#[derive(Resource, Default)]
pub struct Air {
    from: usize,
    to: usize,
    share: f32,
    reach: f32,
    begun: bool,
    /// 0 by day, 1 when the sun is on the horizon, 2 at night, and how hard it rains.
    pub dark: f32,
    pub rain: f32,
}

/// Seconds it takes the sky to change from one region to the next.
const TURNS: f32 = 4.5;
/// Seconds a shower takes to come or go when one walks into another region.
const CLOUDS_OVER: f32 = 6.0;

impl Air {
    /// For the camera (see `flashes` in `look.rs`).
    pub fn told(&self) -> Vec3 {
        // Thousandths of the hour, then the rain after the point.
        Vec3::new(self.reach, ramp(0.0, 1.0, self.share), (self.dark * 1000.0).round() + self.rain.clamp(0.0, 0.99))
    }

    /// The looks it is between.
    pub fn between(&self) -> (usize, usize) {
        (self.from, self.to)
    }

    /// Whether one stands among the peaks, where rain falls below.
    pub fn above(&self) -> bool {
        self.to >= 3
    }

    /// Leaves, snow or petals: what was planted here.
    pub fn falls(&self) -> usize {
        self.to % 3
    }
}

pub fn breathe(time: Res<Time>, place: Res<Place>, regions: Res<Regions>, wave: Res<Wave>, clock: Res<Clock>, heroes: Query<(&Player, &Body)>, mut air: ResMut<Air>, mut last: Local<Vec3>, mut held: Local<Option<f32>>) {
    let Some((_, body)) = heroes.iter().find(|(player, _)| **player == Player(0)) else { return };
    let region = place.0.terrain.region(body.at.xz());
    let wanted = look_of(place.0.terrain.biome(region), regions.planted(region));
    // Whoever travels far at once arrives under the sky of that place.
    let rain = clock.rain(place.0.terrain.seed, region);
    let step = time.delta_secs() / CLOUDS_OVER;
    air.rain += (rain - air.rain).clamp(-step, step);
    air.dark = clock.dark();
    if std::mem::replace(&mut *held, clock.held) != clock.held {
        air.rain = rain;
    }
    if std::mem::replace(&mut *last, body.at).distance(body.at) > 40.0 || !std::mem::replace(&mut air.begun, true) {
        (air.from, air.to, air.share) = (wanted, wanted, 1.0);
        air.rain = rain;
    }
    air.share = (air.share + time.delta_secs() / TURNS).min(1.0);
    if air.share == 1.0 && air.to != wanted {
        (air.from, air.to, air.share) = (air.to, wanted, 0.0);
    }
    air.reach = wave.reach();
}

/// The region as it would be once planted, or a hero who carries a heart-seed to a wild one.
pub fn try_out(name: &str) -> impl Fn(ResMut<Regions>, ResMut<Clock>, Query<&mut Arms, With<Player>>) + use<> {
    let seed = match name {
        "frost" => Some(Seed::Frost),
        "bloom" => Some(Seed::Bloom),
        "wild" | "armor" | "new" | "dusk" | "night" | "rain" => None,
        other => {
            eprintln!("unknown region {other}. Choose wild, frost, bloom, armor, dusk, night, rain or new");
            std::process::exit(2);
        }
    };
    let sky = match name {
        // Just before, to see it come.
        "dusk" => Some(Clock::at(0.76)),
        "night" => Some(Clock::at(0.88)),
        "rain" => Some(Clock { held: Some(1.0), ..Clock::at(0.5) }),
        _ => None,
    };
    let (clothes, new) = (name == "armor", name == "new");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |now| now.as_nanos() as u32);
    move |mut regions, mut clock, mut heroes| {
        // Somebody who has nothing yet, in a wild region: see `main.rs`.
        if let Some(sky) = sky {
            *clock = sky;
        }
        if new || sky.is_some() {
            return;
        }
        regions.forget(HOME);
        if let Some(seed) = seed {
            regions.plant(HOME, seed);
        }
        for mut arms in &mut heroes {
            arms.hearts = (seed.is_none() && !clothes) as u32;
            if clothes {
                // One of everything, some of it rare, and weapons of the kind in hand to compare.
                let mut luck = Luck::new(now);
                Wear::ALL.into_iter().for_each(|wear| { arms.receive(luck.sew(wear, 0.5)); });
                let kind = arms.weapon();
                let found: Vec<_> = (0..40).map(|_| luck.find(0.5, 0)).filter(|gear| gear.kind == kind).take(5).collect();
                for gear in found {
                    if arms.has_room(kind) {
                        arms.bag.push(gear);
                    }
                }
            }
            // Both can be planted, whatever was found.
            for seed in GROWS {
                if !arms.found.has(seed) {
                    arms.found.toggle(seed);
                }
            }
        }
    }
}

/// A seed for the whole region: a dark kernel that opens on its light, with a first leaf.
pub fn heart_seed(voxel: f32) -> Assembly {
    let model = VoxelModel::from_fn(IVec3::new(15, 21, 15), |p| {
        let (x, y, z) = (p.x as f32 - 7.0, p.y as f32, p.z as f32 - 7.0);
        let t = (y / 14.0).clamp(0.0, 1.0);
        let wide = 6.6 * (t.powf(0.6) * std::f32::consts::PI).sin().max(0.0).powf(0.6);
        let r = x.hypot(z);
        let turn = z.atan2(x) + y * 0.16;
        let slit = (turn * 1.5).sin().abs() < 0.24;
        let leaf = |side: f32| {
            let along = (y - 13.0) * 0.8 + x * side * 0.6;
            (0.0..6.5).contains(&along) && (x * side - along * 0.62).abs() < 1.5 && z.abs() < 0.8 && y > 13.0
        };
        match () {
            _ if y <= 14.0 && r < wide => Some(if slit || r < wide - 1.6 { Mat::Glow } else if hash(p.x, p.y / 3, p.z) > 0.5 { Mat::Bark } else { Mat::BarkDark }),
            _ if leaf(1.0) || leaf(-1.0) => Some(Mat::Sprout),
            _ => (r < 0.8 && (13.0..17.0).contains(&y)).then_some(Mat::LeafMid),
        }
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::new(7.5, 9.0, 7.5), Vec3::ZERO, Quat::IDENTITY, voxel));
    out
}

/// The gourds of the heart-tree, which stay red as long as it is wild.
#[derive(Component)]
pub struct Gourds(pub Assembly, pub RegionId);

/// Comes out of the ground once the wave has passed: when, how large, and how much of it is out.
#[derive(Component)]
struct Rises {
    region: RegionId,
    size: f32,
    out: f32,
}

/// Belongs to a lotus of the rules.
#[derive(Component)]
struct Flower {
    of: Entity,
    open: f32,
}

#[allow(clippy::too_many_arguments)]
fn follow(
    mut commands: Commands,
    time: Res<Time>,
    (place, regions): (Res<Place>, Res<Regions>),
    mut wave: ResMut<Wave>,
    mut news: MessageReader<Planted>,
    bodies: Query<&Body>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut orbit: ResMut<Orbit>,
    mut rings: Local<f32>,
) {
    if let Some((_, age)) = &mut wave.0 {
        *age += time.delta_secs();
    }
    for planted in news.read() {
        (wave.0, *rings) = (Some((planted.region, 0.0)), 0.0);
        let tree = place.0.site(planted.region).map_or(Vec3::ZERO, |site| site.heart_tree);
        orbit.shake = 1.0;
        let shades = [shade(planted.seed), Mat::Flower];
        let from = bodies.get(planted.by).map_or(tree, |body| body.at) + Vec3::Y;
        ring(&mut commands, &chips, &ink, &shades, from, Vec3::Y, 26, 6.0, 0.6, 0.5);
        for i in 0..90 {
            let dice = |salt: i32| hash(i, salt, 29);
            // Light leaves the hero, and climbs both sides of the gate.
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let angle = dice(1) * std::f32::consts::PI;
            let on_gate = tree + Vec3::new(side * angle.sin() * 3.4, 2.7 - angle.cos() * 3.4, 0.9 - dice(2) * 1.8);
            streak(&mut commands, &chips, &ink, shades[i as usize % 2], on_gate, on_gate + Vec3::Y * (0.5 + dice(3) * 1.6), 0.05, 0.5 + dice(4) * 1.2);
            let speed = Vec3::new(dice(5) - 0.5, 0.8 + dice(6) * 1.6, dice(7) - 0.5) * 3.0;
            spark(&mut commands, &chips, &ink, shades[(i as usize / 2) % 2], from.lerp(on_gate, dice(8)), speed, 0.6, 1.0 + dice(9) * 1.4, 0.06 + dice(10) * 0.07);
        }
    }
    // Rings along the ground, for the first moments.
    if let Some((region, age)) = wave.0
        && age < 1.6
        && let (Some(seed), Some(site)) = (regions.planted(region), place.0.site(region))
    {
        *rings += time.delta_secs();
        if *rings > 0.3 {
            *rings = 0.0;
            ring(&mut commands, &chips, &ink, &[Mat::Flower, shade(seed)], site.heart_tree + Vec3::Y * 0.3, Vec3::Y, 44, 13.0, 1.1, 0.9);
            orbit.shake = orbit.shake.max(0.35);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn raise(
    mut commands: Commands,
    regions: Res<Regions>,
    place: Res<Place>,
    lotuses: Query<(Entity, &Lotus), Added<Lotus>>,
    grown: Query<(Entity, &Rises)>,
    ink: Res<Ink>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut shapes: Local<Vec<Handle<Mesh>>>,
) {
    if regions.is_changed() || place.is_changed() {
        for (entity, rises) in &grown {
            if place.0.site(rises.region).is_none() {
                commands.entity(entity).despawn();
            }
        }
        for site in place.0.sites().filter(|site| regions.planted(site.id) == Some(Seed::Frost)) {
            if grown.iter().any(|(_, rises)| rises.region == site.id) {
                continue;
            }
            if shapes.is_empty() {
                *shapes = (0..3).map(|i| meshes.add(mesh_of(&props::crystals(i * 7 + 2)))).collect();
            }
            for (i, (at, size)) in site.crystals.iter().enumerate() {
                let turn = Quat::from_rotation_y(hash(i as i32, 3, 5) * TAU);
                commands.spawn((
                    Rises { region: site.id, size: *size, out: 0.0 },
                    Mesh3d(shapes[i % 3].clone()),
                    MeshMaterial3d(ink.0.clone()),
                    Transform::from_translation(*at).with_rotation(turn).with_scale(Vec3::splat(0.001)),
                ));
            }
        }
    }
    if lotuses.is_empty() {
        return;
    }
    let shape = meshes.add(mesh_of(&props::lotus()));
    for (of, lotus) in &lotuses {
        commands.spawn((
            Rises { region: lotus.region, size: 1.0, out: 0.0 },
            Flower { of, open: 0.0 },
            Mesh3d(shape.clone()),
            MeshMaterial3d(ink.0.clone()),
            Transform::from_translation(lotus.at + Vec3::Y * 0.02).with_rotation(Quat::from_rotation_y(lotus.at.x)).with_scale(Vec3::splat(0.001)),
        ));
    }
}

/// Ice breaks out, lotuses unfold. A lotus that was emptied closes, and opens again once full.
#[allow(clippy::too_many_arguments)]
fn open(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    wave: Res<Wave>,
    lotuses: Query<&Lotus>,
    bodies: Query<&Body>,
    mut things: Query<(&mut Rises, Option<&mut Flower>, &mut Transform)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut count: Local<i32>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    if dt == 0.0 {
        return;
    }
    let reach = wave.reach();
    for (mut rises, flower, mut drawn) in &mut things {
        let tree = place.0.terrain.heart(rises.region);
        if wave.is_in(rises.region) && drawn.translation.xz().distance(tree) > reach {
            continue;
        }
        rises.out = (rises.out + dt / if flower.is_some() { 1.3 } else { 0.45 }).min(1.0);
        // Shoots past its size, then settles.
        let out = ramp(0.0, 0.7, rises.out) * 1.12 - ramp(0.7, 1.0, rises.out) * 0.12;
        let mut size = Vec3::splat((out * rises.size).max(0.001));
        if let Some(mut flower) = flower
            && let Ok(lotus) = lotuses.get(flower.of)
        {
            let wanted = if lotus.open { 0.72 + 0.28 * lotus.full() } else { 0.0 };
            flower.open += (wanted - flower.open) * (1.0 - (-4.0 * dt).exp());
            // Closed, it stands like a bud.
            size *= Vec3::new(0.38 + 0.62 * flower.open, 1.5 - 0.5 * flower.open, 0.38 + 0.62 * flower.open);
            let drunk = lotus.open && bodies.iter().any(|body| body.at.xz().distance(lotus.at.xz()) < LOTUS_REACH);
            let every = |rate: f32| ((t + lotus.at.x) * rate).floor() != ((t + lotus.at.x - dt) * rate).floor();
            if lotus.open && every(if drunk { 28.0 } else { 3.0 }) {
                *count = (*count + 1) % 100_000;
                let dice = |salt: i32| hash(*count, salt, 71);
                let around = Vec2::from_angle(dice(1) * TAU) * dice(2).sqrt() * LOTUS_REACH * 0.8;
                let at = lotus.at + Vec3::new(around.x, 0.25, around.y);
                let mat = [Mat::Glow, Mat::Petal, Mat::Flower][*count as usize % 3];
                spark(&mut commands, &chips, &ink, mat, at, Vec3::Y * (0.5 + dice(3) * if drunk { 1.6 } else { 0.4 }), -0.1, 1.2 + dice(4) * 0.6, 0.045 + dice(5) * 0.03);
            }
        }
        drawn.scale = size;
    }
}

/// The tree calls whoever carries something to plant in it: light rises in the gate.
fn call(mut commands: Commands, time: Res<Time>, regions: Res<Regions>, place: Res<Place>, heroes: Query<(&Player, &Body, &Arms)>, chips: Res<Chips>, ink: Res<Ink>, mut wait: Local<f32>, mut count: Local<i32>) {
    let carries = heroes.iter().find(|(player, ..)| **player == Player(0)).and_then(|(_, body, arms)| regions.awaits(arms, place.0.around(body.at)));
    let Some(tree) = carries else { return };
    *wait += time.delta_secs();
    if *wait < 0.07 {
        return;
    }
    *wait = 0.0;
    *count = (*count + 1) % 100_000;
    let dice = |salt: i32| hash(*count, salt, 37);
    let out = Vec2::from_angle(dice(1) * TAU) * (0.3 + dice(2) * 0.9);
    let foot = tree + Vec3::new(out.x, 0.1, out.y);
    let mat = [Mat::Sprout, Mat::Glow, Mat::Flower][*count as usize % 3];
    streak(&mut commands, &chips, &ink, mat, foot, foot + Vec3::Y * (1.0 + dice(3) * 3.2), 0.045, 0.9);
    spark(&mut commands, &chips, &ink, mat, foot, Vec3::Y * (0.8 + dice(4) * 1.4), 0.0, 1.6, 0.06);
}

/// The gourds burn with the light of the seed.
fn lamps(regions: Res<Regions>, mut gourds: Query<(Ref<Gourds>, &mut Mesh3d)>, mut meshes: ResMut<Assets<Mesh>>) {
    for (gourds, mut mesh) in &mut gourds {
        let Some(seed) = regions.planted(gourds.1).filter(|_| regions.is_changed() || gourds.is_added()) else { continue };
        let (skin, waist, light) = if seed == Seed::Frost { (Mat::Ice, Mat::ClothLight, Mat::Flower) } else { (Mat::Petal, Mat::Flower, Mat::Glow) };
        let mut painted = gourds.0.clone();
        for part in &mut painted.parts {
            let model = &part.model;
            part.model = VoxelModel::from_fn(model.size, |p| {
                let mat = model.get(p);
                Mat::ALL.into_iter().find(|other| *other as u8 == mat).map(|mat| match mat {
                    Mat::Cinnabar => skin,
                    Mat::CinnabarDark => waist,
                    Mat::Glow => light,
                    other => other,
                })
            });
        }
        mesh.0 = meshes.add(mesh_of(&painted));
    }
}
