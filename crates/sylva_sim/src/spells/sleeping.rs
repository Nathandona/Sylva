//! Sleeping flower: a bud that opens and puts to sleep those around it.

use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3};

use super::Aimed;
use crate::{
    answers::Answer,
    arms::Weapon,
    newspells::{DROWSY, Everyone},
    skills::Skill,
    spell::{self, Field, Flies, Flight, Kind},
};

/// How long the bud takes to open, how far it reaches, and for how long they sleep.
pub const BUD_OPENS: f32 = 1.2;
pub const BUD: f32 = 3.0;
const BUD_AT_HAND: f32 = 2.0;
pub const SLEEPS: f32 = 3.0;
/// What the blow that wakes one hurts more, and the pace left to those sleep does not take.
pub(crate) const WAKES_HURT: f32 = 1.5;
pub(crate) const DOZY_PACE: f32 = 0.5;

pub(crate) fn cast(commands: &mut Commands, aim: &Aimed, everyone: &mut Everyone) -> Option<Flight> {
    let Aimed { by, weapon, from, at, target, power, .. } = *aim;
    let Ok((_, _, _, caster, _)) = everyone.get(by) else { return None };
    let (at, reach, opens) = match weapon {
        Weapon::Daggers => (from, BUD, BUD_OPENS),
        // A moment all the same, so that it is seen.
        Weapon::Sword => (from, BUD_AT_HAND, 0.1),
        _ => (at, BUD, BUD_OPENS),
    };
    commands.spawn(Field { half: reach * caster.petals(), ..Field::new(Kind::Bud, by, at, opens, power) });
    (weapon == Weapon::Daggers).then(|| Flight { kind: Flies::Back, age: 0.0, left: spell::BACK.1, from, to: from, target, power })
}

/// The bud of `by` opens at `at`.
pub(crate) fn open(by: Entity, at: Vec3, reach: f32, standing: &[(Entity, Vec3, f32)], everyone: &mut Everyone) {
    let Ok((_, _, _, caster, _)) = everyone.get(by) else { return };
    let (long, drowses) = (SLEEPS * caster.petals(), caster.knows(Skill::DrowsyPollen));
    for (foe, _) in spell::within(standing, at, reach) {
        let Ok((_, mut body, _, mut fighter, _)) = everyone.get_mut(foe) else { continue };
        if fighter.waking() {
            continue;
        }
        if drowses {
            fighter.marks.drowsy = DROWSY;
        }
        // A bell keeps itself awake, and the tough only grow heavy.
        if fighter.tough || fighter.answers == Answer::Bell {
            fighter.answered += (!fighter.tough) as u32;
            fighter.marks.dozy = long;
        } else {
            (fighter.marks.asleep, fighter.held) = (long, long);
            fighter.swing = None;
            body.shove = Vec2::ZERO;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        fight::Fighter,
        skills::{Skill, Spell, tests::{cast, learnt, still}},
        testing::arena,
    };

    #[test]
    fn a_sleeping_flower_holds_until_a_blow_which_hurts_more() {
        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, &[Skill::SleepingFlower], [Some(Spell::Sleeping), None, None]);
        let foe = still(&mut app, spawn, 2.0);
        cast(&mut app, hero, 110);
        let marks = app.world().get::<Fighter>(foe).unwrap().marks;
        assert!(marks.asleep > 0.0 && app.world().get::<Fighter>(foe).unwrap().held > 0.0);
        assert_eq!(app.world_mut().get_mut::<Fighter>(foe).unwrap().marks.suffer(hero, 10.0), 15.0);
        app.update();
        assert_eq!(app.world().get::<Fighter>(foe).unwrap().held, 0.0, "awake");
    }
}
