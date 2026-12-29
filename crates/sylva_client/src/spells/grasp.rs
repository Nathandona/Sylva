//! The grasping roots: what it looks and sounds like, what is written of it, and its views.

use super::{Builder, How, floor};
use crate::{stage::{AHEAD, Scene, taught}, synth::Snd};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use sylva_sim::{Place, arms::Weapon::{self, Daggers, Staff, Sword}, skills::Spell, spell::{Field}};
use sylva_worldgen::{Mat, noise::hash};

pub(crate) const SOUND: Snd = Snd::Grasp;
pub(crate) const NAME: &str = "Grasping roots";

pub(crate) fn about(weapon: Weapon) -> &'static str {
    match weapon {
        Weapon::Sword => "Roots drag up to four enemies to your feet and hold them.",
        Weapon::Daggers => "Roots pull you to your target and hold up to four enemies around it.",
        _ => "Roots pull up to four enemies together where you aim, and hold them.",
    }
}

/// Its views for `--capture`, played out in `stage.rs`.
pub(crate) const VIEWS: &[Scene] = &[
    taught("k4-roots-staff", Staff, &[Spell::Roots], AHEAD, 36),
    taught("k4-roots-daggers", Daggers, &[Spell::Roots], AHEAD, 36),
    taught("k4-roots-sword", Sword, &[Spell::Roots], AHEAD, 36),
];

pub(super) fn show(b: &mut Builder, field: &Field, place: &Place, salt: i32) {
    let at = field.at;
    // Roots that run in along the ground from all round.
    for i in 0..11 {
        let turn = i as f32 * TAU / 11.0 + hash(i, 1, salt) * 0.4;
        let out = Vec3::new(turn.cos(), 0.0, turn.sin());
        let side = Vec3::new(-out.z, 0.0, out.x);
        for step in 0..14 {
            let far = field.half * (1.0 - step as f32 / 16.0);
            let p = at + out * far + side * (step as f32 * 0.9 + i as f32).sin() * 0.22;
            let p = floor(place, p.x, p.z, at.y) + Vec3::Y * (0.04 + (step as f32 * 1.4).sin().abs() * 0.08);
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

pub(super) fn caught(b: &mut Builder, field: &Field) {
    let at = field.at;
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
