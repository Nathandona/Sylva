//! The hail: what it looks and sounds like, what is written of it, and its views.

use super::{Builder, How, floor};
use crate::{stage::{AHEAD, ROUND, Scene, taught}, synth::Snd};
use bevy::prelude::*;
use std::f32::consts::{TAU};
use sylva_sim::{Place, arms::Weapon::{self, Daggers, Staff, Sword}, skills::Spell, spell::{FAN_HALF, Field}};
use sylva_worldgen::{Mat, noise::hash};

pub(crate) const SOUND: Snd = Snd::Hail;
pub(crate) const NAME: &str = "Hail";

pub(crate) fn about(weapon: Weapon) -> &'static str {
    match weapon {
        Weapon::Sword => "Hail falls in a fan before you. Every third stone on an enemy freezes it.",
        Weapon::Daggers => "Hail falls around you and goes where you go. Every third stone on an enemy freezes it.",
        _ => "Hail falls where you aim. Every third stone on an enemy freezes it.",
    }
}

/// Its views for `--capture`, played out in `stage.rs`.
pub(crate) const VIEWS: &[Scene] = &[
    taught("k1-hail-staff", Staff, &[Spell::Hail], AHEAD, 80),
    taught("k1-hail-daggers", Daggers, &[Spell::Hail], ROUND, 80),
    taught("k1-hail-sword", Sword, &[Spell::Hail], AHEAD, 80),
];

pub(super) fn show(b: &mut Builder, field: &Field, place: &Place, salt: i32) {
    let at = field.at;
    let ahead = Vec3::new(field.way.x, 0.0, field.way.y).normalize_or(Vec3::NEG_Z);
    if field.burning {
        // A fan has two sides and an arc.
        for side in [-1.0, 1.0] {
            let out = Quat::from_rotation_y(side * FAN_HALF) * ahead;
            for step in 1..9 {
                let p = at + out * field.half * step as f32 / 8.5;
                let p = floor(place, p.x, p.z, at.y) + Vec3::Y * 0.03;
                b.chip(Mat::Ice, Vec3::new(0.1, 0.045, 0.4), How::Lay, 0.0, p, Quat::from_rotation_arc(Vec3::Z, out));
            }
        }
    } else {
        b.circle(place, at, field.half, 26, Mat::Ice, 0.12);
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
        let p = floor(place, p.x, p.z, at.y);
        let how = How::Stone { speed: 1.6 + dice(3) * 0.8, phase: dice(4) };
        let mat = if i % 3 == 0 { Mat::Flower } else { Mat::Ice };
        b.chip(mat, Vec3::new(0.11, 0.2, 0.11), how, dice(5) * 0.2, p, Quat::from_rotation_y(0.7));
    }
}
