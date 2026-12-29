//! The step of wind: what it looks and sounds like, what is written of it, and its views.

use super::{Builder, How};
use crate::{stage::{AHEAD, NEAR, Scene, taught}, synth::Snd};
use bevy::prelude::*;
use sylva_sim::{arms::Weapon::{self, Daggers, Staff, Sword}, skills::Spell, spell::{Field}};
use sylva_worldgen::{Mat, noise::hash};

pub(crate) const SOUND: Snd = Snd::Step;
pub(crate) const NAME: &str = "Step of wind";

pub(crate) fn about(weapon: Weapon) -> &'static str {
    match weapon {
        Weapon::Sword => "Cross 8 metres untouched, through everyone. Those you cross are thrown aside.",
        Weapon::Daggers => "Cross up to 8 metres untouched and end behind your target.",
        _ => "Cross 8 metres untouched, through everyone. A little whirlwind stays where you were.",
    }
}

/// Its views for `--capture`, played out in `stage.rs`.
pub(crate) const VIEWS: &[Scene] = &[
    taught("k5-step-staff", Staff, &[Spell::Step], NEAR, 30),
    taught("k5-step-daggers", Daggers, &[Spell::Step], AHEAD, 24),
    taught("k5-step-sword", Sword, &[Spell::Step], NEAR, 26),
];

pub(super) fn show(b: &mut Builder, field: &Field, salt: i32) {
    let at = field.at;
    // Lines of wind left along the way that was crossed.
    let way = Vec3::new(field.way.x, 0.0, field.way.y);
    let long = way.length();
    let along = Quat::from_rotation_arc(Vec3::Z, way.normalize_or(Vec3::Z));
    let across = Vec3::Y.cross(way.normalize_or(Vec3::Z));
    for i in 0..(long * 3.0) as i32 {
        let dice = |k: i32| hash(i, k, salt);
        let p = at + way * dice(1) + across * (dice(2) - 0.5) * 0.9 + Vec3::Y * (0.2 + dice(3) * 1.5);
        let mat = if i % 3 == 0 { Mat::Flower } else { Mat::Gale };
        b.chip(mat, Vec3::new(0.04, 0.04, 0.4 + dice(4) * 0.7), How::Pop, dice(1) * 0.12, p, along);
    }
}
