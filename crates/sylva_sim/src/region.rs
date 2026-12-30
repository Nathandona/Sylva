//! What a region becomes. A guardian leaves a heart-seed, a hero plants it in the heart-tree, and
//! the seed chosen for it changes the ground, the enemies and the heroes, for good.
//!
//! What frost and bloom do is below, what the others bring out of the ground is in `ground.rs`. The
//! client has a biome file for each of them, and draws what they grow in `grown.rs`.

use crate::{
    loot::Gift,
    Body, Intent, Place, Player,
    arms::{Arms, BAGS, Seed},
    fight::{Struck, Vitals},
    foe::Foe,
    ground::Sprout,
    roster::Carried,
    wild::Lair,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec3, Vec3Swizzles};
use bevy_time::Time;
use std::collections::{BTreeMap, HashSet};
use sylva_worldgen::{RegionId, Site};

pub const TREE_REACH: f32 = 4.5;

/// Where bloom grows, an enemy that hurts a hero gives this much health to all those around it.
const MENDS: f32 = 14.0;
const MENDS_WITHIN: f32 = 8.0;

/// How close to its middle a great lotus heals, how fast, how much it holds, and how long it takes
/// to fill again.
pub const LOTUS_REACH: f32 = 1.3;
const LOTUS_HEALS: f32 = 12.0;
const LOTUS_HOLDS: f32 = 36.0;
const LOTUS_FILLS: f32 = 150.0;

/// What is owed to the heroes: the region it is of, whether it is the weapon of a planted one
/// rather than a prize, who it is for, and which of theirs: 0 for what is won once (the wanted,
/// the planting), from 1 for what can be won again (a trial, a guardian of the Roots).
pub type Owed = ((i32, i32), bool, Option<u8>, u16);

/// What heroes did to the world. All the rest of it comes from the seed.
#[derive(Resource, Default, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Regions {
    /// Only those present at planting have a place here. None is a choice still open.
    /// Trees from older journeys have no entry and keep their original benefit.
    pub offers: BTreeMap<(i32, i32), BTreeMap<u8, Option<Seed>>>,
    planted: BTreeMap<(i32, i32), Seed>,
    /// The regions planted, in the order they were.
    order: Vec<RegionId>,
    /// Those whose guardian was beaten, and those whose heart-tree was reached.
    pub tamed: HashSet<RegionId>,
    pub reached: HashSet<RegionId>,
    pub opened: HashSet<Lair>,
    /// Those whose waystone was read: every place there is known.
    pub read: HashSet<RegionId>,
    /// Those at whose heart-tree a hero has rested.
    pub rested: HashSet<RegionId>,
    /// Those whose wanted was beaten.
    pub hunted: HashSet<RegionId>,
    /// Regions that already gave a weapon in journeys saved before individual prizes.
    pub armed: HashSet<RegionId>,
    /// The best score won at each heart-tree in a trial.
    #[serde(default)]
    pub best: BTreeMap<(i32, i32), u8>,
    /// The deepest anyone went in the Roots of this world.
    pub deepest: u32,
    /// Those who took their first rest after planting, and those who beat each guardian.
    pub equipped: std::collections::BTreeSet<((i32, i32), u8)>,
    pub victors: std::collections::BTreeSet<((i32, i32), u8)>,
    /// The regions whose great place was won (`places.rs`).
    #[serde(default)]
    pub conquered: std::collections::BTreeSet<(i32, i32)>,
    /// The regions whose rope bridge was let down (`places/bridge.rs`), for good.
    #[serde(default)]
    pub roped: std::collections::BTreeSet<(i32, i32)>,
    /// How often the beast of the tracks of a region ran off, and whether it was reached (`tracks.rs`).
    #[serde(default)]
    pub tracks: BTreeMap<(i32, i32), (u8, bool)>,
    /// The day on which the shrine of a region was last lit: it sleeps until the next one
    /// (`shrine.rs`).
    #[serde(default)]
    pub shrines: std::collections::BTreeMap<(i32, i32), u32>,
    /// What was earned for good and not yet taken, and where it lies.
    pub owed: BTreeMap<Owed, (Gift, Vec3)>,
}

impl Regions {
    /// Keeps a prize that can be won again until it is taken, beside those that wait already.
    pub(crate) fn owe(&mut self, region: RegionId, owner: u8, gift: Gift, at: Vec3) -> Owed {
        let which = (1..=u16::MAX).find(|which| !self.owed.contains_key(&((region.x, region.y), false, Some(owner), *which))).unwrap_or(u16::MAX);
        let owed = ((region.x, region.y), false, Some(owner), which);
        self.owed.insert(owed, (gift, at));
        owed
    }

    /// What grows in the heart-tree of a region. Nothing if it is wild.
    pub fn planted(&self, region: RegionId) -> Option<Seed> {
        self.planted.get(&(region.x, region.y)).copied()
    }

    pub fn plant(&mut self, region: RegionId, seed: Seed) {
        self.planted.insert((region.x, region.y), seed);
        self.order.retain(|other| *other != region);
        self.order.push(region);
    }

    /// Wild again. Only for trying things out.
    pub fn forget(&mut self, region: RegionId) {
        self.offers.remove(&(region.x, region.y));
        self.planted.remove(&(region.x, region.y));
        self.order.retain(|other| *other != region);
    }

    pub fn all_planted(&self) -> impl Iterator<Item = (RegionId, Seed)> + '_ {
        self.planted.iter().map(|((x, y), seed)| (RegionId::new(*x, *y), *seed))
    }

    /// What grows where, the latest planting last.
    pub fn in_order(&self) -> impl Iterator<Item = (RegionId, Seed)> + '_ {
        self.order.iter().filter_map(|id| Some((*id, self.planted(*id)?)))
    }

    /// In how many heart-trees a seed grows.
    pub fn trees(&self, seed: Seed) -> usize {
        self.planted.values().filter(|other| **other == seed).count()
    }

    pub fn may_give(&self, player: Player, region: RegionId) -> bool {
        self.offers.get(&(region.x, region.y)).and_then(|gifts| gifts.get(&player.0)) == Some(&None)
    }

    /// In how many trees of this world this seed grows for this hero.
    pub fn depth(&self, player: Player, seed: Seed) -> usize {
        self.planted.iter().filter(|(id, land)| {
            self.offers.get(id).map_or(**land == seed, |gifts| gifts.get(&player.0) == Some(&Some(seed)))
        }).count()
    }

    /// How many regions where this seed of this hero grows lost their Wanted.
    pub fn bounties(&self, player: Player, seed: Seed) -> usize {
        self.planted.iter().filter(|(id, land)| {
            self.hunted.contains(&RegionId::new(id.0, id.1)) && self.offers.get(id).map_or(**land == seed, |gifts| gifts.get(&player.0) == Some(&Some(seed)))
        }).count()
    }

    /// How many regions lost their guardian.
    pub fn freed(&self) -> usize {
        self.tamed.len() + self.planted.keys().filter(|(x, y)| !self.tamed.contains(&RegionId::new(*x, *y))).count()
    }

    /// The heart-tree of a site, if this hero has something to plant there.
    pub fn awaits(&self, arms: &Arms, site: &Site) -> Option<Vec3> {
        // The First Tree takes a seed only once its keeper has fallen.
        let kept = site.id == site.terrain.first_tree() && !self.tamed.contains(&site.id);
        (self.planted(site.id).is_none() && arms.hearts > 0 && !kept).then_some(site.heart_tree)
    }
}

/// A heart-seed was just planted.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Planted {
    pub by: Entity,
    pub region: RegionId,
    pub seed: Seed,
}

/// A friend gave a seed of their own to a tree that was planted before them.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Gave {
    pub by: Entity,
    pub seed: Seed,
}

/// Heals whoever stands in it, friend or foe, until it is empty. Then it closes for a while.
#[derive(Component, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Lotus {
    pub region: RegionId,
    pub at: Vec3,
    left: f32,
    pub open: bool,
}

impl Lotus {
    /// How full it is, 0 to 1.
    pub fn full(&self) -> f32 {
        self.left / LOTUS_HOLDS
    }
}

pub fn plant(place: Res<Place>, mut regions: ResMut<Regions>, mut heroes: Query<(Entity, &Body, &mut Intent, &mut Arms, &Vitals, &Player)>, mut news: MessageWriter<Planted>, mut given: MessageWriter<Gave>) {
    if !heroes.iter().any(|(_, _, intent, ..)| intent.grow.is_some()) { return; }
    let present: Vec<_> = heroes.iter().map(|(_, body, .., player)| (player.0, body.at)).collect();
    for (by, body, mut intent, mut arms, vitals, player) in &mut heroes {
        let Some(seed) = intent.grow.take() else { continue };
        let site = place.0.around(body.at);
        if vitals.is_down() || !arms.found.has(seed) || body.at.distance(site.heart_tree) >= TREE_REACH {
            continue;
        }
        let key = (site.id.x, site.id.y);
        if regions.may_give(*player, site.id) {
            regions.offers.get_mut(&key).unwrap().insert(player.0, Some(seed));
            given.write(Gave { by, seed });
            continue;
        }
        if regions.awaits(&arms, site).is_some() {
            arms.hearts -= 1;
            regions.plant(site.id, seed);
            let gifts = present.iter().filter(|(_, at)| at.distance(site.heart_tree) <= crate::group::NEAR)
                .map(|(id, _)| (*id, (*id == player.0).then_some(seed))).collect();
            regions.offers.insert(key, gifts);
            news.write(Planted { by, region: site.id, seed });
        }
    }
}

/// Everything follows its region, whether it was just planted or comes from an earlier game.
pub fn adapt(
    mut commands: Commands,
    regions: Res<Regions>,
    mut place: ResMut<Place>,
    mut everyone: Query<(&mut Arms, &Body, Has<Foe>, Option<&Player>, Option<Ref<Carried>>)>,
    lotuses: Query<(Entity, &Lotus)>,
    sprouts: Query<(Entity, &Sprout)>,
) {
    for (mut arms, body, foe, player, carried) in everyone.iter_mut().filter(|(arms, .., carried)| regions.is_changed() || arms.is_added() || carried.as_ref().is_some_and(|carried| carried.is_changed())) {
        if !foe {
            // What grew elsewhere stays with the hero, and so does a bag that was once larger.
            let carried = carried.map_or_else(Carried::default, |carried| *carried);
            if let Some(player) = player {
                Seed::ALL.into_iter().for_each(|seed| arms.seeds.deepen(seed, regions.depth(*player, seed) + carried.grown[seed as usize] as usize));
            }
            arms.bags = regions.freed().max(carried.bags as usize).min(BAGS);
        } else if let Some(seed @ (Seed::Frost | Seed::Thorn | Seed::Gale)) = regions.planted(place.0.terrain.region(body.at.xz()))
            && !arms.seeds.has(seed)
        {
            // They slow, cut, or throw back, as weapons with that seed do.
            arms.seeds.toggle(seed);
        }
    }
    if !regions.is_changed() && !place.is_changed() {
        return;
    }
    // With gale as the law of the world, columns of wind stand wherever nothing else grows.
    let windy = crate::ending::law(&regions, place.0.terrain.first_tree()) == Some(Seed::Gale);
    let grows = |id: RegionId| regions.planted(id).or(windy.then_some(Seed::Gale));
    let known: Vec<(RegionId, Option<Seed>, bool)> = place.0.sites().map(|site| (site.id, grows(site.id), site.frozen)).collect();
    for (entity, lotus) in &lotuses {
        if !known.iter().any(|(id, seed, _)| *id == lotus.region && *seed == Some(Seed::Bloom)) {
            commands.entity(entity).despawn();
        }
    }
    for (entity, sprout) in &sprouts {
        if !known.iter().any(|(id, seed, _)| *id == sprout.region && *seed == Some(sprout.seed)) {
            commands.entity(entity).despawn();
        }
    }
    for (id, seed, frozen) in known {
        match seed {
            Some(Seed::Frost) if !frozen => place.0.freeze(id),
            Some(Seed::Bloom) if !lotuses.iter().any(|(_, lotus)| lotus.region == id) => {
                for at in place.0.site(id).map_or(&[][..], |site| &site.lotuses) {
                    commands.spawn(Lotus { region: id, at: *at, left: LOTUS_HOLDS, open: true });
                }
            }
            Some(seed @ (Seed::Thorn | Seed::Ember | Seed::Gale)) if !sprouts.iter().any(|(_, sprout)| (sprout.region, sprout.seed) == (id, seed)) => {
                for at in place.0.site(id).map_or(&[][..], |site| &site.sprouts) {
                    commands.spawn(Sprout::new(id, seed, *at));
                }
            }
            _ => {}
        }
    }
}

/// Where bloom grows, blood feeds the enemies around whoever drew it.
pub fn mend(regions: Res<Regions>, place: Res<Place>, mut news: MessageReader<Struck>, heroes: Query<(), With<Player>>, mut foes: Query<(&Body, &mut Vitals), With<Foe>>) {
    for hit in news.read() {
        if hit.attack == crate::arms::Attack::Warded || !heroes.contains(hit.victim) || !foes.contains(hit.by) || regions.planted(place.0.terrain.region(hit.at.xz())) != Some(Seed::Bloom) {
            continue;
        }
        for (body, mut vitals) in &mut foes {
            if !vitals.is_down() && body.at.distance(hit.at) < MENDS_WITHIN {
                vitals.heal(MENDS);
            }
        }
    }
}

pub fn nectar(time: Res<Time>, mut lotuses: Query<&mut Lotus>, mut everyone: Query<(&Body, &mut Vitals)>) {
    let dt = time.delta_secs();
    for mut lotus in &mut lotuses {
        let mut drunk = false;
        if lotus.open {
            for (body, mut vitals) in &mut everyone {
                let gap = body.at - lotus.at;
                let hurt = !vitals.is_down() && vitals.arriving == 0.0 && vitals.health < vitals.health_most;
                if hurt && gap.xz().length() < LOTUS_REACH && gap.y.abs() < 1.5 && lotus.left > 0.0 {
                    vitals.heal(LOTUS_HEALS * dt);
                    lotus.left = (lotus.left - LOTUS_HEALS * dt).max(0.0);
                    drunk = true;
                }
            }
            lotus.open = lotus.left > 0.0;
        }
        if !drunk && lotus.left < LOTUS_HOLDS {
            lotus.left = (lotus.left + LOTUS_HOLDS / LOTUS_FILLS * dt).min(LOTUS_HOLDS);
            lotus.open |= lotus.left == LOTUS_HOLDS;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        SimPlugin,
        arms::{DEEPER, Weapon},
        fight::{Fighter, Side},
        foe::{Brain, foe},
        loot::{Fallen, Gift},
        wear::Wear,
    };
    use bevy_app::App;
    use bevy_math::Vec2;
    use bevy_time::{TimePlugin, TimeUpdateStrategy};
    use std::time::Duration;
    use sylva_worldgen::{Dweller, HOME, World};

    /// A hero in front of the heart-tree, and an enemy that does not think, 3 m further back.
    pub(crate) fn scene(kind: Dweller) -> (App, Entity, Entity) {
        let mut app = App::new();
        let mut world = World::new(7);
        world.home_mut().lairs.clear();
        let on_ground = |p: Vec3| p.with_y(world.terrain.surface(p.x, p.z));
        let (at, home) = (on_ground(world.home().heart_tree + Vec3::Z * 3.0), on_ground(world.home().heart_tree + Vec3::Z * 6.0));
        app.insert_resource(Place(world))
            .add_plugins((TimePlugin, SimPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
        let hero = app.world_mut().spawn((Player(0), Arms::new(Weapon::Staff), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id();
        let foe = app.world_mut().spawn(foe(kind, home, 3)).remove::<Brain>().id();
        app.update();
        (app, hero, foe)
    }

    #[test]
    fn what_grew_in_other_worlds_stays_with_the_hero() {
        let (mut app, hero, _) = scene(Dweller::Hollow);
        let mut grown = [0; Seed::ALL.len()];
        grown[Seed::Ember as usize] = 1;
        app.world_mut().entity_mut(hero).insert(Carried { grown, bags: 2 });
        app.update();
        let arms = app.world().get::<Arms>(hero).unwrap();
        assert_eq!((arms.seeds.trees(Seed::Ember), arms.seeds.trees(Seed::Frost), arms.bags), (1, 0, 2));
    }

    fn grow(app: &mut App, hero: Entity, seed: Seed) -> Option<Seed> {
        app.world_mut().get_mut::<Intent>(hero).unwrap().grow = Some(seed);
        app.update();
        app.world().resource::<Regions>().planted(HOME)
    }

    pub(crate) fn planted(kind: Dweller, seed: Seed) -> (App, Entity, Entity) {
        let (mut app, hero, foe) = scene(kind);
        let mut arms = app.world_mut().get_mut::<Arms>(hero).unwrap();
        arms.hearts = 1;
        arms.found.toggle(seed);
        assert_eq!(grow(&mut app, hero, seed), Some(seed));
        (app, hero, foe)
    }

    #[test]
    fn a_heart_seed_becomes_a_seed_already_found_once() {
        let (mut app, hero, _) = scene(Dweller::Hollow);
        let arms = |app: &mut App, f: &dyn Fn(&mut Arms)| f(&mut app.world_mut().get_mut::<Arms>(hero).unwrap());
        arms(&mut app, &|arms| arms.found.toggle(Seed::Frost));
        assert_eq!(grow(&mut app, hero, Seed::Frost), None, "nothing to plant");
        arms(&mut app, &|arms| arms.hearts = 1);
        assert_eq!(grow(&mut app, hero, Seed::Bloom), None, "not found yet");
        let tree = app.world().get::<Body>(hero).unwrap().at;
        app.world_mut().get_mut::<Body>(hero).unwrap().at.z += 12.0;
        assert_eq!(grow(&mut app, hero, Seed::Frost), None, "too far");
        app.world_mut().get_mut::<Body>(hero).unwrap().at = tree;
        assert_eq!(grow(&mut app, hero, Seed::Frost), Some(Seed::Frost));
        let after = app.world().get::<Arms>(hero).unwrap().clone();
        assert!(after.hearts == 0 && after.found.has(Seed::Frost), "the seed itself is kept");
        assert_eq!((after.seeds.depth(Seed::Frost), after.seeds.depth(Seed::Bloom)), (DEEPER[1], 1.0));
        // For good.
        arms(&mut app, &|arms| {
            arms.hearts = 1;
            arms.found.toggle(Seed::Bloom);
        });
        assert_eq!(grow(&mut app, hero, Seed::Bloom), Some(Seed::Frost));
    }

    #[test]
    fn the_elder_leaves_one_heart_seed_while_the_region_is_wild() {
        let (mut app, hero, elder) = scene(Dweller::Elder);
        let beat = |app: &mut App| {
            let blow = Struck {
                by: hero,
                victim: elder,
                at: Vec3::ZERO,
                towards: Vec2::Y,
                attack: crate::arms::Attack::Bolt,
                seeds: Default::default(),
                deadly: true,
                behind: false,
            };
            app.world_mut().write_message(blow);
            app.update();
            app.world_mut().query::<&Fallen>().iter(app.world()).filter(|fallen| fallen.gift == Gift::HeartSeed).count()
        };
        assert_eq!((beat(&mut app), beat(&mut app)), (1, 1));
        // Never gone, however long it waits, and taken like everything else.
        (0..60 * 200).for_each(|_| app.update());
        let at = app.world_mut().query::<&Fallen>().iter(app.world()).find(|fallen| fallen.gift == Gift::HeartSeed).unwrap().at;
        app.world_mut().get_mut::<Body>(hero).unwrap().at = at;
        app.world_mut().get_mut::<Intent>(hero).unwrap().reach_out = true;
        (0..60).for_each(|_| app.update());
        assert!(app.world().get::<Arms>(hero).unwrap().hearts > 0);
        assert_eq!(beat(&mut app), 0, "one is enough");
        app.world_mut().get_mut::<Arms>(hero).unwrap().hearts = 0;
        app.world_mut().resource_mut::<Regions>().plant(HOME, Seed::Bloom);
        assert_eq!(beat(&mut app), 0, "it is planted");
        let hats = |app: &mut App| app.world_mut().query::<&Fallen>().iter(app.world()).filter(|fallen| matches!(fallen.gift, Gift::Wear(piece) if piece.wear == Wear::LotusHat)).count();
        assert_eq!(hats(&mut app), 1, "what only a planted region gives, once");
    }

    #[test]
    fn frost_freezes_the_stream_and_the_blows_of_enemies() {
        let (mut app, hero, foe) = planted(Dweller::Hollow, Seed::Frost);
        assert!(app.world().resource::<Place>().0.home().frozen);
        let (at, prey) = (app.world().get::<Body>(foe).unwrap().at, app.world().get::<Body>(hero).unwrap().at);
        app.world_mut().get_mut::<Body>(hero).unwrap().at = at + (prey - at).normalize() * 1.4;
        app.world_mut().get_mut::<Intent>(foe).unwrap().attack = true;
        app.world_mut().get_mut::<Intent>(foe).unwrap().face = Some((prey - at).xz().normalize());
        let slowed = (0..90).any(|_| {
            app.update();
            app.world().get::<Fighter>(hero).unwrap().chill > 0.0
        });
        assert!(slowed);
        // Those who come later are no different.
        let late = app.world_mut().spawn(crate::foe::foe(Dweller::Thistle, at, 5)).id();
        app.update();
        assert!(app.world().get::<Arms>(late).unwrap().seeds.has(Seed::Frost));
    }

    #[test]
    fn a_lotus_heals_anyone_until_it_is_empty() {
        let (mut app, hero, foe) = planted(Dweller::Hollow, Seed::Bloom);
        app.update();
        let at = app.world_mut().query::<&Lotus>().iter(app.world()).next().unwrap().at;
        let drink = |app: &mut App, who: Entity| {
            app.world_mut().get_mut::<Body>(who).unwrap().at = at;
            let mut vitals = app.world_mut().get_mut::<Vitals>(who).unwrap();
            vitals.health = 20.0;
            for _ in 0..60 * 5 {
                // Not the peace that closes wounds by itself.
                app.world_mut().get_mut::<Vitals>(who).unwrap().calm = 0.0;
                app.update();
            }
            app.world().get::<Vitals>(who).unwrap().health - 20.0
        };
        let first = drink(&mut app, foe);
        assert!((first - LOTUS_HOLDS).abs() < 1.0, "healed {first}");
        assert_eq!(drink(&mut app, hero), 0.0, "closed");
        app.world_mut().get_mut::<Body>(hero).unwrap().at = at + Vec3::Z * 5.0;
        (0..60 * 151).for_each(|_| app.update());
        assert!(drink(&mut app, hero) > 30.0);
    }

    #[test]
    fn where_bloom_grows_a_wound_heals_the_enemies_around() {
        let (mut app, hero, foe) = planted(Dweller::Hollow, Seed::Bloom);
        app.world_mut().get_mut::<Vitals>(foe).unwrap().health = 30.0;
        app.world_mut().get_mut::<Vitals>(foe).unwrap().calm = 0.0;
        let at = app.world().get::<Body>(hero).unwrap().at;
        let hit = |by, victim| Struck { by, victim, at, towards: Vec2::Y, attack: crate::arms::Attack::Claw, seeds: Default::default(), deadly: false, behind: false };
        app.world_mut().write_message(hit(hero, foe));
        app.update();
        assert_eq!(app.world().get::<Vitals>(foe).unwrap().health, 30.0);
        app.world_mut().write_message(hit(foe, hero));
        app.update();
        assert_eq!(app.world().get::<Vitals>(foe).unwrap().health, 30.0 + MENDS);
    }
}
