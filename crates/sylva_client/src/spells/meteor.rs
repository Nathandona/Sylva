//! The meteor: what it looks and sounds like, what is written of it, and its views.

use super::{Builder, How, Shapes, floor};
use crate::{stage::{AHEAD, ROUND, Scene, taught}, synth::Snd};
use bevy::prelude::*;
use std::f32::consts::{TAU};
use sylva_sim::{Place, arms::Weapon::{self, Daggers, Staff, Sword}, skills::Spell, spell::{Field}, spells::meteor::METEOR};
use sylva_worldgen::{Mat};

pub(crate) const SOUND: Snd = Snd::Meteor;
pub(crate) const NAME: &str = "Meteor";

pub(crate) fn about(weapon: Weapon) -> &'static str {
    match weapon {
        Weapon::Sword => "Leap, and come down with a falling rock. It spares you.",
        Weapon::Daggers => "A rock falls on the enemy you aim at and follows it. It burns you too if you stay close.",
        _ => "A great rock falls where you aim. It burns you too if you stay close.",
    }
}

/// Its views for `--capture`, played out in `stage.rs`.
pub(crate) const VIEWS: &[Scene] = &[
    taught("s89-meteor-falls", Staff, &[Spell::Meteor], AHEAD, 108),
    taught("s89-meteor-staff", Staff, &[Spell::Meteor], AHEAD, 138),
    taught("s89-meteor-sword", Sword, &[Spell::Meteor], ROUND, 70),
    taught("s89-meteor-daggers", Daggers, &[Spell::Meteor], AHEAD, 108),
];

pub(super) fn show(b: &mut Builder, field: &Field, place: &Place, shapes: &Shapes) {
    let at = field.at;
    const HIGH: f32 = 14.0;
    let ground = floor(place, at.x, at.z, at.y);
    b.circle(place, at, METEOR, 44, Mat::Flame, 0.3);
    b.circle(place, at, METEOR * 0.5, 22, Mat::Glow, 0.2);
    for i in 0..28 {
        let turn = i as f32 * TAU / 28.0;
        b.chip(Mat::Glow, Vec3::new(0.18, 0.07, 0.7), How::Close { radius: METEOR, turn }, 0.0, ground + Vec3::Y * 0.07, Quat::IDENTITY);
    }
    b.shape(&shapes.rock, How::Fall(HIGH), 0.0, Transform::from_translation(ground + Vec3::Y * 0.9));
    for i in 0..9 {
        let size = 1.3 - i as f32 * 0.12;
        let mat = if i < 3 { Mat::Glow } else { Mat::Flame };
        let rest = ground + Vec3::Y * (2.0 + i as f32 * 0.7);
        b.chip(mat, Vec3::new(size, 0.7, size), How::Fall(HIGH), 0.0, rest, Quat::IDENTITY);
    }
}
