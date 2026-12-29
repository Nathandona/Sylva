//! Meteor: a rock called from the sky, which does not spare whoever called it.

use bevy_ecs::prelude::*;
use bevy_math::{Vec3, Vec3Swizzles};

use super::Aimed;
use crate::{
    Body,
    arms::{Attack, Seed, Weapon},
    fight::Struck,
    newspells::Everyone,
    spell::{Field, Flies, Flight, Kind, only},
};

/// How long it falls, how far it reaches, what it does, what is left of it at the edge, what it
/// does to its caster, and how high the sword leaps with it.
pub const METEOR_FALLS: f32 = 2.0;
pub const METEOR: f32 = 5.0;
const METEOR_HURTS: f32 = 170.0;
const METEOR_EDGE: f32 = 0.5;
pub(crate) const METEOR_OWN: f32 = 40.0;
pub const LEAP_HIGH: f32 = 6.0;
/// For the book: how close two meteors must fall.
pub(crate) const SHOWER: f32 = 2.0;

pub(crate) fn cast(commands: &mut Commands, aim: &Aimed, everyone: &mut Everyone) -> Option<Flight> {
    let Aimed { by, weapon, from, forward, at, target, power, .. } = *aim;
    let at = match (weapon, target) {
        (Weapon::Daggers, Some(foe)) => everyone.get(foe).map_or(at, |(_, body, ..)| body.at),
        (Weapon::Sword, _) if target.is_none() => from + Vec3::new(forward.x, 0.0, forward.y) * METEOR,
        _ => at,
    };
    let follows = target.filter(|_| weapon == Weapon::Daggers);
    // Whoever falls with it is not hurt by it.
    let spares = weapon == Weapon::Sword;
    commands.spawn(Field { on: follows, burning: spares, ..Field::new(Kind::Meteor, by, at, METEOR_FALLS, power) });
    spares.then(|| Flight { kind: Flies::Leap, age: 0.0, left: METEOR_FALLS, from, to: at, target, power })
}

/// The rock on its way: it follows whom it was called on, and says where it lands once there.
pub(crate) fn fall(field: &mut Field, everyone: &Everyone) -> Option<(Vec3, f32, f32)> {
    if let Some(there) = field.on.and_then(|on| everyone.get(on).ok()).filter(|(.., vitals)| !vitals.is_down()).map(|(_, body, ..)| body.at) {
        field.at = there;
    }
    (field.age >= field.lasts).then(|| (field.at, METEOR, METEOR_HURTS * field.power))
}

/// Weaker at its edge.
pub(crate) fn weakened(damage: f32, at: Vec3, middle: Vec3, reach: f32) -> f32 {
    damage * (1.0 - METEOR_EDGE * (at.xz().distance(middle.xz()) / reach).min(1.0))
}

/// The rock also falls on whoever called it.
pub(crate) fn falls_on_caller(by: Entity, middle: Vec3, own: f32, everyone: &mut Everyone, news: &mut MessageWriter<Struck>) {
    let Ok((_, body, _, _, mut vitals)) = everyone.get_mut(by) else { return };
    vitals.health = (vitals.health - METEOR_OWN * own).max(vitals.floor);
    vitals.calm = 0.0;
    news.write(Struck { by, victim: by, at: body.at + Vec3::Y, towards: (body.at - middle).xz().normalize_or_zero(), attack: Attack::Spell, seeds: only(Seed::Ember), deadly: vitals.is_down(), behind: false });
}

/// The leap of the sword: an arc that comes down as the rock does.
pub(crate) fn arc(body: &mut Body, age: f32) {
    if age < METEOR_FALLS * 0.9 {
        body.velocity.y = 4.0 * LEAP_HIGH / METEOR_FALLS * (1.0 - 2.0 * age / METEOR_FALLS);
        (body.grounded, body.borne) = (false, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        skills::{Skill, Spell, tests::{cast, hurt, learnt, still}},
        testing::arena,
    };

    #[test]
    fn a_meteor_falls_on_its_caller_too() {
        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, &[Skill::Meteor], [Some(Spell::Meteor), None, None]);
        let foe = still(&mut app, spawn, 2.0);
        // Aimed at an enemy so close that one stands under it.
        cast(&mut app, hero, 200);
        assert!(hurt(&app, foe) > 90.0, "{}", hurt(&app, foe));
        assert!(hurt(&app, hero) >= METEOR_OWN - 1.0, "{}", hurt(&app, hero));
    }
}
