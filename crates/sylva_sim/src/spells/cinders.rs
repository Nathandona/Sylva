//! Trail of cinders: patches of burning ground, in a line, a ring or behind the one who runs.

use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3};

use super::Aimed;
use crate::{
    arms::{Arms, Seed, Weapon},
    fight::Fighter,
    newspells::Everyone,
    spell::{Field, Flight, Kind},
};

/// The width of one patch, how long it burns, each second, and its shapes.
pub const CINDER: f32 = 0.9;
pub const CINDERS_LAST: f32 = 5.0;
pub(crate) const CINDERS_HURT: f32 = 14.0;
const CINDER_LINE: f32 = 9.0;
const CINDER_RING: (f32, usize) = (3.0, 12);
/// How long the daggers leave a trail, and the step between two patches.
const CINDER_TRAIL: (f32, f32) = (4.0, 0.8);

pub(crate) fn cast(commands: &mut Commands, aim: &Aimed, everyone: &mut Everyone) -> Option<Flight> {
    let Aimed { by, weapon, from, ahead, power, .. } = *aim;
    let mut patch = |at: Vec3| drop(commands.spawn(Field::new(Kind::Cinders, by, at, CINDERS_LAST, power)));
    let flat = |way: Vec2| Vec3::new(way.x, 0.0, way.y);
    match weapon {
        Weapon::Daggers => {
            patch(from);
            if let Ok((_, _, _, mut fighter, _)) = everyone.get_mut(by) {
                (fighter.boons.trail, fighter.boons.trail_at) = (CINDER_TRAIL.0, from);
            }
        }
        Weapon::Sword => (0..CINDER_RING.1).for_each(|i| patch(from + flat(Vec2::from_angle(i as f32 / CINDER_RING.1 as f32 * std::f32::consts::TAU) * CINDER_RING.0))),
        _ => {
            let patches = (CINDER_LINE / (CINDER * 1.5)).ceil() as usize;
            (0..patches).for_each(|i| patch(from + flat(ahead) * (1.0 + i as f32 / (patches - 1) as f32 * (CINDER_LINE - 1.0))));
        }
    }
    None
}

/// Leaves a patch behind whoever still runs with a trail.
pub(crate) fn trail(commands: &mut Commands, who: Entity, at: Vec3, fighter: &mut Fighter, arms: &Query<&Arms>, dt: f32) {
    if fighter.boons.trail > 0.0 {
        fighter.boons.trail -= dt;
        if at.distance(fighter.boons.trail_at) > CINDER_TRAIL.1 {
            fighter.boons.trail_at = at;
            let power = arms.get(who).map_or(1.0, |arms| arms.might() * arms.seeds.depth(Seed::Ember));
            commands.spawn(Field::new(Kind::Cinders, who, at, CINDERS_LAST, power));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        skills::{Skill, Spell, tests::{cast, hurt, learnt, still}},
        testing::arena,
    };

    #[test]
    fn cinders_burn_a_line_once_however_many_patches() {
        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, &[Skill::TrailOfCinders], [Some(Spell::Cinders), None, None]);
        let foe = still(&mut app, spawn, 4.0);
        cast(&mut app, hero, 60 * 7);
        assert!((40.0..90.0).contains(&hurt(&app, foe)), "{}", hurt(&app, foe));
    }
}
