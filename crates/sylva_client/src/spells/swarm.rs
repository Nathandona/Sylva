//! The swarm of petals: what it looks and sounds like, what is written of it, and its views.

use super::{Builder, How};
use crate::{stage::{AHEAD, ROUND, Scene, taught}, synth::Snd};
use bevy::prelude::*;
use std::f32::consts::{TAU};
use sylva_sim::{arms::Weapon::{self, Daggers, Staff, Sword}, skills::Spell, spell::{Field}};
use sylva_worldgen::{Mat, noise::hash};

pub(crate) const SOUND: Snd = Snd::Petals;
pub(crate) const NAME: &str = "Swarm of petals";

pub(crate) fn about(weapon: Weapon) -> &'static str {
    match weapon {
        Weapon::Sword => "Petals fly to the three most wounded heroes and heal them. Each one then stops the next blow.",
        Weapon::Daggers => "Petals fly to the three most wounded heroes and heal them. They run faster for a moment.",
        _ => "Petals fly to the three most wounded heroes and heal them. Then they jump once more.",
    }
}

/// Its views for `--capture`, played out in `stage.rs`.
pub(crate) const VIEWS: &[Scene] = &[
    taught("s87-swarm-staff", Staff, &[Spell::Swarm], AHEAD, 22),
    taught("s89-swarm-daggers", Daggers, &[Spell::Swarm], AHEAD, 22),
    taught("s89-swarm-sword", Sword, &[Spell::Swarm], ROUND, 22),
];

pub(super) fn show(b: &mut Builder, field: &Field, salt: i32) {
    let at = field.at;
    let way = Vec3::new(field.way.x, field.half, field.way.y);
    for i in 0..14 {
        let dice = |k: i32| hash(i, k, salt);
        let from = at + Vec3::new(dice(1) - 0.5, 0.9 + dice(2) * 0.5, dice(3) - 0.5) * Vec3::new(0.7, 1.0, 0.7);
        let mat = [Mat::Petal, Mat::Petal, Mat::Flower, Mat::Glow][i as usize % 4];
        b.chip(mat, Vec3::new(0.11, 0.04, 0.18), How::Arc { way, lag: dice(4) * 0.3 }, 0.0, from, Quat::from_rotation_y(dice(5) * TAU));
    }
}
