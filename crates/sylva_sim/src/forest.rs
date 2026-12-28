//! The blows of the forest: what the hollow, the thistle, the boulder, the stalker and the elder
//! do besides their first attack, and what the elder does to its clearing below half its health.
//! Also what any blow asks of the hero: see `Tell`.

use crate::{
    Body, Place, Player,
    arms::{Attack, Blow, Shape},
    balance::FULL,
    fight::{Fighter, Vitals},
    foe::{Brain, Foe, Mood},
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;
use std::f32::consts::{PI, TAU};
use sylva_worldgen::{Dweller, World};

/// What a blow asks of the hero. Each has a sign of its own over the enemy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tell {
    /// Low and all around: jump over it.
    Sweep,
    /// Held back for longer than it looks: roll late.
    Delayed,
    /// Two, and the second one keeps another time.
    Combo,
    /// A ring with room in its middle: step in.
    Ring,
}

pub fn tell(attack: Attack) -> Option<Tell> {
    use Attack::*;
    match attack {
        Reap | Bristle | Stomp | Wingsweep | Lash | Swat => Some(Tell::Sweep),
        Fell | Maul | Trample | Crush | Sting => Some(Tell::Delayed),
        Twin | Respit | Peck | Redart | Rake | Backswing => Some(Tell::Combo),
        Toll | Halo => Some(Tell::Ring),
        _ => None,
    }
}

/// Whether a shield can stop it. What comes from below, from above or from all around, and the
/// charges of the heaviest, still ask for a roll or a jump.
pub fn blockable(attack: Attack) -> bool {
    use Attack::*;
    !matches!(
        attack,
        Reap | Bristle | Stomp | Wingsweep | Lash | Swat | Toll | Halo | Crush | Maul | Trample | Tumble | Butt | Pounce | Burrow | Stoop | Swoop | Quake | Upheaval | Scour | Downpour | Lob | Spores | Blast | Hex | Wake
    )
}

/// How high the feet must be above the ground for a low sweep to pass under them, in metres. A tap
/// of the jump key is above it for a quarter of a second, a held one for half a second.
pub const CLEARS: f32 = 0.35;

/// Whether a low sweep passes under this one.
pub(crate) fn cleared(world: &World, attack: Attack, body: &Body) -> bool {
    tell(attack) == Some(Tell::Sweep) && !body.grounded && body.at.y - world.floor(body.at.x, body.at.z, body.at.y) > CLEARS
}

/// The middle of a ring, where it does not reach, in metres.
const TOLL_SAFE: f32 = 2.8;
const HALO_SAFE: f32 = 3.2;

pub fn safe_within(attack: Attack) -> f32 {
    match attack {
        Attack::Toll => TOLL_SAFE,
        Attack::Halo => HALO_SAFE,
        _ => 0.0,
    }
}

/// Share of the windup during which a delayed blow still follows its prey, instead of the usual.
const LATE_COMMITS: f32 = 0.86;
/// How close someone winding up a delayed blow walks to its prey, in metres.
const CLOSES_TO: f32 = 1.6;

pub(crate) fn commits(attack: Attack, usual: f32) -> f32 {
    if tell(attack) == Some(Tell::Delayed) && attack != Attack::Sting { LATE_COMMITS } else { usual }
}

/// Whether the one winding this up creeps after its prey meanwhile, so that rolling early does not
/// simply take the hero out of reach.
pub(crate) fn creeps(attack: Attack, far: f32) -> bool {
    matches!(attack, Attack::Fell | Attack::Maul | Attack::Trample | Attack::Crush) && far > CLOSES_TO
}

/// Where a delayed blow brings its owner as it falls, in metres from the prey, and how fast at
/// most.
const FALLS_AT: f32 = 1.3;
const FALL_SPEED: f32 = 22.0;

/// Speed of the lunge of a delayed blow, so that it falls on whoever rolled away too soon. `left`
/// is how long the strike still lasts.
pub(crate) fn closing(attack: Attack, far: f32, left: f32) -> Option<f32> {
    matches!(attack, Attack::Fell | Attack::Maul | Attack::Trample | Attack::Crush).then(|| ((far - FALLS_AT) / left).clamp(0.0, FALL_SPEED))
}

/// The second of a pair, asked for during the first.
pub(crate) fn follows(attack: Attack) -> Option<Attack> {
    match attack {
        Attack::Twin => Some(Attack::Respit),
        Attack::Peck => Some(Attack::Redart),
        _ => None,
    }
}

/// How long before a ring can be made again.
const RING_REST: f32 = 6.0;

pub(crate) fn rests(attack: Attack) -> Option<f32> {
    matches!(attack, Attack::Toll | Attack::Halo).then_some(RING_REST)
}

/// Closer than this a thistle shakes its spines out, and a boulder stamps instead of rolling.
const CROWDED: f32 = 2.8;
const STAMPS: f32 = 2.6;
/// How often a hollow reaps or fells, a thistle spits twice, a stalker mauls, and an angry elder
/// lashes or crushes.
const REAPS: f32 = 0.35;
const FELLS: f32 = 0.3;
const TWINS: f32 = 0.35;
const MAULS: f32 = 0.35;
const LASHES: f32 = 0.35;
const CRUSHES: f32 = 0.3;

/// The attack of one of the forest, when it is its turn to strike. The first blow of a hunt is
/// always the plain one, so that each is met before it varies.
pub(crate) fn picks(kind: Dweller, far: f32, angry: bool, met: bool, roll: impl FnOnce() -> f32) -> Option<Attack> {
    if !met {
        return None;
    }
    match kind {
        Dweller::Hollow => {
            let roll = roll();
            if roll < REAPS { Some(Attack::Reap) } else { (roll < REAPS + FELLS).then_some(Attack::Fell) }
        }
        Dweller::Thistle if far < CROWDED => Some(Attack::Bristle),
        Dweller::Thistle => (roll() < TWINS).then_some(Attack::Twin),
        Dweller::Boulder => (far < STAMPS).then_some(Attack::Stomp),
        Dweller::Stalker => (roll() < MAULS).then_some(Attack::Maul),
        Dweller::Elder if angry => {
            let roll = roll();
            if roll < LASHES { Some(Attack::Lash) } else { (roll < LASHES + CRUSHES).then_some(Attack::Crush) }
        }
        _ => None,
    }
}

#[rustfmt::skip]
pub(crate) fn blow(attack: Attack) -> &'static Blow {
    /// A low sweep, all around.
    const fn sweep(windup: f32, reach: f32, damage: f32) -> Blow {
        Blow {
            windup, strike: 0.16, recover: 0.90, shape: Shape::Arc { reach, half: PI }, damage,
            shove: 6.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.06, staggers: true, breaks: false, charge: 0.0,
        }
    }
    /// A blow that is held, then falls all at once. It creeps after its prey until then.
    const fn held(windup: f32, reach: f32, damage: f32) -> Blow {
        Blow {
            windup, strike: 0.20, recover: 1.10, shape: Shape::Arc { reach, half: 1.1 }, damage,
            shove: 9.0, lunge: 0.0, glide: 0.6, stamina: 0.0, freeze: 0.09, staggers: true, breaks: false, charge: 0.0,
        }
    }
    const fn thorn(windup: f32, recover: f32) -> Blow {
        Blow {
            windup, strike: 0.10, recover, shape: Shape::Shot { range: 15.0, speed: 10.0 }, damage: 10.0,
            shove: 4.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.05, staggers: true, breaks: false, charge: 0.0,
        }
    }
    match attack {
        Attack::Reap => const { &sweep(0.80, 2.6, 14.0) },
        Attack::Fell => const { &held(1.35, 2.6, 22.0) },
        Attack::Twin => const { &thorn(0.75, 0.45) },
        // Sooner than one has learnt to expect.
        Attack::Respit => const { &thorn(0.50, 0.90) },
        Attack::Bristle => const { &sweep(0.75, 2.8, 10.0) },
        Attack::Stomp => const { &sweep(0.85, 3.0, 16.0) },
        Attack::Maul => const { &held(1.30, 2.9, 24.0) },
        Attack::Lash => const { &sweep(1.00, 4.6, 26.0) },
        Attack::Crush => const { &held(1.55, 3.8, 26.0) },
        // The change of a guardian: it hurts nobody, and nothing hurts it.
        _ => const { &Blow {
            windup: 2.4, strike: 0.1, recover: 0.5, shape: Shape::Arc { reach: 0.0, half: 0.0 }, damage: 0.0,
            shove: 0.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.0, staggers: false, breaks: false, charge: 0.0,
        } },
    }
}

/// A guardian that has changed, until it has all its health again.
#[derive(Component)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Woken;

/// A guardian has begun to change.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Turned {
    pub boss: Entity,
    pub kind: Dweller,
    pub at: Vec3,
}

/// Below half its health a guardian stops everything and changes, once in each fight.
pub fn wake(
    mut commands: Commands,
    mut bosses: Query<(Entity, &Foe, &Brain, &Body, &mut Fighter, &Vitals, Has<Woken>)>,
    mut news: MessageWriter<Turned>,
) {
    for (boss, Foe(kind), brain, body, mut fighter, vitals, woken) in &mut bosses {
        if !matches!(kind, Dweller::Elder | Dweller::Lion) {
            continue;
        }
        if woken {
            if vitals.health >= vitals.health_most || vitals.is_down() {
                commands.entity(boss).remove::<Woken>();
            }
        } else if brain.mood != Mood::Rest && !vitals.is_down() && vitals.health < vitals.health_most * 0.5
            // Not from its knees, where the change would be cut short and lost.
            && fighter.balance.down <= 0.0 && fighter.balance.fill < FULL
        {
            commands.entity(boss).insert(Woken);
            fighter.begin(Attack::Wake);
            news.write(Turned { boss, kind: *kind, at: body.at });
        }
    }
}

/// Where the walls of roots of the elder stand around where it lives: how many, from how far to how
/// far, how fast they go round in radians per second, and their half width and height in metres.
/// A held jump clears them.
pub const SPOKES: usize = 3;
pub const SPOKE: (f32, f32) = (4.5, 11.0);
const GOES_ROUND: f32 = 0.11;
pub const THICK: f32 = 0.3;
pub const HIGH: f32 = 0.8;
/// Seconds they take to rise, from the start of the change. Nothing is in the way before.
pub const RISES: f32 = 3.0;

/// One wall of roots, running outwards.
#[derive(Component, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Spoke {
    #[entities]
    of: Entity,
    pub home: Vec3,
    pub angle: f32,
    pub age: f32,
}

impl Spoke {
    pub fn new(of: Entity, home: Vec3, angle: f32) -> Self {
        Self { of, home, angle, age: 0.0 }
    }

    pub fn way(&self) -> Vec2 {
        Vec2::from_angle(self.angle)
    }

    pub fn stands(&self) -> bool {
        self.age >= RISES
    }
}

/// Raises the walls of an elder that has changed, turns them, and keeps heroes from going through.
pub fn roots(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    elders: Query<(Entity, &Foe, &Brain, &Vitals), With<Woken>>,
    mut spokes: Query<(Entity, &mut Spoke)>,
    mut heroes: Query<&mut Body, With<Player>>,
) {
    let dt = time.delta_secs();
    let fighting = |brain: &Brain, vitals: &Vitals| brain.mood != Mood::Rest && !vitals.is_down();
    for (entity, mut spoke) in &mut spokes {
        if !elders.get(spoke.of).is_ok_and(|(_, _, brain, vitals)| fighting(brain, vitals)) {
            commands.entity(entity).despawn();
            continue;
        }
        spoke.age += dt;
        if !spoke.stands() {
            continue;
        }
        let was = spoke.way();
        spoke.angle = (spoke.angle + GOES_ROUND * dt).rem_euclid(TAU);
        let way = spoke.way();
        for mut body in &mut heroes {
            let out = body.at.xz() - spoke.home.xz();
            let along = out.dot(way);
            let room = THICK + 0.32;
            let over = body.at.y - place.0.floor(body.at.x, body.at.z, body.at.y) > HIGH;
            if !(SPOKE.0..SPOKE.1).contains(&along) || over || (body.at.y - spoke.home.y).abs() > 3.0 {
                continue;
            }
            // On the side they were a moment ago, so that nobody slips through.
            let before = was.perp_dot(body.before.xz() - spoke.home.xz());
            let now = way.perp_dot(out);
            if now.abs() >= room && (now > 0.0) == (before > 0.0) {
                continue;
            }
            // Crossing far to the side is going round the middle, not through the wall.
            if now.abs() > room + 1.0 {
                continue;
            }
            let side = if before == 0.0 { 1.0 } else { before.signum() };
            let to = spoke.home.xz() + way * along + way.perp() * side * room;
            (body.at.x, body.at.z) = (to.x, to.y);
        }
    }
    for (elder, Foe(kind), brain, vitals) in &elders {
        if *kind != Dweller::Elder || !fighting(brain, vitals) || spokes.iter().any(|(_, spoke)| spoke.of == elder) {
            continue;
        }
        for i in 0..SPOKES {
            commands.spawn(Spoke::new(elder, brain.home(), (i as f32 + 0.5) * TAU / SPOKES as f32));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        Intent, SimPlugin,
        arms::{Arms, Weapon},
        fight::Side,
        foe::foe,
    };
    use bevy_app::App;
    use bevy_time::{TimePlugin, TimeUpdateStrategy};
    use std::time::Duration;

    /// A hero and an enemy `gap` metres in front of them that does only what it is told.
    pub(crate) fn told(kind: Dweller, gap: f32) -> (App, Entity, Entity) {
        let (mut app, hero, foe) = against(kind, gap);
        app.world_mut().entity_mut(foe).remove::<Brain>();
        (app, hero, foe)
    }

    pub(crate) fn against(kind: Dweller, gap: f32) -> (App, Entity, Entity) {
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

    pub(crate) fn lost(app: &App, who: Entity) -> f32 {
        let vitals = app.world().get::<Vitals>(who).unwrap();
        vitals.health_most - vitals.health
    }

    /// The enemy makes this attack, and its second if it has one. `does` says what the hero wants,
    /// from the attack in course and the seconds since it began. Returns the health lost.
    pub(crate) fn play(kind: Dweller, attack: Attack, gap: f32, does: impl Fn(Attack, f32, Vec2, &mut Intent)) -> f32 {
        let (mut app, hero, foe) = told(kind, gap);
        let at = |app: &App, who| app.world().get::<Body>(who).unwrap().at.xz();
        let mut wanted = Some(attack);
        for _ in 0..60 * 5 {
            let towards = at(&app, hero) - at(&app, foe);
            let fighter = app.world().get::<Fighter>(foe).unwrap();
            let (swing, since, winding) = (fighter.swing, fighter.since, fighter.winding_up());
            // Asked for once, then the second of the pair if there is one.
            if swing.is_some() && swing == wanted {
                wanted = swing.and_then(follows);
            }
            {
                let mut intent = app.world_mut().get_mut::<Intent>(foe).unwrap();
                intent.face = Some(towards.normalize_or_zero());
                // What the brain does meanwhile.
                intent.walk = if winding && swing.is_some_and(|swing| creeps(swing, towards.length())) { towards.normalize_or_zero() } else { Vec2::ZERO };
                if let Some(wanted) = wanted {
                    (intent.attack, intent.art) = (true, Some(wanted));
                }
            }
            if let Some(now) = swing {
                let mut intent = app.world_mut().get_mut::<Intent>(hero).unwrap();
                intent.walk = Vec2::ZERO;
                does(now, since, -towards.normalize_or_zero(), &mut intent);
            }
            app.update();
        }
        // As the blow says: some kinds strike harder than it.
        (lost(&app, hero) / crate::foe::might(kind) * 10.0).round() / 10.0
    }

    pub(crate) fn stands(_: Attack, _: f32, _: Vec2, _: &mut Intent) {}

    /// Jumps just before the blow falls, and holds the key.
    pub(crate) fn jumps(attack: Attack, since: f32, _: Vec2, intent: &mut Intent) {
        let ahead = attack.blow().windup - since;
        intent.jump |= (0.13..0.15).contains(&ahead);
        intent.jump_held = ahead < 0.15 && ahead > -0.5;
    }

    /// Rolls to the side this long before the blow falls.
    pub(crate) fn rolls(before: f32) -> impl Fn(Attack, f32, Vec2, &mut Intent) {
        move |attack, since, towards, intent| {
            let ahead = attack.blow().windup - since;
            if (before - 0.02..before).contains(&ahead) {
                (intent.roll, intent.walk) = (true, towards.perp());
            }
        }
    }

    #[test]
    fn a_jump_clears_the_low_sweeps() {
        for (kind, attack, gap) in [(Dweller::Hollow, Attack::Reap, 1.9), (Dweller::Thistle, Attack::Bristle, 1.9), (Dweller::Boulder, Attack::Stomp, 2.0), (Dweller::Elder, Attack::Lash, 3.0)] {
            assert_eq!(play(kind, attack, gap, stands), attack.blow().damage, "{attack:?} on who stands");
            assert_eq!(play(kind, attack, gap, jumps), 0.0, "{attack:?} on who jumps");
        }
    }

    #[test]
    fn a_delayed_blow_catches_an_early_roll() {
        for (kind, attack, gap) in [(Dweller::Hollow, Attack::Fell, 1.9), (Dweller::Stalker, Attack::Maul, 2.2), (Dweller::Elder, Attack::Crush, 3.0)] {
            assert_eq!(play(kind, attack, gap, stands), attack.blow().damage, "{attack:?} on who stands");
            assert_eq!(play(kind, attack, gap, rolls(0.65)), attack.blow().damage, "{attack:?} on who rolls early");
            assert_eq!(play(kind, attack, gap, rolls(0.12)), 0.0, "{attack:?} on who rolls late");
        }
    }

    #[test]
    fn a_thistle_spits_twice() {
        let both = Attack::Twin.blow().damage + Attack::Respit.blow().damage;
        assert_eq!(play(Dweller::Thistle, Attack::Twin, 7.0, stands), both);
        let aside = |attack: Attack, since: f32, towards: Vec2, intent: &mut Intent| {
            // Steps one way, then the other, once each thorn has left.
            if since > attack.blow().windup {
                intent.walk = towards.perp() * if attack == Attack::Twin { 1.0 } else { -1.0 };
            }
        };
        assert_eq!(play(Dweller::Thistle, Attack::Twin, 7.0, aside), 0.0);
    }

    #[test]
    fn the_first_blow_is_the_plain_one() {
        for kind in [Dweller::Hollow, Dweller::Thistle, Dweller::Boulder, Dweller::Stalker] {
            assert_eq!(picks(kind, 1.0, false, false, || 0.0), None);
        }
        assert_eq!(picks(Dweller::Hollow, 1.0, false, true, || 0.0), Some(Attack::Reap));
        assert_eq!(picks(Dweller::Hollow, 1.0, false, true, || 0.9), None);
        assert_eq!(picks(Dweller::Thistle, 8.0, false, true, || 0.0), Some(Attack::Twin));
        assert_eq!(picks(Dweller::Elder, 2.0, false, true, || 0.0), None);
        assert_eq!(picks(Dweller::Elder, 2.0, true, true, || 0.0), Some(Attack::Lash));
    }

    #[test]
    fn every_new_warning_lasts_long_enough_even_in_anger() {
        use Attack::*;
        for attack in [Reap, Fell, Twin, Respit, Bristle, Stomp, Maul, Lash, Crush, Peck, Redart, Wingsweep, Trample, Toll, Halo, Swat] {
            // Guardians and stalkers wind up 1.3 times faster once angry.
            let angry = matches!(attack, Maul | Lash | Crush | Halo | Swat);
            assert!(attack.blow().windup / if angry { 1.3 } else { 1.0 } >= 0.5, "{attack:?}");
            assert!(attack == Twin || tell(attack).is_some(), "{attack:?} has no sign");
        }
    }

    pub(crate) fn wound(app: &mut App, boss: Entity, share: f32) {
        let mut vitals = app.world_mut().get_mut::<Vitals>(boss).unwrap();
        (vitals.health, vitals.calm) = (vitals.health_most * share, 0.0);
    }

    pub(crate) fn run(app: &mut App, hero: Entity, ticks: usize) {
        for _ in 0..ticks {
            app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 100.0;
            app.update();
        }
    }

    #[test]
    fn a_guardian_changes_once_untouchable_and_harmless() {
        for kind in [Dweller::Elder, Dweller::Lion] {
            let (mut app, hero, boss) = against(kind, 6.0);
            run(&mut app, hero, 10);
            wound(&mut app, boss, 0.45);
            let mut changes = 0;
            for _ in 0..60 {
                app.update();
                changes += app.world_mut().resource_mut::<bevy_ecs::message::Messages<Turned>>().drain().count();
            }
            assert!(app.world().get::<Fighter>(boss).unwrap().waking(), "{kind:?}");
            // A blow right beside it does nothing.
            let at = app.world().get::<Body>(boss).unwrap().at;
            app.world_mut().spawn(crate::magic::Blast::new(hero, Side::Heroes, Default::default(), at, 50.0));
            let before = lost(&app, boss);
            let hurt = lost(&app, hero);
            run(&mut app, hero, 30);
            assert_eq!((lost(&app, boss), hurt), (before, 0.0), "{kind:?}");
            for _ in 0..60 * 10 {
                run(&mut app, hero, 1);
                changes += app.world_mut().resource_mut::<bevy_ecs::message::Messages<Turned>>().drain().count();
            }
            assert_eq!(changes, 1, "{kind:?}");
        }
    }

    #[test]
    fn the_elder_closes_its_clearing_with_walls_that_turn() {
        let (mut app, hero, elder) = against(Dweller::Elder, 6.0);
        wound(&mut app, elder, 0.45);
        run(&mut app, hero, 2);
        let spokes = |app: &mut App| app.world_mut().query::<&Spoke>().iter(app.world()).copied().collect::<Vec<_>>();
        let first = spokes(&mut app);
        assert_eq!(first.len(), SPOKES);
        assert!(!first[0].stands(), "in the way before it was announced");
        // It stops striking: only the walls are looked at from here.
        app.world_mut().entity_mut(elder).remove::<Fighter>();
        run(&mut app, hero, (RISES * 60.0) as usize + 10);
        let spoke = spokes(&mut app)[0];
        // Put just ahead of a wall, the hero is pushed by it and never goes through.
        let ahead = Vec2::from_angle(spoke.angle + 0.06) * 8.0 + spoke.home.xz();
        let y = app.world().resource::<Place>().0.floor(ahead.x, ahead.y, spoke.home.y + 2.0);
        let body = &mut app.world_mut().get_mut::<Body>(hero).unwrap();
        (body.at, body.before) = (Vec3::new(ahead.x, y, ahead.y), Vec3::new(ahead.x, y, ahead.y));
        run(&mut app, hero, 120);
        let now = spokes(&mut app)[0];
        assert!(now.angle > spoke.angle + 0.15, "it does not move");
        let out = app.world().get::<Body>(hero).unwrap().at.xz() - now.home.xz();
        assert!(now.way().perp_dot(out) > 0.0, "it went through");
        // Gone with the fight.
        app.world_mut().get_mut::<Vitals>(elder).unwrap().health = 0.0;
        run(&mut app, hero, 3);
        assert!(spokes(&mut app).is_empty());
    }
}
