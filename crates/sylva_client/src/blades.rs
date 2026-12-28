//! What daggers do besides cutting: the light that gathers before a dash, the lines it leaves,
//! and the drips of whoever bleeds.

use crate::{
    camera::Orbit,
    effects::{Chips, Edge, ring, shades, spark, streak},
    hero::Hero,
    look::Ink,
};
use bevy::{ecs::entity::EntityHashMap, prelude::*};
use std::f32::consts::TAU;
use sylva_sim::{
    Body, Player, SimSystems,
    arms::{Arms, Attack, Weapon},
    fight::Fighter,
};
use sylva_worldgen::{Mat, noise::hash};

pub struct BladesPlugin;

impl Plugin for BladesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (dash, bleed).after(SimSystems).after(crate::hero::animate));
    }
}

/// How a dash was going at the frame before.
#[derive(Default)]
struct Going {
    at: Vec3,
    charge: f32,
    dashing: bool,
    /// Metres crossed.
    gone: f32,
}

fn dash(
    me: Res<crate::Me>,
    mut commands: Commands,
    heroes: Query<(Entity, &Fighter, &Edge, &Arms, &Hero, &Transform, &Player)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut orbit: ResMut<Orbit>,
    mut before: Local<EntityHashMap<Going>>,
    mut count: Local<i32>,
) {
    before.retain(|who, _| heroes.contains(*who));
    for (who, fighter, edge, arms, hero, body, player) in &heroes {
        let going = before.entry(who).or_default();
        let last = std::mem::replace(going, Going { at: hero.feet, charge: fighter.charge, dashing: fighter.dashing() && fighter.striking(), gone: 0.0 });
        if arms.weapon() != Weapon::Daggers || fighter.swing != Some(Attack::Dash) {
            continue;
        }
        *count = (*count + 1) % 100_000;
        let dice = |salt: i32| hash(*count, salt, 29);
        let shades = shades(arms.seeds);
        let forward = body.rotation * Vec3::NEG_Z;

        if fighter.winding_up() {
            // Threads of light run along both blades, more of them as it charges.
            let tips = [Some((edge.at, edge.inner)), edge.second.map(|(tip, inner, _)| (tip, inner))];
            for (which, (tip, inner)) in tips.into_iter().flatten().enumerate() {
                let salt = which as i32 * 10;
                let out = (Vec3::new(dice(salt), dice(salt + 1), dice(salt + 2)) - 0.5).normalize_or(Vec3::Y);
                let far = 0.35 + fighter.charge * 0.35;
                streak(&mut commands, &chips, &ink, shades[*count as usize % shades.len()], tip + out * far, tip + out * 0.08, 0.025 + fighter.charge * 0.03, 0.12);
                streak(&mut commands, &chips, &ink, Mat::Flower, inner, tip, 0.03 + fighter.charge * 0.05, 0.06);
            }
            if fighter.charge > 0.0 {
                // Dust is drawn in at the feet.
                let around = Vec2::from_angle(dice(5) * TAU);
                let out = Vec3::new(around.x, 0.0, around.y);
                streak(&mut commands, &chips, &ink, shades[0], hero.feet + out * 1.1 + Vec3::Y * 0.12, hero.feet + out * 0.6 + Vec3::Y * 0.12, 0.05, 0.16);
            }
            if fighter.charge >= 1.0 && last.charge < 1.0 {
                ring(&mut commands, &chips, &ink, &[Mat::Flower, shades[0]], hero.feet + Vec3::Y * 0.15, Vec3::Y, 20, 5.0, 0.45, 0.28);
                ring(&mut commands, &chips, &ink, &[shades[0], Mat::Flower], hero.feet + Vec3::Y * 1.1, forward, 14, 6.0, 0.4, 0.24);
                if *player == me.0 {
                    orbit.shake = orbit.shake.max(0.2);
                }
            }
            continue;
        }

        if !going.dashing {
            continue;
        }
        if !last.dashing {
            // The air it leaves in closes behind.
            ring(&mut commands, &chips, &ink, &[Mat::Flower, shades[0]], last.at + Vec3::Y * 0.9, forward, 16, 5.0, 0.4, 0.22);
            for i in 0..10 {
                let dice = |salt: i32| hash(i, salt, *count);
                let speed = (Vec3::new(dice(1) - 0.5, dice(2) * 0.8, dice(3) - 0.5) - forward * 0.8) * 4.0;
                spark(&mut commands, &chips, &ink, [Mat::Earth, Mat::Moss, Mat::Grass][i as usize % 3], last.at + Vec3::Y * 0.1, speed, 12.0, 0.5, 0.05 + dice(4) * 0.05);
            }
        }
        // The hero is drawn out into threads: the red of the cloak in the middle, and the colours
        // of the seeds wound around it. They do not all begin at the same place.
        let side = body.rotation * Vec3::X;
        let (from, to) = (last.gone, last.gone + last.at.distance(hero.feet));
        going.gone = to;
        const THREADS: usize = 6;
        for i in 0..THREADS {
            let red = i % 2 == 0;
            let starts = 0.3 + hash(i as i32, 4, 7) * 1.5;
            if to < starts {
                continue;
            }
            let place = |far: f32| {
                let angle = i as f32 * TAU / THREADS as f32 + far * if red { 0.25 } else { 0.8 };
                let wide = if red { 0.22 } else { 0.42 } * (0.4 + (far - starts).max(0.0) * 0.4).min(1.0);
                let along = last.at.lerp(hero.feet, (far - from) / (to - from).max(0.001));
                along + Vec3::Y * (0.95 + angle.sin() * wide * 1.3) + side * angle.cos() * wide
            };
            let mat = if red { Mat::Cinnabar } else { shades[i / 2 % shades.len()] };
            let wide = if red { 0.085 } else { 0.05 };
            const STEPS: usize = 3;
            for k in 0..STEPS {
                let far = |k: usize| from.max(starts) + (to - from.max(starts)) * k as f32 / STEPS as f32;
                streak(&mut commands, &chips, &ink, mat, place(far(k)), place(far(k + 1)), wide, 0.16 + hash(i as i32, 9, 7) * 0.14);
            }
        }
    }
}

/// Sap or blood, it falls the same.
fn bleed(
    mut commands: Commands,
    time: Res<Time>,
    bodies: Query<(&Body, &Fighter)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut wait: Local<f32>,
    mut count: Local<i32>,
) {
    *wait += time.delta_secs();
    if *wait < 0.07 {
        return;
    }
    *wait = 0.0;
    for (body, _) in bodies.iter().filter(|(_, fighter)| fighter.bleeds > 0.0) {
        for _ in 0..2 {
            *count = (*count + 1) % 100_000;
            let dice = |salt: i32| hash(*count, salt, 73);
            let around = Vec2::from_angle(dice(1) * TAU);
            let at = body.at + Vec3::new(around.x * 0.42, 0.7 + dice(2) * 0.7, around.y * 0.42);
            let speed = Vec3::new(around.x, 0.6 + dice(3), around.y) * 0.9;
            let mat = if *count % 3 == 0 { Mat::Flower } else { Mat::Sprout };
            spark(&mut commands, &chips, &ink, mat, at, speed, 9.0, 0.5, 0.05 + dice(4) * 0.05);
        }
    }
}
