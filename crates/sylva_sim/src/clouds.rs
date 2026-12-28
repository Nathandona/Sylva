//! The blows of the sea of clouds: what the crane, the ram, the bell and the lion do besides their
//! first attack, and the clouds that close in on the lion's ground below half its health.

use crate::{
    Body, Place, Player,
    arms::{Attack, Blow, Shape},
    fight::{Struck, Vitals},
    foe::{Brain, Foe, Mood},
    forest::Woken,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;
use std::f32::consts::PI;
use sylva_worldgen::Dweller;

/// Closer than this a crane can beat its wing, and a ram rears up instead of charging.
const WING: f32 = 2.4;
const REARS: f32 = 2.8;
/// Between these a bell can toll, and a lion raise its halo.
const TOLLS: (f32, f32) = (3.6, 7.5);
const HALOS: (f32, f32) = (2.0, 8.0);
/// How often each is chosen when it can be.
const SWEEPS: f32 = 0.5;
const PECKS: f32 = 0.35;
const TRAMPLES: f32 = 0.75;
const TOLLED: f32 = 0.45;
const HALOED: f32 = 0.55;
const SWATS: f32 = 0.45;

/// A ring, made once in a while. `ready` once it has rested.
pub(crate) fn opens(kind: Dweller, far: f32, angry: bool, ready: bool, roll: impl FnOnce() -> f32) -> Option<Attack> {
    let within = |(least, most): (f32, f32)| (least..most).contains(&far);
    match kind {
        Dweller::Bell if ready && within(TOLLS) => (roll() < TOLLED).then_some(Attack::Toll),
        Dweller::Lion if ready && angry && within(HALOS) => (roll() < HALOED).then_some(Attack::Halo),
        _ => None,
    }
}

/// The attack of one of the clouds, when it is its turn to strike. The first blow of a hunt is
/// always the plain one.
pub(crate) fn picks(kind: Dweller, far: f32, angry: bool, met: bool, roll: impl FnOnce() -> f32) -> Option<Attack> {
    if !met {
        return None;
    }
    match kind {
        Dweller::Crane => {
            let roll = roll();
            if far < WING && roll < SWEEPS { Some(Attack::Wingsweep) } else { (roll > 1.0 - PECKS).then_some(Attack::Peck) }
        }
        Dweller::Ram if far < REARS => (roll() < TRAMPLES).then_some(Attack::Trample),
        Dweller::Lion if angry => (roll() < SWATS).then_some(Attack::Swat),
        _ => None,
    }
}

#[rustfmt::skip]
pub(crate) fn blow(attack: Attack) -> &'static Blow {
    const fn dart(windup: f32, recover: f32) -> Blow {
        Blow {
            windup, strike: 0.24, recover, shape: Shape::Arc { reach: 1.0, half: 0.9 }, damage: 13.0,
            shove: 7.0, lunge: 15.0, glide: 0.0, stamina: 0.0, freeze: 0.06, staggers: true, breaks: false, charge: 0.0,
        }
    }
    /// A ring of sound or of light, with room in the middle.
    const fn ring(windup: f32, damage: f32) -> Blow {
        Blow {
            windup, strike: 0.16, recover: 1.10, shape: Shape::Arc { reach: 9.0, half: PI }, damage,
            shove: 12.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.07, staggers: true, breaks: false, charge: 0.0,
        }
    }
    match attack {
        Attack::Peck => const { &dart(0.60, 0.40) },
        // Later than one expects after the first.
        Attack::Redart => const { &dart(0.90, 0.95) },
        Attack::Wingsweep => const { &Blow {
            windup: 0.75, strike: 0.16, recover: 0.90, shape: Shape::Arc { reach: 2.6, half: PI }, damage: 12.0,
            shove: 8.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.05, staggers: true, breaks: false, charge: 0.0,
        } },
        Attack::Trample => const { &Blow {
            windup: 1.40, strike: 0.20, recover: 1.20, shape: Shape::Arc { reach: 2.7, half: 1.2 }, damage: 22.0,
            shove: 14.0, lunge: 0.0, glide: 0.6, stamina: 0.0, freeze: 0.09, staggers: true, breaks: false, charge: 0.0,
        } },
        Attack::Toll => const { &ring(1.30, 14.0) },
        Attack::Halo => const { &ring(1.45, 24.0) },
        // The paw of the lion, along the ground.
        _ => const { &Blow {
            windup: 0.95, strike: 0.16, recover: 0.90, shape: Shape::Arc { reach: 4.5, half: PI }, damage: 20.0,
            shove: 9.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.08, staggers: true, breaks: false, charge: 0.0,
        } },
    }
}

/// How far from where the lion lives the clouds stand, at first and once closed, in metres. They
/// wait while it changes, then take this long to close.
pub const OPEN: f32 = 16.0;
pub const CLOSED: f32 = 9.0;
pub const WAITS: f32 = 2.5;
const CLOSES: f32 = 8.0;
/// Seconds one may stay in them unharmed, and health they take each second after that. Beyond this
/// distance one has left the fight.
const GRACE: f32 = 0.6;
const EATS: f32 = 9.0;
const LEFT: f32 = 22.0;

/// The clouds around the lion's ground.
#[derive(Component, Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Tide {
    #[entities]
    of: Entity,
    pub home: Vec3,
    pub age: f32,
    /// How long each hero has been in them.
    #[serde(skip)]
    inside: Vec<(Entity, f32)>,
}

impl Tide {
    pub fn new(of: Entity, home: Vec3) -> Self {
        Self { of, home, age: 0.0, inside: Vec::new() }
    }

    pub fn radius(&self) -> f32 {
        OPEN - (OPEN - CLOSED) * ((self.age - WAITS) / CLOSES).clamp(0.0, 1.0)
    }
}

/// Brings the clouds in on a lion that has changed, and takes health from whoever stays in them.
pub fn tide(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    lions: Query<(Entity, &Foe, &Brain, &Vitals), (With<Woken>, Without<Player>)>,
    mut tides: Query<(Entity, &mut Tide)>,
    mut heroes: Query<(Entity, &Body, &mut Vitals), With<Player>>,
    mut news: MessageWriter<Struck>,
) {
    let dt = time.delta_secs();
    let fighting = |brain: &Brain, vitals: &Vitals| brain.mood != Mood::Rest && !vitals.is_down();
    for (entity, mut tide) in &mut tides {
        if !lions.get(tide.of).is_ok_and(|(_, _, brain, vitals)| fighting(brain, vitals)) {
            commands.entity(entity).despawn();
            continue;
        }
        tide.age += dt;
        let (radius, home, of) = (tide.radius(), tide.home, tide.of);
        for (hero, body, mut vitals) in &mut heroes {
            let far = body.at.xz().distance(home.xz());
            let caught = tide.age > WAITS && far > radius && far < LEFT && !vitals.is_down() && vitals.arriving == 0.0;
            let at = tide.inside.iter().position(|(who, _)| *who == hero);
            if !caught {
                if let Some(at) = at {
                    tide.inside.swap_remove(at);
                }
                continue;
            }
            let at = at.unwrap_or_else(|| {
                tide.inside.push((hero, 0.0));
                tide.inside.len() - 1
            });
            tide.inside[at].1 += dt;
            if tide.inside[at].1 < GRACE {
                continue;
            }
            vitals.health = (vitals.health - EATS * dt).max(0.0);
            vitals.calm = 0.0;
            if vitals.is_down() {
                let towards = (body.at.xz() - home.xz()).normalize_or(Vec2::Y);
                news.write(Struck { by: of, victim: hero, at: body.at + Vec3::Y, towards, attack: Attack::Blast, seeds: Default::default(), deadly: true, behind: false });
            }
        }
    }
    for (lion, Foe(kind), brain, vitals) in &lions {
        if *kind != Dweller::Lion || !fighting(brain, vitals) || tides.iter().any(|(_, tide)| tide.of == lion) {
            continue;
        }
        let home = brain.home();
        commands.spawn(Tide::new(lion, home.with_y(place.0.floor(home.x, home.z, home.y))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_app::App;
    use crate::{
        Intent,
        forest::tests::{against, jumps, lost, play, rolls, run, stands, wound},
    };

    #[test]
    fn a_jump_clears_a_wing_and_a_paw() {
        for (kind, attack, gap) in [(Dweller::Crane, Attack::Wingsweep, 1.9), (Dweller::Lion, Attack::Swat, 3.0)] {
            assert_eq!(play(kind, attack, gap, stands), attack.blow().damage, "{attack:?} on who stands");
            assert_eq!(play(kind, attack, gap, jumps), 0.0, "{attack:?} on who jumps");
        }
    }

    #[test]
    fn a_ram_holds_its_hooves_to_catch_an_early_roll() {
        let damage = Attack::Trample.blow().damage;
        assert_eq!(play(Dweller::Ram, Attack::Trample, 2.0, stands), damage);
        assert_eq!(play(Dweller::Ram, Attack::Trample, 2.0, rolls(0.65)), damage);
        assert_eq!(play(Dweller::Ram, Attack::Trample, 2.0, rolls(0.12)), 0.0);
    }

    #[test]
    fn a_crane_pecks_then_darts_later_than_thought() {
        let both = Attack::Peck.blow().damage + Attack::Redart.blow().damage;
        assert_eq!(play(Dweller::Crane, Attack::Peck, 2.2, stands), both);
        assert_eq!(play(Dweller::Crane, Attack::Peck, 2.2, rolls(0.12)), 0.0);
    }

    #[test]
    fn a_ring_is_left_by_stepping_in() {
        for (kind, attack) in [(Dweller::Bell, Attack::Toll), (Dweller::Lion, Attack::Halo)] {
            assert_eq!(play(kind, attack, 5.0, stands), attack.blow().damage, "{attack:?} on who stands");
            assert_eq!(play(kind, attack, 2.4, stands), 0.0, "{attack:?} on who was close");
            let steps_in = |attack: Attack, since: f32, towards: Vec2, intent: &mut Intent| {
                if since < attack.blow().windup && towards.length() > 0.0 {
                    // Walks in, and stops in the middle.
                    intent.walk = if since < 0.75 { towards } else { Vec2::ZERO };
                }
            };
            assert_eq!(play(kind, attack, 5.0, steps_in), 0.0, "{attack:?} on who steps in");
        }
    }

    #[test]
    fn clouds_close_on_the_lion_and_eat_whoever_stays() {
        let (mut app, hero, lion) = against(Dweller::Lion, 6.0);
        wound(&mut app, lion, 0.45);
        run(&mut app, hero, 2);
        let radius = |app: &mut App| app.world_mut().query::<&Tide>().iter(app.world()).next().map(Tide::radius);
        assert_eq!(radius(&mut app), Some(OPEN));
        run(&mut app, hero, 60 * 12);
        assert_eq!(radius(&mut app), Some(CLOSED));
        // Out of reach of the lion, so that only the clouds hurt.
        app.world_mut().entity_mut(lion).remove::<crate::fight::Fighter>();
        let home = app.world_mut().query::<&Tide>().iter(app.world()).next().unwrap().home;
        let put = |app: &mut App, far: f32| {
            let at = home + Vec3::Z * far;
            let at = at.with_y(app.world().resource::<Place>().0.floor(at.x, at.z, at.y + 2.0));
            let mut body = app.world_mut().get_mut::<Body>(hero).unwrap();
            (body.at, body.before) = (at, at);
            app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 100.0;
            (0..120).for_each(|_| app.update());
            lost(app, hero)
        };
        assert_eq!(put(&mut app, CLOSED - 2.0), 0.0);
        assert!(put(&mut app, CLOSED + 2.0) > 10.0);
    }

    #[test]
    fn a_bell_only_tolls_from_mid_range() {
        assert_eq!(opens(Dweller::Bell, 5.0, false, true, || 0.0), Some(Attack::Toll));
        assert_eq!(opens(Dweller::Bell, 2.0, false, true, || 0.0), None);
        assert_eq!(opens(Dweller::Lion, 5.0, false, true, || 0.0), None);
        assert_eq!(opens(Dweller::Lion, 5.0, true, true, || 0.0), Some(Attack::Halo));
    }
}
