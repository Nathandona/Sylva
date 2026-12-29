//! Swarm of petals: it flies to the most wounded and mends them.

use bevy_ecs::prelude::*;
use bevy_math::{Vec3, Vec3Swizzles};

use super::Aimed;
use crate::{
    arms::Weapon,
    newspells::{Everyone, mend, wounded},
    spell::{Field, Flight, Kind},
};

/// How many heroes, how far, what each gets, and what the weapons add.
const SWARM: (usize, f32, f32) = (3, 14.0, 30.0);
const SWIFT: f32 = 3.0;
pub(crate) const SWIFT_PACE: f32 = 1.2;
const STOPS: f32 = 8.0;
const PETALS_FLY: f32 = 0.5;

pub(crate) fn cast(commands: &mut Commands, aim: &Aimed, everyone: &mut Everyone) -> Option<Flight> {
    let Aimed { by, weapon, from, power, .. } = *aim;
    let Ok((_, _, _, caster, _)) = everyone.get(by) else { return None };
    let reach = SWARM.1 * caster.petals();
    let near = wounded(everyone, from, reach);
    let mut reached: Vec<(Entity, Vec3, Vec3)> = near.iter().take(SWARM.0).map(|(hero, at)| (*hero, from, *at)).collect();
    // From the staff each swarm jumps once more. Alone, it comes back to the caster.
    if weapon == Weapon::Staff {
        let mut others: Vec<(Entity, Vec3)> = near.iter().skip(SWARM.0).copied().collect();
        if near.len() == 1 {
            others = near.clone();
        }
        let jumps: Vec<(Entity, Vec3, Vec3)> = reached.iter().zip(others).map(|((_, _, start), (hero, at))| (hero, *start, at)).collect();
        reached.extend(jumps);
    }
    for (hero, start, end) in reached {
        mend(everyone, by, hero, SWARM.2 * power);
        if let Ok((_, _, _, mut fighter, _)) = everyone.get_mut(hero) {
            match weapon {
                Weapon::Daggers => fighter.boons.swift = SWIFT,
                Weapon::Sword => fighter.boons.stops = STOPS,
                _ => {}
            }
        }
        let line = end - start;
        commands.spawn(Field { way: line.xz(), half: line.y, ..Field::new(Kind::Petals, by, start, PETALS_FLY, power) });
    }
    None
}

#[cfg(test)]
mod tests {
    use crate::{
        fight::{Fighter, Vitals},
        newspells::SKIN,
        skills::{Skill, Spell, tests::{cast, learnt}},
        testing::{arena, vitals},
    };

    #[test]
    fn a_swarm_alone_comes_back_to_the_caster_and_leaves_petals() {
        let (mut app, hero, _) = arena();
        learnt(&mut app, hero, &[Skill::Overflow, Skill::SwarmOfPetals], [Some(Spell::Swarm), None, None]);
        app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 50.0;
        cast(&mut app, hero, 60);
        let vitals = vitals(&app, hero);
        assert_eq!(vitals.health, vitals.health_most, "30, then 30 again from the staff");
        let skin = app.world().get::<Fighter>(hero).unwrap().boons.skin;
        assert!(skin > 0.0 && skin <= SKIN, "{skin}");
    }
}
