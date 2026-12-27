//! Several journeys, each in a folder of its own with its hero, its chart and the seed of its
//! world, and the way from one to another without closing the game. Nothing is ever deleted: what
//! is erased is moved aside, and what was saved before there were journeys is copied, not moved.

use crate::{camera::{Lock, Orbit}, chart::Chart, grown::{Air, Wave}, menu::Menu, notice::Notices, save, stream};
use bevy::{ecs::system::RunSystemOnce, prelude::*};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};
use sylva_sim::{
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
    wild::Reached,
};
use sylva_worldgen::World as Land;

pub const SLOTS: usize = 3;
/// The world everyone had before there was a choice.
pub const FIRST_SEED: i32 = 7;
/// Seeds that are rolled have five figures, short enough to tell a friend.
const ROLLED: (i32, i32) = (10_000, 99_999);
const SAVE: &str = "save.ron";
const MAP: &str = "map.ron";

/// The title screen is up: nothing that happens is kept.
#[derive(Resource)]
pub struct AtTitle;

/// Was there when the game had started, and stays from one world to the next.
#[derive(Component)]
struct Lasts;

/// Belongs to one world, though it was made when the game started.
#[derive(Component)]
pub struct Bound;

/// The journey that is loaded, if it is one that is kept, and its world.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Open {
    pub slot: Option<usize>,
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

/// Where all the journeys are.
pub fn root() -> Option<PathBuf> {
    save::file("journeys.ron").and_then(|file| file.parent().map(Path::to_path_buf))
}

pub fn folder(root: &Path, slot: usize) -> PathBuf {
    root.join(format!("journey-{slot}"))
}

pub fn save_file(root: &Path, slot: usize) -> PathBuf {
    folder(root, slot).join(SAVE)
}

pub fn map_file(root: &Path, slot: usize) -> PathBuf {
    folder(root, slot).join(MAP)
}

/// What is known of a journey besides what `save.rs` keeps.
#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(default)]
struct Card {
    seed: i32,
    /// Seconds since 1970.
    played_last: u64,
}

impl Default for Card {
    fn default() -> Self {
        Self { seed: FIRST_SEED, played_last: 0 }
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Index {
    last: usize,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |now| now.as_secs())
}

pub fn roll(dice: u64) -> i32 {
    // Nearby times must not give nearby worlds.
    let mixed = dice.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32;
    ROLLED.0 + (mixed % (ROLLED.1 - ROLLED.0 + 1) as u64) as i32
}

/// A slot is taken as soon as there is anything in its folder, even a file nobody can read.
pub fn taken(root: &Path, slot: usize) -> bool {
    fs::read_dir(folder(root, slot)).is_ok_and(|mut files| files.next().is_some())
}

#[cfg(test)]
fn free(root: &Path) -> Option<usize> {
    (1..=SLOTS).find(|slot| !taken(root, *slot))
}

pub fn seed(root: &Path, slot: usize) -> i32 {
    save::read::<Card>(&folder(root, slot).join("journey.ron")).seed
}

pub fn played_last(root: &Path, slot: usize) -> u64 {
    save::read::<Card>(&folder(root, slot).join("journey.ron")).played_last
}

/// The journey played last, or else the first there is.
pub fn last(root: &Path) -> Option<usize> {
    let last = save::read::<Index>(&root.join("journeys.ron")).last;
    Some(last).filter(|slot| (1..=SLOTS).contains(slot) && taken(root, *slot)).or_else(|| (1..=SLOTS).find(|slot| taken(root, *slot)))
}

/// Marks a journey as the one being played.
pub fn visit(root: &Path, slot: usize) -> io::Result<()> {
    let card = Card { seed: seed(root, slot), played_last: now() };
    save::write(&folder(root, slot).join("journey.ron"), &card)?;
    save::write(&root.join("journeys.ron"), &Index { last: slot })
}

/// A new journey, in a slot that is free.
pub fn begin(root: &Path, slot: usize, seed: i32) -> io::Result<()> {
    if taken(root, slot) {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, "this journey is taken"));
    }
    save::write(&folder(root, slot).join("journey.ron"), &Card { seed, played_last: now() })?;
    save::write(&root.join("journeys.ron"), &Index { last: slot })
}

/// Moves a journey aside, where it can be found again.
pub fn erase(root: &Path, slot: usize) -> io::Result<PathBuf> {
    let aside = (1..).map(|n| root.join(format!("erased-{n}"))).find(|aside| !aside.exists()).expect("there is always a free number");
    fs::rename(folder(root, slot), &aside)?;
    Ok(aside)
}

/// Copies the one save there was into the first journey. The old files stay where they are.
pub fn migrate(root: &Path) -> io::Result<()> {
    let old = [SAVE, MAP].map(|name| root.join(name));
    if root.join("journeys.ron").exists() || folder(root, 1).exists() || old.iter().all(|file| !file.exists()) {
        return Ok(());
    }
    // All of it, or nothing.
    let fresh = root.join("journey-1.new");
    fs::create_dir_all(&fresh)?;
    for file in old.iter().filter(|file| file.exists()) {
        fs::copy(file, fresh.join(file.file_name().expect("named above")))?;
    }
    save::write(&fresh.join("journey.ron"), &Card { seed: FIRST_SEED, played_last: now() })?;
    fs::rename(fresh, folder(root, 1))?;
    save::write(&root.join("journeys.ron"), &Index { last: 1 })
}

/// Everything that knows something of the old world is thrown away or made again, and the journey
/// is loaded as when the game starts.
pub fn reset(world: &mut World, open: Open) {
    stream::restart(world, sylva_worldgen::Terrain { seed: open.seed });
    let mut things = world.query_filtered::<(Entity, Has<Lasts>, Has<Bound>), (
        Or<(With<Transform>, With<Body>, With<Chest>, With<Lantern>, With<Spring>, With<Fallen>, With<Sprout>, With<Field>, With<Shot>, With<Roots>, With<Blast>, With<Lotus>)>,
        Without<ChildOf>,
    )>();
    let gone: Vec<Entity> = things.iter(world).filter(|(_, lasts, bound)| !lasts || *bound).map(|(thing, ..)| thing).collect();
    for thing in gone {
        // Some go with another.
        let _ = world.try_despawn(thing);
    }

    let land = Land::new(open.seed);
    stream::plant(world, land.home().placements.clone());
    world.insert_resource(open);
    world.insert_resource(Place(land));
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
    world.insert_resource(Luck::new(now() as u32 ^ open.seed as u32));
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

    let failed = world.run_system_once(crate::hero::spawn).is_err()
        || world.run_system_once(crate::scene::bridge).is_err()
        || world.run_system_once(crate::rest::grow).is_err();
    if failed {
        error!("the new world could not be made");
    }
    let root = root().zip(open.slot);
    save::open(world, root.as_ref().map(|(root, slot)| save_file(root, *slot)));
    world.resource_mut::<Chart>().open(root.map(|(root, slot)| map_file(&root, slot)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder_for(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("sylva-journey-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_old_save_becomes_the_first_journey_and_stays() {
        let root = folder_for("migrate");
        migrate(&root).unwrap();
        assert_eq!((last(&root), free(&root)), (None, Some(1)), "nothing to copy");
        fs::write(root.join(SAVE), "(health_most: 120.0)").unwrap();
        fs::write(root.join(MAP), "(rows: [])").unwrap();
        migrate(&root).unwrap();
        assert_eq!((last(&root), seed(&root, 1), free(&root)), (Some(1), FIRST_SEED, Some(2)));
        for name in [SAVE, MAP] {
            assert_eq!(fs::read(root.join(name)).unwrap(), fs::read(folder(&root, 1).join(name)).unwrap());
        }
        // Once only, even after it was erased.
        fs::write(save_file(&root, 1), "(health_most: 140.0)").unwrap();
        migrate(&root).unwrap();
        assert_eq!(fs::read_to_string(save_file(&root, 1)).unwrap(), "(health_most: 140.0)");
        erase(&root, 1).unwrap();
        migrate(&root).unwrap();
        assert_eq!(last(&root), None);
        assert!(root.join(SAVE).exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn three_slots_and_nothing_is_lost() {
        let root = folder_for("slots");
        for slot in 1..=SLOTS {
            assert_eq!(free(&root), Some(slot));
            begin(&root, slot, 100 + slot as i32).unwrap();
        }
        assert_eq!((free(&root), last(&root), seed(&root, 2)), (None, Some(3), 102));
        assert!(begin(&root, 2, 5).is_err(), "never over another");
        visit(&root, 2).unwrap();
        assert_eq!((last(&root), seed(&root, 2)), (Some(2), 102));
        assert!(played_last(&root, 2) > 0);
        let first = erase(&root, 2).unwrap();
        assert_eq!((free(&root), last(&root)), (Some(2), Some(1)));
        begin(&root, 2, 5).unwrap();
        let second = erase(&root, 2).unwrap();
        assert!(first != second && first.join("journey.ron").exists() && second.join("journey.ron").exists());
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
}
