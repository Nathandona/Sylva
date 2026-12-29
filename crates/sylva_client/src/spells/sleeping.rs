//! The sleeping flower: what it looks and sounds like, what is written of it, and its views.

use super::{Builder, How, Shapes, floor};
use crate::{stage::{AHEAD, ROUND, Scene, taught}, synth::Snd};
use bevy::prelude::*;
use std::f32::consts::{TAU};
use sylva_sim::{Place, arms::Weapon::{self, Daggers, Staff, Sword}, skills::Spell, spell::{Field}};
use sylva_worldgen::{Mat, noise::hash};

pub(crate) const SOUND: Snd = Snd::Lull;
pub(crate) const NAME: &str = "Sleeping flower";

pub(crate) fn about(weapon: Weapon) -> &'static str {
    match weapon {
        Weapon::Sword => "A flower opens around you at once and puts enemies to sleep. The blow that wakes one hurts more.",
        Weapon::Daggers => "Leap back and leave a bud that puts enemies to sleep. The blow that wakes one hurts more.",
        _ => "A bud opens where you aim and puts enemies to sleep. The blow that wakes one hurts more.",
    }
}

/// Its views for `--capture`, played out in `stage.rs`.
pub(crate) const VIEWS: &[Scene] = &[
    taught("s88-bud-staff", Staff, &[Spell::Sleeping], AHEAD, 50),
    taught("s88-asleep-staff", Staff, &[Spell::Sleeping], AHEAD, 100),
    taught("s88-asleep-sword", Sword, &[Spell::Sleeping], ROUND, 40),
    taught("s88-bud-daggers", Daggers, &[Spell::Sleeping], ROUND, 50),
];

pub(super) fn show(b: &mut Builder, field: &Field, place: &Place, shapes: &Shapes, salt: i32) {
    let at = field.at;
    b.circle(place, at, field.half, 24, Mat::Petal, 0.1);
    for i in 0..7 {
        let turn = i as f32 * TAU / 7.0;
        let rest = Transform::from_translation(floor(place, at.x, at.z, at.y) + Vec3::Y * 0.05).with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(0.8));
        b.shape(&shapes.petal, How::Unfold, i as f32 * 0.02, rest);
    }
    // The closed bud in the middle, tall enough to be seen among their legs.
    let foot = floor(place, at.x, at.z, at.y);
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
