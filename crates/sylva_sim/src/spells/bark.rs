//! Skin of bark: it eases the blows on those it wraps, and cuts whoever gives them.

use bevy_ecs::prelude::*;
use bevy_math::Vec3Swizzles;

use super::Aimed;
use crate::{
    arms::{Arms, Seed, Weapon},
    fight::Side,
    newspells::Everyone,
    spell::{self, Flight},
};

/// How long, and for the daggers, the share it takes away, and how far the sword reaches friends.
pub const SKIN_OF_BARK: (f32, f32) = (6.0, 3.0);
pub(crate) const SKIN_EASES: f32 = 0.4;
pub const BARK_REACH: f32 = 5.0;

pub(crate) fn cast(_commands: &mut Commands, aim: &Aimed, everyone: &mut Everyone) -> Option<Flight> {
    let Aimed { by, weapon, from, ahead, .. } = *aim;
    let mut wrapped = vec![by];
    let friends = everyone.iter().filter(|(who, _, _, fighter, vitals)| *who != by && fighter.side == Side::Heroes && !fighter.decoy && !vitals.is_down());
    match weapon {
        Weapon::Sword => wrapped.extend(friends.filter(|(_, body, ..)| body.at.distance(from) < BARK_REACH).map(|(who, ..)| who)),
        Weapon::Daggers => {}
        // The friend one looks at.
        _ => wrapped.extend(
            friends
                .map(|(who, body, ..)| (who, (body.at - from).xz()))
                .filter(|(_, gap)| gap.length() < spell::FAR && ahead.angle_to(*gap).abs() < 0.4)
                .min_by(|a, b| a.1.length().total_cmp(&b.1.length()))
                .map(|(who, _)| who),
        ),
    }
    let long = if weapon == Weapon::Daggers { SKIN_OF_BARK.1 } else { SKIN_OF_BARK.0 };
    for hero in wrapped {
        let Ok((.., mut fighter, _)) = everyone.get_mut(hero) else { continue };
        (fighter.boons.skin_of_bark, fighter.boons.barked_by) = (long, Some(by));
        if weapon == Weapon::Daggers {
            fighter.boons.stops = long;
        }
    }
    None
}

/// Cuts whoever struck a skin of bark: `whom` struck it, `by` gave it.
pub(crate) fn prick(whom: Entity, by: Entity, everyone: &mut Everyone, arms: &Query<&Arms>) {
    let might = arms.get(by).map_or(1.0, |arms| arms.might() * arms.seeds.depth(Seed::Thorn));
    let gashes = everyone.get(by).map_or(1.0, |(.., fighter, _)| fighter.gashes());
    let Ok((.., mut fighter, vitals)) = everyone.get_mut(whom) else { return };
    if !vitals.is_down() && fighter.side == Side::Foes {
        fighter.marks.gashed(by, spell::GASH * might * gashes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        frostthorn::tests::{blow, of},
        skills::{Skill, Spell, tests::{cast, hurt, learnt, still}},
        testing::arena,
    };

    #[test]
    fn a_skin_of_bark_eases_blows_and_cuts_who_gives_them() {
        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, &[Skill::SkinOfBark], [Some(Spell::Bark), None, None]);
        let foe = still(&mut app, spawn, 8.0);
        cast(&mut app, hero, 40);
        blow(&mut app, foe, spawn);
        let lost = hurt(&app, hero);
        assert!((lost - 40.0 * (1.0 - SKIN_EASES)).abs() < 1.0, "{lost}");
        assert!(of(&app, foe).marks.bleeding > 0.0);
    }
}
