//! The updraft: what it looks and sounds like, what is written of it, and its views.

use super::{Builder, How, Shapes, floor};
use crate::{stage::{AHEAD, ROUND, Scene, taught}, synth::Snd};
use bevy::prelude::*;
use std::f32::consts::{TAU};
use sylva_sim::{Place, arms::Weapon::{self, Daggers, Staff, Sword}, skills::Spell, spell::{Field}, spells::updraft::UPDRAFT_HIGH};
use sylva_worldgen::{Mat, noise::hash};

pub(crate) const SOUND: Snd = Snd::Spout;
pub(crate) const NAME: &str = "Updraft";

pub(crate) fn about(weapon: Weapon) -> &'static str {
    match weapon {
        Weapon::Sword => "Air rises around you and holds enemies up. Jump in it to ride up and glide.",
        Weapon::Daggers => "You rise first in a column of air, and your next dive hurts half as much again.",
        _ => "Air rises where you aim and holds enemies up. Any hero can jump in it and glide.",
    }
}

/// Its views for `--capture`, played out in `stage.rs`.
pub(crate) const VIEWS: &[Scene] = &[
    taught("k5-updraft-staff", Staff, &[Spell::Updraft], AHEAD, 50),
    taught("k5-updraft-daggers", Daggers, &[Spell::Updraft], ROUND, 30),
    taught("k5-updraft-sword", Sword, &[Spell::Updraft], ROUND, 50),
];

pub(super) fn show(b: &mut Builder, field: &Field, place: &Place, shapes: &Shapes, salt: i32) {
    let at = field.at;
    let ground = floor(place, at.x, at.z, at.y);
    b.circle(place, at, field.half, 20, Mat::Gale, 0.12);
    // Strokes of wind that wind their way up, wide apart enough to see through.
    for i in 0..10 {
        let how = How::Turn { radius: 0.0, height: 0.2 + i as f32 * 0.85, phase: i as f32 * 2.4, speed: 6.0 - i as f32 * 0.25 };
        let size = if i % 3 == 0 { 2 } else { 1 };
        b.shape(&shapes.wind[0][size], how, i as f32 * 0.03, Transform::from_translation(ground));
    }
    // Motes and leaves that climb, which say which way it goes.
    for i in 0..30 {
        let dice = |k: i32| hash(i, k, salt);
        let turn = dice(1) * TAU;
        let p = ground + Vec3::new(turn.cos(), 0.0, turn.sin()) * (dice(2).sqrt() * field.half);
        let how = How::Climb { far: 4.0 + dice(3) * UPDRAFT_HIGH * 0.55, speed: 0.55 + dice(4) * 0.5, phase: dice(5) };
        let mat = [Mat::Flower, Mat::Gale, Mat::LeafLight][i as usize % 3];
        b.chip(mat, Vec3::new(0.06, 0.4, 0.06), how, dice(6) * 0.4, p, Quat::from_rotation_y(turn));
    }
}
