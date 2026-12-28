//! Remembers what the hero has earned between two games. One small text file, written again
//! whenever something is gained. Only the game that hosts the hero saves.

use crate::journey;
use bevy::{ecs::system::RunSystemOnce, prelude::*};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{fs, io, path::{Path, PathBuf}};
use sylva_sim::{
    loot::Gift,
    mastery::Mastery,
    ending::Tally,
    Body, Place, Player, SimSystems,
    arms::{Arms, BAGS, Gear, Knack, POWER_LIMIT, Rank, SLOTS_LIMIT, Seed, Temper, Weapon},
    fight::Vitals,
    hours::Clock,
    loot::{HEALTH_LIMIT, Luck, SPARED},
    spell::SAP_MOST,
    region::Regions,
    risk::{Beaten, Flasks, Remnant, Remnants},
    wear::{Charm, Piece, Wear},
    wild::Lair,
};
use sylva_worldgen::{HOME, RegionId, Site};

/// With `--try`, the hero comes with everything they have, but nothing that happens is kept.
pub struct SavePlugin {
    pub keeps: bool,
    /// The save of the journey that is loaded, if there is one.
    pub file: Option<PathBuf>,
}

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        if let Some(file) = self.file.clone() {
            app.insert_resource(Slot { file, last: None });
        }
        app.add_systems(PostStartup, load.run_if(resource_exists::<Slot>));
        if self.keeps {
            app.add_systems(Update, keep.after(SimSystems).run_if(resource_exists::<Slot>.and_then(not(resource_exists::<journey::AtTitle>))));
            keep_on_closing(app);
        }
    }
}

/// More than there are guardians within a year of walking.
const HEARTS_LIMIT: u32 = 99;

/// Names in the file, so that the order of `Seed` can change.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
enum Name {
    Frost,
    Thorn,
    Bloom,
    Ember,
    Gale,
}

const NAMES: [(Name, Seed); 5] = [(Name::Ember, Seed::Ember), (Name::Frost, Seed::Frost), (Name::Thorn, Seed::Thorn), (Name::Bloom, Seed::Bloom), (Name::Gale, Seed::Gale)];

fn name_of(seed: Seed) -> Option<Name> {
    NAMES.iter().find(|(_, other)| *other == seed).map(|(name, _)| *name)
}

fn seed_of(name: Name) -> Option<Seed> {
    NAMES.iter().find(|(other, _)| *other == name).map(|(_, seed)| *seed)
}

/// What was done and chosen of mastery, and how far each feat is.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
struct Feats {
    done: u16,
    picks: Vec<u8>,
    counts: Vec<u8>,
}

impl Feats {
    fn of(mastery: &Mastery) -> Self {
        Self { done: mastery.done, picks: mastery.picks.to_vec(), counts: mastery.counts.to_vec() }
    }

    fn give(&self) -> Mastery {
        let mut mastery = Mastery::default();
        mastery.done = self.done;
        for (to, from) in mastery.picks.iter_mut().zip(&self.picks) {
            *to = (*from).min(2);
        }
        for (to, from) in mastery.counts.iter_mut().zip(&self.counts) {
            *to = *from;
        }
        mastery
    }
}

/// Something owed: the region, whether it is the weapon of a planted one, what it is (a weapon
/// or a piece of clothing), and where.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Waiting {
    #[serde(default)]
    owner: Option<u8>,
    region: (i32, i32),
    grown: bool,
    #[serde(default)]
    tool: Option<Tool>,
    #[serde(default)]
    cloth: Option<Cloth>,
    at: (f32, f32, f32),
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
enum Held {
    Staff,
    Daggers,
    Sword,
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
    Rime,
    Barbed,
    Nectar,
    Sunder,
    Squall,
}

const DOES: [(Does, Knack); 10] = [
    (Does::Winter, Knack::Winter), (Does::Reaper, Knack::Reaper), (Does::Spring, Knack::Spring), (Does::Harvest, Knack::Harvest), (Does::Breath, Knack::Breath),
    (Does::Rime, Knack::Rime), (Does::Barbed, Knack::Barbed), (Does::Nectar, Knack::Nectar), (Does::Sunder, Knack::Sunder), (Does::Squall, Knack::Squall),
];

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
            kind: match gear.kind {
                Weapon::Daggers => Held::Daggers,
                Weapon::Sword => Held::Sword,
                _ => Held::Staff,
            },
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

fn cloth_of(piece: &Piece, worn: bool) -> Cloth {
    Cloth { wear: format!("{:?}", piece.wear), gain: piece.gain, charm: piece.charm.map(|charm| format!("{charm:?}")), worn }
}

fn known_wear(name: &str) -> Option<Wear> {
    Wear::ALL.into_iter().find(|wear| format!("{wear:?}") == name)
}

/// The piece a file tells of, within what the game gives.
fn piece_of(cloth: &Cloth) -> Option<Piece> {
    let wear = known_wear(&cloth.wear)?;
    let (least, most) = wear.range();
    let charm = Charm::ALL.into_iter().find(|charm| cloth.charm.as_deref() == Some(&format!("{charm:?}")));
    Some(Piece { wear, gain: cloth.gain.clamp(least, most), charm })
}

fn weapon(kind: Held) -> Weapon {
    match kind {
        Held::Daggers => Weapon::Daggers,
        Held::Sword => Weapon::Sword,
        _ => Weapon::Staff,
    }
}

fn is_zero(value: &u8) -> bool {
    *value == 0
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
struct Save {
    health_most: f32,
    /// Health left, so that quitting heals nothing. None is full.
    #[serde(skip_serializing_if = "Option::is_none")]
    health: Option<f32>,
    found: Vec<Name>,
    /// In the order of their keys.
    planted: Vec<Name>,
    /// The key of each: 0, 1 or 2. Older files do not say.
    sockets: Vec<u8>,
    /// All that was known of weapons before they could be found.
    #[serde(skip_serializing)]
    held: Held,
    hand: Option<Tool>,
    bag: Vec<Tool>,
    /// The one that waits at the root.
    rested: Option<Tool>,
    /// Heart-seeds that wait to be planted.
    hearts: u32,
    /// What grows in the heart-tree of each region, those already seen, those whose guardian was
    /// beaten, and the chests opened, by their place in their region.
    regions: Vec<((i32, i32), Name)>,
    reached: Vec<(i32, i32)>,
    tamed: Vec<(i32, i32)>,
    chests: Vec<((i32, i32), usize)>,
    /// Regions whose waystone was read.
    read: Vec<(i32, i32)>,
    /// Regions at whose heart-tree one has rested.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    rests: Vec<(i32, i32)>,
    /// Regions whose wanted was beaten.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    hunted: Vec<(i32, i32)>,
    /// Planted regions that gave their weapon.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    armed: Vec<(i32, i32)>,
    /// The region the hero returns to.
    rests_in: (i32, i32),
    /// All there was when the world was one clearing.
    #[serde(skip_serializing)]
    opened: Vec<usize>,
    #[serde(skip_serializing)]
    heart: bool,
    #[serde(skip_serializing)]
    region: Option<Name>,
    /// Clothes from before they had numbers, and those of now.
    #[serde(skip_serializing)]
    clothes: Vec<String>,
    wardrobe: Vec<Cloth>,
    /// Enemies and stalkers beaten since the last weapon.
    awaited: (u32, u32),
    /// Seconds played in this world, from which the hour and the weather follow.
    played: f64,
    /// Empty flasks.
    #[serde(skip_serializing_if = "is_zero")]
    flasks: u8,
    /// Ordinary enemies that stay beaten until a rest.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    beaten: Vec<((i32, i32), usize)>,
    /// Where the hero's light stands, with the sap and the heart-seeds it keeps.
    #[serde(skip_serializing_if = "Option::is_none")]
    light: Option<((f32, f32, f32), f32, u32)>,
    /// Times a hero went down, whether a seed grows in the First Tree, and the regions in the
    /// order they were planted.
    #[serde(skip_serializing_if = "is_nought")]
    deaths: u32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    ended: bool,
    /// What was done and chosen of mastery.
    feats: Feats,
    /// What was earned for good and waits where it fell.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    owed: Vec<Waiting>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    equipped: Vec<((i32, i32), u8)>,
    victors: Vec<((i32, i32), u8)>,
    offers: Vec<((i32, i32), u8, Option<Name>)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    order: Vec<(i32, i32)>,
}

fn is_nought(count: &u32) -> bool {
    *count == 0
}

impl Default for Save {
    fn default() -> Self {
        Self { health_most: 100.0, health: None, found: Vec::new(), planted: Vec::new(), sockets: Vec::new(), held: Held::Staff, hand: None, bag: Vec::new(), rested: None, hearts: 0, regions: Vec::new(), reached: Vec::new(), tamed: Vec::new(), chests: Vec::new(), read: Vec::new(), rests: Vec::new(), hunted: Vec::new(), armed: Vec::new(), rests_in: (0, 0), opened: Vec::new(), heart: false, region: None, clothes: Vec::new(), wardrobe: Vec::new(), awaited: (0, SPARED), played: 0.0, flasks: 0, beaten: Vec::new(), light: None, deaths: 0, ended: false, order: Vec::new(), feats: Feats::default(), equipped: Vec::new(), victors: Vec::new(), offers: Vec::new(), owed: Vec::new() }
    }
}

impl Save {
    fn of(arms: &Arms, vitals: &Vitals) -> Self {
        Self {
            health_most: vitals.health_most,
            // At least 1: nobody comes back to a hero already down.
            health: (vitals.health < vitals.health_most).then(|| vitals.health.max(1.0)),
            found: Seed::ALL.into_iter().filter(|seed| arms.found.has(*seed)).filter_map(name_of).collect(),
            planted: arms.planted().filter_map(name_of).collect(),
            sockets: arms.planted().filter_map(|seed| arms.socket_of(seed)).map(|socket| socket as u8).collect(),
            hand: Some(Tool::of(&arms.gear)),
            bag: arms.bag.iter().map(Tool::of).collect(),
            rested: arms.rested.as_ref().map(Tool::of),
            hearts: arms.hearts,
            wardrobe: {
                let worn = arms.clothes().count() - arms.folded.len();
                let cloth = |(i, piece): (usize, Piece)| cloth_of(&piece, i < worn);
                arms.clothes().enumerate().map(cloth).collect()
            },
            ..default()
        }
    }

    fn mastering(mut self, mastery: Option<&Mastery>) -> Self {
        self.feats = mastery.map(Feats::of).unwrap_or_default();
        self
    }

    /// From when the world was one clearing.
    fn moved(mut self) -> Self {
        self.hearts += self.heart as u32;
        self.heart = false;
        self.regions.extend(self.region.take().map(|name| ((0, 0), name)));
        self.chests.extend(self.opened.drain(..).map(|which| ((0, 0), which)));
        self
    }

    /// Adds what is known of the world to what is known of the hero.
    fn with(mut self, regions: &Regions, luck: &Luck) -> Self {
        let pair = |id: &RegionId| (id.x, id.y);
        self.regions = regions.all_planted().filter_map(|(id, seed)| Some((pair(&id), name_of(seed)?))).collect();
        self.regions.sort_unstable_by_key(|(id, _)| *id);
        self.reached = regions.reached.iter().map(pair).collect();
        self.reached.sort_unstable();
        self.tamed = regions.tamed.iter().map(pair).collect();
        self.tamed.sort_unstable();
        self.chests = regions.opened.iter().map(|lair| (pair(&lair.region), lair.which)).collect();
        self.chests.sort_unstable();
        self.read = regions.read.iter().map(pair).collect();
        self.read.sort_unstable();
        self.rests = regions.rested.iter().map(pair).collect();
        self.rests.sort_unstable();
        self.hunted = regions.hunted.iter().map(pair).collect();
        self.hunted.sort_unstable();
        self.armed = regions.armed.iter().map(pair).collect();
        self.armed.sort_unstable();
        self.equipped = regions.equipped.iter().copied().collect();
        self.victors = regions.victors.iter().copied().collect();
        self.owed = regions.owed.iter().map(|((region, grown, owner), (gift, at))| {
            let (tool, cloth) = match gift {
                Gift::Gear(gear) => (Some(Tool::of(gear)), None),
                Gift::Wear(piece) => (None, Some(cloth_of(piece, false))),
                _ => (None, None),
            };
            Waiting { owner: *owner, region: *region, grown: *grown, tool, cloth, at: (at.x, at.y, at.z) }
        }).collect();
        self.offers = regions.offers.iter().flat_map(|(id, gifts)| {
            gifts.iter().map(move |(player, seed)| (*id, *player, seed.and_then(name_of)))
        }).collect();
        self.awaited = luck.awaited();
        self.order = regions.in_order().map(|(id, _)| (id.x, id.y)).collect();
        self
    }

    /// Adds what the end of the game counts.
    fn counting(mut self, tally: &Tally) -> Self {
        (self.deaths, self.ended) = (tally.deaths, tally.ended);
        self
    }

    fn lay(&self, regions: &mut Regions, luck: &mut Luck) {
        let id = |(x, z): &(i32, i32)| RegionId::new(*x, *z);
        // Those whose turn is known first, then any a file from before knows nothing about.
        let turn = |region: &(i32, i32)| self.order.iter().position(|other| other == region).unwrap_or(usize::MAX);
        let mut planted = self.regions.clone();
        planted.sort_by_key(|(region, _)| turn(region));
        for (region, seed) in planted.iter().filter_map(|(region, name)| Some((id(region), seed_of(*name)?))) {
            regions.plant(region, seed);
        }
        for &(id, player, seed) in &self.offers {
            regions.offers.entry(id).or_default().insert(player, seed.and_then(seed_of));
        }
        regions.reached.extend(self.reached.iter().map(id));
        regions.tamed.extend(self.tamed.iter().map(id));
        regions.opened.extend(self.chests.iter().map(|(region, which)| Lair { region: id(region), which: *which }));
        regions.read.extend(self.read.iter().map(id));
        regions.rested.extend(self.rests.iter().map(id));
        regions.hunted.extend(self.hunted.iter().map(id));
        regions.armed.extend(self.armed.iter().map(id));
        regions.equipped.extend(self.equipped.iter().copied());
        regions.victors.extend(self.victors.iter().copied());
        for waiting in &self.owed {
            let gift = waiting.tool.map(|tool| Gift::Gear(tool.gear())).or_else(|| waiting.cloth.as_ref().and_then(piece_of).map(Gift::Wear));
            let (x, y, z) = waiting.at;
            if let Some(gift) = gift.filter(|_| [x, y, z].iter().all(|value| value.is_finite())) {
                regions.owed.insert((waiting.region, waiting.grown, waiting.owner), (gift, Vec3::new(x, y, z)));
            }
        }
        luck.resume((self.awaited.0, self.awaited.1.min(SPARED)));
    }

    /// Adds what was risked: flasks, beaten enemies and the light.
    fn risking(mut self, flasks: &Flasks, beaten: &Beaten, remnants: &Remnants) -> Self {
        self.flasks = flasks.used;
        self.beaten = beaten.down.iter().map(|lair| ((lair.region.x, lair.region.y), lair.which)).collect();
        self.beaten.sort_unstable();
        self.light = remnants.0.get(&0).map(|light| ((light.at.x, light.at.y, light.at.z), light.sap, light.hearts));
        self
    }

    fn resume(&self, flasks: &mut Flasks, beaten: &mut Beaten, remnants: &mut Remnants) {
        flasks.used = self.flasks;
        beaten.down.extend(self.beaten.iter().map(|((x, z), which)| Lair { region: RegionId::new(*x, *z), which: *which }));
        if let Some(((x, y, z), sap, hearts)) = self.light
            && [x, y, z, sap].iter().all(|value| value.is_finite())
        {
            remnants.0.insert(0, Remnant { at: Vec3::new(x, y, z), sap: sap.clamp(0.0, SAP_MOST), hearts: hearts.min(HEARTS_LIMIT) });
        }
    }

    /// Whatever the file says, nobody gets more than the game can give.
    fn give(&self, arms: &mut Arms, vitals: &mut Vitals) {
        let hand = self.hand.map_or(Gear::worn(weapon(self.held)), Tool::gear);
        *arms = Arms::new(hand.kind);
        arms.gear = hand;
        // Before anything goes into it.
        let freed: std::collections::HashSet<_> = self.tamed.iter().chain(self.regions.iter().map(|(id, _)| id)).collect();
        arms.bags = freed.len().min(BAGS);
        for gear in self.bag.iter().map(|tool| tool.gear()) {
            if arms.has_room(gear.kind) {
                arms.bag.push(gear);
            }
        }
        arms.rested = self.rested.map(Tool::gear);
        arms.hearts = self.hearts.min(HEARTS_LIMIT);
        for cloth in &self.wardrobe {
            let Some(piece) = piece_of(cloth) else { continue };
            let wear = piece.wear;
            if cloth.worn && arms.outfit.at(wear.spot()).is_none() {
                arms.outfit.put(piece);
            } else if arms.folded.len() < arms.room() {
                // Even beside a full bag: clothes had a place of their own before, and none is lost.
                arms.folded.push(piece);
            }
        }
        for wear in self.clothes.iter().filter_map(|name| known_wear(name)) {
            if arms.best(wear).is_none() {
                arms.folded.push(Piece::plain(wear));
            }
        }
        // Everyone has at least a worn one of each.
        for kind in Weapon::HELD {
            if arms.gear.kind != kind && arms.bag.iter().all(|gear| gear.kind != kind) {
                arms.bag.push(Gear::worn(kind));
            }
        }
        for seed in self.found.iter().copied().filter_map(seed_of) {
            if !arms.found.has(seed) {
                arms.found.toggle(seed);
            }
        }
        for (i, seed) in self.planted.iter().enumerate().filter_map(|(i, name)| Some((i, seed_of(*name)?))) {
            match self.sockets.get(i) {
                Some(socket) => arms.place(seed, *socket as usize),
                None if !arms.seeds.has(seed) => arms.plant(seed),
                None => {}
            }
        }
        vitals.health_most = if self.health_most.is_finite() { self.health_most.clamp(100.0, HEALTH_LIMIT) } else { 100.0 };
        vitals.health = self.health.filter(|health| health.is_finite()).map_or(vitals.health_most, |health| health.clamp(1.0, vitals.health_most));
    }
}

/// Health alone is not worth a write at every blow, so whatever closes the game writes once more.
fn keep_on_closing(app: &mut App) {
    app.add_systems(Last, keep_now.run_if(on_message::<AppExit>.and_then(not(resource_exists::<journey::AtTitle>))));
}

#[derive(Resource)]
pub struct Slot {
    file: PathBuf,
    last: Option<Save>,
}

/// Loads another journey into the hero that was just made, or none.
pub fn open(world: &mut World, file: Option<PathBuf>) {
    world.remove_resource::<Slot>();
    if let Some(file) = file {
        world.insert_resource(Slot { file, last: None });
        if world.run_system_once(load).is_err() {
            error!("the journey could not be loaded");
        }
    }
}

/// Writes all there is to write, the time included, before the journey is left.
pub fn keep_now(world: &mut World) {
    if let Some(mut slot) = world.get_resource_mut::<Slot>() {
        slot.last = None;
        let _ = world.run_system_once(keep);
    }
}

/// What the title screen says of a journey.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Facts {
    pub rests_in: (i32, i32),
    pub planted: usize,
    pub seeds: usize,
    pub played: f64,
    pub weapon: Weapon,
    pub power: u32,
}

/// A journey with nothing saved yet reads as one that has just begun.
pub fn facts(file: &Path) -> Facts {
    let save = read::<Save>(file).moved();
    let hand = save.hand.map_or(Gear::worn(weapon(save.held)), Tool::gear);
    Facts { rests_in: save.rests_in, planted: save.regions.len(), seeds: save.found.len(), played: save.played.max(0.0), weapon: hand.kind, power: hand.power }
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

pub fn load(
    mut slot: ResMut<Slot>,
    mut heroes: Query<(&Player, &mut Arms, &mut Vitals, &mut Body)>,
    place: Res<Place>,
    mut luck: ResMut<Luck>,
    mut regions: ResMut<Regions>,
    mut clock: ResMut<Clock>,
    (mut flasks, mut beaten, mut remnants): (Query<(&Player, &mut Flasks)>, ResMut<Beaten>, ResMut<Remnants>),
    mut tally: ResMut<Tally>,
    mut commands: Commands,
    players: Query<(Entity, &Player)>,
) {
    let Some((_, mut arms, mut vitals, mut body)) = heroes.iter_mut().find(|(player, ..)| **player == Player(0)) else { return };
    let save = read::<Save>(&slot.file).moved();
    save.give(&mut arms, &mut vitals);
    save.lay(&mut regions, &mut luck);
    let mastery = save.feats.give();
    if let Some((hero, _)) = players.iter().find(|(_, player)| **player == Player(0)) {
        commands.entity(hero).insert(mastery.clone());
    }
    let Some((_, mut flasks)) = flasks.iter_mut().find(|(player, _)| **player == Player(0)) else { return };
    save.resume(&mut flasks, &mut beaten, &mut remnants);
    // The land has risen since some lights were left: none stays inside the rock.
    for light in remnants.0.values_mut() {
        light.at.y = light.at.y.max(place.0.terrain.surface(light.at.x, light.at.z));
    }
    *tally = Tally { deaths: save.deaths, ended: save.ended };
    clock.played = if save.played.is_finite() { save.played.max(0.0) } else { 0.0 };
    let rests_in = RegionId::new(save.rests_in.0, save.rests_in.1);
    if rests_in != HOME && regions.reached.contains(&rests_in) {
        body.at = Site::new(place.0.terrain, rests_in).spawn;
        vitals.return_to(body.at);
    } else if regions.reached.contains(&HOME) {
        // Whoever has been to the first tree no longer sets out from the start of the journey.
        body.at = place.0.home().spawn;
        vitals.return_to(body.at);
    }
    slot.last = Some(Save { rests_in: save.rests_in, played: clock.played, ..Save::of(&arms, &vitals).with(&regions, &luck).risking(&flasks, &beaten, &remnants).counting(&tally).mastering(Some(&mastery)) });
}

fn keep(mut slot: ResMut<Slot>, (beaten, remnants, tally): (Res<Beaten>, Res<Remnants>, Res<Tally>), heroes: Query<(&Player, &Arms, &Vitals, &Flasks, Option<&Mastery>)>, place: Res<Place>, luck: Res<Luck>, regions: Res<Regions>, clock: Res<Clock>) {
    let Some((_, arms, vitals, flasks, mastery)) = heroes.iter().find(|(player, ..)| **player == Player(0)) else { return };
    let rests_in = place.0.terrain.region(vitals.returns_to().xz());
    let mut now = Save { rests_in: (rests_in.x, rests_in.y), played: slot.last.as_ref().map_or(0.0, |last| last.played), ..Save::of(arms, vitals).with(&regions, &luck).risking(flasks, &beaten, &remnants).counting(&tally).mastering(mastery) };
    // The time alone is written once a minute, and health waits for it or for something gained.
    let health = now.health;
    now.health = slot.last.as_ref().map_or(health, |last| last.health);
    if slot.last.as_ref() == Some(&now) && (clock.played - now.played).abs() < 60.0 {
        return;
    }
    (now.played, now.health) = (clock.played, health);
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
    fn what_was_risked_is_remembered() {
        let mut flasks = Flasks::default();
        flasks.used = 2;
        let mut beaten = Beaten::default();
        beaten.down.insert(Lair { region: RegionId::new(1, -2), which: 4 });
        let mut remnants = Remnants::default();
        remnants.fall(0, Vec3::new(3.0, 1.0, -8.0), 35.0, 1);
        let text = ron::to_string(&Save::default().risking(&flasks, &beaten, &remnants)).unwrap();
        let save: Save = ron::from_str(&text).unwrap();
        let (mut again, mut down, mut lights) = (Flasks::default(), Beaten::default(), Remnants::default());
        save.resume(&mut again, &mut down, &mut lights);
        assert_eq!((again.used, down.down, lights.0), (2, beaten.down, remnants.0));
        // An older file says nothing of it.
        flasks.used = 3;
        ron::from_str::<Save>("()").unwrap().resume(&mut flasks, &mut Beaten::default(), &mut Remnants::default());
        assert_eq!(flasks.used, 0);
    }

    #[test]
    fn the_end_and_the_order_of_plantings_are_remembered() {
        let mut regions = Regions::default();
        let turns = [(RegionId::new(2, 0), Seed::Gale), (RegionId::new(-1, 0), Seed::Frost), (RegionId::new(6, -6), Seed::Bloom)];
        turns.into_iter().for_each(|(id, seed)| regions.plant(id, seed));
        regions.hunted.insert(RegionId::new(2, 0));
        regions.armed.insert(RegionId::new(-1, 0));
        let tally = Tally { deaths: 7, ended: true };
        let text = ron::to_string(&Save::default().with(&regions, &Luck::new(1)).counting(&tally)).unwrap();
        let save: Save = ron::from_str(&text).unwrap();
        let mut again = Regions::default();
        save.lay(&mut again, &mut Luck::new(1));
        assert_eq!(again.in_order().collect::<Vec<_>>(), turns);
        assert!(again.hunted.contains(&RegionId::new(2, 0)) && again.armed.contains(&RegionId::new(-1, 0)));
        assert_eq!((save.deaths, save.ended), (7, true));
        // An older file says nothing of it, and its regions come all the same.
        let old: Save = ron::from_str("(regions: [((1, 0), Frost)])").unwrap();
        let mut regions = Regions::default();
        old.lay(&mut regions, &mut Luck::new(1));
        assert_eq!((old.deaths, old.ended, regions.in_order().count()), (0, false, 1));
    }

    #[test]
    fn a_save_gives_back_what_was_earned() {
        let folder = folder("round");
        let file = folder.join("deeper/save.ron");
        let (mut arms, mut vitals) = hero();
        arms.found.toggle(Seed::Frost);
        arms.found.toggle(Seed::Bloom);
        arms.seeds.toggle(Seed::Bloom);
        (vitals.health_most, vitals.health) = (140.0, 140.0);
        // One worn, one that waits, and one place left bare.
        [Wear::SilkHat, Wear::BarkHat, Wear::BarkHat, Wear::SilkBoots].into_iter().for_each(|wear| arms.receive(Piece { charm: Some(Charm::Dew), ..Piece::plain(wear) }));
        arms.put_on(1);
        arms.take_off(Spot::Boots);
        let (outfit, folded) = (arms.outfit, arms.folded.clone());
        arms.gear = Gear { kind: Weapon::Daggers, rank: Rank::Rare, power: 17, slots: 3, knack: Some(Knack::Spring), temper: Some((Temper::Keen, 33)) };
        arms.bag = vec![Gear { power: 12, ..Gear::worn(Weapon::Staff) }, Gear::worn(Weapon::Sword)];
        let gear = arms.gear;
        let save = Save::of(&arms, &vitals);
        write(&file, &save).unwrap();

        let (mut arms, mut vitals) = hero();
        read::<Save>(&file).give(&mut arms, &mut vitals);
        assert_eq!(Save::of(&arms, &vitals), save);
        assert_eq!((vitals.health, arms.outfit, arms.folded), (140.0, outfit, folded));
        assert_eq!((arms.gear, arms.bag[0].power, arms.bag.len()), (gear, 12, 2));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn what_is_owed_is_kept() {
        let mut regions = Regions::default();
        let prize = Gift::Gear(Gear { rank: Rank::Rare, power: 17, slots: 3, ..Gear::worn(Weapon::Sword) });
        let hat = Gift::Wear(Piece::plain(Wear::SilkHat));
        regions.owed.insert(((1, 0), false, Some(3)), (hat, Vec3::new(1.0, 2.0, 3.0)));
        regions.owed.insert(((0, 0), true, None), (prize, Vec3::new(4.0, 5.0, 6.0)));
        regions.offers.insert((1, 0), [(1, Some(Seed::Frost)), (2, None)].into());
        regions.equipped.insert(((1, 0), 1));
        regions.victors.insert(((1, 0), 2));
        let text = ron::to_string(&Save::default().with(&regions, &Luck::new(1))).unwrap();
        let save: Save = ron::from_str(&text).unwrap();
        let mut back = Regions::default();
        save.lay(&mut back, &mut Luck::new(1));
        assert_eq!(back.owed, regions.owed);
        assert_eq!(back.offers, regions.offers);
        assert_eq!(back.equipped, regions.equipped);
        assert_eq!(back.victors, regions.victors);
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
        assert_eq!(vitals.health, 120.0, "an older file says nothing of health");
        assert_eq!((vitals.health_most, arms.gear, arms.bag), (120.0, Gear::worn(Weapon::Daggers), vec![Gear::worn(Weapon::Staff), Gear::worn(Weapon::Sword)]));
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
        assert_eq!((arms.gear.power, arms.gear.slots, arms.bag.len()), (POWER_LIMIT, SLOTS_LIMIT, arms.room() + 2));
        assert!(arms.other().is_some());
    }

    /// The rules a save needs, without anybody playing.
    fn game(folder: &Path) -> App {
        let mut app = App::new();
        app.insert_resource(Slot { file: folder.join("save.ron"), last: None })
            .insert_resource(Place(sylva_worldgen::World::new(7)))
            .init_resource::<Luck>()
            .init_resource::<Regions>()
            .init_resource::<Beaten>()
            .init_resource::<Remnants>()
            .init_resource::<Tally>()
            .init_resource::<Clock>()
            .add_systems(Startup, |mut commands: Commands| drop(commands.spawn((Player(0), hero(), Body::new(Vec3::ZERO)))))
            .add_systems(PostStartup, (load, sylva_sim::wild::furnish).chain())
            .add_systems(Update, keep);
        keep_on_closing(&mut app);
        app.update();
        app
    }

    #[test]
    fn a_second_game_starts_where_the_first_ended() {
        let folder = folder("games");
        let mut first = game(&folder);
        assert!(!folder.join("save.ron").exists(), "nothing to save yet");
        let world = first.world_mut();
        world.query::<&mut Arms>().single_mut(world).unwrap().found.toggle(Seed::Thorn);
        let mut vitals = world.query::<&mut Vitals>().single_mut(world).unwrap();
        (vitals.health_most, vitals.health) = (120.0, 120.0);
        first.update();

        let mut second = game(&folder);
        let world = second.world_mut();
        assert!(world.query::<&Arms>().single(world).unwrap().found.has(Seed::Thorn));
        assert_eq!(world.query::<&Vitals>().single(world).unwrap().health, 120.0);

        // The next time, from another region.
        let east = RegionId::new(1, 0);
        let spawn = Site::new(world.resource::<Place>().0.terrain, east).spawn;
        let mut regions = world.resource_mut::<Regions>();
        regions.reached.insert(east);
        regions.tamed.insert(east);
        regions.read.insert(east);
        regions.plant(east, Seed::Frost);
        world.resource_mut::<Clock>().played = 700.0;
        world.query::<&mut Vitals>().single_mut(world).unwrap().return_to(spawn);
        second.update();
        let mut third = game(&folder);
        let world = third.world_mut();
        assert_eq!(world.query_filtered::<&Body, With<Player>>().single(world).unwrap().at, spawn);
        let regions = world.resource::<Regions>();
        assert_eq!((regions.planted(east), regions.planted(HOME)), (Some(Seed::Frost), None));
        assert_eq!(world.resource::<Clock>().played, 700.0);
        assert!(regions.tamed.contains(&east) && regions.read.contains(&east) && regions.reached.contains(&east));
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn whoever_has_reached_the_first_tree_wakes_by_it() {
        let folder = folder("first-tree");
        let woken = || {
            let mut app = game(&folder);
            let world = app.world_mut();
            (world.query_filtered::<&Body, With<Player>>().single(world).unwrap().at, app)
        };
        // Before that, the hero is left where the journey put them.
        let (at, mut first) = woken();
        assert_eq!(at, Vec3::ZERO);
        first.world_mut().resource_mut::<Regions>().reached.insert(HOME);
        first.world_mut().resource_mut::<Regions>().rested.insert(HOME);
        first.update();
        let (at, second) = woken();
        assert_eq!(at, second.world().resource::<Place>().0.home().spawn);
        assert!(second.world().resource::<Regions>().rested.contains(&HOME));
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn closing_the_game_heals_nothing() {
        let folder = folder("health");
        let file = folder.join("save.ron");
        let health = |app: &mut App| app.world_mut().query::<&Vitals>().single(app.world()).unwrap().health;
        let hurt = |app: &mut App, left: f32| app.world_mut().query::<&mut Vitals>().single_mut(app.world_mut()).unwrap().health = left;

        let mut first = game(&folder);
        first.world_mut().query::<&mut Arms>().single_mut(first.world_mut()).unwrap().hearts = 1;
        first.update();
        let written = fs::read_to_string(&file).unwrap();
        hurt(&mut first, 30.0);
        first.update();
        assert_eq!(fs::read_to_string(&file).unwrap(), written, "a blow alone writes nothing");
        first.world_mut().write_message(AppExit::Success);
        first.update();

        let mut second = game(&folder);
        assert_eq!(health(&mut second), 30.0);
        // Left for the title while down.
        hurt(&mut second, 0.0);
        keep_now(second.world_mut());
        assert_eq!(health(&mut game(&folder)), 1.0);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn chests_stay_open() {
        use sylva_sim::loot::Chest;
        let folder = folder("chests");
        let open = |app: &mut App| {
            let world = app.world_mut();
            let mut chests: Vec<_> = world.query::<(&Chest, &Lair)>().iter(world).filter(|(_, lair)| lair.region == HOME && lair.which < 3).map(|(chest, lair)| (lair.which, chest.open)).collect();
            chests.sort_unstable();
            chests.into_iter().map(|(_, open)| open).collect::<Vec<_>>()
        };
        // As it was written when the world was one clearing.
        fs::write(folder.join("save.ron"), "(health_most: 100.0, opened: [0, 1, 2], heart: true, region: Some(Bloom))").unwrap();
        // Each still holds a seed and a piece of clothing that were not taken.
        let mut first = game(&folder);
        assert_eq!(open(&mut first), [false, false, false]);
        first.world_mut().resource_mut::<Luck>().resume((12, 3));
        let world = first.world_mut();
        let mut arms = world.query::<&mut Arms>().single_mut(world).unwrap();
        assert_eq!(arms.hearts, 1);
        [Seed::Ember, Seed::Frost, Seed::Thorn].into_iter().for_each(|seed| arms.found.toggle(seed));
        [Wear::SilkHat, Wear::LeatherBoots, Wear::BarkCloak].into_iter().for_each(|wear| { arms.receive(Piece::plain(wear)); });
        first.update();
        let mut second = game(&folder);
        assert_eq!(open(&mut second), [true, true, true]);
        assert_eq!(second.world().resource::<Luck>().awaited(), (12, 3));
        assert_eq!(second.world().resource::<Regions>().planted(HOME), Some(Seed::Bloom));
        fs::remove_dir_all(&folder).unwrap();
    }
}

/// Read only what a visitor brings along. Never repair or move the original.
pub fn visiting(file: Option<&Path>) -> sylva_net::Visitor {
    let mut visitor = sylva_net::Visitor::default();
    if let Some(save) = file.and_then(|file| fs::read_to_string(file).ok()).and_then(|text| ron::from_str::<Save>(&text).ok()) {
        let save = save.moved();
        let mut vitals = Vitals::hero(Vec3::ZERO);
        save.give(&mut visitor.arms, &mut vitals);
        visitor.health_most = vitals.health_most;
        visitor.mastery = save.feats.give();
    }
    visitor
}
