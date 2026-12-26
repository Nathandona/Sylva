//! Remembers what the hero has earned between two games. One small text file, written again
//! whenever something is gained. Only the game that hosts the hero saves.

use bevy::prelude::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{fs, io, path::{Path, PathBuf}};
use sylva_sim::{
    Place, Player, SimSystems,
    arms::{Arms, BAG, Gear, Knack, POWER_LIMIT, Rank, SLOTS_LIMIT, Seed, Temper, Weapon},
    fight::Vitals,
    loot::{Chest, HEALTH_LIMIT, Luck, SPARED},
    region::Region,
    wear::{Charm, Piece, Wear},
};

/// With `--try`, the hero comes with everything they have, but nothing that happens is kept.
pub struct SavePlugin {
    pub keeps: bool,
}

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        let Some(file) = file("save.ron") else {
            warn!("no folder to save in: this game will not be remembered");
            return;
        };
        app.insert_resource(Slot { file, last: None }).add_systems(PostStartup, load);
        if self.keeps {
            app.add_systems(Update, keep.after(SimSystems));
        }
    }
}

/// Names in the file, so that the order of `Seed` can change.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
enum Name {
    Frost,
    Thorn,
    Bloom,
    Ember,
}

const NAMES: [(Name, Seed); 4] = [(Name::Ember, Seed::Ember), (Name::Frost, Seed::Frost), (Name::Thorn, Seed::Thorn), (Name::Bloom, Seed::Bloom)];

fn name_of(seed: Seed) -> Option<Name> {
    NAMES.iter().find(|(_, other)| *other == seed).map(|(name, _)| *name)
}

fn seed_of(name: Name) -> Option<Seed> {
    NAMES.iter().find(|(other, _)| *other == name).map(|(_, seed)| *seed)
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
enum Held {
    Staff,
    Daggers,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
enum Made {
    Worn,
    Fine,
    Rare,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
enum Does {
    Winter,
    Reaper,
    Spring,
    Harvest,
    Breath,
}

const DOES: [(Does, Knack); 5] =
    [(Does::Winter, Knack::Winter), (Does::Reaper, Knack::Reaper), (Does::Spring, Knack::Spring), (Does::Harvest, Knack::Harvest), (Does::Breath, Knack::Breath)];

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
enum Trait {
    Swift,
    Heavy,
    Light,
    Keen,
}

const TRAITS: [(Trait, Temper); 4] = [(Trait::Swift, Temper::Swift), (Trait::Heavy, Temper::Heavy), (Trait::Light, Temper::Light), (Trait::Keen, Temper::Keen)];

/// A piece of clothing, by its names in `Wear` and `Charm`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Cloth {
    wear: String,
    gain: u32,
    charm: Option<String>,
    worn: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
struct Tool {
    kind: Held,
    made: Made,
    power: u32,
    slots: usize,
    does: Option<Does>,
    #[serde(default)]
    temper: Option<(Trait, u32)>,
}

impl Tool {
    fn of(gear: &Gear) -> Self {
        Self {
            kind: if gear.kind == Weapon::Daggers { Held::Daggers } else { Held::Staff },
            made: match gear.rank {
                Rank::Worn => Made::Worn,
                Rank::Fine => Made::Fine,
                Rank::Rare => Made::Rare,
            },
            power: gear.power,
            slots: gear.slots,
            does: gear.knack.and_then(|knack| DOES.iter().find(|(_, other)| *other == knack)).map(|(does, _)| *does),
            temper: gear.temper.and_then(|(temper, much)| TRAITS.iter().find(|(_, other)| *other == temper).map(|(name, _)| (*name, much))),
        }
    }

    fn gear(self) -> Gear {
        Gear {
            kind: weapon(self.kind),
            rank: match self.made {
                Made::Worn => Rank::Worn,
                Made::Fine => Rank::Fine,
                Made::Rare => Rank::Rare,
            },
            power: self.power.clamp(1, POWER_LIMIT),
            slots: self.slots.clamp(1, SLOTS_LIMIT),
            knack: self.does.and_then(|does| DOES.iter().find(|(other, _)| *other == does)).map(|(_, knack)| *knack),
            temper: self.temper.and_then(|(name, much)| {
                let temper = TRAITS.iter().find(|(other, _)| *other == name)?.1;
                Some((temper, much.clamp(temper.range().0, temper.range().1)))
            }),
        }
    }
}

fn weapon(kind: Held) -> Weapon {
    if kind == Held::Daggers { Weapon::Daggers } else { Weapon::Staff }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
struct Save {
    health_most: f32,
    found: Vec<Name>,
    /// The oldest first.
    planted: Vec<Name>,
    /// All that was known of weapons before they could be found.
    #[serde(skip_serializing)]
    held: Held,
    hand: Option<Tool>,
    bag: Vec<Tool>,
    /// The one that waits at the root.
    rested: Option<Tool>,
    /// Chests already opened, by their place in the clearing.
    opened: Vec<usize>,
    /// A heart-seed that waits to be planted, and what grows in the heart-tree.
    heart: bool,
    region: Option<Name>,
    /// Clothes from before they had numbers, and those of now.
    #[serde(skip_serializing)]
    clothes: Vec<String>,
    wardrobe: Vec<Cloth>,
    /// Enemies and stalkers beaten since the last weapon.
    awaited: (u32, u32),
}

impl Default for Save {
    fn default() -> Self {
        Self { health_most: 100.0, found: Vec::new(), planted: Vec::new(), held: Held::Staff, hand: None, bag: Vec::new(), rested: None, opened: Vec::new(), heart: false, region: None, clothes: Vec::new(), wardrobe: Vec::new(), awaited: (0, SPARED) }
    }
}

impl Save {
    fn of(arms: &Arms, vitals: &Vitals) -> Self {
        Self {
            health_most: vitals.health_most,
            found: Seed::ALL.into_iter().filter(|seed| arms.found.has(*seed)).filter_map(name_of).collect(),
            planted: arms.planted().filter_map(name_of).collect(),
            held: Held::Staff,
            hand: Some(Tool::of(&arms.gear)),
            bag: arms.bag.iter().map(Tool::of).collect(),
            rested: arms.rested.as_ref().map(Tool::of),
            opened: Vec::new(),
            heart: arms.heart,
            region: None,
            clothes: Vec::new(),
            wardrobe: {
                let worn = arms.clothes().count() - arms.folded.len();
                let cloth = |(i, piece): (usize, Piece)| Cloth { wear: format!("{:?}", piece.wear), gain: piece.gain, charm: piece.charm.map(|charm| format!("{charm:?}")), worn: i < worn };
                arms.clothes().enumerate().map(cloth).collect()
            },
            awaited: (0, SPARED),
        }
    }

    /// Whatever the file says, nobody gets more than the game can give.
    fn give(&self, arms: &mut Arms, vitals: &mut Vitals) {
        let hand = self.hand.map_or(Gear::worn(weapon(self.held)), Tool::gear);
        *arms = Arms::new(hand.kind);
        arms.gear = hand;
        for gear in self.bag.iter().map(|tool| tool.gear()) {
            if arms.has_room(gear.kind) {
                arms.bag.push(gear);
            }
        }
        arms.rested = self.rested.map(Tool::gear);
        arms.heart = self.heart;
        let known = |name: &str| Wear::ALL.into_iter().find(|wear| format!("{wear:?}") == name);
        for cloth in &self.wardrobe {
            let Some(wear) = known(&cloth.wear) else { continue };
            let (least, most) = wear.range();
            let charm = Charm::ALL.into_iter().find(|charm| cloth.charm.as_deref() == Some(&format!("{charm:?}")));
            let piece = Piece { wear, gain: cloth.gain.clamp(least, most), charm };
            if cloth.worn && arms.outfit.at(wear.spot()).is_none() {
                arms.outfit.put(piece);
            } else if arms.folded.len() < BAG {
                // Even beside a full bag: clothes had a place of their own before, and none is lost.
                arms.folded.push(piece);
            }
        }
        for wear in self.clothes.iter().filter_map(|name| known(name)) {
            if arms.best(wear).is_none() {
                arms.folded.push(Piece::plain(wear));
            }
        }
        // Everyone has at least a worn one of each.
        for kind in [Weapon::Staff, Weapon::Daggers] {
            if arms.gear.kind != kind && arms.bag.iter().all(|gear| gear.kind != kind) {
                arms.bag.push(Gear::worn(kind));
            }
        }
        for seed in self.found.iter().copied().filter_map(seed_of) {
            if !arms.found.has(seed) {
                arms.found.toggle(seed);
            }
        }
        for seed in self.planted.iter().copied().filter_map(seed_of) {
            if !arms.seeds.has(seed) {
                arms.plant(seed);
            }
        }
        vitals.health_most = if self.health_most.is_finite() { self.health_most.clamp(100.0, HEALTH_LIMIT) } else { 100.0 };
        vitals.health = vitals.health_most;
    }
}

#[derive(Resource)]
pub struct Slot {
    file: PathBuf,
    last: Option<Save>,
}

/// Where one of the game's files goes.
pub fn file(name: &str) -> Option<PathBuf> {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let folder = if cfg!(windows) {
        set("APPDATA")
    } else {
        set("XDG_DATA_HOME").or_else(|| Some(set("HOME")?.join(".local/share")))
    };
    Some(folder?.join("sylva").join(name))
}

pub fn read<T: DeserializeOwned + Default>(file: &Path) -> T {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                warn!("cannot read {}: {error}", file.display());
            }
            return T::default();
        }
    };
    ron::from_str(&text).unwrap_or_else(|error| {
        // Kept aside, as the next save would replace it.
        let aside = file.with_extension("broken.ron");
        warn!("cannot understand {}: {error}. It was moved to {}", file.display(), aside.display());
        if let Err(error) = fs::rename(file, &aside) {
            warn!("could not move it: {error}");
        }
        T::default()
    })
}

/// Writes beside the old file, then swaps them: a crash cannot leave half a save.
pub fn write(file: &Path, save: &impl Serialize) -> io::Result<()> {
    let text = ron::ser::to_string_pretty(save, default()).map_err(io::Error::other)?;
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let fresh = file.with_extension("new.ron");
    fs::write(&fresh, text)?;
    fs::rename(fresh, file)
}

fn which(place: &Place, chest: &Chest) -> Option<usize> {
    place.0.chests.iter().position(|(at, _)| *at == chest.at)
}

#[allow(clippy::too_many_arguments)]
pub fn load(
    mut slot: ResMut<Slot>,
    mut heroes: Query<(&Player, &mut Arms, &mut Vitals)>,
    mut chests: Query<&mut Chest>,
    place: Option<Res<Place>>,
    luck: Option<ResMut<Luck>>,
    region: Option<ResMut<Region>>,
) {
    let Some((_, mut arms, mut vitals)) = heroes.iter_mut().find(|(player, ..)| **player == Player(0)) else { return };
    let save = read::<Save>(&slot.file);
    save.give(&mut arms, &mut vitals);
    if let Some(place) = place {
        for mut chest in chests.iter_mut().filter(|chest| which(&place, chest).is_some_and(|which| save.opened.contains(&which))) {
            chest.was_opened(&arms);
        }
    }
    if let Some(mut luck) = luck {
        luck.resume(save.awaited);
    }
    if let Some(mut region) = region
        && save.region.is_some()
    {
        region.planted = save.region.and_then(seed_of);
    }
    slot.last = Some(Save { region: save.region, opened: save.opened, awaited: (save.awaited.0, save.awaited.1.min(SPARED)), ..Save::of(&arms, &vitals) });
}

fn keep(mut slot: ResMut<Slot>, heroes: Query<(&Player, &Arms, &Vitals)>, chests: Query<&Chest>, place: Option<Res<Place>>, luck: Option<Res<Luck>>, region: Option<Res<Region>>) {
    let Some((_, arms, vitals)) = heroes.iter().find(|(player, ..)| **player == Player(0)) else { return };
    // Those opened before stay so, even if a seed waits in them again.
    let mut opened = slot.last.as_ref().map_or(Vec::new(), |last| last.opened.clone());
    if let Some(place) = place {
        opened.extend(chests.iter().filter(|chest| chest.open).filter_map(|chest| which(&place, chest)));
        opened.sort_unstable();
        opened.dedup();
    }
    let region = region.and_then(|region| region.planted).and_then(name_of);
    let now = Save { region, opened, awaited: luck.map_or((0, SPARED), |luck| luck.awaited()), ..Save::of(arms, vitals) };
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
    use sylva_sim::wear::Spot;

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
        // One worn, one that waits, and one place left bare.
        [Wear::SilkHat, Wear::BarkHat, Wear::BarkHat, Wear::SilkBoots].into_iter().for_each(|wear| arms.receive(Piece { charm: Some(Charm::Dew), ..Piece::plain(wear) }));
        arms.put_on(1);
        arms.take_off(Spot::Boots);
        let (outfit, folded) = (arms.outfit, arms.folded.clone());
        arms.gear = Gear { kind: Weapon::Daggers, rank: Rank::Rare, power: 17, slots: 3, knack: Some(Knack::Spring), temper: Some((Temper::Keen, 33)) };
        arms.bag = vec![Gear { power: 12, ..Gear::worn(Weapon::Staff) }];
        let gear = arms.gear;
        let save = Save::of(&arms, &vitals);
        write(&file, &save).unwrap();

        let (mut arms, mut vitals) = hero();
        read::<Save>(&file).give(&mut arms, &mut vitals);
        assert_eq!(Save::of(&arms, &vitals), save);
        assert_eq!((vitals.health, arms.outfit, arms.folded), (140.0, outfit, folded));
        assert_eq!((arms.gear, arms.bag[0].power, arms.bag.len()), (gear, 12, 1));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_broken_save_is_kept_aside() {
        let folder = folder("broken");
        let file = folder.join("save.ron");
        assert_eq!(read::<Save>(&file), Save::default());
        fs::write(&file, "(health_most: ").unwrap();
        assert_eq!(read::<Save>(&file), Save::default());
        // From before there was a choice of weapons.
        fs::write(&file, "(health_most: 120.0, found: [Frost, Bloom], planted: [Frost, Bloom], held: Daggers)").unwrap();
        let old: Save = read(&file);
        let (mut arms, mut vitals) = hero();
        old.give(&mut arms, &mut vitals);
        assert_eq!((vitals.health_most, arms.gear, arms.bag), (120.0, Gear::worn(Weapon::Daggers), vec![Gear::worn(Weapon::Staff)]));
        // Worn daggers only have room for the last one.
        assert!(arms.seeds.has(Seed::Bloom) && !arms.seeds.has(Seed::Frost));
        fs::remove_file(&file).unwrap();
        assert!(!file.exists() && folder.join("save.broken.ron").exists());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn nobody_gets_more_than_the_game_gives() {
        let (mut arms, mut vitals) = hero();
        let cheat = Tool { kind: Held::Staff, made: Made::Rare, power: 900, slots: 40, does: None, temper: Some((Trait::Swift, 900)) };
        Save { health_most: 9000.0, found: vec![Name::Frost], planted: vec![Name::Thorn], hand: Some(cheat), bag: vec![cheat; 99], ..default() }.give(&mut arms, &mut vitals);
        assert_eq!(vitals.health_most, HEALTH_LIMIT);
        assert!(arms.found.has(Seed::Frost) && !arms.seeds.has(Seed::Thorn));
        assert_eq!(arms.gear.temper, Some((Temper::Swift, Temper::Swift.range().1)));
        assert_eq!((arms.gear.power, arms.gear.slots, arms.bag.len()), (POWER_LIMIT, SLOTS_LIMIT, BAG + 1));
        assert!(arms.other().is_some());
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

    #[test]
    fn chests_stay_open() {
        use sylva_sim::loot::settle;
        let folder = folder("chests");
        let game = || {
            let mut app = App::new();
            app.insert_resource(Slot { file: folder.join("save.ron"), last: None })
                .insert_resource(Place(sylva_worldgen::clearing::Clearing::new(7)))
                .init_resource::<Luck>()
                .init_resource::<Region>()
                .add_systems(Startup, (settle, |mut commands: Commands| drop(commands.spawn((Player(0), hero())))))
                .add_systems(PostStartup, load)
                .add_systems(Update, keep);
            app.update();
            app
        };
        let open = |app: &mut App| {
            let world = app.world_mut();
            world.query::<&Chest>().iter(world).map(|chest| chest.open).collect::<Vec<_>>()
        };
        let mut first = game();
        let world = first.world_mut();
        world.query::<&mut Chest>().iter_mut(world).for_each(|mut chest| chest.open = true);
        first.update();
        // Each still holds a seed and a piece of clothing that were not taken.
        assert_eq!(open(&mut game()), [false, false, false]);
        let mut third = game();
        third.world_mut().resource_mut::<Luck>().resume((12, 3));
        third.world_mut().resource_mut::<Region>().planted = Some(Seed::Bloom);
        let world = third.world_mut();
        let mut arms = world.query::<&mut Arms>().single_mut(world).unwrap();
        [Seed::Ember, Seed::Frost, Seed::Thorn].into_iter().for_each(|seed| arms.found.toggle(seed));
        [Wear::SilkHat, Wear::LeatherBoots, Wear::BarkCloak].into_iter().for_each(|wear| { arms.receive(Piece::plain(wear)); });
        third.update();
        let mut fourth = game();
        assert_eq!(open(&mut fourth), [true, true, true]);
        assert_eq!(fourth.world().resource::<Luck>().awaited(), (12, 3));
        assert_eq!(fourth.world().resource::<Region>().planted, Some(Seed::Bloom));
        fs::remove_dir_all(&folder).unwrap();
    }
}
