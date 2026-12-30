//! Heroes and worlds, each in a folder of its own, and the way from one to another without closing
//! the game. A hero goes into any world, their own or a friend's. Nothing is ever deleted: what is
//! erased is moved aside, and what was saved before heroes and worlds were apart is copied, not
//! moved.

use crate::{camera::{Lock, Orbit}, chart::Chart, finale::{Finale, Pending}, grown::{Air, Wave}, menu::Menu, notice::Notices, roots::Last, save, stream, words};
use bevy::{ecs::system::RunSystemOnce, prelude::*};
use serde::{Deserialize, Serialize};
use std::{collections::hash_map::RandomState, fs, hash::{BuildHasher, Hasher}, io, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};
use sylva_net::Me;
use sylva_sim::{
    places::temple::Sluice,
    forest::Turned,
    ending::{Chambers, Patrols, Tally},
    Body, Place,
    finds::{Lantern, Slain, Spring},
    fight::Struck,
    ground::Sprout,
    hours::Clock,
    loot::{Chest, Fallen, Luck, Picked},
    magic::{Blast, Roots, Shot},
    region::{Lotus, Planted, Regions},
    spell::Field,
    risk::{Beaten, Remnants, Rested, Resting, Revived},
    roots::{Delve, Ended, Stash},
    roster::Roster,
    trials::{Called, Kept, Over, Trials},
    wild::Reached,
    Player,
};
use sylva_worldgen::World as Land;

/// How many heroes there can be, and as many worlds.
pub const SLOTS: usize = 6;
/// The world everyone had before there was a choice.
pub const FIRST_SEED: i32 = 7;
/// Seeds that are rolled have five figures, short enough to tell a friend.
const ROLLED: (i32, i32) = (10_000, 99_999);
/// The journeys of old, which held one hero and one world each.
const OLD_SLOTS: usize = 3;
/// Written once the old journeys have become heroes and worlds.
const MIGRATED: &str = "migrated.ron";

/// The title screen is up: nothing that happens is kept.
#[derive(Resource)]
pub struct AtTitle;

/// Was there when the game had started, and stays from one world to the next.
#[derive(Component)]
struct Lasts;

/// Belongs to one world, though it was made when the game started.
#[derive(Component)]
pub struct Bound;

/// The hero and the world that are loaded, if they are kept, and the seed of the world.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Open {
    pub hero: Option<usize>,
    pub world: Option<usize>,
    pub seed: i32,
}

pub struct JourneyPlugin {
    pub open: Open,
}

impl Plugin for JourneyPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.open).add_systems(First, remember.run_if(bevy::ecs::schedule::common_conditions::run_once));
    }
}

fn remember(mut commands: Commands, things: Query<Entity, (With<Transform>, Without<ChildOf>)>) {
    things.iter().for_each(|thing| {
        commands.entity(thing).insert(Lasts);
    });
}

/// Where all of it is.
pub fn root() -> Option<PathBuf> {
    save::file("index.ron").and_then(|file| file.parent().map(Path::to_path_buf))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shelf {
    Heroes,
    Worlds,
}

impl Shelf {
    fn name(self) -> &'static str {
        match self {
            Shelf::Heroes => "heroes",
            Shelf::Worlds => "worlds",
        }
    }
}

pub fn folder(root: &Path, shelf: Shelf, slot: usize) -> PathBuf {
    root.join(shelf.name()).join(slot.to_string())
}

pub fn hero_file(root: &Path, slot: usize) -> PathBuf {
    folder(root, Shelf::Heroes, slot).join("hero.ron")
}

pub fn world_file(root: &Path, slot: usize) -> PathBuf {
    folder(root, Shelf::Worlds, slot).join("world.ron")
}

pub fn map_file(root: &Path, slot: usize) -> PathBuf {
    folder(root, Shelf::Worlds, slot).join("map.ron")
}

/// The files of the hero and the world that are open, if both are kept.
pub fn files(root: &Path, open: Open) -> Option<(PathBuf, PathBuf)> {
    Some((hero_file(root, open.hero?), world_file(root, open.world?)))
}

/// What is known of a hero or a world besides what `save.rs` keeps.
#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(default)]
pub struct Card {
    /// A world's seed and its own id. A hero's file holds theirs.
    pub seed: i32,
    pub id: u64,
    /// Seconds since 1970.
    pub played_last: u64,
    /// The old journey this came from.
    from: Option<usize>,
}

impl Default for Card {
    fn default() -> Self {
        Self { seed: FIRST_SEED, id: 0, played_last: 0, from: None }
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Index {
    hero: usize,
    world: usize,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |now| now.as_secs())
}

/// An id that nobody else has: each hasher of the standard library starts from its own chance.
pub fn fresh_id() -> u64 {
    let mut chance = RandomState::new().build_hasher();
    chance.write_u64(now());
    chance.finish().max(1)
}

pub fn roll(dice: u64) -> i32 {
    // Nearby times must not give nearby worlds.
    let mixed = dice.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32;
    ROLLED.0 + (mixed % (ROLLED.1 - ROLLED.0 + 1) as u64) as i32
}

/// A name for a hero who has none yet.
pub fn suggest(dice: u64) -> &'static str {
    words::NAMES[(dice % words::NAMES.len() as u64) as usize]
}

/// A slot is taken as soon as there is anything in its folder, even a file nobody can read.
pub fn taken(root: &Path, shelf: Shelf, slot: usize) -> bool {
    fs::read_dir(folder(root, shelf, slot)).is_ok_and(|mut files| files.next().is_some())
}

pub fn free(root: &Path, shelf: Shelf) -> Option<usize> {
    (1..=SLOTS).find(|slot| !taken(root, shelf, *slot))
}

pub fn card(root: &Path, shelf: Shelf, slot: usize) -> Card {
    save::read::<Card>(&folder(root, shelf, slot).join("card.ron"))
}

/// The hero and the world played last, or else the first there are.
pub fn last(root: &Path) -> (Option<usize>, Option<usize>) {
    let index = save::read::<Index>(&root.join("index.ron"));
    let pick = |shelf, last: usize| Some(last).filter(|slot| (1..=SLOTS).contains(slot) && taken(root, shelf, *slot)).or_else(|| (1..=SLOTS).find(|slot| taken(root, shelf, *slot)));
    (pick(Shelf::Heroes, index.hero), pick(Shelf::Worlds, index.world))
}

/// Marks a hero and a world as those being played. A guest has no world of their own open.
pub fn visit(root: &Path, hero: Option<usize>, world: Option<usize>) -> io::Result<()> {
    let mut index = save::read::<Index>(&root.join("index.ron"));
    for (shelf, slot) in [(Shelf::Heroes, hero), (Shelf::Worlds, world)] {
        let Some(slot) = slot else { continue };
        let card = Card { played_last: now(), ..card(root, shelf, slot) };
        save::write(&folder(root, shelf, slot).join("card.ron"), &card)?;
        match shelf {
            Shelf::Heroes => index.hero = slot,
            Shelf::Worlds => index.world = slot,
        }
    }
    save::write(&root.join("index.ron"), &index)
}

fn free_to_take(root: &Path, shelf: Shelf, slot: usize) -> io::Result<()> {
    if taken(root, shelf, slot) {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, "this slot is taken"));
    }
    Ok(())
}

pub fn new_hero(root: &Path, slot: usize, name: &str) -> io::Result<()> {
    free_to_take(root, Shelf::Heroes, slot)?;
    save::create(&hero_file(root, slot), fresh_id(), name)?;
    visit(root, Some(slot), None)
}

pub fn new_world(root: &Path, slot: usize, seed: i32) -> io::Result<()> {
    free_to_take(root, Shelf::Worlds, slot)?;
    save::write(&folder(root, Shelf::Worlds, slot).join("card.ron"), &Card { seed, id: fresh_id(), played_last: now(), from: None })?;
    visit(root, None, Some(slot))
}

/// Moves a hero or a world aside, where it can be found again.
pub fn erase(root: &Path, shelf: Shelf, slot: usize) -> io::Result<PathBuf> {
    let aside = (1..).map(|n| root.join(format!("erased-{n}"))).find(|aside| !aside.exists()).expect("there is always a free number");
    fs::rename(folder(root, shelf, slot), &aside)?;
    Ok(aside)
}

/// Read without ever repairing or moving the file.
fn look<T: serde::de::DeserializeOwned + Default>(file: &Path) -> T {
    fs::read_to_string(file).ok().and_then(|text| ron::from_str(&text).ok()).unwrap_or_default()
}

#[derive(Deserialize)]
#[serde(default)]
struct OldCard {
    seed: i32,
    played_last: u64,
}

impl Default for OldCard {
    fn default() -> Self {
        Self { seed: FIRST_SEED, played_last: 0 }
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct OldIndex {
    last: usize,
}

/// Where the folder of an old journey was copied to, or the slot where it can be.
fn copy_of(root: &Path, shelf: Shelf, from: usize) -> (usize, bool) {
    let made = (1..=SLOTS).find(|slot| taken(root, shelf, *slot) && card(root, shelf, *slot).from == Some(from));
    match made {
        Some(slot) => (slot, true),
        None => (free(root, shelf).unwrap_or(SLOTS + from), false),
    }
}

/// Copies every old journey, or the one save from before them, into a hero and a world. The old
/// files stay where they are. It is done once, and whatever stops it halfway, it goes on from
/// there: a folder is made aside and only then put in its place, whole.
pub fn migrate(root: &Path) -> io::Result<()> {
    if root.join(MIGRATED).exists() {
        return Ok(());
    }
    let mut old: Vec<(usize, PathBuf)> = (1..=OLD_SLOTS).map(|n| (n, root.join(format!("journey-{n}")))).filter(|(_, folder)| folder.is_dir()).collect();
    let one = !root.join("journeys.ron").exists() && ["save.ron", "map.ron"].iter().any(|name| root.join(name).exists());
    if old.is_empty() && one {
        old.push((1, root.to_path_buf()));
    }
    if old.is_empty() {
        return Ok(());
    }
    let aside = root.join("migrating");
    let _ = fs::remove_dir_all(&aside);
    let mut made = Vec::new();
    for (n, from) in &old {
        let (hero, has_hero) = copy_of(root, Shelf::Heroes, *n);
        let (world, has_world) = copy_of(root, Shelf::Worlds, *n);
        let card: OldCard = look(&from.join("journey.ron"));
        let (mine, land) = (aside.join(format!("hero-{n}")), aside.join(format!("world-{n}")));
        fs::create_dir_all(&mine)?;
        fs::create_dir_all(&land)?;
        let (id, name) = if has_hero { save::identity(&hero_file(root, hero)) } else { (fresh_id(), suggest(*n as u64 - 1).into()) };
        let text = save::convert(&from.join("save.ron"), &mine.join("hero.ron"), id, &name)?;
        if !has_world {
            fs::write(land.join("world.ron"), text)?;
            if from.join("map.ron").exists() {
                fs::copy(from.join("map.ron"), land.join("map.ron"))?;
            }
            save::write(&land.join("card.ron"), &Card { seed: card.seed, id: fresh_id(), played_last: card.played_last, from: Some(*n) })?;
        }
        if !has_hero {
            save::write(&mine.join("card.ron"), &Card { played_last: card.played_last, from: Some(*n), ..default() })?;
            fs::create_dir_all(root.join(Shelf::Heroes.name()))?;
            fs::rename(&mine, folder(root, Shelf::Heroes, hero))?;
        }
        if !has_world {
            fs::create_dir_all(root.join(Shelf::Worlds.name()))?;
            fs::rename(&land, folder(root, Shelf::Worlds, world))?;
        }
        made.push((*n, hero, world));
    }
    let last = look::<OldIndex>(&root.join("journeys.ron")).last;
    let (_, hero, world) = *made.iter().find(|(n, ..)| *n == last).unwrap_or(&made[0]);
    save::write(&root.join("index.ron"), &Index { hero, world })?;
    let _ = fs::remove_dir_all(&aside);
    save::write(&root.join(MIGRATED), &true)
}

/// Everything that knows something of the old world is thrown away, and the land of another one
/// is laid. Nobody is in it yet: see `reset` for one's own, and `coop.rs` for a friend's.
pub fn clear(world: &mut World, seed: i32) {
    land(world, seed);
    let mut things = world.query_filtered::<(Entity, Has<Lasts>, Has<Bound>), (
        Or<(With<Transform>, With<Body>, With<Chest>, With<Lantern>, With<Spring>, With<Fallen>, With<Sprout>, With<Field>, With<Shot>, With<Roots>, With<Blast>, With<Lotus>, With<Sluice>, With<sylva_sim::shrine::Shrine>)>,
        Without<ChildOf>,
    )>();
    let gone: Vec<Entity> = things.iter(world).filter(|(_, lasts, bound)| !lasts || *bound).map(|(thing, ..)| thing).collect();
    for thing in gone {
        // Some go with another.
        let _ = world.try_despawn(thing);
    }
    world.insert_resource(Regions::default());
    world.insert_resource(Tally::default());
    world.insert_resource(Patrols::default());
    world.insert_resource(Chambers::default());
    let held = world.get_resource::<Clock>().and_then(|clock| clock.held);
    world.insert_resource(Clock { held, ..default() });
    world.insert_resource(Slain::default());
    world.insert_resource(Beaten::default());
    world.insert_resource(sylva_sim::night::Beaten::default());
    world.insert_resource(Remnants::default());
    world.insert_resource(Roster::default());
    // A trial or a run of the Roots does not follow into another world. A guest is told the
    // host's again once they have joined.
    world.insert_resource(Trials::default());
    world.insert_resource(Kept::default());
    world.insert_resource(Delve::default());
    world.insert_resource(Stash::default());
    world.insert_resource(Last::default());
    // Nor does an end being shown, or one to come.
    world.remove_resource::<Finale>();
    world.insert_resource(Pending::default());
    world.insert_resource(Luck::new(now() as u32 ^ seed as u32));
    let distance = world.resource::<Orbit>().distance;
    world.insert_resource(Orbit { distance, ..default() });
    world.insert_resource(Lock::default());
    world.insert_resource(Wave::default());
    world.insert_resource(Air::default());
    world.insert_resource(Notices::default());
    world.resource_mut::<Menu>().forget();
    world.resource_mut::<Time<Virtual>>().unpause();
    world.resource_mut::<Messages<Picked>>().clear();
    world.resource_mut::<Messages<Reached>>().clear();
    world.resource_mut::<Messages<Planted>>().clear();
    world.resource_mut::<Messages<Struck>>().clear();
    world.resource_mut::<Messages<Turned>>().clear();
    world.resource_mut::<Messages<Resting>>().clear();
    world.resource_mut::<Messages<Rested>>().clear();
    world.resource_mut::<Messages<Revived>>().clear();
    world.resource_mut::<Messages<Called>>().clear();
    world.resource_mut::<Messages<Over>>().clear();
    world.resource_mut::<Messages<Ended>>().clear();
    world.resource_mut::<Chart>().open(None);
}

/// Lays the land of a seed around nobody, with what is built at the start of it.
pub fn land(world: &mut World, seed: i32) {
    stream::restart(world, sylva_worldgen::Terrain { seed });
    let land = Land::new(seed);
    stream::plant(world, land.home().placements.clone());
    world.insert_resource(Place(land));
}

/// What stands in a world from the start, and is not the land itself.
pub fn built(world: &mut World) {
    if world.run_system_once(crate::scene::bridge).is_err() || world.run_system_once(crate::rest::grow).is_err() {
        error!("the new world could not be made");
    }
}

/// One's own world, with one's own hero in it, as when the game starts.
pub fn reset(world: &mut World, open: Open) {
    clear(world, open.seed);
    world.insert_resource(open);
    let root = root();
    let files = root.as_deref().and_then(|root| files(root, open));
    let mut me = Player(0);
    if let Some((hero, land)) = &files {
        let id = root.as_deref().zip(open.world).map_or(0, |(root, slot)| card(root, Shelf::Worlds, slot).id);
        let (roster, player) = save::prepare(hero, land, id);
        world.insert_resource(roster);
        me = player;
    }
    world.insert_resource(Me(me));
    if world.run_system_once(crate::hero::spawn).is_err() {
        error!("the hero could not be made");
    }
    built(world);
    save::open(world, files);
    let map = root.zip(open.world).map(|(root, slot)| map_file(&root, slot));
    world.resource_mut::<Chart>().open(map);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn folder_for(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("sylva-journey-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// Every file under a folder, with what is in it.
    fn all(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut out = BTreeMap::new();
        for entry in fs::read_dir(folder).unwrap().map(Result::unwrap) {
            if entry.path().is_dir() {
                out.extend(all(&entry.path()));
            } else {
                out.insert(entry.path(), fs::read(entry.path()).unwrap());
            }
        }
        out
    }

    fn untouched(before: &BTreeMap<PathBuf, Vec<u8>>, root: &Path) {
        let now = all(root);
        for (file, bytes) in before {
            assert_eq!(now.get(file), Some(bytes), "{} has changed", file.display());
        }
    }

    #[test]
    fn the_one_save_of_the_first_days_becomes_a_hero_and_a_world() {
        let root = folder_for("oldest");
        migrate(&root).unwrap();
        assert_eq!(last(&root), (None, None), "nothing to copy");
        // As it was written when the world was one clearing.
        fs::write(root.join("save.ron"), "(health_most: 140.0, health: Some(55.0), found: [Frost, Bloom], planted: [Bloom], held: Daggers, opened: [0, 1], heart: true, region: Some(Frost), clothes: [\"SilkHat\"])").unwrap();
        fs::write(root.join("map.ron"), "(rows: [])").unwrap();
        let before = all(&root);
        migrate(&root).unwrap();
        untouched(&before, &root);
        assert_eq!(last(&root), (Some(1), Some(1)));
        let hero = save::hero_facts(&hero_file(&root, 1));
        assert_eq!((hero.weapon, hero.seeds, hero.name.as_str()), (sylva_sim::arms::Weapon::Daggers, 2, words::NAMES[0]));
        let brings = save::visitor(&hero_file(&root, 1));
        assert_eq!((brings.health_most, brings.health, brings.arms.clothes().count(), brings.arms.hearts), (140.0, 55.0, 1, 0));
        let world = save::world_facts(&world_file(&root, 1));
        assert_eq!((world.planted, card(&root, Shelf::Worlds, 1).seed), (1, FIRST_SEED));
        assert_eq!(fs::read(map_file(&root, 1)).unwrap(), b"(rows: [])");
        // The heart-seed that was carried waits in the world for that hero.
        let (roster, me) = save::prepare(&hero_file(&root, 1), &world_file(&root, 1), 5);
        assert_eq!((me, roster.hearts()), (Player(0), 1));
        // Once only, even after it was erased.
        erase(&root, Shelf::Heroes, 1).unwrap();
        migrate(&root).unwrap();
        assert_eq!(last(&root).0, None);
        fs::remove_dir_all(root).unwrap();
    }

    /// Three journeys, one never saved and one that nobody can read.
    fn journeys(root: &Path) {
        for n in 1..=3 {
            let folder = root.join(format!("journey-{n}"));
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("journey.ron"), format!("(seed: {}, played_last: {n})", 100 + n)).unwrap();
        }
        fs::write(root.join("journeys.ron"), "(last: 2)").unwrap();
        fs::write(root.join("save.ron"), "(health_most: 180.0)").unwrap();
        fs::write(root.join("journey-1/save.ron"), "(health_most: 120.0, regions: [((1, 0), Gale)], hand: Some((kind: Daggers, made: Rare, power: 17, slots: 3, does: None)))").unwrap();
        fs::write(root.join("journey-2/save.ron"), "(health_most: ").unwrap();
    }

    #[test]
    fn every_journey_becomes_a_hero_and_a_world() {
        let root = folder_for("journeys");
        journeys(&root);
        let before = all(&root);
        migrate(&root).unwrap();
        untouched(&before, &root);
        assert_eq!(last(&root), (Some(2), Some(2)));
        for n in 1..=3 {
            assert_eq!(card(&root, Shelf::Worlds, n).seed, 100 + n as i32);
            assert_eq!(card(&root, Shelf::Worlds, n).played_last, n as u64);
        }
        assert_eq!(save::hero_facts(&hero_file(&root, 1)).power, 17);
        assert_eq!(save::world_facts(&world_file(&root, 1)).planted, 1);
        // What could not be read is kept beside its hero.
        assert_eq!(fs::read_to_string(folder(&root, Shelf::Heroes, 2).join("old.broken.ron")).unwrap(), "(health_most: ");
        let ids: std::collections::HashSet<_> = (1..=3).map(|n| save::identity(&hero_file(&root, n)).0).collect();
        assert_eq!(ids.len(), 3);
        assert!(free(&root, Shelf::Heroes) == Some(4) && !root.join("migrating").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_copy_that_was_stopped_halfway_is_finished() {
        let root = folder_for("halfway");
        journeys(&root);
        migrate(&root).unwrap();
        let done = all(&root);
        let id = save::identity(&hero_file(&root, 1)).0;
        // As if it had stopped after the first hero: no world yet, and a folder half made.
        fs::remove_file(root.join(MIGRATED)).unwrap();
        fs::remove_dir_all(folder(&root, Shelf::Worlds, 1)).unwrap();
        fs::remove_dir_all(folder(&root, Shelf::Worlds, 3)).unwrap();
        fs::remove_dir_all(folder(&root, Shelf::Heroes, 3)).unwrap();
        fs::create_dir_all(root.join("migrating/hero-3")).unwrap();
        fs::write(root.join("migrating/hero-3/hero.ron"), "(").unwrap();
        migrate(&root).unwrap();
        assert_eq!(save::identity(&hero_file(&root, 1)).0, id, "the hero that was made is the one of the world");
        let (roster, me) = save::prepare(&hero_file(&root, 1), &world_file(&root, 1), 5);
        assert_eq!((me, roster.heroes.len()), (Player(0), 1));
        assert_eq!((free(&root, Shelf::Heroes), free(&root, Shelf::Worlds)), (Some(4), Some(4)), "nothing twice");
        assert_eq!(done[&hero_file(&root, 2)], fs::read(hero_file(&root, 2)).unwrap());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn six_of_each_and_nothing_is_lost() {
        let root = folder_for("slots");
        for slot in 1..=SLOTS {
            assert_eq!((free(&root, Shelf::Heroes), free(&root, Shelf::Worlds)), (Some(slot), Some(slot)));
            new_hero(&root, slot, "Moss").unwrap();
            new_world(&root, slot, 100 + slot as i32).unwrap();
        }
        assert_eq!((free(&root, Shelf::Heroes), last(&root), card(&root, Shelf::Worlds, 2).seed), (None, (Some(6), Some(6)), 102));
        assert!(new_world(&root, 2, 5).is_err() && new_hero(&root, 2, "Ash").is_err(), "never over another");
        visit(&root, Some(2), None).unwrap();
        assert_eq!(last(&root), (Some(2), Some(6)));
        assert!(card(&root, Shelf::Heroes, 2).played_last > 0);
        let first = erase(&root, Shelf::Worlds, 2).unwrap();
        new_world(&root, 2, 5).unwrap();
        let second = erase(&root, Shelf::Worlds, 2).unwrap();
        assert!(first != second && first.join("card.ron").exists() && second.join("card.ron").exists());
        fs::remove_dir_all(root).unwrap();
    }

    /// Whatever is rolled, the first clearing can be played.
    #[test]
    fn every_world_starts_well() {
        let mut seen = std::collections::HashSet::new();
        for dice in 0..60u64 {
            let seed = roll(dice);
            assert!((ROLLED.0..=ROLLED.1).contains(&seed));
            seen.insert(seed);
            let land = Land::new(seed);
            let home = land.home();
            let terrain = land.terrain;
            let start = home.start;
            assert!(!land.blocked(start.xz(), 0.3), "seed {seed}: the hero starts inside something");
            assert!((start.y - terrain.surface(start.x, start.z)).abs() < 0.5, "seed {seed}");
            // The first chest is on the way from the start, two more wait by the glade.
            assert!(home.chests.len() >= 3 && home.chests[0].0.distance(start) < 75.0 && home.chests[1..3].iter().all(|(at, _)| at.distance(home.spawn) < 60.0), "seed {seed}: chests");
            assert!(home.heart_tree.xz().distance(terrain.heart(sylva_worldgen::HOME)) < 1.0, "seed {seed}");
            // The road behind the first heart-tree leads to the clouds, and a canyon is one region away.
            assert_eq!(terrain.biome(IVec2::new(0, -1)), sylva_worldgen::Biome::CloudSea, "seed {seed}");
            assert_eq!(terrain.biome(terrain.first_canyon()), sylva_worldgen::Biome::RedCanyon, "seed {seed}");
            assert_eq!(terrain.first_canyon().abs().element_sum(), 1);
            // The three first roads leave the glade on dry ground.
            for way in [IVec2::X, IVec2::NEG_X, IVec2::Y] {
                let heart = terrain.heart(way);
                assert!(heart.distance(terrain.heart(sylva_worldgen::HOME)) > 100.0, "seed {seed}");
            }
        }
        assert!(seen.len() > 55, "the dice are not loaded");
    }

    #[test]
    fn a_trial_or_a_run_does_not_follow_into_another_world() {
        use sylva_sim::{roots::Run, trials::Trial};
        let mut world = World::new();
        world.insert_resource(stream::Stream::bare());
        world.init_resource::<Orbit>();
        world.init_resource::<Lock>();
        world.init_resource::<Menu>();
        world.init_resource::<Chart>();
        world.init_resource::<Time<Virtual>>();
        world.init_resource::<Messages<Picked>>();
        world.init_resource::<Messages<Reached>>();
        world.init_resource::<Messages<Planted>>();
        world.init_resource::<Messages<Struck>>();
        world.init_resource::<Messages<Turned>>();
        world.init_resource::<Messages<Resting>>();
        world.init_resource::<Messages<Rested>>();
        world.init_resource::<Messages<Revived>>();
        world.init_resource::<Messages<Called>>();
        world.init_resource::<Messages<Over>>();
        world.init_resource::<Messages<Ended>>();
        world.insert_resource(Finale(3.0));
        let temple = world.spawn(Sluice { region: sylva_worldgen::HOME, high: [true; 2], pads: [1, 3], held: [false; 2], hint: None }).id();
        world.write_message(Over { region: sylva_worldgen::HOME, won: true, score: 3, better: true });
        world.write_message(Called { by: Entity::PLACEHOLDER, region: sylva_worldgen::HOME, score: 3 });
        world.insert_resource(Delve { run: Some(Run::before(5, 1, vec![0])) });
        world.insert_resource(Trials { running: Some(Trial { region: sylva_worldgen::HOME, hardships: 0, age: 3.0, heroes: vec![0], came: Vec::new() }) });
        let who = world.spawn_empty().id();
        world.insert_resource(Last(Some(Ended { who, number: 5, depth: 1, seconds: 9.0, lost: true, rows: [None; 4] })));
        clear(&mut world, 8);
        assert!(world.get_entity(temple).is_err(), "a temple does not follow either");
        assert!(world.resource::<Place>().0.floats().is_empty());
        assert_eq!(world.resource::<Delve>().run, None);
        assert_eq!(world.resource::<Trials>().running, None);
        assert!(world.resource::<Last>().0.is_none());
        assert!(!world.contains_resource::<Finale>(), "the end is left too");
        assert!(world.resource::<Messages<Over>>().is_empty() && world.resource::<Messages<Called>>().is_empty());
    }
}
