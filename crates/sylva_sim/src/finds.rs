//! What the places between two heart-trees do (`finds.rs` of the world says where they are): camps
//! that keep a chest shut, lanterns to light in one go, springs, and stones that know the land.

use crate::{
    Body, Place, Player,
    fight::{Struck, Vitals},
    loot::Chest,
    region::Regions,
    risk::Flasks,
    wild::Lair,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec3, Vec3Swizzles};
use bevy_time::Time;
use std::collections::HashSet;
use sylva_worldgen::{FindKind, RegionId, Site};

/// Seconds a lantern burns while others are still dark. A run from one to the next takes about two.
pub const BURNS: f32 = 10.0;
pub const LANTERN_REACH: f32 = 2.0;
/// How close to its middle a spring heals, how fast, how much it holds and how long it takes to fill.
pub const SPRING_REACH: f32 = 2.3;
const SPRING_HEALS: f32 = 30.0;
const SPRING_HOLDS: f32 = 240.0;
const SPRING_FILLS: f32 = 300.0;
/// What a spring gives to fill one flask.
const SPRING_FLASK: f32 = 30.0;
const WAYSTONE_REACH: f32 = 5.0;

/// Those who kept a camp and were beaten. They do not come back.
#[derive(Resource, Default, Debug)]
pub struct Slain(HashSet<Lair>);

impl Slain {
    /// Whether this enemy is gone for good: it was beaten in its camp, now or in an earlier game.
    pub(crate) fn has(&self, regions: &Regions, site: &Site, lair: Lair) -> bool {
        let camp = || site.finds.iter().find(|find| find.lairs.contains(&lair.which));
        self.0.contains(&lair) || camp().and_then(|camp| camp.chest).is_some_and(|which| regions.opened.contains(&Lair { region: lair.region, which }))
    }
}

/// What keeps a chest shut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Seal {
    Guards,
    Lanterns,
    /// On the back of a beast that nobody has reached yet (`tracks.rs`).
    Beast,
}

#[derive(Component, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Lantern {
    pub region: RegionId,
    /// The chest it helps to open.
    chest: usize,
    pub at: Vec3,
    /// Seconds it still burns.
    pub left: f32,
    /// All were lit: it burns for good.
    pub done: bool,
}

impl Lantern {
    pub fn is_lit(&self) -> bool {
        self.done || self.left > 0.0
    }

    pub(crate) fn light(&mut self) {
        self.left = BURNS;
    }
}

#[derive(Component, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Spring {
    pub region: RegionId,
    pub at: Vec3,
    left: f32,
    /// Somebody drinks from it right now.
    pub drunk: bool,
}

impl Spring {
    pub fn full(&self) -> f32 {
        self.left / SPRING_HOLDS
    }
}

/// A place gave what it had: a chest opens, or a stone was read.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Solved {
    pub kind: FindKind,
    pub region: RegionId,
    pub at: Vec3,
}

/// Places come with their region, once its chests are there.
pub(crate) fn lay(mut commands: Commands, place: Res<Place>, regions: Res<Regions>, lanterns: Query<(Entity, &Lantern)>, springs: Query<(Entity, &Spring)>) {
    if !place.is_changed() {
        return;
    }
    let gone = |region: RegionId| place.0.site(region).is_none();
    let all = lanterns.iter().map(|(entity, lantern)| (entity, lantern.region)).chain(springs.iter().map(|(entity, spring)| (entity, spring.region)));
    all.filter(|(_, region)| gone(*region)).for_each(|(entity, _)| commands.entity(entity).despawn());
    for site in place.0.sites() {
        let region = site.id;
        if lanterns.iter().any(|(_, lantern)| lantern.region == region) || springs.iter().any(|(_, spring)| spring.region == region) {
            continue;
        }
        for find in &site.finds {
            match (find.kind, find.chest) {
                (FindKind::Spring, _) => drop(commands.spawn(Spring { region, at: find.at, left: SPRING_HOLDS, drunk: false })),
                (FindKind::Lanterns, Some(chest)) => {
                    let done = regions.opened.contains(&Lair { region, which: chest });
                    find.marks.iter().for_each(|at| drop(commands.spawn(Lantern { region, chest, at: *at, left: 0.0, done })));
                }
                _ => {}
            }
        }
    }
}

/// What keeps this chest shut in a new game.
pub(crate) fn seal(site: &Site, which: usize) -> Option<Seal> {
    site.keeper(which).and_then(|find| match find.kind {
        FindKind::Camp | FindKind::Caravan => Some(Seal::Guards),
        FindKind::Lanterns => Some(Seal::Lanterns),
        FindKind::Tracks => Some(Seal::Beast),
        _ => None,
    })
}

/// The lair of the guard who brought this fighter. It never replaces the original guard.
#[derive(Component)]
pub(crate) struct Reinforcement(pub Lair);

/// The chest of a camp opens once all who kept it were beaten, one after the other if need be.
pub(crate) fn storm(
    place: Res<Place>,
    mut slain: ResMut<Slain>,
    mut struck: MessageReader<Struck>,
    mut foes: Query<(Option<&Lair>, Option<&Reinforcement>, &mut Vitals, &crate::group::Fight), Without<Chest>>,
    heroes: Query<&Player>,
    mut chests: Query<(&Lair, &mut Chest)>,
    mut news: MessageWriter<Solved>,
) {
    for hit in struck.read().filter(|hit| hit.deadly) {
        let Ok((original, extra, mut vitals, fight)) = foes.get_mut(hit.victim) else { continue };
        let Some(lair) = original.copied().or_else(|| extra.map(|extra| extra.0)) else { continue };
        let Some(site) = place.0.site(lair.region) else { continue };
        let Some(camp) = site.finds.iter().find(|find| find.lairs.contains(&lair.which)) else { continue };
        vitals.never_returns();
        if original.is_some() { slain.0.insert(lair); }
        for (_, mut chest) in chests.iter_mut().filter(|(own, _)| own.region == lair.region && Some(own.which) == camp.chest) {
            for &player in fight.joined.iter().chain(heroes.get(hit.by)) {
                if !chest.earned.contains(&player) { chest.earned.push(player); }
            }
        }
        if foes.iter().any(|(_, extra, v, _)| extra.is_some_and(|guard| guard.0.region == lair.region && camp.lairs.contains(&guard.0.which)) && !v.is_down()) {
            continue;
        }
        if !camp.lairs.clone().all(|which| slain.0.contains(&Lair { region: lair.region, which })) {
            continue;
        }
        for (_, mut chest) in chests.iter_mut().filter(|(own, chest)| own.region == lair.region && Some(own.which) == camp.chest && chest.seal.is_some()) {
            chest.seal = None;
            news.write(Solved { kind: camp.kind, region: lair.region, at: chest.at });
        }
    }
}

/// Lanterns go out one by one, unless all of them burn at the same time.
pub(crate) fn burn(time: Res<Time>, mut lanterns: Query<&mut Lantern>, mut chests: Query<(&Lair, &mut Chest)>, mut news: MessageWriter<Solved>) {
    let mut rings: Vec<(RegionId, usize)> = Vec::new();
    for mut lantern in lanterns.iter_mut().filter(|lantern| !lantern.done && lantern.left > 0.0) {
        lantern.left = (lantern.left - time.delta_secs()).max(0.0);
        let ring = (lantern.region, lantern.chest);
        if !rings.contains(&ring) {
            rings.push(ring);
        }
    }
    for (region, chest) in rings {
        let of = |lantern: &Lantern| lantern.region == region && lantern.chest == chest;
        if !lanterns.iter().filter(|lantern| of(lantern)).all(Lantern::is_lit) {
            continue;
        }
        lanterns.iter_mut().filter(|lantern| of(lantern)).for_each(|mut lantern| lantern.done = true);
        for (_, mut chest) in chests.iter_mut().filter(|(own, _)| own.region == region && own.which == chest) {
            chest.seal = None;
            news.write(Solved { kind: FindKind::Lanterns, region, at: chest.at });
        }
    }
}

/// Heals heroes only: an enemy that drinks would be a fight without end. Once whole, they fill
/// their flasks, one after the other.
pub(crate) fn soak(time: Res<Time>, mut springs: Query<&mut Spring>, mut heroes: Query<(&Body, &mut Vitals, &mut Flasks, Option<&crate::laws::Under>), With<Player>>) {
    let dt = time.delta_secs();
    for mut spring in &mut springs {
        let mut drunk = false;
        for (body, mut vitals, mut flasks, under) in &mut heroes {
            let gap = body.at - spring.at;
            let dry = under.is_some_and(|under| under.0.has(sylva_worldgen::Law::Thirst));
            let there = !dry && !vitals.is_down() && vitals.arriving == 0.0 && gap.xz().length() < SPRING_REACH && gap.y.abs() < 1.5;
            if !there {
                continue;
            }
            if vitals.health < vitals.health_most && spring.left > 0.0 {
                let sip = (SPRING_HEALS * dt).min(spring.left);
                vitals.heal(sip);
                spring.left -= sip;
                drunk = true;
            } else if flasks.used > 0 && spring.left >= SPRING_FLASK {
                flasks.refill();
                spring.left -= SPRING_FLASK;
                drunk = true;
            }
        }
        // Left alone, it sleeps: most of them do, most of the time.
        if spring.drunk != drunk {
            spring.drunk = drunk;
        }
        if !drunk && spring.left < SPRING_HOLDS {
            spring.left = (spring.left + SPRING_HOLDS / SPRING_FILLS * dt).min(SPRING_HOLDS);
        }
    }
}

/// Whoever comes to a waystone reads it.
pub(crate) fn read(place: Res<Place>, mut regions: ResMut<Regions>, heroes: Query<(&Body, &Vitals), With<Player>>, mut news: MessageWriter<Solved>) {
    for (body, vitals) in &heroes {
        let site = place.0.around(body.at);
        let Some(stone) = site.finds.iter().find(|find| find.kind == FindKind::Waystone && find.at.distance(body.at) < WAYSTONE_REACH) else { continue };
        if !vitals.is_down() && !regions.read.contains(&site.id) {
            regions.read.insert(site.id);
            news.write(Solved { kind: FindKind::Waystone, region: site.id, at: stone.at });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Intent, SimPlugin,
        arms::{Arms, Attack, Seeds, Weapon},
        fight::{Fighter, Side},
        foe::Foe,
    };
    use bevy_app::App;
    use bevy_math::Vec2;
    use bevy_time::{TimePlugin, TimeUpdateStrategy};
    use std::time::Duration;
    use sylva_worldgen::{Find, HOME, World};

    /// A hero who stands in one of the places of the first region.
    fn at(kind: FindKind) -> (App, Entity, Find) {
        let mut app = App::new();
        let world = World::new(7);
        let find = world.home().finds.iter().find(|find| find.kind == kind).expect("the first region has one of each").clone();
        app.insert_resource(Place(world))
            .add_plugins((TimePlugin, SimPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
        let hero = app.world_mut().spawn((Player(0), Arms::new(Weapon::Staff), Body::new(find.at), Fighter::new(Side::Heroes), Vitals::hero(find.at))).id();
        (0..60).for_each(|_| app.update());
        (app, hero, find)
    }

    fn chest(app: &mut App, which: usize) -> (Option<Seal>, bool) {
        let world = app.world_mut();
        world.query::<(&Lair, &Chest)>().iter(world).find(|(lair, _)| **lair == Lair { region: HOME, which }).map(|(_, chest)| (chest.seal, chest.open)).unwrap()
    }

    fn reach_out(app: &mut App, hero: Entity, at: Vec3) {
        *app.world_mut().get_mut::<Body>(hero).unwrap() = Body::new(at);
        app.world_mut().get_mut::<Intent>(hero).unwrap().reach_out = true;
        (0..2).for_each(|_| app.update());
    }

    #[test]
    fn a_camp_opens_once_and_stays_empty() {
        let (mut app, hero, camp) = at(FindKind::Camp);
        let which = camp.chest.unwrap();
        let beside = |app: &App| {
            let (at, yaw) = app.world().resource::<Place>().0.home().chests[which];
            at - Vec3::new(yaw.sin(), 0.0, yaw.cos()) * 1.2
        };
        let near = beside(&app);
        reach_out(&mut app, hero, near);
        assert_eq!(chest(&mut app, which), (Some(Seal::Guards), false));
        let world = app.world_mut();
        let keepers: Vec<Entity> = world.query_filtered::<(Entity, &Lair), With<Foe>>().iter(world).filter(|(_, lair)| camp.lairs.contains(&lair.which)).map(|(foe, _)| foe).collect();
        assert_eq!(keepers.len(), camp.lairs.len());
        for foe in keepers {
            assert_eq!(chest(&mut app, which).0, Some(Seal::Guards));
            app.world_mut().get_mut::<Vitals>(foe).unwrap().health = 0.0;
            app.world_mut().write_message(Struck { by: hero, victim: foe, at: camp.at, towards: Vec2::X, attack: Attack::Bolt, seeds: Seeds::default(), deadly: true, behind: false });
            *app.world_mut().get_mut::<Vitals>(hero).unwrap() = Vitals::hero(camp.at);
            (0..2).for_each(|_| app.update());
        }
        reach_out(&mut app, hero, near);
        assert_eq!(chest(&mut app, which), (None, true));
        // Much later, nobody has come back.
        (0..60 * 40).for_each(|_| app.update());
        let world = app.world_mut();
        assert!(world.query::<(&Lair, &Vitals)>().iter(world).filter(|(lair, _)| camp.lairs.contains(&lair.which)).all(|(_, vitals)| vitals.is_down()));
    }

    #[test]
    fn lanterns_must_burn_together() {
        let (mut app, hero, ring) = at(FindKind::Lanterns);
        let which = ring.chest.unwrap();
        let wait = |app: &mut App, seconds: f32| (0..(seconds * 60.0) as i32).for_each(|_| app.update());
        for mark in &ring.marks {
            reach_out(&mut app, hero, *mark);
            wait(&mut app, BURNS * 0.5);
        }
        assert_eq!(chest(&mut app, which), (Some(Seal::Lanterns), false), "too slow");
        wait(&mut app, BURNS);
        for mark in &ring.marks {
            reach_out(&mut app, hero, *mark);
            wait(&mut app, BURNS * 0.25);
        }
        assert_eq!(chest(&mut app, which).0, None);
    }

    /// The time left is short, but enough for anyone who runs.
    #[test]
    fn lanterns_can_be_lit_at_a_run() {
        let mut world = World::new(7);
        for id in [HOME, RegionId::new(0, -1), RegionId::new(1, 0), RegionId::new(0, 1), RegionId::new(-1, 0)] {
            world.follow(&[world.terrain.heart(id)]);
            for ring in world.site(id).unwrap().finds.iter().filter(|find| find.kind == FindKind::Lanterns) {
                let run: f32 = ring.marks.windows(2).map(|pair| pair[0].distance(pair[1]) - LANTERN_REACH).sum();
                let seconds = run / crate::Gait::default().run;
                assert!((3.0..BURNS * 0.8).contains(&seconds), "{id}: {seconds} s");
            }
        }
    }

    #[test]
    fn a_spring_heals_then_fills_flasks_until_it_is_empty() {
        let (mut app, hero, spring) = at(FindKind::Spring);
        let mut vitals = app.world_mut().get_mut::<Vitals>(hero).unwrap();
        (vitals.health_most, vitals.health) = (170.0, 10.0);
        app.world_mut().get_mut::<Flasks>(hero).unwrap().used = 3;
        (0..60 * 9).for_each(|_| app.update());
        assert_eq!(app.world().get::<Vitals>(hero).unwrap().health, 170.0, "at {}", spring.at);
        // 160 of health went, which leaves enough for two flasks and no more.
        assert_eq!(app.world().get::<Flasks>(hero).unwrap().left(), 2);
        app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 10.0;
        (0..60 * 9).for_each(|_| app.update());
        let health = app.world().get::<Vitals>(hero).unwrap().health;
        assert!(health < 40.0, "it takes long to fill again: {health}");
    }

    #[test]
    fn a_waystone_is_read_once() {
        let (app, ..) = at(FindKind::Waystone);
        assert!(app.world().resource::<Regions>().read.contains(&HOME));
    }
}
