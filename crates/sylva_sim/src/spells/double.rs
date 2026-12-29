//! Ice double: a statue of ice that enemies take for the hero, and that bursts when it breaks.

use bevy_ecs::prelude::*;
use bevy_math::{Vec3, Vec3Swizzles};

use super::Aimed;
use crate::{
    Body, Gait, Place,
    arms::Weapon,
    fight::{Fighter, Side, Vitals},
    frostthorn,
    newspells::Everyone,
    spell::{self, Field, Flight, Kind},
};

/// How long it stands, its health, how far its burst freezes and for how long, how far off enemies
/// come to it, how long the daggers are unseen and how far aside the sword puts it.
pub const DOUBLE_LASTS: f32 = 5.0;
const DOUBLE_HEALTH: f32 = 60.0;
pub const DOUBLE_BURSTS: f32 = 3.0;
const DOUBLE_FREEZES: f32 = 1.0;
pub(crate) const DRAWS: f32 = 14.0;
const UNSEEN: f32 = 1.5;
const BESIDE: f32 = 1.3;
/// How long what only shows stays.
const SHOWS: f32 = 0.6;

/// A statue of ice that enemies take for the hero who made it. It is a body like any other, on the
/// side of the heroes, and bursts when it breaks.
#[derive(Component, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Double {
    #[entities]
    pub by: Entity,
    pub left: f32,
}

pub(crate) fn cast(commands: &mut Commands, place: &Place, aim: &Aimed, everyone: &mut Everyone) -> Option<Flight> {
    let Aimed { by, weapon, from, forward, at, .. } = *aim;
    let Ok((_, body, _, caster, _)) = everyone.get(by) else { return None };
    let (yaw, wide) = (body.yaw, caster.wide_winter());
    let mut stands = match weapon {
        Weapon::Daggers => from,
        Weapon::Sword => from + Vec3::new(forward.perp().x, 0.0, forward.perp().y) * BESIDE,
        _ => at,
    };
    if weapon == Weapon::Sword && place.0.blocked(stands.xz(), 0.35) {
        stands = from;
    }
    stands.y = place.0.floor(stands.x, stands.z, stands.y + 0.5);
    let health = DOUBLE_HEALTH * if weapon == Weapon::Sword { 2.0 } else { 1.0 };
    let mut fighter = Fighter::new(Side::Heroes);
    fighter.decoy = true;
    commands.spawn((
        Double { by, left: DOUBLE_LASTS },
        Body { yaw, ..Body::new(stands) },
        Gait { walk: 0.0, run: 0.0, turn: 0.0, radius: 0.35 },
        fighter,
        Vitals::decoy(health, stands),
    ));
    if weapon == Weapon::Daggers
        && let Ok((.., mut fighter, _)) = everyone.get_mut(by)
    {
        fighter.boons.unseen = UNSEEN;
    }
    frostthorn::chilled(commands, by, (stands, DOUBLE_BURSTS * wide), everyone);
    None
}

/// Statues: broken or done, they burst.
pub(crate) fn burst(commands: &mut Commands, doubles: &mut Query<(Entity, &mut Double)>, standing: &[(Entity, Vec3, f32)], everyone: &mut Everyone, dt: f32) {
    let mut newest: Vec<(Entity, Entity, f32)> = Vec::new();
    for (id, double) in doubles.iter() {
        newest.push((id, double.by, double.left));
    }
    for (id, mut double) in doubles {
        double.left -= dt;
        // It takes no turn of its own, so its mercy after a blow runs out here.
        if let Ok((.., mut fighter, _)) = everyone.get_mut(id) {
            fighter.mercy_runs_out(dt);
        }
        // One statue for each hero: an older one breaks when another is made.
        let older = newest.iter().any(|(other, by, left)| *other != id && *by == double.by && *left > double.left + dt);
        let Ok((_, body, _, _, vitals)) = everyone.get(id) else { continue };
        if double.left > 0.0 && !older && !vitals.is_down() {
            continue;
        }
        let (by, at) = (double.by, body.at);
        let wide = everyone.get(by).map_or(1.0, |(.., fighter, _)| fighter.wide_winter());
        for (foe, _) in spell::within(standing, at, DOUBLE_BURSTS * wide) {
            spell::freeze(foe, by, DOUBLE_FREEZES, false, everyone);
        }
        commands.spawn(Field { half: DOUBLE_BURSTS * wide, ..Field::new(Kind::Shards, by, at, SHOWS, 1.0) });
        commands.entity(id).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arms::Arms,
        frostthorn::tests::{boons, of},
        skills::{Skill, Spell, tests::{cast, learnt, still}},
        testing::{arena, run},
    };

    #[test]
    fn an_ice_double_draws_enemies_and_bursts() {
        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, &[Skill::IceDouble], [Some(Spell::Double), None, None]);
        app.world_mut().get_mut::<Arms>(hero).unwrap().gear = crate::arms::Gear::worn(Weapon::Daggers);
        let hunter = app.world_mut().spawn(crate::foe::foe(sylva_worldgen::Dweller::Hollow, spawn - Vec3::Z * 4.0, 3)).id();
        cast(&mut app, hero, 40);
        assert!(boons(&app, hero).unseen > 0.0);
        assert_eq!(app.world_mut().query::<&Double>().iter(app.world()).count(), 1);
        run(&mut app, 60 * 6);
        assert_eq!(app.world_mut().query::<&Double>().iter(app.world()).count(), 0);
        assert!(app.world().get_entity(hunter).is_ok());
    }

    #[test]
    fn a_statue_can_be_hurt_again() {
        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, &[Skill::IceDouble], [Some(Spell::Double), None, None]);
        cast(&mut app, hero, 40);
        let foe = still(&mut app, spawn, 9.0);
        let (statue, at) = app.world_mut().query_filtered::<(bevy_ecs::entity::Entity, &Body), bevy_ecs::query::With<Double>>().iter(app.world()).map(|(id, body)| (id, body.at)).next().unwrap();
        let health = |app: &bevy_app::App| app.world().get::<Vitals>(statue).unwrap().health;
        let first = health(&app);
        for _ in 0..2 {
            crate::frostthorn::tests::blow(&mut app, foe, at);
            run(&mut app, 60);
        }
        assert!(app.world().get_entity(statue).is_err() || health(&app) <= first - 80.0, "{first} then {}", health(&app));
    }

    #[test]
    fn a_double_that_ends_freezes_those_near() {
        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, &[Skill::IceDouble], [Some(Spell::Double), None, None]);
        let foe = still(&mut app, spawn, 7.0);
        cast(&mut app, hero, 40);
        let mut held = 0.0f32;
        for _ in 0..60 * 6 {
            app.update();
            held = held.max(of(&app, foe).held);
        }
        assert!((1.0..=1.3).contains(&held), "{held}");
    }
}
