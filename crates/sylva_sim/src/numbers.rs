//! The plain numbers of a hero, as the fight works them out. The bag shows them as they are and as
//! they would be, so it asks here instead of working them out again.

use crate::{
    arms::{Arms, Attack, Gear},
    wear::Outfit,
};

/// Stamina a roll costs, and how much comes back each second once rested, without any clothes.
pub const ROLL_COST: f32 = 20.0;
pub const BREATH: f32 = 40.0;

/// How much harder than its own numbers an attack hits, `opening` when a roll was just made.
pub fn force(wears: &Outfit, gear: &Gear, heavy: bool, attack: Attack, opening: bool) -> f32 {
    wears.hits(opening) * gear.hits(heavy, attack.ends_chain())
}

/// What the hero would do and bear, with nothing else going on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Numbers {
    /// Damage of the first hit of a chain and of a heavy one that was not charged, without seeds.
    pub light: f32,
    pub heavy: f32,
    pub health: f32,
    pub stamina: f32,
    /// Stamina that comes back each second.
    pub breath: f32,
    /// Stamina a roll costs.
    pub roll: f32,
    /// Share of a blow that is felt.
    pub taken: f32,
}

/// `health` and `stamina` are the most the hero has, which no weapon or clothes change.
pub fn numbers(arms: &Arms, health: f32, stamina: f32) -> Numbers {
    let damage = |heavy: bool| {
        let attack = arms.weapon().attack(heavy, 0, false);
        attack.blow().damage * arms.might() * force(&arms.outfit, &arms.gear, heavy, attack, false)
    };
    let wears = &arms.outfit;
    Numbers { light: damage(false), heavy: damage(true), health, stamina, breath: BREATH * wears.breath(), roll: ROLL_COST * wears.rolls_for(), taken: wears.feels(false, false) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Body, Intent, Place, Player, SimPlugin,
        arms::{Rank, Temper, Weapon},
        fight::{Fighter, Side, Vitals},
        foe::{Brain, foe},
        wear::{Piece, Wear},
    };
    use bevy_app::App;
    use bevy_ecs::prelude::Entity;
    use bevy_math::{Vec2, Vec3};
    use bevy_time::{TimePlugin, TimeUpdateStrategy};
    use std::time::Duration;
    use sylva_worldgen::{Dweller, World};

    fn scene(arms: &Arms, far: f32) -> (App, Entity, Entity) {
        let mut app = App::new();
        let mut world = World::new(7);
        world.home_mut().lairs.clear();
        let on_ground = |p: Vec3| p.with_y(world.terrain.surface(p.x, p.z));
        let (at, home) = (on_ground(world.home().spawn + Vec3::Z * 3.0), on_ground(world.home().spawn + Vec3::Z * (3.0 - far)));
        app.insert_resource(Place(world))
            .add_plugins((TimePlugin, SimPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
        let hero = app.world_mut().spawn((Player(0), arms.clone(), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id();
        let foe = app.world_mut().spawn(foe(Dweller::Hollow, home, 3)).remove::<Brain>().id();
        app.update();
        (app, hero, foe)
    }

    fn arms(kind: Weapon, clothes: &[Wear]) -> Arms {
        let mut arms = Arms::new(kind);
        arms.gear = Gear { rank: Rank::Fine, power: 13, temper: Some((Temper::Heavy, 30)), ..Gear::worn(kind) };
        clothes.iter().for_each(|wear| { arms.outfit.put(Piece::plain(*wear)); });
        arms
    }

    /// Health the hollow loses to the first hit.
    fn hits(arms: &Arms, heavy: bool) -> f32 {
        let (mut app, hero, foe) = scene(arms, 1.3);
        let whole = app.world().get::<Vitals>(foe).unwrap().health;
        // It faces the hero: what is shown is a hit from the front, daggers do more in a back.
        app.world_mut().get_mut::<Body>(foe).unwrap().yaw = std::f32::consts::PI;
        *app.world_mut().get_mut::<Intent>(hero).unwrap() = Intent { attack: !heavy, heavy, look: Some(Vec2::NEG_Y), ..Default::default() };
        for _ in 0..120 {
            app.update();
            let lost = whole - app.world().get::<Vitals>(foe).unwrap().health;
            if lost > 0.0 {
                return lost;
            }
        }
        panic!("missed");
    }

    #[test]
    fn what_is_shown_is_what_happens() {
        for (kind, clothes) in [(Weapon::Staff, &[][..]), (Weapon::Staff, &[Wear::LeatherHat]), (Weapon::Daggers, &[Wear::LeatherHat])] {
            let arms = arms(kind, clothes);
            let told = numbers(&arms, 100.0, 100.0);
            // A staff pushes who comes close, so only its roots are tried that close.
            if kind == Weapon::Daggers {
                assert!((hits(&arms, false) - told.light).abs() < 0.01, "light {kind:?} {clothes:?}");
            }
            assert!((hits(&arms, true) - told.heavy).abs() < 0.01, "heavy {kind:?} {clothes:?}");
        }
    }

    #[test]
    fn a_roll_and_a_blow_cost_what_is_shown() {
        let swiped = |arms: &Arms| {
            let (mut app, hero, foe) = scene(arms, 1.4);
            *app.world_mut().get_mut::<Intent>(foe).unwrap() = Intent { attack: true, face: Some(Vec2::Y), ..Default::default() };
            (0..120)
                .find_map(|_| {
                    app.update();
                    Some(100.0 - app.world().get::<Vitals>(hero).unwrap().health).filter(|lost| *lost > 0.0)
                })
                .expect("the hollow missed")
        };
        let (bare, dressed) = (arms(Weapon::Staff, &[]), arms(Weapon::Staff, &[Wear::BarkCloak, Wear::SilkHat]));
        let told = numbers(&dressed, 100.0, 100.0).taken / numbers(&bare, 100.0, 100.0).taken;
        assert!((swiped(&dressed) / swiped(&bare) - told).abs() < 0.001);
        let (mut app, hero, _) = scene(&arms(Weapon::Staff, &[Wear::LeatherCloak]), 8.0);
        *app.world_mut().get_mut::<Intent>(hero).unwrap() = Intent { roll: true, walk: Vec2::Y, ..Default::default() };
        app.update();
        let spent = 100.0 - app.world().get::<Vitals>(hero).unwrap().stamina;
        let told = numbers(&arms(Weapon::Staff, &[Wear::LeatherCloak]), 100.0, 100.0).roll;
        assert!((spent - told).abs() < 0.01, "{spent} and {told}");
    }
}
