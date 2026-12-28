//! The air of the mushroom hollow, where spores drift and glow at any hour, and the views of
//! `--capture` that show it: `m-road`, `m-high` and the rest. `SYLVA_TIME` and `night` or `rain` in
//! front work on them as on the others.

use crate::{capture::View, look::Ink, meshing::mesh_of};
use bevy::{light::NotShadowCaster, prelude::*};
use sylva_sim::{Body, Place, Player, arms::Seed};
use sylva_worldgen::{Assembly, Character, Mat, Part, Terrain, VoxelModel, noise::hash, terrain::WATER_LEVEL, woods::TILE};

pub struct DampPlugin;

impl Plugin for DampPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, hang).add_systems(Update, drift);
    }
}

/// How many drift around the hero, over what square, and how high over the ground.
const SPORES: i32 = 70;
const AROUND: f32 = 30.0;
const HIGH: f32 = 4.5;
/// How much of the hollow there must be where the hero stands for them to show.
const THICK: f32 = 0.35;

#[derive(Component)]
struct Spore {
    which: i32,
    ground: f32,
}

fn hang(mut commands: Commands, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    let lights = [Mat::Ice, Mat::Ice, Mat::Sprout, Mat::Gale].map(|mat| {
        let mut light = Assembly::default();
        let model = VoxelModel::from_fn(IVec3::ONE, |_| Some(mat));
        light.push(Part::new(model, Vec3::splat(0.5), Vec3::ZERO, Quat::IDENTITY, 0.05));
        meshes.add(mesh_of(&light))
    });
    for which in 0..SPORES {
        commands.spawn((Spore { which, ground: f32::NAN }, Mesh3d(lights[which as usize % 4].clone()), MeshMaterial3d(ink.0.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster));
    }
}

/// `v` moved by whole sizes until it is around `middle`.
fn wrap(v: f32, middle: f32, size: f32) -> f32 {
    middle + (v - middle).rem_euclid(size) - size / 2.0
}

/// Each rises slowly from the ground, wandering, and starts again.
fn drift(me: Res<crate::Me>, time: Res<Time>, place: Res<Place>, heroes: Query<(&Player, &Body)>, mut spores: Query<(&mut Spore, &mut Transform, &mut Visibility)>, mut turn: Local<i32>) {
    let Some((_, hero)) = heroes.iter().find(|(player, _)| **player == me.0) else { return };
    let thick = place.0.terrain.shape(hero.at.x, hero.at.z).hollow > THICK && !crate::roots::below(hero.at);
    *turn = (*turn + 1) % SPORES;
    let now = time.elapsed_secs_wrapped();
    for (mut spore, mut drawn, mut seen) in &mut spores {
        let wanted = if thick { Visibility::Inherited } else { Visibility::Hidden };
        if *seen != wanted {
            *seen = wanted;
        }
        if !thick {
            continue;
        }
        let i = spore.which;
        let (a, b, c) = (hash(i, 1, 21), hash(i, 2, 21), hash(i, 3, 21));
        let t = now * (0.05 + c * 0.05) + a * 7.0;
        let x = wrap(a * AROUND + (now * 0.17 + b * 9.0).sin() * 1.3, hero.at.x, AROUND);
        let z = wrap(b * AROUND + (now * 0.13 + c * 9.0).cos() * 1.3, hero.at.z, AROUND);
        // Asking for the ground is slow: one of them each frame, and those that jumped.
        if spore.ground.is_nan() || spore.which == *turn || drawn.translation.xz().distance(Vec2::new(x, z)) > 2.0 {
            spore.ground = place.0.terrain.surface(x, z).max(WATER_LEVEL);
        }
        let up = t.fract();
        drawn.translation = Vec3::new(x, spore.ground + 0.2 + up * HIGH, z);
        drawn.scale = Vec3::splat((up * std::f32::consts::PI).sin() * (0.6 + c * 0.7));
    }
}

const AWAY: f32 = 6.5;

macro_rules! view {
    ($name:literal, $at:expr, $yaw:expr, $pitch:expr, $distance:expr) => {
        View { name: $name, at: $at, yaw: $yaw, pitch: $pitch, distance: $distance, walk: Vec2::ZERO }
    };
}

pub const VIEWS: &[View] = &[
    view!("title-hollow", Vec2::new(0.4, 11.0), 0.0, -0.1, AWAY),
    view!("m-road", Vec2::ZERO, 0.0, -0.08, AWAY),
    view!("m-high", Vec2::ZERO, 0.0, -0.62, 56.0),
    view!("m-heart", Vec2::new(1.0, 17.0), 0.05, 0.1, AWAY),
    view!("m-caps", Vec2::ZERO, 0.0, -0.05, 9.0),
    view!("m-climb", Vec2::ZERO, 0.0, -0.3, 9.0),
    view!("m-puffball", Vec2::new(1.0, 22.0), 0.5, -0.25, 4.5),
    view!("m-shellcap", Vec2::new(1.0, 22.0), 0.5, -0.25, 4.5),
    view!("m-glimmer", Vec2::new(1.0, 22.0), 0.5, -0.25, 4.5),
    view!("m-lure", Vec2::new(1.0, 22.0), 0.0, -0.2, 6.0),
    view!("m-spores", Vec2::new(1.0, 22.0), 0.3, -0.45, 9.0),
    view!("m-elites", Vec2::new(1.0, 22.0), 0.0, -0.28, 5.0),
    view!("m-guardian", Vec2::new(1.5, 18.0), 0.35, -0.02, 6.5),
    view!("m-guardian-dark", Vec2::new(1.5, 18.0), 0.35, -0.02, 6.5),
    view!("m-frost", Vec2::new(1.0, 22.0), 0.05, -0.04, AWAY),
    view!("m-thorn", Vec2::new(1.0, 22.0), 0.05, -0.04, AWAY),
    view!("m-bloom", Vec2::new(1.0, 22.0), 0.05, -0.04, AWAY),
    view!("m-ember", Vec2::new(1.0, 22.0), 0.05, -0.04, AWAY),
    view!("m-gale", Vec2::new(1.0, 22.0), 0.05, -0.04, AWAY),
    view!("m-map", Vec2::new(1.0, 14.0), 0.0, -0.1, AWAY),
];

/// The seed planted in the hollow for a view named after it.
pub fn planted(name: &str) -> Option<Seed> {
    Seed::ALL.into_iter().find(|seed| name.ends_with(&format!("-{seed:?}").to_lowercase()))
}

/// Where a view of this module stands, and which way it looks.
pub fn spot(land: &Terrain, view: &View) -> Option<(Vec3, f32)> {
    if !VIEWS.iter().any(|other| other.name == view.name) {
        return None;
    }
    let at = |p: Vec2, yaw: f32| Some((Vec3::new(p.x, land.surface(p.x, p.y), p.y), yaw));
    let id = land.first_hollow();
    let heart = land.heart(id);
    let facing = |way: Vec2| (-way.x).atan2(-way.y);
    match view.name {
        "m-road" | "m-high" => {
            let points = land.along_roads(id, 4.0);
            let walked = if view.name == "m-road" { 80.0 } else { 120.0 };
            let pair = points.windows(2).filter(|pair| pair[0].1 < pair[1].1 && land.region(pair[0].0) == id).min_by(|a, b| (a[0].1 - walked).abs().total_cmp(&(b[0].1 - walked).abs()))?;
            at(pair[0].0, facing((pair[1].0 - pair[0].0).normalize_or(Vec2::NEG_Y)))
        }
        // The closest great caps with their steps, from the ground and from the first of them.
        "m-caps" | "m-climb" => {
            let middle = (heart / TILE).floor().as_ivec2();
            let great = land.first_of(Character::Caps).map_or(middle, |id| (land.heart(id) / TILE).floor().as_ivec2());
            let caps = (-7..=7).flat_map(|x| (-7..=7).map(move |z| great + IVec2::new(x, z))).flat_map(|tile| land.trees(tile)).filter_map(|plant| sylva_worldgen::Cap::of(&plant));
            let caps: Vec<_> = caps.collect();
            let step = caps.iter().filter(|cap| cap.variant == 5).min_by(|a, b| a.at.distance(heart).total_cmp(&b.at.distance(heart)))?;
            let big = caps.iter().filter(|cap| cap.variant < 4).min_by(|a, b| a.at.distance(step.at).total_cmp(&b.at.distance(step.at)))?;
            let way = (big.at - step.at).normalize_or(Vec2::Y);
            if view.name == "m-climb" {
                return Some((Vec3::new(step.at.x, step.top(), step.at.y), facing(way)));
            }
            let from = step.at - way * 20.0 + way.perp() * 7.0;
            at(from, facing((big.at - from).normalize()))
        }
        _ => at(heart + view.at, view.yaw),
    }
}
