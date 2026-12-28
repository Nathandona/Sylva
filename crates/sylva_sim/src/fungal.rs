//! Those of the mushroom hollow: what each of their blows is, which one they pick, the clouds of
//! spores a puffball leaves in the air, and the cap of a shellcap, shut until it attacks.

use crate::{
    Body, Gait, Place, Player,
    arms::{Attack, Blow, Seeds, Shape},
    elites::{Elite, Rule},
    fight::{Everyone, Fighter, Side, Struck, Vitals, Wound},
    foe::Foe,
    spell::{Field, Kind},
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;
use std::f32::consts::PI;
use sylva_worldgen::Dweller;

/// Seconds between two thrown pods, and between two great attacks of the moth queen.
const LOB_REST: f32 = 5.0;
const GREAT_REST: f32 = 5.0;
/// From how far a puffball throws, and the moth swoops.
const THROWS: (f32, f32) = (3.5, 11.0);
const SWOOPS: (f32, f32) = (3.6, 8.5);
/// How far the scales of the moth are thrown from.
const SCALES: f32 = 14.0;
/// How often a great attack of the moth is the fall of spores once its light is out, and a swoop
/// rather than scales when it could be either.
const POURS: f32 = 0.5;
const SWOOPS_OFTEN: f32 = 0.6;
/// How often a shellcap stamps rather than clamps.
const STAMPS: f32 = 0.35;
/// Beyond this a glimmer lashes out, closer in it dazzles.
const LASHES: f32 = 2.6;

/// How far a cloud of spores reaches, how long it hangs, and how often it bites.
pub const CLOUD: f32 = 2.6;
pub const HANGS: f32 = 4.0;
const BITES: f32 = 0.75;
/// Seconds the ground glows before a thrown pod opens.
pub const WARNS: f32 = 1.1;
/// How fast the clouds of an elite drift to whoever is closest, in metres per second.
const DRIFTS: f32 = 0.9;
/// How close a whirlwind, a gust or a sweep of the staff must come to blow a cloud away.
const WINDS: f32 = 2.4;
/// Where the fall of spores lands around the moth: how many clouds, and how far out. They leave room
/// between them.
const POUR: (usize, f32) = (5, 5.0);
/// Seconds the elite glimmer waits before the light bursts where its prey stood.
pub const ECHOES: f32 = 1.2;
const ECHO_HURTS: f32 = 14.0;

/// An attack that is only made once in a while, if `kind` has one for this distance.
pub(crate) fn opens(kind: Dweller, far: f32, angry: bool, ready: bool, roll: impl FnOnce() -> f32) -> Option<Attack> {
    let within = |(least, most): (f32, f32)| (least..most).contains(&far);
    match kind {
        Dweller::Puffball if ready && within(THROWS) => Some(Attack::Lob),
        Dweller::Moth if ready && far < SCALES => {
            let roll = roll();
            if angry && far < SWOOPS.1 && roll < POURS {
                Some(Attack::Downpour)
            } else if within(SWOOPS) {
                Some(if roll < SWOOPS_OFTEN { Attack::Swoop } else { Attack::Scales })
            } else {
                (far >= SWOOPS.1).then_some(Attack::Scales)
            }
        }
        _ => None,
    }
}

/// The attack of one of the hollow when it is its turn to strike.
pub(crate) fn picks(kind: Dweller, far: f32, roll: impl FnOnce() -> f32) -> Option<Attack> {
    match kind {
        Dweller::Puffball => Some(Attack::Puff),
        Dweller::Shellcap => Some(if roll() < STAMPS { Attack::Stamp } else { Attack::Clamp }),
        Dweller::Glimmer => Some(if far > LASHES { Attack::Tendril } else { Attack::Dazzle }),
        Dweller::Moth => Some(Attack::Buffet),
        _ => None,
    }
}

/// How long before it can make this one again.
pub(crate) fn rests(attack: Attack) -> Option<f32> {
    match attack {
        Attack::Lob => Some(LOB_REST),
        Attack::Swoop | Attack::Scales | Attack::Downpour => Some(GREAT_REST),
        _ => None,
    }
}

#[rustfmt::skip]
pub(crate) fn blow(attack: Attack) -> &'static Blow {
    match attack {
        // Swells for a long moment, then opens all around.
        Attack::Puff => &Blow {
            windup: 1.00, strike: 0.14, recover: 1.30, shape: Shape::Arc { reach: 2.8, half: PI }, damage: 12.0,
            shove: 7.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.05, staggers: true, breaks: false, charge: 0.0,
        },
        // Only the cloud it throws hurts.
        Attack::Lob => &Blow {
            windup: 0.80, strike: 0.10, recover: 0.90, shape: Shape::Arc { reach: 0.0, half: 0.0 }, damage: 0.0,
            shove: 0.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.0, staggers: false, breaks: false, charge: 0.0,
        },
        // What a cloud does, each time it bites.
        Attack::Spores => &Blow {
            windup: 0.0, strike: 0.1, recover: 0.0, shape: Shape::Arc { reach: 0.0, half: PI }, damage: 8.0,
            shove: 0.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.0, staggers: false, breaks: false, charge: 0.0,
        },
        // The cap snaps shut on what is ahead, and stays open long after.
        Attack::Clamp => &Blow {
            windup: 0.80, strike: 0.16, recover: 1.30, shape: Shape::Arc { reach: 2.1, half: 1.0 }, damage: 16.0,
            shove: 7.0, lunge: 6.0, glide: 0.0, stamina: 0.0, freeze: 0.06, staggers: true, breaks: false, charge: 0.0,
        },
        Attack::Stamp => &Blow {
            windup: 1.10, strike: 0.16, recover: 1.50, shape: Shape::Arc { reach: 2.7, half: PI }, damage: 20.0,
            shove: 11.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.08, staggers: true, breaks: false, charge: 0.0,
        },
        // The lights gather, then flash.
        Attack::Dazzle => &Blow {
            windup: 0.90, strike: 0.14, recover: 1.00, shape: Shape::Arc { reach: 3.0, half: PI }, damage: 15.0,
            shove: 9.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.06, staggers: true, breaks: false, charge: 0.0,
        },
        Attack::Tendril => &Blow {
            windup: 0.85, strike: 0.14, recover: 1.00, shape: Shape::Arc { reach: 4.6, half: 0.3 }, damage: 18.0,
            shove: 4.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.07, staggers: true, breaks: false, charge: 0.0,
        },
        Attack::Buffet => &Blow {
            windup: 0.85, strike: 0.16, recover: 1.00, shape: Shape::Arc { reach: 3.6, half: 1.4 }, damage: 26.0,
            shove: 15.0, lunge: 4.0, glide: 0.0, stamina: 0.0, freeze: 0.09, staggers: true, breaks: false, charge: 0.0,
        },
        Attack::Swoop => &Blow {
            windup: 1.00, strike: 0.60, recover: 1.20, shape: Shape::Arc { reach: 2.6, half: PI }, damage: 28.0,
            shove: 11.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.10, staggers: true, breaks: false, charge: 0.0,
        },
        Attack::Scales => &Blow {
            windup: 1.10, strike: 0.14, recover: 1.10, shape: Shape::Shot { range: 14.0, speed: 9.0 }, damage: 17.0,
            shove: 5.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.06, staggers: true, breaks: false, charge: 0.0,
        },
        // Only the clouds it lets fall hurt.
        _ => &Blow {
            windup: 1.30, strike: 0.14, recover: 1.40, shape: Shape::Arc { reach: 0.0, half: 0.0 }, damage: 0.0,
            shove: 0.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.0, staggers: false, breaks: false, charge: 0.0,
        },
    }
}

/// Spores that hang in the air and bite whoever stays in them.
#[derive(Component, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Cloud {
    #[entities]
    of: Entity,
    pub at: Vec3,
    /// Seconds until it opens. The ground glows meanwhile.
    pub warns: f32,
    /// Seconds it still hangs once open.
    pub left: f32,
    bite: f32,
    damage: f32,
    drifts: bool,
}

impl Cloud {
    fn new(of: Entity, at: Vec3, warns: f32, damage: f32, drifts: bool) -> Self {
        Self { of, at, warns, left: HANGS, bite: 0.0, damage, drifts }
    }
}

/// What the blows of the hollow leave behind, as they are let go: clouds from a puffball and from
/// the moth, and after the blows of an elite glimmer, a light where its prey stood.
pub fn sow(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    foes: Query<(Entity, &Foe, &Fighter, &Body, &crate::arms::Arms, Option<&Elite>)>,
    heroes: Query<(&Body, &Vitals), With<Player>>,
) {
    let dt = time.delta_secs();
    for (me, Foe(kind), fighter, body, arms, elite) in &foes {
        let Some(attack) = fighter.swing else { continue };
        // The tick the windup ends.
        let windup = attack.blow().windup;
        if !(windup..windup + dt).contains(&fighter.since) {
            continue;
        }
        let might = arms.might();
        let bite = blow(Attack::Spores).damage * might;
        let drifts = elite.is_some_and(|elite| elite.rule == Rule::Drifts);
        let ground = |at: Vec2| Vec3::new(at.x, place.0.floor(at.x, at.y, body.at.y + 1.0), at.y);
        let prey = heroes
            .iter()
            .filter(|(_, vitals)| !vitals.is_down())
            .map(|(hero, _)| hero.at)
            .min_by(|a, b| a.distance(body.at).total_cmp(&b.distance(body.at)));
        match attack {
            // Opens with the blow itself.
            Attack::Puff => {
                commands.spawn(Cloud { bite: BITES, ..Cloud::new(me, ground(body.at.xz()), 0.0, bite, drifts) });
            }
            Attack::Lob => {
                if let Some(at) = prey {
                    commands.spawn(Cloud::new(me, ground(at.xz()), WARNS, bite, drifts));
                }
            }
            Attack::Downpour => {
                let (count, out) = POUR;
                let turn = body.yaw;
                for i in 0..count {
                    let at = body.at.xz() + Vec2::from_angle(turn + i as f32 * std::f32::consts::TAU / count as f32) * out;
                    commands.spawn(Cloud::new(me, ground(at), WARNS, bite, false));
                }
            }
            Attack::Dazzle | Attack::Tendril if *kind == Dweller::Glimmer && elite.is_some_and(|elite| elite.rule == Rule::Echoes) => {
                if let Some(at) = prey {
                    commands.spawn(crate::magic::Blast::warned(me, Side::Foes, Seeds::default(), ground(at.xz()), ECHO_HURTS * might, ECHOES));
                }
            }
            _ => {}
        }
    }
}

/// The clouds hang, drift, bite, and are blown away.
pub fn spores(
    mut commands: Commands,
    time: Res<Time>,
    mut clouds: Query<(Entity, &mut Cloud)>,
    winds: Query<&Field>,
    mut everyone: Everyone,
    gaits: Query<&Gait>,
    mut news: MessageWriter<Struck>,
) {
    let dt = time.delta_secs();
    for (entity, mut cloud) in &mut clouds {
        let near = |at: Vec3, reach: f32| at.xz().distance(cloud.at.xz()) < CLOUD + reach;
        let blown = winds.iter().any(|field| matches!(field.kind, Kind::Gust | Kind::Whirlwind) && near(field.at, WINDS))
            || everyone.iter().any(|(_, body, _, fighter, _)| fighter.side == Side::Heroes && fighter.swing == Some(Attack::Push) && fighter.striking() && near(body.at, WINDS));
        if cloud.warns > 0.0 {
            cloud.warns -= dt;
        } else {
            cloud.left -= dt;
        }
        if blown || cloud.left <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        if cloud.warns > 0.0 {
            continue;
        }
        if cloud.drifts {
            let prey = everyone
                .iter()
                .filter(|(_, _, _, fighter, vitals)| fighter.side == Side::Heroes && !vitals.is_down())
                .map(|(_, body, ..)| body.at.xz() - cloud.at.xz())
                .min_by(|a, b| a.length().total_cmp(&b.length()));
            if let Some(way) = prey.filter(|way| way.length() > 0.2) {
                let step = way.normalize() * DRIFTS * dt;
                cloud.at += Vec3::new(step.x, 0.0, step.y);
            }
        }
        cloud.bite -= dt;
        if cloud.bite > 0.0 {
            continue;
        }
        cloud.bite = BITES;
        for (victim, mut body, _, mut fighter, mut vitals) in &mut everyone {
            let gap = body.at - cloud.at;
            if gap.xz().length() > CLOUD || gap.y.abs() > 2.5 || !fighter.can_be_hurt_by(Side::Foes, &body, &vitals) {
                continue;
            }
            let towards = gap.xz().normalize_or(-body.forward());
            let girth = gaits.get(victim).map_or(0.3, |gait| gait.radius);
            let wound = Wound { by: cloud.of, attack: Attack::Spores, seeds: Seeds::default(), knack: None, damage: cloud.damage, towards, girth, swing: None };
            news.write(wound.land(victim, &mut body, &mut fighter, &mut vitals));
        }
    }
}

/// A shellcap is hurt only from behind while its cap is shut, which it is until it attacks. An
/// elite one snaps back at whoever strikes the shell.
pub fn shells(mut foes: Query<(&Foe, &mut Fighter, &mut crate::Intent, Option<&Elite>)>) {
    for (Foe(kind), mut fighter, mut intent, elite) in &mut foes {
        if *kind != Dweller::Shellcap {
            continue;
        }
        fighter.guard.plated = fighter.swing.is_none();
        let blocked = std::mem::take(&mut fighter.guard.blocks) > 0;
        if blocked && fighter.swing.is_none() && elite.is_some_and(|elite| elite.rule == Rule::Spites) {
            (intent.attack, intent.art) = (true, Some(Attack::Clamp));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Intent, SimPlugin,
        arms::{Arms, Weapon},
        foe::foe,
    };
    use bevy_app::App;
    use bevy_time::{TimePlugin, TimeUpdateStrategy};
    use std::time::Duration;
    use sylva_worldgen::World;

    /// A hero and one of the hollow, `gap` metres in front of them.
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

    fn clouds(app: &mut App) -> Vec<Cloud> {
        app.world_mut().query::<&Cloud>().iter(app.world()).copied().collect()
    }

    #[test]
    fn each_of_the_hollow_warns_before_it_hurts() {
        for (kind, gap) in [(Dweller::Puffball, 6.0), (Dweller::Shellcap, 4.0), (Dweller::Glimmer, 4.0), (Dweller::Moth, 6.0)] {
            let (mut app, hero, foe) = against(kind, gap);
            let mut warned = 0;
            for _ in 0..60 * 14 {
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
    fn a_cloud_is_left_by_walking_away_and_blown_away_by_a_wind() {
        let (mut app, hero, puffball) = against(Dweller::Puffball, 7.0);
        for _ in 0..60 * 8 {
            app.update();
            if !clouds(&mut app).is_empty() {
                break;
            }
        }
        let cloud = clouds(&mut app)[0];
        assert!(cloud.warns > 0.0, "a thrown pod warns first");
        app.world_mut().entity_mut(puffball).despawn();
        // Walks out before it opens.
        for _ in 0..(60.0 * WARNS) as usize {
            app.world_mut().get_mut::<Intent>(hero).unwrap().walk = Vec2::X;
            app.world_mut().get_mut::<Intent>(hero).unwrap().run = true;
            app.update();
        }
        app.world_mut().get_mut::<Intent>(hero).unwrap().walk = Vec2::ZERO;
        (0..60).for_each(|_| app.update());
        assert_eq!(health(&app, hero), 100.0);

        // One that hangs where the hero stands bites until a gust takes it.
        let at = app.world().get::<Body>(hero).unwrap().at;
        app.world_mut().spawn(Cloud::new(hero, at, 0.0, 6.0, false));
        (0..3).for_each(|_| app.update());
        assert_eq!(health(&app, hero), 94.0);
        app.world_mut().spawn(Field::new(Kind::Gust, hero, at, 0.5, 1.0));
        (0..3).for_each(|_| app.update());
        assert!(clouds(&mut app).iter().all(|cloud| cloud.at.distance(at) > 0.1));
    }

    #[test]
    fn a_shut_shellcap_is_only_hurt_from_behind_until_it_attacks() {
        let (mut app, _, foe) = against(Dweller::Shellcap, 12.0);
        app.world_mut().entity_mut(foe).remove::<crate::foe::Brain>();
        app.update();
        let guard = app.world().get::<Fighter>(foe).unwrap().guard;
        assert!(guard.plated);
        app.world_mut().get_mut::<Intent>(foe).unwrap().attack = true;
        (0..10).for_each(|_| app.update());
        assert!(!app.world().get::<Fighter>(foe).unwrap().guard.plated);
    }

    #[test]
    fn only_a_moth_that_has_lost_half_its_health_lets_spores_fall() {
        assert_eq!(opens(Dweller::Moth, 6.0, false, true, || 0.0), Some(Attack::Swoop));
        assert_eq!(opens(Dweller::Moth, 6.0, true, true, || 0.0), Some(Attack::Downpour));
        assert_eq!(opens(Dweller::Moth, 11.0, false, true, || 0.0), Some(Attack::Scales));
        assert_eq!(picks(Dweller::Glimmer, 4.0, || 0.0), Some(Attack::Tendril));
    }
}
