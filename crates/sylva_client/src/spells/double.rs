//! The ice double: what it looks and sounds like, what is written of it, and its views.

use super::{ARRIVES, Shapes, one};
use crate::{look::Ink, stage::{AHEAD, ROUND, Scene, taught}, synth::Snd};
use bevy::prelude::*;
use sylva_sim::{Body, arms::Weapon::{self, Daggers, Staff, Sword}, skills::Spell, spells::double::Double};
use sylva_worldgen::{Assembly, Mat, VoxelModel, noise::hash};

pub(crate) const SOUND: Snd = Snd::Double;
pub(crate) const NAME: &str = "Ice double";

pub(crate) fn about(weapon: Weapon) -> &'static str {
    match weapon {
        Weapon::Sword => "A sturdy statue of you stands at your side and draws enemies. It freezes those near as it bursts.",
        Weapon::Daggers => "Leave a statue where you stood and pass unseen for a moment. It freezes those near as it bursts.",
        _ => "A statue of you stands where you aim and draws enemies. It freezes those near as it bursts.",
    }
}

/// Its views for `--capture`, played out in `stage.rs`.
pub(crate) const VIEWS: &[Scene] = &[
    taught("k2-double-staff", Staff, &[Spell::Double], AHEAD, 70),
    taught("k2-double-daggers", Daggers, &[Spell::Double], ROUND, 50),
    taught("k2-double-sword", Sword, &[Spell::Double], ROUND, 60),
    taught("k2-double-bursts", Staff, &[Spell::Double], AHEAD, 330),
];

/// The wanderer in ice, as a double is: the hat and its sapling, the scarf, the cloak and the staff.
pub(super) fn statue() -> Assembly {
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
pub(super) fn statues(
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
pub(super) struct Grown(f32);
