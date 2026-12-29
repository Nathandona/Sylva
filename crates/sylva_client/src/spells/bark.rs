//! The skin of bark: what it looks and sounds like, what is written of it, and its views.

use super::{Builder, How};
use crate::{stage::{AHEAD, ROUND, Scene, taught}, synth::Snd};
use bevy::prelude::*;
use std::f32::consts::{TAU};
use sylva_sim::{arms::Weapon::{self, Daggers, Staff, Sword}, skills::Spell};
use sylva_worldgen::{Mat};

pub(crate) const SOUND: Snd = Snd::Bark;
pub(crate) const NAME: &str = "Skin of bark";

pub(crate) fn about(weapon: Weapon) -> &'static str {
    match weapon {
        Weapon::Sword => "Bark covers you and the friends close by, and blows hurt less. Whoever strikes you bleeds.",
        Weapon::Daggers => "Bark covers you for a moment and stops the first blow whole. Whoever strikes you bleeds.",
        _ => "Bark covers you and the friend you look at, and blows hurt less. Whoever strikes bleeds.",
    }
}

/// Its views for `--capture`, played out in `stage.rs`.
pub(crate) const VIEWS: &[Scene] = &[
    taught("k3-bark-staff", Staff, &[Spell::Bark], AHEAD, 60),
    taught("k3-bark-daggers", Daggers, &[Spell::Bark], ROUND, 45),
    taught("k3-bark-sword", Sword, &[Spell::Bark], ROUND, 45),
];

/// What it leaves on whoever wears it.
pub(super) fn mark(b: &mut Builder) {
    // Plates of bark that go slowly round, in two rows that leave the face clear.
    for i in 0..10 {
        let turn = i as f32 * TAU / 10.0;
        let (height, mat) = if i % 2 == 0 { (0.55, Mat::Bark) } else { (1.05, Mat::BarkDark) };
        let how = How::Turn { radius: 0.6, height, phase: turn, speed: 0.5 };
        b.chip(mat, Vec3::new(0.11, 0.56, 0.3), how, i as f32 * 0.015, Vec3::ZERO, Quat::IDENTITY);
        b.chip(Mat::Sprout, Vec3::new(0.12, 0.07, 0.07), how, i as f32 * 0.015, Vec3::Y * 0.22, Quat::IDENTITY);
    }
}
