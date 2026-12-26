//! Remembers what the hero has earned between two games. One small text file, written again
//! whenever something is gained. Only the game that hosts the hero saves.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::{Path, PathBuf}};
use sylva_sim::{
    Player, SimSystems,
    arms::{Arms, Seed, Seeds, Weapon},
    fight::Vitals,
    loot::HEALTH_LIMIT,
};

pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        let Some(file) = file() else {
            warn!("no folder to save in: this game will not be remembered");
            return;
        };
        app.insert_resource(Slot { file, last: None }).add_systems(PostStartup, load).add_systems(Update, keep.after(SimSystems));
    }
}

/// Names in the file, so that the order of `Seed` can change.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
enum Name {
    Frost,
    Thorn,
    Bloom,
}

const NAMES: [(Name, Seed); 3] = [(Name::Frost, Seed::Frost), (Name::Thorn, Seed::Thorn), (Name::Bloom, Seed::Bloom)];

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
enum Held {
    Staff,
    Daggers,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
struct Save {
    health_most: f32,
    found: Vec<Name>,
    planted: Vec<Name>,
    /// The other one waits at the heart-tree.
    held: Held,
}

impl Default for Save {
    fn default() -> Self {
        Self { health_most: 100.0, found: Vec::new(), planted: Vec::new(), held: Held::Staff }
    }
}

impl Save {
    fn of(arms: &Arms, vitals: &Vitals) -> Self {
        let names = |seeds: Seeds| NAMES.iter().filter(|(_, seed)| seeds.has(*seed)).map(|(name, _)| *name).collect();
        let held = if arms.weapon == Weapon::Daggers { Held::Daggers } else { Held::Staff };
        Self { health_most: vitals.health_most, found: names(arms.found), planted: names(arms.seeds), held }
    }

    /// Whatever the file says, nobody gets more than the game can give.
    fn give(&self, arms: &mut Arms, vitals: &mut Vitals) {
        (arms.found, arms.seeds) = default();
        for (_, seed) in NAMES.iter().filter(|(name, _)| self.found.contains(name)) {
            arms.found.toggle(*seed);
        }
        for (_, seed) in NAMES.iter().filter(|(name, seed)| self.planted.contains(name) && arms.found.has(*seed)) {
            arms.seeds.toggle(*seed);
        }
        let (weapon, other) = match self.held {
            Held::Staff => (Weapon::Staff, Weapon::Daggers),
            Held::Daggers => (Weapon::Daggers, Weapon::Staff),
        };
        (arms.weapon, arms.other) = (weapon, Some(other));
        vitals.health_most = if self.health_most.is_finite() { self.health_most.clamp(100.0, HEALTH_LIMIT) } else { 100.0 };
        vitals.health = vitals.health_most;
    }
}

#[derive(Resource)]
struct Slot {
    file: PathBuf,
    last: Option<Save>,
}

fn file() -> Option<PathBuf> {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let folder = if cfg!(windows) {
        set("APPDATA")
    } else {
        set("XDG_DATA_HOME").or_else(|| Some(set("HOME")?.join(".local/share")))
    };
    Some(folder?.join("sylva/save.ron"))
}

fn read(file: &Path) -> Save {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                warn!("cannot read {}: {error}", file.display());
            }
            return Save::default();
        }
    };
    ron::from_str(&text).unwrap_or_else(|error| {
        // Kept aside, as the next save would replace it.
        let aside = file.with_extension("broken.ron");
        warn!("cannot understand {}: {error}. It was moved to {}", file.display(), aside.display());
        if let Err(error) = fs::rename(file, &aside) {
            warn!("could not move it: {error}");
        }
        Save::default()
    })
}

/// Writes beside the old file, then swaps them: a crash cannot leave half a save.
fn write(file: &Path, save: &Save) -> io::Result<()> {
    let text = ron::ser::to_string_pretty(save, default()).map_err(io::Error::other)?;
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let fresh = file.with_extension("new.ron");
    fs::write(&fresh, text)?;
    fs::rename(fresh, file)
}

fn load(mut slot: ResMut<Slot>, mut heroes: Query<(&Player, &mut Arms, &mut Vitals)>) {
    let Some((_, mut arms, mut vitals)) = heroes.iter_mut().find(|(player, ..)| **player == Player(0)) else { return };
    read(&slot.file).give(&mut arms, &mut vitals);
    slot.last = Some(Save::of(&arms, &vitals));
}

fn keep(mut slot: ResMut<Slot>, heroes: Query<(&Player, &Arms, &Vitals)>) {
    let Some((_, arms, vitals)) = heroes.iter().find(|(player, ..)| **player == Player(0)) else { return };
    let now = Save::of(arms, vitals);
    if slot.last.as_ref() == Some(&now) {
        return;
    }
    if let Err(error) = write(&slot.file, &now) {
        warn!("could not save to {}: {error}", slot.file.display());
    }
    slot.last = Some(now);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hero() -> (Arms, Vitals) {
        (Arms::hero(), Vitals::hero(Vec3::ZERO))
    }

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("sylva-test-{}-{name}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_save_gives_back_what_was_earned() {
        let folder = folder("round");
        let file = folder.join("deeper/save.ron");
        let (mut arms, mut vitals) = hero();
        arms.found.toggle(Seed::Frost);
        arms.found.toggle(Seed::Bloom);
        arms.seeds.toggle(Seed::Bloom);
        vitals.health_most = 140.0;
        (arms.weapon, arms.other) = (Weapon::Daggers, Some(Weapon::Staff));
        let save = Save::of(&arms, &vitals);
        write(&file, &save).unwrap();

        let (mut arms, mut vitals) = hero();
        read(&file).give(&mut arms, &mut vitals);
        assert_eq!(Save::of(&arms, &vitals), save);
        assert_eq!(vitals.health, 140.0);
        assert_eq!((arms.weapon, arms.other), (Weapon::Daggers, Some(Weapon::Staff)));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_broken_save_is_kept_aside() {
        let folder = folder("broken");
        let file = folder.join("save.ron");
        assert_eq!(read(&file), Save::default());
        fs::write(&file, "(health_most: ").unwrap();
        assert_eq!(read(&file), Save::default());
        // From before there was a choice of weapons.
        fs::write(&file, "(health_most: 120.0, found: [Frost])").unwrap();
        let old = read(&file);
        assert_eq!((old.health_most, old.held), (120.0, Held::Staff));
        fs::remove_file(&file).unwrap();
        assert!(!file.exists() && folder.join("save.broken.ron").exists());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn nobody_gets_more_than_the_game_gives() {
        let (mut arms, mut vitals) = hero();
        Save { health_most: 9000.0, found: vec![Name::Frost], planted: vec![Name::Thorn], held: Held::Staff }.give(&mut arms, &mut vitals);
        assert_eq!(vitals.health_most, HEALTH_LIMIT);
        assert!(arms.found.has(Seed::Frost) && !arms.seeds.has(Seed::Thorn));
    }

    #[test]
    fn a_second_game_starts_where_the_first_ended() {
        let folder = folder("games");
        let game = || {
            let mut app = App::new();
            app.insert_resource(Slot { file: folder.join("save.ron"), last: None })
                .add_systems(Startup, |mut commands: Commands| drop(commands.spawn((Player(0), hero()))))
                .add_systems(PostStartup, load)
                .add_systems(Update, keep);
            app.update();
            app
        };
        let mut first = game();
        assert!(!folder.join("save.ron").exists(), "nothing to save yet");
        let world = first.world_mut();
        world.query::<&mut Arms>().single_mut(world).unwrap().found.toggle(Seed::Thorn);
        world.query::<&mut Vitals>().single_mut(world).unwrap().health_most = 120.0;
        first.update();

        let mut second = game();
        let world = second.world_mut();
        assert!(world.query::<&Arms>().single(world).unwrap().found.has(Seed::Thorn));
        assert_eq!(world.query::<&Vitals>().single(world).unwrap().health, 120.0);
        fs::remove_dir_all(&folder).unwrap();
    }
}
