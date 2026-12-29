//! The trail of cinders: what it looks and sounds like, what is written of it, and its views.

use super::{Builder, How, floor};
use crate::{stage::{AHEAD, ROUND, Scene, taught}, synth::Snd};
use bevy::prelude::*;
use std::f32::consts::{TAU};
use sylva_sim::{Place, arms::Weapon::{self, Daggers, Staff, Sword}, skills::Spell, spell::{Field}, spells::cinders::CINDER};
use sylva_worldgen::{Mat, noise::hash};

pub(crate) const SOUND: Snd = Snd::Cinders;
pub(crate) const NAME: &str = "Trail of cinders";

pub(crate) fn about(weapon: Weapon) -> &'static str {
    match weapon {
        Weapon::Sword => "A ring of ground burns around you. It sets alight whatever stands in it.",
        Weapon::Daggers => "The ground burns behind your steps for a while. It sets alight whatever stands in it.",
        _ => "A line of ground burns ahead of you. It sets alight whatever stands in it.",
    }
}

/// Its views for `--capture`, played out in `stage.rs`.
pub(crate) const VIEWS: &[Scene] = &[
    taught("s89-cinders-staff", Staff, &[Spell::Cinders], AHEAD, 60),
    taught("s89-cinders-sword", Sword, &[Spell::Cinders], ROUND, 45),
    taught("s89-cinders-daggers", Daggers, &[Spell::Cinders], AHEAD, 130),
];

pub(super) fn show(b: &mut Builder, field: &Field, place: &Place, salt: i32) {
    let at = field.at;
    for i in 0..11 {
        let dice = |k: i32| hash(i, k, salt);
        let turn = dice(1) * TAU;
        let p = at + Vec3::new(turn.cos(), 0.0, turn.sin()) * (dice(2).sqrt() * CINDER);
        let p = floor(place, p.x, p.z, at.y);
        if i % 3 == 0 {
            // Small and broken: wide flat ones read as paper.
            b.chip(Mat::BarkDark, Vec3::new(0.28, 0.04, 0.2), How::Lay, 0.0, p + Vec3::Y * 0.02, Quat::from_rotation_y(turn));
            b.chip(Mat::BarkDark, Vec3::new(0.14, 0.05, 0.14), How::Lay, 0.0, p + Vec3::new(0.24, 0.025, -0.16), Quat::from_rotation_y(turn * 2.0));
        } else {
            let how = How::Climb { far: 0.35 + dice(3) * 0.5, speed: 1.0 + dice(4), phase: dice(5) };
            let mat = if i % 3 == 1 { Mat::Flame } else { Mat::Glow };
            b.chip(mat, Vec3::new(0.12, 0.28, 0.12), how, dice(6) * 0.15, p, Quat::from_rotation_y(turn));
        }
    }
}
