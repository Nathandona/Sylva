//! Those of the red canyon: which of its attacks each one picks, and the vents that the mantis
//! opens in the ground once it is angry.

use crate::{
    Body, Place,
    arms::{Attack, Seeds},
    fight::{Side, Vitals},
    foe::{Brain, Foe, Mood},
    magic::Blast,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;
use std::f32::consts::TAU;
use sylva_worldgen::Dweller;

/// Seconds between two burrows of a lizard, and between two great attacks of the mantis.
const BURROW_REST: f32 = 6.0;
const GREAT_REST: f32 = 5.0;
/// From how far a lizard goes under, and the mantis throws itself or its shards.
const UNDER: (f32, f32) = (3.0, 8.0);
const STOOPS: (f32, f32) = (3.6, 8.0);
const SHARDS: f32 = 14.0;
/// How often a great attack of the mantis is the upheaval once it is angry, and a leap rather than
/// shards when it could be either.
const UPHEAVES: f32 = 0.45;
const LEAPS: f32 = 0.6;
/// Beyond this a scorpion strikes with its tail, and how often it does closer in.
const PINCERS: f32 = 2.1;
const STINGS: f32 = 0.3;
/// Closer than this a whirl sweeps around itself instead of spitting coals.
const SCOURS: f32 = 2.8;
/// How often a scythe comes back from the other side.
pub(crate) const BACKSWINGS: f32 = 0.7;

/// An attack that is only made once in a while, if `kind` has one for this distance. `ready` once
/// it has rested.
pub(crate) fn opens(kind: Dweller, far: f32, angry: bool, ready: bool, roll: impl FnOnce() -> f32) -> Option<Attack> {
    let within = |(least, most): (f32, f32)| (least..most).contains(&far);
    match kind {
        Dweller::Lizard if ready && within(UNDER) => Some(Attack::Burrow),
        Dweller::Mantis if ready && far < SHARDS => {
            let roll = roll();
            if angry && far < STOOPS.1 && roll < UPHEAVES {
                Some(Attack::Upheaval)
            } else if within(STOOPS) {
                Some(if roll < LEAPS { Attack::Stoop } else { Attack::Shards })
            } else {
                (far >= STOOPS.1).then_some(Attack::Shards)
            }
        }
        _ => None,
    }
}

/// The attack of one that has more than one, when it is its turn to strike.
pub(crate) fn picks(kind: Dweller, far: f32, roll: impl FnOnce() -> f32) -> Option<Attack> {
    match kind {
        Dweller::Scorpion => Some(if far > PINCERS || roll() < STINGS { Attack::Sting } else { Attack::Pincer }),
        Dweller::Lizard => Some(Attack::Snap),
        Dweller::Whirl => Some(if far < SCOURS { Attack::Scour } else { Attack::Coals }),
        Dweller::Mantis => Some(Attack::Scythe),
        _ => None,
    }
}

/// How long before it can make this one again.
pub(crate) fn rests(attack: Attack) -> Option<f32> {
    match attack {
        Attack::Burrow => Some(BURROW_REST),
        Attack::Stoop | Attack::Shards | Attack::Upheaval => Some(GREAT_REST),
        _ => None,
    }
}

/// Where the vents open around where the mantis lives: how many, and how far out.
const RINGS: [(usize, f32); 2] = [(4, 4.0), (6, 8.5)];
/// Seconds between two bursts of a vent, for how long it glows before each, and what it hurts.
const CYCLE: f32 = 6.0;
pub const WARNS: f32 = 1.2;
const HURTS: f32 = 16.0;

/// A crack in the ground that throws fire, again and again, as long as the mantis fights.
#[derive(Component, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Vent {
    #[entities]
    of: Entity,
    pub at: Vec3,
    /// Seconds until it glows again.
    pub wait: f32,
}

impl Vent {
    pub fn new(of: Entity, at: Vec3, wait: f32) -> Self {
        Self { of, at, wait }
    }
}

/// Below half its health the mantis breaks the ground open around its heart-tree.
pub fn vents(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    mantes: Query<(Entity, &Foe, &Brain, &Body, &Vitals)>,
    mut vents: Query<(Entity, &mut Vent)>,
) {
    let fighting = |brain: &Brain, vitals: &Vitals| brain.mood != Mood::Rest && !vitals.is_down() && vitals.health < vitals.health_most * 0.5;
    for (entity, mut vent) in &mut vents {
        if !mantes.get(vent.of).is_ok_and(|(_, _, brain, _, vitals)| fighting(brain, vitals)) {
            commands.entity(entity).despawn();
            continue;
        }
        vent.wait -= time.delta_secs();
        if vent.wait <= 0.0 {
            vent.wait += CYCLE;
            commands.spawn(Blast::warned(vent.of, Side::Foes, Seeds::default(), vent.at, HURTS, WARNS));
        }
    }
    for (mantis, foe, brain, body, vitals) in &mantes {
        if foe.0 != Dweller::Mantis || !fighting(brain, vitals) || vents.iter().any(|(_, vent)| vent.of == mantis) {
            continue;
        }
        let home = brain.home();
        let count: usize = RINGS.iter().map(|(count, _)| count).sum();
        let around = RINGS.iter().enumerate().flat_map(|(ring, (count, out))| (0..*count).map(move |i| Vec2::from_angle((i as f32 + ring as f32 * 0.5) * TAU / *count as f32) * *out));
        for (i, offset) in around.enumerate() {
            let at = home.xz() + offset;
            let at = Vec3::new(at.x, place.0.floor(at.x, at.y, body.at.y + 1.0), at.y);
            // Never all at once, and no two neighbours one after the other.
            let turn = (i * 3 % count) as f32 / count as f32;
            commands.spawn(Vent::new(mantis, at, 0.5 + CYCLE * turn));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Intent, Player, SimPlugin,
        arms::{Arms, Weapon},
        fight::{Fighter, Struck},
        foe::foe,
    };
    use bevy_app::App;
    use bevy_ecs::message::Messages;
    use bevy_time::{TimePlugin, TimeUpdateStrategy};
    use std::time::Duration;
    use sylva_worldgen::World;

    /// A hero and one of the canyon, `gap` metres in front of them.
    fn against(kind: Dweller, gap: f32) -> (App, Entity, Entity) {
        let mut app = App::new();
        let mut world = World::new(7);
        world.home_mut().lairs.clear();
        let spawn = world.home().spawn;
        app.insert_resource(Place(world))
            .add_plugins((TimePlugin, SimPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
        let hero = app
            .world_mut()
            .spawn((Player(0), Arms::new(Weapon::Staff), Body::new(spawn), Fighter::new(Side::Heroes), Vitals::hero(spawn)))
            .id();
        let foe = app.world_mut().spawn(foe(kind, spawn - Vec3::Z * gap, 3)).id();
        app.update();
        (app, hero, foe)
    }

    fn health(app: &App, who: Entity) -> f32 {
        app.world().get::<Vitals>(who).unwrap().health
    }

    #[test]
    fn each_of_the_canyon_warns_before_it_hurts() {
        for (kind, gap) in [(Dweller::Scorpion, 6.0), (Dweller::Lizard, 6.0), (Dweller::Whirl, 7.0), (Dweller::Mantis, 6.0)] {
            let (mut app, hero, foe) = against(kind, gap);
            let mut warned = 0;
            for _ in 0..60 * 12 {
                app.update();
                warned += app.world().get::<Fighter>(foe).unwrap().winding_up() as i32;
                if health(&app, hero) < 100.0 {
                    break;
                }
            }
            assert!(health(&app, hero) < 100.0, "{kind:?} never hurt anyone");
            assert!(warned >= 30, "{kind:?} only warned for {warned} ticks");
        }
    }

    #[test]
    fn a_lizard_under_the_ground_cannot_be_hurt_and_can_be_dodged() {
        let (mut app, hero, foe) = against(Dweller::Lizard, 6.0);
        let mut under = 0;
        for _ in 0..60 * 4 {
            let fighter = app.world().get::<Fighter>(foe).unwrap();
            if fighter.under() {
                under += 1;
                // Walks away from where it will come out.
                app.world_mut().get_mut::<Intent>(hero).unwrap().walk = Vec2::X;
            }
            app.update();
        }
        assert!(under > 30, "under for {under} ticks");
        assert_eq!(health(&app, hero), 100.0);
    }

    #[test]
    fn a_far_scorpion_stings_and_a_near_one_pinches() {
        assert_eq!(picks(Dweller::Scorpion, 2.5, || 0.9), Some(Attack::Sting));
        assert_eq!(picks(Dweller::Scorpion, 1.2, || 0.9), Some(Attack::Pincer));
        assert_eq!(picks(Dweller::Whirl, 1.5, || 0.9), Some(Attack::Scour));
        assert_eq!(picks(Dweller::Whirl, 7.0, || 0.9), Some(Attack::Coals));
    }

    #[test]
    fn only_an_angry_mantis_upheaves() {
        assert_eq!(opens(Dweller::Mantis, 3.0, false, true, || 0.0), None);
        assert_eq!(opens(Dweller::Mantis, 3.0, true, true, || 0.0), Some(Attack::Upheaval));
        assert_eq!(opens(Dweller::Mantis, 6.0, false, true, || 0.0), Some(Attack::Stoop));
        assert_eq!(opens(Dweller::Mantis, 11.0, false, true, || 0.0), Some(Attack::Shards));
        assert_eq!(opens(Dweller::Mantis, 6.0, true, false, || 0.0), None);
    }

    #[test]
    fn a_wounded_mantis_opens_the_ground_and_closes_it_once_beaten() {
        let (mut app, _, mantis) = against(Dweller::Mantis, 8.0);
        let vents = |app: &mut App| app.world_mut().query::<&Vent>().iter(app.world()).count();
        (0..30).for_each(|_| app.update());
        assert_eq!(vents(&mut app), 0);
        let mut vitals = app.world_mut().get_mut::<Vitals>(mantis).unwrap();
        (vitals.health, vitals.calm) = (vitals.health_most * 0.4, 0.0);
        (0..10).for_each(|_| app.update());
        assert_eq!(vents(&mut app), 10);
        // They burst in turn, after glowing, and leave the mantis alone.
        let before = health(&app, mantis);
        (0..60 * 7).for_each(|_| app.update());
        assert_eq!(health(&app, mantis), before);
        app.world_mut().get_mut::<Vitals>(mantis).unwrap().health = 0.0;
        (0..3).for_each(|_| app.update());
        assert_eq!(vents(&mut app), 0);
        app.world_mut().resource_mut::<Messages<Struck>>().clear();
    }
}
