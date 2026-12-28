//! Roles in groups. In camps and bands some enemies get a role that shows on them: a shield bearer
//! stops blows from the front, a mender heals the most hurt, a caller brings two more. Which one to
//! beat first becomes a question. Who gets what follows from the seed of the world alone.

use crate::{
    Body, Intent, Place, Player,
    arms::Attack,
    elites::Elite,
    fight::{Fighter, Struck, Vitals},
    foe::{Brain, Foe, Mood, foe, health},
    risk::Rested,
    spell::Reacted,
    wild::Lair,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;
use std::ops::Range;
use sylva_worldgen::{Site, noise::hash};

/// How often a group of two or more has someone with a role, and how often one of them is an elite.
pub const HAS_ROLE: f32 = 0.65;
pub const HAS_ELITE: f32 = 0.18;
/// A blow comes from the front when it goes this much against the way its victim looks.
const FRONT: f32 = -0.35;
/// How close an ally must stand behind a shield to be covered by it.
pub const COVERS: f32 = 2.5;
/// Mender: seconds of its cast, share of the health it gives, how far, how hurt the ally must be,
/// and the rest after a cast or after being interrupted.
pub const MENDING: f32 = 1.8;
pub const MENDS: f32 = 0.35;
const MENDS_FAR: f32 = 12.0;
const HURT_ENOUGH: f32 = 0.8;
const MENDER_REST: f32 = 7.0;
const BROKEN_REST: f32 = 4.0;
/// Caller: seconds of its cast, how many come, how far from it, and the rest after being
/// interrupted.
pub const CALLING: f32 = 2.2;
pub const CALLED: usize = 2;
/// They are hurried and frail: health never comes back by itself for the heroes.
const CALLED_HEALTH: f32 = 0.7;
const CALLED_AT: f32 = 3.0;
const CALLER_REST: f32 = 8.0;
/// Seconds a called one lies where it fell before it is gone.
const LIES: f32 = 4.0;

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[require(Knows)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Role {
    Shield,
    Mender,
    Caller,
}

/// The group an enemy belongs to.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Band(pub u32);

/// What a role remembers.
#[derive(Component, Default, Debug)]
pub struct Knows {
    rest: f32,
    /// A caller calls once in its life.
    called: bool,
    /// The shield of a bearer was broken.
    broken: bool,
}

/// Someone casting slowly, to be seen and stopped.
#[derive(Component, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Cast {
    pub role: Role,
    /// Seconds left, out of `of`.
    pub left: f32,
    pub of: f32,
    #[entities]
    pub on: Option<Entity>,
}

/// Came when a caller blew its horn. It is gone once beaten.
#[derive(Component)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Called;

/// What keeps blows out. Set each tick from what the enemy is.
#[derive(Clone, Copy, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Guard {
    /// A shield that is up.
    pub shield: bool,
    /// Hurt only from behind, or when open.
    pub plated: bool,
    /// Its whirl sweeps shots aside, unless it is about to strike.
    pub windy: bool,
    /// Behind a shield that looks this way.
    pub cover: Option<Vec2>,
    /// Broken by a heavy blow: the role takes note.
    pub broke: bool,
    /// Blows stopped so far, for the client to show.
    pub blocks: u32,
}

impl Guard {
    /// Whether a weapon blow that goes `towards` someone looking `forward` is stopped. `open` is a
    /// moment in which nothing holds, and `winding` a windup of the victim.
    pub(crate) fn stops(&mut self, attack: Attack, towards: Vec2, forward: Vec2, open: bool, winding: bool) -> bool {
        let heavy = attack.is_heavy();
        let front = forward.dot(towards) < FRONT;
        if heavy && self.shield {
            (self.shield, self.broke) = (false, true);
            return false;
        }
        let behind = forward.dot(towards) > 0.45;
        let covered = !heavy && self.cover.is_some_and(|way| way.dot(towards) < FRONT);
        let shot = matches!(attack, Attack::Bolt | Attack::SecondBolt | Attack::GreatBolt);
        let stopped = !heavy && self.shield && front || covered || self.plated && !behind && !open || self.windy && shot && !winding;
        self.blocks += stopped as u32;
        stopped
    }
}

/// What someone of a group is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Lot {
    pub band: Option<u32>,
    pub role: Option<Role>,
    pub elite: bool,
}

/// The groups of a site: its bands and those who keep its camps. Nobody set by hand in the first
/// glade is in one, so that the first group a new player meets has no role.
fn groups(site: &Site) -> Vec<Range<usize>> {
    let camps = site.finds.iter().filter(|find| !find.lairs.is_empty()).map(|find| find.lairs.clone());
    site.bands.iter().cloned().chain(camps).collect()
}

/// What each enemy of a site is. Never more than one role in a group, so never two menders, and at
/// most one elite, who has no role.
pub fn lots(seed: i32, site: &Site) -> Vec<Lot> {
    let mut lots = vec![Lot::default(); site.lairs.len()];
    for group in groups(site) {
        let salt = group.start as i32;
        let band = (site.id.x * 1009 + site.id.y).unsigned_abs().wrapping_mul(4096) + group.start as u32;
        let roll = |what: i32| hash(site.id.x * 4096 + salt, seed.wrapping_add(7000 + what), site.id.y);
        let members: Vec<usize> = group.filter(|&which| site.lairs.get(which).is_some_and(|(kind, _)| !kind.guards() && !kind.hunts_alone())).collect();
        members.iter().for_each(|&which| lots[which].band = Some(band));
        if members.len() < 2 {
            continue;
        }
        let pick = |what: i32, among: usize| (roll(what) * among as f32) as usize % among;
        let elite = (roll(1) < HAS_ELITE).then(|| members[pick(2, members.len())]);
        if let Some(elite) = elite {
            lots[elite].elite = true;
        }
        let others: Vec<usize> = members.iter().copied().filter(|which| Some(*which) != elite).collect();
        if !others.is_empty() && roll(3) < HAS_ROLE {
            lots[others[pick(4, others.len())]].role = Some([Role::Shield, Role::Mender, Role::Caller][pick(5, 3)]);
        }
    }
    lots
}

/// Gives their lot to enemies as they come.
pub fn mark(mut commands: Commands, place: Res<Place>, new: Query<(Entity, &Lair), (With<Foe>, Added<Lair>)>) {
    for (entity, lair) in &new {
        let Some(site) = place.0.site(lair.region) else { continue };
        let Some(lot) = lots(place.0.terrain.seed, site).get(lair.which).copied() else { continue };
        let mut entity = commands.entity(entity);
        if let Some(band) = lot.band {
            entity.insert(Band(band));
        }
        if let Some(role) = lot.role {
            entity.insert(role);
        }
        if lot.elite
            && let Some(elite) = Elite::of(site.lairs[lair.which].0)
        {
            entity.insert(elite);
        }
    }
}

type Members<'w, 's> = Query<'w, 's, (Entity, &'static Foe, &'static Body, &'static mut Fighter, &'static mut Vitals, &'static mut Intent, Option<&'static Band>, Option<&'static Role>, Option<&'static mut Knows>, Option<&'static mut Cast>, Option<&'static Brain>)>;

/// Keeps shields up and leads the slow casts. Runs after the minds, so that whoever casts stands
/// still.
#[allow(clippy::too_many_arguments)]
pub fn work(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    mut foes: Members,
    elites: Query<&Elite>,
    mut struck: MessageReader<Struck>,
    mut reacted: MessageReader<Reacted>,
) {
    let dt = time.delta_secs();
    let hit: Vec<Entity> = struck.read().map(|hit| hit.victim).collect();
    let reacted: Vec<Entity> = reacted.read().filter_map(|told| told.victim).collect();

    // Who stands, to be healed or covered.
    let standing: Vec<(Entity, Option<u32>, Vec3, f32)> = foes
        .iter()
        .filter(|(.., vitals, _, _, _, _, _, _)| !vitals.is_down())
        .map(|(who, _, body, _, vitals, _, band, ..)| (who, band.map(|band| band.0), body.at, vitals.health / vitals.health_most))
        .collect();
    let mut bearers: Vec<(Entity, Vec3, Vec2)> = Vec::new();

    for (me, _, body, mut fighter, vitals, _, _, role, knows, ..) in &mut foes {
        if role != Some(&Role::Shield) {
            continue;
        }
        let Some(mut knows) = knows else { continue };
        if vitals.is_down() {
            knows.broken = false;
        }
        knows.broken |= std::mem::take(&mut fighter.guard.broke) || reacted.contains(&me) || fighter.balance.down > 0.0;
        fighter.guard.shield = !knows.broken && !vitals.is_down();
        if fighter.guard.shield {
            bearers.push((me, body.at, body.forward()));
        }
    }

    // Behind a shield, or nothing.
    for (who, _, body, mut fighter, _, _, _, _, _, _, _) in &mut foes {
        let cover = bearers
            .iter()
            .filter(|(bearer, at, forward)| *bearer != who && at.distance(body.at) < COVERS && (body.at - *at).xz().dot(*forward) < 0.3)
            .map(|(_, _, forward)| *forward)
            .next();
        fighter.guard.cover = cover;
        if let Ok(elite) = elites.get(who) {
            elite.guards(&mut fighter.guard);
        }
    }

    let mut calls = Vec::new();
    let mut heals = Vec::new();
    for (me, Foe(kind), body, fighter, vitals, mut intent, band, role, knows, cast, brain) in &mut foes {
        let (Some(role), Some(mut knows)) = (role, knows) else { continue };
        knows.rest -= dt;
        if vitals.is_down() {
            knows.called = false;
        }
        let fighting = brain.is_some_and(|brain| brain.mood != Mood::Rest) && !vitals.is_down() && fighter.balance.down <= 0.0;
        if let Some(mut cast) = cast {
            // Any blow stops it, unless a shield took it.
            let stopped = hit.contains(&me) && fighter.guard.cover.is_none();
            if stopped || !fighting {
                commands.entity(me).remove::<Cast>();
                knows.rest = if *role == Role::Mender { BROKEN_REST } else { CALLER_REST };
                continue;
            }
            cast.left -= dt;
            (intent.walk, intent.attack, intent.heavy, intent.roll) = (Vec2::ZERO, false, false, false);
            intent.face = cast.on.and_then(|on| standing.iter().find(|(who, ..)| *who == on)).map(|(_, _, at, _)| (*at - body.at).xz().normalize_or_zero()).or(intent.face);
            if cast.left > 0.0 {
                continue;
            }
            commands.entity(me).remove::<Cast>();
            match role {
                Role::Mender => {
                    heals.extend(cast.on);
                    knows.rest = MENDER_REST;
                }
                _ => {
                    knows.called = true;
                    calls.push((*kind, body.at, body.forward(), band.copied()));
                }
            }
            continue;
        }
        if !fighting || knows.rest > 0.0 || fighter.swing.is_some() || fighter.flinch > 0.0 {
            continue;
        }
        let hurt = || {
            let band = band.map(|band| band.0)?;
            standing
                .iter()
                .filter(|(who, own, at, share)| *who != me && *own == Some(band) && at.distance(body.at) < MENDS_FAR && *share < HURT_ENOUGH)
                .min_by(|a, b| a.3.total_cmp(&b.3))
                .map(|(who, ..)| *who)
        };
        let (of, on) = match role {
            Role::Mender => match hurt() {
                Some(on) => (MENDING, Some(on)),
                None => continue,
            },
            Role::Caller if !knows.called => (CALLING, None),
            _ => continue,
        };
        commands.entity(me).insert(Cast { role: *role, left: of, of, on });
        (intent.walk, intent.attack, intent.heavy, intent.roll) = (Vec2::ZERO, false, false, false);
    }

    for who in heals {
        if let Ok((.., mut vitals, _, _, _, _, _, _)) = foes.get_mut(who)
            && !vitals.is_down()
        {
            vitals.health = (vitals.health + vitals.health_most * MENDS).min(vitals.health_most);
        }
    }
    for (kind, from, forward, band) in calls {
        for i in 0..CALLED {
            let side = if i == 0 { 1.0 } else { -1.0 };
            let at = from.xz() + forward.perp() * side * CALLED_AT;
            let at = if place.0.blocked(at, 0.6) { from.xz() } else { at };
            let at = Vec3::new(at.x, place.0.floor(at.x, at.y, from.y + 0.5), at.y);
            let mut brain = Brain::new(at, 977 * (i as u32 + 1));
            brain.mood = Mood::Hunt;
            let mut called = commands.spawn(foe(kind, at, 977 * (i as u32 + 1)));
            let health = (health(kind) * CALLED_HEALTH).round();
            called.insert((brain, Called, Vitals::foe(at, health, f32::MAX)));
            if let Some(band) = band {
                called.insert(band);
            }
        }
    }
}

/// Those who were called do not come back, and leave with the fight, or when a hero rests. A rest
/// also gives bearers their shield back and callers their horn.
pub fn leave_again(
    mut commands: Commands,
    mut rested: MessageReader<Rested>,
    mut called: Query<(Entity, &Body, &mut Vitals, Option<&Brain>), With<Called>>,
    mut knows: Query<(&Body, &mut Knows)>,
    heroes: Query<(Entity, &Body), With<Player>>,
) {
    let rests: Vec<_> = rested.read().map(|rest| rest.who).collect();
    let reset = |body: &Body| !rests.is_empty() && !heroes.iter().any(|(who, hero)| {
        !rests.contains(&who) && body.at.distance(hero.at) <= crate::group::NEAR
    });
    if !rests.is_empty() {
        for (body, mut knows) in &mut knows {
            if reset(body) { *knows = Knows::default(); }
        }
    }
    for (entity, body, mut vitals, brain) in &mut called {
        vitals.never_returns();
        let far = heroes.iter().all(|(_, hero)| hero.at.distance(body.at) > 100.0);
        if reset(body) || vitals.down > LIES || far && brain.is_none_or(|brain| brain.mood == Mood::Rest) {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{arms::Seeds, testing::*};
    use sylva_worldgen::{Dweller, HOME, RegionId, World};

    #[test]
    fn roles_follow_from_the_seed_and_never_double_up() {
        let mut world = World::new(7);
        let mut seen = (0, 0);
        for region in [HOME, RegionId::new(0, -1), RegionId::new(1, 0), RegionId::new(-1, 0), RegionId::new(1, 1), RegionId::new(-1, 1)] {
            world.follow(&[world.terrain.heart(region)]);
            let site = world.site(region).unwrap();
            let all = lots(7, site);
            assert_eq!(all, lots(7, site));
            for group in groups(site) {
                let group = &all[group];
                assert!(group.iter().filter(|lot| lot.role.is_some()).count() <= 1);
                assert!(group.iter().filter(|lot| lot.elite).count() <= 1);
                assert!(group.iter().all(|lot| lot.role.is_none() || !lot.elite));
            }
            seen.0 += all.iter().filter(|lot| lot.role.is_some()).count();
            seen.1 += all.iter().filter(|lot| lot.elite).count();
        }
        assert!(seen.0 > 10 && seen.1 > 3, "{seen:?}");
        world.follow(&[world.terrain.heart(HOME)]);
        let glade = lots(7, world.home());
        assert!(glade.iter().take(10).all(|lot| *lot == Lot::default()), "the first glade is plain");
    }

    fn give(app: &mut bevy_app::App, who: Entity, role: Role) {
        app.world_mut().entity_mut(who).insert((role, Band(1)));
        app.update();
    }

    #[test]
    fn a_shield_stops_blows_until_a_heavy_one() {
        let (mut app, hero, spawn) = arena();
        let bearer = dummy(&mut app, spawn, Dweller::Hollow, 3.0);
        give(&mut app, bearer, Role::Shield);
        wish(&mut app, hero, |i| i.attack = true);
        run(&mut app, 70);
        assert_eq!(vitals(&app, bearer).health, health(Dweller::Hollow));
        assert_eq!(fighter(&app, bearer).guard.blocks, 1);
        wish(&mut app, hero, |i| i.heavy = true);
        run(&mut app, 90);
        assert!(!fighter(&app, bearer).guard.shield);
        assert!(vitals(&app, bearer).health < health(Dweller::Hollow));
    }

    fn healing(app: &mut bevy_app::App, spawn: Vec3) -> (Entity, Entity) {
        let mender = facing(app, spawn, Dweller::Hollow, 8.0);
        let ally = dummy(app, spawn, Dweller::Boulder, 12.0);
        let mut hurt = app.world_mut().get_mut::<Vitals>(ally).unwrap();
        (hurt.health, hurt.calm) = (20.0, 0.0);
        app.world_mut().entity_mut(ally).insert(Band(1));
        give(app, mender, Role::Mender);
        (mender, ally)
    }

    #[test]
    fn a_mender_heals_the_most_hurt_unless_hit() {
        let (mut app, _, spawn) = arena();
        let (mender, ally) = healing(&mut app, spawn);
        run(&mut app, 5);
        assert!(app.world().get::<Cast>(mender).is_some());
        run(&mut app, (MENDING * 60.0) as usize + 5);
        assert!(vitals(&app, ally).health > 40.0);

        let (mut app, hero, spawn) = arena();
        let (mender, ally) = healing(&mut app, spawn);
        run(&mut app, 5);
        app.world_mut().write_message(Struck { by: hero, victim: mender, at: Vec3::ZERO, towards: Vec2::Y, attack: Attack::Bolt, seeds: Seeds::default(), deadly: false, behind: false });
        run(&mut app, (MENDING * 60.0) as usize + 5);
        assert!(app.world().get::<Cast>(mender).is_none());
        assert_eq!(vitals(&app, ally).health, 20.0);
    }

    #[test]
    fn a_caller_brings_two_once() {
        let (mut app, hero, spawn) = arena();
        let caller = facing(&mut app, spawn, Dweller::Hollow, 8.0);
        give(&mut app, caller, Role::Caller);
        run(&mut app, (CALLING * 60.0) as usize + 20);
        let called = |app: &mut bevy_app::App| app.world_mut().query::<&Called>().iter(app.world()).count();
        assert_eq!(called(&mut app), CALLED);
        run(&mut app, ((CALLER_REST + CALLING) * 60.0) as usize);
        assert!(called(&mut app) <= CALLED);
        // A friend who is still there keeps the fight going.
        let friend = app.world_mut().spawn((Player(1), Body::new(spawn))).id();
        app.world_mut().write_message(Rested { who: hero });
        run(&mut app, 2);
        assert_eq!(called(&mut app), CALLED);
        app.world_mut().despawn(friend);
        app.world_mut().write_message(Rested { who: hero });
        run(&mut app, 2);
        assert_eq!(called(&mut app), 0, "a rest sends them away");
    }
}
