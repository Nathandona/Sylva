//! Reasons to go one way and not another: the seed a region's guardian keeps, the one who is
//! wanted there, and the weapon that grows once it is planted. What is where comes from the seed
//! of the world alone (`sylva_worldgen::gifts`), this gives it out.

use crate::{
    Body, Place, Player,
    arms::{Arms, Gear, Knack, Rank, Seed, SLOTS_LIMIT, POWER_LIMIT, Weapon},
    elites::{Elite, Rule},
    fight::{Struck, Vitals},
    foe::{foe, strengthen},
    loot::{Fallen, Gift, Luck},
    movement::heading,
    packs::Role,
    region::Regions,
    risk::{Beaten, Rested},
    wear::Wear,
    wild::{Lair, Quiet},
};
use bevy_ecs::prelude::*;
use bevy_math::Vec3Swizzles;
use bevy_time::Time;
use sylva_worldgen::{Dweller, Odd, RegionId, SeedKind, Terrain, noise::hash};

/// The place of the one who is wanted among the enemies of a region: apart from all others.
pub const WANTED: usize = 200;
/// They are there this close to a hero, as all enemies are.
const WAKES: f32 = 88.0;
/// How much more health than an elite, and how much harder their blows are, for each kind and
/// each rule, so that a usual player takes thirty seconds to a minute one region out and does not
/// always win (`duel wanted`). No blow takes more than 40% of a hero there.
fn hardiness(kind: Dweller, odd: Odd) -> (f32, f32) {
    let (health, might) = match kind {
        Dweller::Hollow => (3.4, 1.2),
        Dweller::Thistle => (3.3, 2.1),
        Dweller::Boulder => (2.4, 1.1),
        Dweller::Crane => (3.2, 1.65),
        Dweller::Bell => (3.2, 1.85),
        Dweller::Ram => (2.6, 1.2),
        Dweller::Scorpion => (2.7, 1.1),
        Dweller::Lizard => (1.8, 1.15),
        Dweller::Puffball => (2.6, 1.4),
        Dweller::Shellcap => (2.4, 1.3),
        Dweller::Glimmer => (2.9, 1.4),
        _ => (2.0, 1.0),
    };
    // What hides behind a rule is hurt more slowly. A whirl about them also leaves a staff with
    // little time, so their blows are softer.
    let (slower, softer) = match odd {
        // A shellcap is plated already: the rule gives it nothing but the smaller health of its elite.
        Odd::Plated if kind == Dweller::Shellcap => (1.5, 1.0),
        Odd::Plated => (0.8, 1.0),
        Odd::Gusty => (0.75, 0.85),
        _ => (1.0, 1.0),
    };
    (health * slower, might * softer)
}

impl From<SeedKind> for Seed {
    fn from(kind: SeedKind) -> Self {
        match kind {
            SeedKind::Frost => Seed::Frost,
            SeedKind::Thorn => Seed::Thorn,
            SeedKind::Bloom => Seed::Bloom,
            SeedKind::Ember => Seed::Ember,
            SeedKind::Gale => Seed::Gale,
        }
    }
}

impl Regions {
    /// Whether what a region holds is told: one has rested at its heart-tree or beside it, or read
    /// a waystone there.
    pub fn tells(&self, region: RegionId) -> bool {
        (-1..=1).any(|x| (-1..=1).any(|y| {
            let beside = region + RegionId::new(x, y);
            self.rested.contains(&beside) || self.read.contains(&beside)
        }))
    }
}

/// The seed the guardian of a region keeps.
pub fn held(terrain: &Terrain, region: RegionId) -> Option<Seed> {
    terrain.held_seed(region).map(Seed::from)
}

/// Whether some hero still misses this seed and it lies nowhere.
pub(crate) fn owed<'a, 'b>(seed: Seed, heroes: impl IntoIterator<Item = &'a Arms>, mut fallen: impl Iterator<Item = &'b Fallen>) -> bool {
    heroes.into_iter().any(|arms| !arms.found.has(seed)) && !fallen.any(|fallen| fallen.gift == Gift::Seed(seed))
}

/// The seed of a guardian that was beaten waits where it stood, for as long as a hero misses it:
/// whoever leaves without it, or quits, finds it there again.
pub(crate) fn waits(mut commands: Commands, place: Res<Place>, regions: Res<Regions>, heroes: Query<(&Player, &Arms)>, fallen: Query<&Fallen>) {
    for site in place.0.sites() {
        let Some(seed) = held(&place.0.terrain, site.id).filter(|_| regions.tamed.contains(&site.id)) else { continue };
        let Some((_, at)) = site.lairs.iter().find(|(kind, _)| kind.guards()) else { continue };
        let key = (site.id.x, site.id.y);
        let legacy = !regions.victors.iter().any(|(region, _)| *region == key);
        for (player, arms) in &heroes {
            if (legacy || regions.victors.contains(&(key, player.0)))
                && owed(seed, [arms], fallen.iter().filter(|gift| gift.for_player(*player)))
            {
                commands.spawn(Fallen { owner: Some(*player), ..Fallen::new(Gift::Seed(seed), *at) });
            }
        }
    }
    // The prize of a wanted and the weapon of a planted region, the same way.
    for (owed, (gift, at)) in &regions.owed {
        let near = place.0.sites().any(|site| (site.id.x, site.id.y) == owed.0);
        if near && !fallen.iter().any(|fallen| fallen.owed == Some(*owed)) {
            commands.spawn(Fallen { owner: owed.2.map(Player), stays: true, owed: Some(*owed), ..Fallen::new(*gift, *at) });
        }
    }
}

/// The one who is wanted in a region, as they stand in the world. Their name and their rule are
/// `Terrain::wanted`.
#[derive(Component, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Quarry {
    pub region: RegionId,
    pub odd: Odd,
}

/// What their rule is made of: the rule of an elite, or the role of one in a group.
pub fn rule(odd: Odd) -> (Rule, Option<Role>) {
    match odd {
        Odd::Bursts => (Rule::Bursts, None),
        Odd::Plated => (Rule::Plated, None),
        Odd::Twins => (Rule::Twins, None),
        Odd::Thief => (Rule::Thief, None),
        Odd::Venom => (Rule::Venom, None),
        Odd::Gusty => (Rule::Gusty, None),
        Odd::Shield => (Rule::Plain, Some(Role::Shield)),
        Odd::Caller => (Rule::Plain, Some(Role::Caller)),
    }
}

/// Makes an enemy the wanted one of a region.
pub fn mark_wanted(entity: &mut EntityCommands, region: RegionId, odd: Odd) {
    let (rule, role) = rule(odd);
    entity.insert((Elite::with(rule), Quarry { region, odd }));
    if let Some(role) = role {
        entity.insert(role);
    }
}

/// They are there as long as nobody has beaten them, at their own lair.
#[allow(clippy::type_complexity)]
pub(crate) fn populate(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    regions: Res<Regions>,
    beaten: Res<Beaten>,
    heroes: Query<&Body, With<Player>>,
    there: Query<&Lair, With<Quarry>>,
    quiet: Option<Res<Quiet>>,
    mut wait: Local<f32>,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 || quiet.is_some() {
        return;
    }
    *wait = 0.4;
    for site in place.0.sites() {
        let lair = Lair { region: site.id, which: WANTED };
        let (Some(home), Some(wanted)) = (site.wanted, place.0.terrain.wanted(site.id)) else { continue };
        let near = heroes.iter().any(|hero| hero.at.xz().distance(home.xz()) < WAKES);
        if !near || regions.hunted.contains(&site.id) || there.iter().any(|other| *other == lair) || beaten.down.contains(&lair) || beaten.resting.contains_key(&lair) {
            continue;
        }
        let dice = 7919 * (WANTED as u32) + (site.id.x * 31 + site.id.y * 1009).unsigned_abs();
        let mut new = commands.spawn((foe(wanted.kind, home, dice), lair));
        new.insert(Body { yaw: heading((site.spawn - home).xz()), ..Body::new(home) });
        strengthen(&mut new, wanted.kind, home, place.0.terrain.far(site.id));
        mark_wanted(&mut new, site.id, wanted.odd);
    }
}

/// Once they are an elite (`elites::raise`), the health that is theirs alone.
pub(crate) fn harden(mut new: Query<(&Quarry, &crate::foe::Foe, &mut Vitals, &mut Arms), Added<Elite>>) {
    for (quarry, kind, mut vitals, mut arms) in &mut new {
        let (health, might) = hardiness(kind.0, quarry.odd);
        *vitals = Vitals::foe(vitals.returns_to(), (vitals.health_most * health).round(), f32::MAX);
        arms.gear.power = (arms.gear.power as f32 * might).round() as u32;
    }
}

/// What beating the wanted of a region gives, for certain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Prize {
    /// Something rare to wear.
    Wear(Wear),
    /// A rare weapon of this kind.
    Weapon(Weapon),
}

pub fn prize(terrain: &Terrain, region: RegionId) -> Prize {
    let common: Vec<Wear> = Wear::ALL.into_iter().filter(|wear| wear.grows_with().is_none()).collect();
    let pick = (hash(region.x, terrain.seed + 950, region.y) * (common.len() + Weapon::HELD.len()) as f32) as usize % (common.len() + Weapon::HELD.len());
    match common.get(pick) {
        Some(wear) => Prize::Wear(*wear),
        None => Prize::Weapon(Weapon::HELD[pick - common.len()]),
    }
}

/// Whoever beats them finds the prize, which waits, and they never come back.
pub(crate) fn claim(mut commands: Commands, mut news: MessageReader<Struck>, place: Res<Place>, mut regions: ResMut<Regions>, mut luck: ResMut<Luck>, wanted: Query<(&Quarry, &Body, &crate::group::Fight)>, heroes: Query<(Entity, &Player, &Body)>) {
    for hit in news.read().filter(|hit| hit.deadly) {
        let Ok((quarry, body, fight)) = wanted.get(hit.victim) else { continue };
        if regions.hunted.contains(&quarry.region) {
            continue;
        }
        regions.hunted.insert(quarry.region);
        let terrain = place.0.terrain;
        let alone = heroes.iter().count() == 1;
        for (who, player, hero) in &heroes {
            if !alone && hit.by != who && !fight.includes(*player, hero.at, body.at) { continue; }
            let luck = luck.of(*player);
            let gift = match prize(&terrain, quarry.region) {
                Prize::Wear(wear) => Gift::Wear(luck.sew(wear, 1.0)),
                Prize::Weapon(kind) => Gift::Gear(Gear { kind, ..luck.find(1.0, terrain.far(quarry.region)) }),
            };
            let owed = ((quarry.region.x, quarry.region.y), false, Some(player.0), 0);
            regions.owed.insert(owed, (gift, body.at));
            commands.spawn(Fallen { owner: Some(*player), stays: true, owed: Some(owed), ..Fallen::new(gift, body.at) });
        }
    }
}

/// Power of the weapon of a planted region, and how much more for each region on the way.
const GROWN_POWER: u32 = 17;
const GROWN_RICHER: u32 = 2;

/// The first rest at the heart-tree of a planted region gives a weapon of the kind in hand, with the
/// one trait that only its seed gives. Once for each region.
pub(crate) fn arm(mut commands: Commands, mut rested: MessageReader<Rested>, place: Res<Place>, mut regions: ResMut<Regions>, mut luck: ResMut<Luck>, heroes: Query<(&Body, &Arms, &Player)>) {
    for rest in rested.read() {
        let Ok((body, arms, player)) = heroes.get(rest.who) else { continue };
        let region = place.0.terrain.region(body.at.xz());
        let Some(seed) = regions.planted(region).filter(|_| !regions.armed.contains(&region)) else { continue };
        if !regions.equipped.insert(((region.x, region.y), player.0)) { continue; }
        let luck = luck.of(*player);
        let power = (GROWN_POWER + GROWN_RICHER * crate::foe::growth(place.0.terrain.far(region))).min(POWER_LIMIT);
        let temper = luck.find(1.0, 0).temper;
        let gear = Gear { kind: arms.weapon(), rank: Rank::Rare, power, slots: SLOTS_LIMIT, knack: Some(Knack::grown(seed)), temper };
        // A step to one side of who rested.
        let beside = bevy_math::Vec3::new(-body.yaw.cos(), 0.0, body.yaw.sin()) * 1.4;
        let at = body.at + beside;
        let at = at.with_y(place.0.floor(at.x, at.z, body.at.y + 0.5));
        let owed = ((region.x, region.y), true, Some(player.0), 0);
        regions.owed.insert(owed, (Gift::Gear(gear), at));
        commands.spawn(Fallen { owner: Some(*player), stays: true, owed: Some(owed), ..Fallen::new(Gift::Gear(gear), at) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use bevy_math::Vec3;

    /// Five heart-trees can always be planted with three seeds or more: the two of the first region
    /// and those of the regions beside it.
    #[test]
    fn what_was_earned_waits_until_it_is_taken() {
        let (mut app, hero, spawn) = arena();
        let owed = ((0, 0), true, None, 0);
        let gift = Gift::Gear(Gear::worn(Weapon::Sword));
        app.world_mut().resource_mut::<Regions>().owed.insert(owed, (gift, spawn + Vec3::X * 2.0));
        run(&mut app, 3);
        let lying = |app: &mut bevy_app::App| app.world_mut().query::<&Fallen>().iter(app.world()).filter(|fallen| fallen.owed == Some(owed)).count();
        assert_eq!(lying(&mut app), 1, "laid again after a quit, and only once");
        app.world_mut().get_mut::<Body>(hero).unwrap().at = spawn + Vec3::X * 2.0;
        for _ in 0..3 {
            wish(&mut app, hero, |intent| intent.reach_out = true);
            run(&mut app, 60);
        }
        assert_eq!(lying(&mut app), 0);
        assert!(app.world().resource::<Regions>().owed.is_empty());
    }

    #[test]
    fn the_ending_can_always_be_reached() {
        for seed in 0..100 {
            let terrain = Terrain { seed };
            let mut found: Vec<Seed> = terrain.first_seeds().map(Seed::from).into();
            let beside = sylva_worldgen::gifts::BESIDE_HOME;
            for id in beside {
                assert_ne!(id, terrain.first_tree());
                let held = held(&terrain, id).expect("each has one");
                if !found.contains(&held) {
                    found.push(held);
                }
            }
            assert!(beside.len() + 1 >= crate::ending::TO_OPEN && found.len() >= crate::ending::KINDS, "seed {seed}: {found:?}");
        }
    }

    #[test]
    fn a_beaten_guardian_keeps_its_seed_until_it_is_taken() {
        let (mut app, hero, _) = arena();
        let east = RegionId::X;
        let at = app.world().resource::<Place>().0.terrain.heart(east);
        let seed = held(&app.world().resource::<Place>().0.terrain, east).unwrap();
        app.world_mut().resource_mut::<Place>().0.follow(&[at]);
        let lying = |app: &mut bevy_app::App| app.world_mut().query::<&Fallen>().iter(app.world()).filter(|fallen| fallen.gift == Gift::Seed(seed)).count();
        run(&mut app, 2);
        assert_eq!(lying(&mut app), 0, "its guardian still stands");
        app.world_mut().resource_mut::<Regions>().tamed.insert(east);
        app.world_mut().resource_mut::<Place>().0.follow(&[at]);
        run(&mut app, 3);
        assert_eq!(lying(&mut app), 1);
        app.world_mut().get_mut::<Arms>(hero).unwrap().found.toggle(seed);
        let taken: Vec<Entity> = app.world_mut().query_filtered::<Entity, With<Fallen>>().iter(app.world()).collect();
        taken.into_iter().for_each(|entity| { app.world_mut().despawn(entity); });
        run(&mut app, 3);
        assert_eq!(lying(&mut app), 0);
    }

    #[test]
    fn the_wanted_leaves_its_prize_once_and_does_not_come_back() {
        let (mut app, hero, _) = arena();
        app.world_mut().remove_resource::<Quiet>();
        let east = RegionId::X;
        let heart = app.world().resource::<Place>().0.terrain.heart(east);
        app.world_mut().resource_mut::<Place>().0.follow(&[heart]);
        let home = app.world().resource::<Place>().0.site(east).unwrap().wanted.unwrap();
        *app.world_mut().get_mut::<Body>(hero).unwrap() = Body::new(home + Vec3::X * 30.0);
        let find = |app: &mut bevy_app::App| app.world_mut().query_filtered::<Entity, With<Quarry>>().iter(app.world()).next();
        run(&mut app, 60);
        let wanted = find(&mut app).expect("at their lair");
        let ordinary = crate::foe::health(app.world().get::<crate::foe::Foe>(wanted).unwrap().0);
        assert!(vitals(&app, wanted).health_most > ordinary * crate::elites::HARDY * 1.5);
        app.world_mut().write_message(Struck { by: hero, victim: wanted, at: home, towards: bevy_math::Vec2::Y, attack: crate::arms::Attack::Bolt, seeds: Default::default(), deadly: true, behind: false });
        app.world_mut().get_mut::<Vitals>(wanted).unwrap().health = 0.0;
        run(&mut app, 3);
        assert!(app.world().resource::<Regions>().hunted.contains(&east));
        let prizes = app.world_mut().query::<&Fallen>().iter(app.world()).filter(|fallen| fallen.stays).count();
        assert_eq!(prizes, 1);
        app.world_mut().despawn(wanted);
        run(&mut app, 120);
        assert!(find(&mut app).is_none(), "beaten for good");
    }

    #[test]
    fn a_tree_one_rested_at_tells_of_the_regions_around() {
        let mut regions = Regions::default();
        assert!(!regions.tells(RegionId::X));
        regions.rested.insert(sylva_worldgen::HOME);
        assert!(regions.tells(RegionId::ONE) && regions.tells(sylva_worldgen::HOME) && !regions.tells(RegionId::new(2, 0)));
        regions.read.insert(RegionId::new(3, 0));
        assert!(regions.tells(RegionId::new(2, 0)));
    }

    #[test]
    fn the_first_rest_in_a_planted_region_gives_its_weapon_once() {
        let (mut app, hero, _) = arena();
        let weapons = |app: &mut bevy_app::App| {
            let found: Vec<Gear> = app.world_mut().query::<&Fallen>().iter(app.world()).filter_map(|fallen| match fallen.gift {
                Gift::Gear(gear) => Some(gear),
                _ => None,
            }).collect();
            found
        };
        let rest = |app: &mut bevy_app::App| {
            app.world_mut().write_message(Rested { who: hero });
            run(app, 2);
        };
        rest(&mut app);
        assert!(weapons(&mut app).is_empty(), "nothing grows in a wild region");
        app.world_mut().resource_mut::<Regions>().plant(sylva_worldgen::HOME, Seed::Frost);
        rest(&mut app);
        rest(&mut app);
        let found = weapons(&mut app);
        assert_eq!((found.len(), found[0].knack, found[0].kind), (1, Some(Knack::Rime), Weapon::Staff));
        assert!(Seed::ALL.iter().all(|seed| !Knack::ALL.contains(&Knack::grown(*seed))));
    }

    #[test]
    fn every_odd_rule_shows() {
        for odd in Odd::ALL {
            let (rule, role) = rule(odd);
            assert!(rule != Rule::Plain || role.is_some(), "{odd:?}");
        }
    }
}
