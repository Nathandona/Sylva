//! Remembers what heroes have earned and what became of worlds, between two games. A hero is
//! one small text file and a world another, written again whenever something is gained. The host
//! writes its hero and its world. A guest writes only their own hero, from what the host says of
//! them, and no world at all.

use bevy::{ecs::system::RunSystemOnce, prelude::*};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{fs, io, path::{Path, PathBuf}};
use crate::journey;
use sylva_net::{Fortune, Identity, Me, Visiting, Visitor};
use sylva_sim::{
    roots::{Deepest, Delver},
    book::{Book, Combo},
    skills::{Skill, Skills, Spell, TABLE},
    newspells::SPRING_AGAIN,
    loot::Gift,
    mastery::Mastery,
    ending::Tally,
    trials::Trials,
    Body, Place, Player, SimSystems,
    arms::{Arms, BAGS, Gear, Knack, POWER_LIMIT, Rank, SLOTS_LIMIT, Seed, Temper, Weapon},
    fight::Vitals,
    hours::Clock,
    loot::{HEALTH_LIMIT, Luck, SPARED},
    spell::SAP_MOST,
    region::Regions,
    risk::{Beaten, Flasks, Remnant, Remnants},
    roster::{Roster, Seated},
    wear::{Charm, Piece, Wear},
    wild::Lair,
};
use sylva_worldgen::{HOME, RegionId, Site};

/// With `--try`, the hero comes with everything they have, but nothing that happens is kept.
pub struct SavePlugin {
    pub keeps: bool,
    /// The files of the hero and the world that are loaded, if there are any.
    pub files: Option<(PathBuf, PathBuf)>,
}

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        if let Some((hero, world)) = self.files.clone() {
            app.insert_resource(Slot::new(hero, Some(world)));
        }
        app.add_systems(PostStartup, load.run_if(resource_exists::<Slot>));
        if self.keeps {
            app.add_systems(Update, keep.after(SimSystems).run_if(resource_exists::<Slot>.and_then(not(resource_exists::<journey::AtTitle>))));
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
    #[serde(default, skip_serializing_if = "is_first")]
    which: u16,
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
    LateSting,
    RamsFall,
    Wandering,
}

const DOES: [(Does, Knack); 13] = [
    (Does::Winter, Knack::Winter), (Does::Reaper, Knack::Reaper), (Does::Spring, Knack::Spring), (Does::Harvest, Knack::Harvest), (Does::Breath, Knack::Breath),
    (Does::Rime, Knack::Rime), (Does::Barbed, Knack::Barbed), (Does::Nectar, Knack::Nectar), (Does::Sunder, Knack::Sunder), (Does::Squall, Knack::Squall),
    (Does::LateSting, Knack::LateSting), (Does::RamsFall, Knack::RamsFall), (Does::Wandering, Knack::Wandering),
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
    Wear::ALL.into_iter().chain(Wear::NAMED).find(|wear| format!("{wear:?}") == name)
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
    /// Regions whose great place was won.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    conquered: Vec<(i32, i32)>,
    /// Regions whose rope bridge was let down.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    roped: Vec<(i32, i32)>,
    /// How far the beast of each of these regions was followed, and whether it was reached.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tracks: Vec<((i32, i32), (u8, bool))>,
    /// The day on which the shrine of a region was last lit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    shrines: Vec<((i32, i32), u32)>,
    /// The best score of a trial at each heart-tree.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    trials: Vec<((i32, i32), u8)>,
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
    /// The eggshell has shut since the last rest.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    cracked: bool,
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
    /// The hero: who they are, how far each seed grew in each world by its id, and the largest
    /// bag they earned.
    #[serde(skip_serializing_if = "is_zero_id")]
    id: u64,
    #[serde(skip_serializing_if = "String::is_empty")]
    name: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    grown: Vec<(u64, [u8; Seed::ALL.len()])>,
    #[serde(skip_serializing_if = "is_zero")]
    bags: u8,
    /// The Wanted beaten where a seed of theirs grows, by world.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    bounties: Vec<(u64, [u8; Seed::ALL.len()])>,
    /// The skills taken, what hangs on the three keys, and the seeds that were offered one. A
    /// file from before them has none: the seeds in the weapon take their keys again.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    skills: Vec<Skill>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    keys: Vec<Option<Spell>>,
    #[serde(skip_serializing_if = "is_zero")]
    offered: u8,
    /// Seconds before the Second spring can raise someone again.
    #[serde(skip_serializing_if = "is_none_left")]
    spring: f32,
    /// The deepest the hero has been in the Roots, and in `depths` anyone in this world.
    #[serde(skip_serializing_if = "is_nought")]
    deepest: u32,
    #[serde(skip_serializing_if = "is_nought")]
    depths: u32,
    /// The combinations found, each with who was there. A file from before has none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    book: Vec<(Combo, Vec<String>)>,
    /// The world: what it keeps of each hero who came, and the lights of all of them by seat.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    heroes: Vec<Seated>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    lights: Vec<(u8, (f32, f32, f32), f32, u32)>,
}

fn is_none_left(seconds: &f32) -> bool {
    *seconds <= 0.0
}

fn is_first(which: &u16) -> bool {
    *which == 0
}

fn is_zero_id(id: &u64) -> bool {
    *id == 0
}

fn is_nought(count: &u32) -> bool {
    *count == 0
}

impl Default for Save {
    fn default() -> Self {
        Self { health_most: 100.0, health: None, found: Vec::new(), planted: Vec::new(), sockets: Vec::new(), held: Held::Staff, hand: None, bag: Vec::new(), rested: None, hearts: 0, regions: Vec::new(), reached: Vec::new(), tamed: Vec::new(), chests: Vec::new(), read: Vec::new(), rests: Vec::new(), hunted: Vec::new(), conquered: Vec::new(), roped: Vec::new(), tracks: Vec::new(), shrines: Vec::new(), trials: Vec::new(), armed: Vec::new(), rests_in: (0, 0), opened: Vec::new(), heart: false, region: None, clothes: Vec::new(), wardrobe: Vec::new(), awaited: (0, SPARED), played: 0.0, flasks: 0, cracked: false, beaten: Vec::new(), light: None, deaths: 0, ended: false, order: Vec::new(), feats: Feats::default(), equipped: Vec::new(), victors: Vec::new(), offers: Vec::new(), owed: Vec::new(), id: 0, name: String::new(), grown: Vec::new(), bounties: Vec::new(), skills: Vec::new(), keys: Vec::new(), offered: 0, deepest: 0, depths: 0, book: Vec::new(), spring: 0.0, bags: 0, heroes: Vec::new(), lights: Vec::new() }
    }
}

impl Save {
    fn of(arms: &Arms, vitals: &Vitals) -> Self {
        Self {
            health_most: vitals.whole(),
            // At least 1: nobody comes back to a hero already down.
            health: (vitals.health < vitals.health_most).then(|| vitals.health.max(1.0)),
            found: Seed::ALL.into_iter().filter(|seed| arms.found.has(*seed)).filter_map(name_of).collect(),
            planted: arms.planted().filter_map(name_of).collect(),
            sockets: arms.planted().filter_map(|seed| arms.socket_of(seed)).map(|socket| socket as u8).collect(),
            hand: Some(Tool::of(&arms.gear)),
            bag: arms.bag.iter().map(Tool::of).collect(),
            rested: arms.rested.as_ref().map(Tool::of),
            hearts: arms.hearts,
            cracked: arms.cracked,
            wardrobe: {
                let worn = arms.clothes().count() - arms.folded.len();
                let cloth = |(i, piece): (usize, Piece)| cloth_of(&piece, i < worn);
                arms.clothes().enumerate().map(cloth).collect()
            },
            ..default()
        }
    }

    fn skilled(mut self, skills: Option<&Skills>) -> Self {
        if let Some(skills) = skills {
            self.skills = TABLE.iter().map(|(skill, ..)| *skill).filter(|skill| skills.has(*skill)).collect();
            (self.keys, self.offered, self.spring) = (skills.keys.to_vec(), skills.offered, skills.spring);
        }
        self
    }

    fn booked(mut self, book: Option<&Book>) -> Self {
        self.book = book.map(|book| book.found.clone()).unwrap_or_default();
        self
    }

    /// The book of this hero, under the name others know them by.
    fn book(&self, name: &str) -> Book {
        Book { name: name.to_string(), found: self.book.clone() }
    }

    /// The tree and the keys of this hero, as they are in the world of this id.
    fn tree(&self, world: u64) -> Skills {
        let spring = if self.spring.is_finite() { self.spring.clamp(0.0, SPRING_AGAIN) } else { 0.0 };
        let mut skills = Skills { offered: self.offered, away: sylva_net::earned(&self.grown, &self.bounties, world), spring, ..default() };
        skills.taken = self.skills.iter().fold(0, |bits, skill| bits | skill.bit());
        for (key, spell) in skills.keys.iter_mut().zip(&self.keys) {
            *key = *spell;
        }
        skills
    }

    /// In the Roots, what is written is what one went down with: nothing of a run is lost or kept
    /// by closing the game, but what was found.
    fn delving(mut self, deepest: Option<&Deepest>, delver: Option<&Delver>) -> Self {
        self.deepest = deepest.map_or(0, |deepest| deepest.0);
        if let Some(delver) = delver {
            (self.flasks, self.health) = (delver.kept.0, None);
        }
        self
    }

    /// In a trial, what is written is what one came with: its emptied flasks are no loss.
    fn trying(mut self, came: Option<u8>) -> Self {
        if let Some(used) = came {
            (self.flasks, self.health) = (used, None);
        }
        self
    }

    fn mastering(mut self, mastery: Option<&Mastery>) -> Self {
        self.feats = mastery.map(Feats::of).unwrap_or_default();
        self
    }

    /// What goes with the hero, wherever they go.
    fn hero_part(&self) -> Self {
        let mut out = Self::default();
        out.take_hero(self);
        out
    }

    fn take_hero(&mut self, from: &Self) {
        (self.id, self.name, self.health_most, self.health) = (from.id, from.name.clone(), from.health_most, from.health);
        (self.found, self.planted, self.sockets, self.held) = (from.found.clone(), from.planted.clone(), from.sockets.clone(), from.held);
        (self.hand, self.bag, self.rested) = (from.hand, from.bag.clone(), from.rested);
        (self.wardrobe, self.clothes, self.feats) = (from.wardrobe.clone(), from.clothes.clone(), from.feats.clone());
        (self.awaited, self.flasks, self.grown, self.bags) = (from.awaited, from.flasks, from.grown.clone(), from.bags);
        (self.bounties, self.skills, self.keys, self.offered) = (from.bounties.clone(), from.skills.clone(), from.keys.clone(), from.offered);
        (self.deepest, self.spring, self.cracked) = (from.deepest, from.spring, from.cracked);
        self.book = from.book.clone();
    }

    /// What stays in the world.
    fn world_part(&self) -> Self {
        Self {
            regions: self.regions.clone(), reached: self.reached.clone(), tamed: self.tamed.clone(), chests: self.chests.clone(), read: self.read.clone(),
            rests: self.rests.clone(), hunted: self.hunted.clone(), conquered: self.conquered.clone(), roped: self.roped.clone(), tracks: self.tracks.clone(), shrines: self.shrines.clone(), trials: self.trials.clone(), armed: self.armed.clone(), equipped: self.equipped.clone(), victors: self.victors.clone(),
            offers: self.offers.clone(), owed: self.owed.clone(), order: self.order.clone(), deaths: self.deaths, ended: self.ended, played: self.played,
            beaten: self.beaten.clone(), heroes: self.heroes.clone(), lights: self.lights.clone(), depths: self.depths, ..default()
        }
    }

    /// A save from before heroes and worlds were apart, cut in two. The one hero there was sits
    /// first, with the heart-seeds, the light and the place of rest they had.
    fn split(self, id: u64, name: &str) -> (Self, Self) {
        let mut save = self.moved();
        // What a file of old only implies (the weapon in hand, clothes without numbers) is written
        // out, as the newer files do not say it in the old way.
        let (mut arms, mut vitals) = (Arms::hero(), Vitals::hero(Vec3::ZERO));
        save.give(&mut arms, &mut vitals);
        let mut mine = Save::of(&arms, &vitals).hero_part();
        (mine.id, mine.name, mine.bags) = (id, name.into(), arms.bags as u8);
        (mine.feats, mine.awaited, mine.flasks) = (Feats::of(&save.feats.give()), save.awaited, save.flasks);
        let rests = save.rests.contains(&save.rests_in) || save.reached.contains(&save.rests_in);
        save.heroes = vec![Seated { id, seat: 0, name: name.into(), rests: rests.then_some(save.rests_in), hearts: save.hearts, stood: None }];
        if let Some((at, sap, hearts)) = save.light {
            save.lights = vec![(0, at, sap, hearts)];
        }
        (mine, save.world_part())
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
        self.depths = regions.deepest;
        self.hunted = regions.hunted.iter().map(pair).collect();
        self.hunted.sort_unstable();
        self.conquered = regions.conquered.iter().copied().collect();
        self.roped = regions.roped.iter().copied().collect();
        self.tracks = regions.tracks.iter().map(|(region, far)| (*region, *far)).collect();
        self.shrines = regions.shrines.iter().map(|(region, day)| (*region, *day)).collect();
        self.trials = regions.best.iter().map(|(region, score)| (*region, *score)).collect();
        self.armed = regions.armed.iter().map(pair).collect();
        self.armed.sort_unstable();
        self.equipped = regions.equipped.iter().copied().collect();
        self.victors = regions.victors.iter().copied().collect();
        self.owed = regions.owed.iter().map(|((region, grown, owner, which), (gift, at))| {
            let (tool, cloth) = match gift {
                Gift::Gear(gear) => (Some(Tool::of(gear)), None),
                Gift::Wear(piece) => (None, Some(cloth_of(piece, false))),
                _ => (None, None),
            };
            Waiting { owner: *owner, region: *region, grown: *grown, which: *which, tool, cloth, at: (at.x, at.y, at.z) }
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
        regions.conquered.extend(self.conquered.iter().copied());
        regions.roped.extend(self.roped.iter().copied());
        regions.tracks.extend(self.tracks.iter().copied());
        regions.shrines.extend(self.shrines.iter().copied());
        regions.deepest = regions.deepest.max(self.depths);
        regions.best.extend(self.trials.iter().copied());
        regions.armed.extend(self.armed.iter().map(id));
        regions.equipped.extend(self.equipped.iter().copied());
        regions.victors.extend(self.victors.iter().copied());
        for waiting in &self.owed {
            let gift = waiting.tool.map(|tool| Gift::Gear(tool.gear())).or_else(|| waiting.cloth.as_ref().and_then(piece_of).map(Gift::Wear));
            let (x, y, z) = waiting.at;
            if let Some(gift) = gift.filter(|_| [x, y, z].iter().all(|value| value.is_finite())) {
                regions.owed.insert((waiting.region, waiting.grown, waiting.owner, waiting.which), (gift, Vec3::new(x, y, z)));
            }
        }
        luck.resume((self.awaited.0, self.awaited.1.min(SPARED)));
    }

    /// Adds what was risked: flasks, beaten enemies and the light.
    fn risking(mut self, flasks: &Flasks, beaten: &Beaten, remnants: &Remnants) -> Self {
        self.flasks = flasks.used;
        self.beaten = beaten.down.iter().map(|lair| ((lair.region.x, lair.region.y), lair.which)).collect();
        self.beaten.sort_unstable();
        self.lights = remnants.0.iter().map(|(seat, light)| (*seat, (light.at.x, light.at.y, light.at.z), light.sap, light.hearts)).collect();
        self
    }

    fn resume(&self, flasks: &mut Flasks, beaten: &mut Beaten, remnants: &mut Remnants) {
        flasks.used = self.flasks;
        beaten.down.extend(self.beaten.iter().map(|((x, z), which)| Lair { region: RegionId::new(*x, *z), which: *which }));
        let old = self.light.map(|(at, sap, hearts)| (0, at, sap, hearts));
        for (seat, (x, y, z), sap, hearts) in self.lights.iter().copied().chain(old) {
            if [x, y, z, sap].iter().all(|value| value.is_finite()) {
                remnants.0.insert(seat, Remnant { at: Vec3::new(x, y, z), sap: sap.clamp(0.0, SAP_MOST), hearts: hearts.min(HEARTS_LIMIT) });
            }
        }
    }

    /// Whatever the file says, nobody gets more than the game can give.
    fn give(&self, arms: &mut Arms, vitals: &mut Vitals) {
        let hand = self.hand.map_or(Gear::worn(weapon(self.held)), Tool::gear);
        *arms = Arms::new(hand.kind);
        arms.gear = hand;
        // Before anything goes into it.
        let freed: std::collections::HashSet<_> = self.tamed.iter().chain(self.regions.iter().map(|(id, _)| id)).collect();
        arms.bags = freed.len().max(self.bags as usize).min(BAGS);
        for gear in self.bag.iter().map(|tool| tool.gear()) {
            if arms.has_room(gear.kind) {
                arms.bag.push(gear);
            }
        }
        arms.rested = self.rested.map(Tool::gear);
        arms.hearts = self.hearts.min(HEARTS_LIMIT);
        arms.cracked = self.cracked;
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
        Skills::default().fit(vitals);
        vitals.health_most = if self.health_most.is_finite() { self.health_most.clamp(100.0, HEALTH_LIMIT) } else { 100.0 };
        // The health left was measured against what the skills make of it.
        self.tree(0).fit(vitals);
        vitals.health = self.health.filter(|health| health.is_finite()).map_or(vitals.health_most, |health| health.clamp(1.0, vitals.health_most));
    }
}

#[derive(Resource)]
pub struct Slot {
    hero: PathBuf,
    /// None for a guest, who writes no world.
    world: Option<PathBuf>,
    /// The hero and the world as they were last written or read.
    last: (Save, Save),
    /// Write even if nothing seems to have changed.
    force: bool,
}

impl Slot {
    pub fn new(hero: PathBuf, world: Option<PathBuf>) -> Self {
        let kept = read::<Save>(&hero).hero_part();
        let land = world.as_deref().map(|world| read::<Save>(world)).unwrap_or_default();
        Self { hero, world, last: (kept, land), force: false }
    }
}

/// Loads another hero and world into what was just made, or none.
pub fn open(world: &mut World, files: Option<(PathBuf, PathBuf)>) {
    world.remove_resource::<Slot>();
    if let Some((hero, land)) = files {
        world.insert_resource(Slot::new(hero, Some(land)));
        if world.run_system_once(load).is_err() {
            error!("the journey could not be loaded");
        }
    }
}

/// The hero of a visit: written from what the host says of them, and no world with it.
pub fn visit(world: &mut World, hero: Option<PathBuf>) {
    world.remove_resource::<Slot>();
    if let Some(hero) = hero {
        world.insert_resource(Slot::new(hero, None));
    }
}

/// Who sits where in this world, and the seat of this hero in it: it says which `Player` the
/// hero of this window is. A hero who was never here takes the next seat.
pub fn prepare(hero: &Path, world: &Path, id: u64) -> (Roster, Player) {
    let kept = read::<Save>(hero);
    let mut roster = Roster { world: id, heroes: read::<Save>(world).heroes };
    let seat = roster.seat(kept.id, &kept.name).map_or(0, |seated| seated.seat);
    (roster, Player(seat))
}

/// Writes all there is to write, the time included, before the hero or the world is left.
pub fn keep_now(world: &mut World) {
    if let Some(mut slot) = world.get_resource_mut::<Slot>() {
        slot.force = true;
        let _ = world.run_system_once(keep);
    }
}

/// What the title screen says of a hero.
#[derive(Clone, Debug, PartialEq)]
pub struct HeroFacts {
    pub name: String,
    pub weapon: Weapon,
    pub power: u32,
    pub seeds: usize,
}

/// And of a world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldFacts {
    /// The region someone last rested in, by their seat.
    pub rests_in: (i32, i32),
    pub planted: usize,
    pub played: f64,
}

/// A hero with nothing saved yet reads as one who has just begun.
pub fn hero_facts(file: &Path) -> HeroFacts {
    let save = read::<Save>(file);
    let hand = save.hand.map_or(Gear::worn(weapon(save.held)), Tool::gear);
    HeroFacts { name: sylva_net::named(&save.name), weapon: hand.kind, power: hand.power, seeds: save.found.len() }
}

pub fn world_facts(file: &Path) -> WorldFacts {
    let save = read::<Save>(file);
    let rests_in = save.heroes.iter().find_map(|hero| hero.rests).unwrap_or(save.rests_in);
    WorldFacts { rests_in, planted: save.regions.len(), played: save.played.max(0.0) }
}

/// A new hero, with a name and an id that never changes.
pub fn create(file: &Path, id: u64, name: &str) -> io::Result<()> {
    write(file, &Save { id, name: sylva_net::named(name), ..default() })
}

/// The id and the name in a hero's file.
pub fn identity(file: &Path) -> (u64, String) {
    let save = read::<Save>(file);
    (save.id, sylva_net::named(&save.name))
}

/// Writes the hero and world of an old journey in their two files. The old file stays as it is,
/// and one that cannot be understood is kept beside the new ones.
pub fn convert(old: &Path, hero: &Path, id: u64, name: &str) -> io::Result<Vec<u8>> {
    let text = fs::read_to_string(old).ok();
    let save = text.as_deref().and_then(|text| ron::from_str::<Save>(text).ok());
    if save.is_none() && let Some(text) = &text {
        write_text(&hero.with_file_name("old.broken.ron"), text)?;
    }
    let (mine, land) = save.unwrap_or_default().split(id, name);
    write(hero, &mine)?;
    ron::ser::to_string_pretty(&land, default()).map(String::into_bytes).map_err(io::Error::other)
}

/// What a hero brings to a friend's world. Never repairs or moves the file.
pub fn visitor(file: &Path) -> Visitor {
    let mut visitor = Visitor::default();
    let Some(save) = fs::read_to_string(file).ok().and_then(|text| ron::from_str::<Save>(&text).ok()) else { return visitor };
    let save = save.moved();
    let mut vitals = Vitals::hero(Vec3::ZERO);
    save.give(&mut visitor.arms, &mut vitals);
    (visitor.id, visitor.name) = (save.id, sylva_net::named(&save.name));
    (visitor.health_most, visitor.health) = (vitals.whole(), vitals.health);
    (visitor.flasks, visitor.awaited) = (save.flasks, save.awaited);
    visitor.grown = save.grown.clone();
    visitor.bounties = save.bounties.clone();
    // No world has this id: all that was earned is counted, and the host takes its own back.
    visitor.skills = save.tree(0);
    visitor.deepest = save.deepest;
    visitor.book = save.book(&visitor.name);
    visitor.mastery = save.feats.give();
    visitor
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
    write_text(file, &ron::ser::to_string_pretty(save, default()).map_err(io::Error::other)?)
}

pub fn write_text(file: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let fresh = file.with_extension("new.ron");
    fs::write(&fresh, text)?;
    fs::rename(fresh, file)
}

#[allow(clippy::too_many_arguments)]
pub fn load(
    mut slot: ResMut<Slot>,
    me: Res<Me>,
    mut heroes: Query<(Entity, &Player, &mut Arms, &mut Vitals, &mut Body, &mut Flasks)>,
    place: Res<Place>,
    mut luck: ResMut<Luck>,
    mut regions: ResMut<Regions>,
    mut clock: ResMut<Clock>,
    (mut beaten, mut remnants, mut tally, mut roster): (ResMut<Beaten>, ResMut<Remnants>, ResMut<Tally>, ResMut<Roster>),
    mut commands: Commands,
) {
    let Some((entity, _, mut arms, mut vitals, mut body, mut flasks)) = heroes.iter_mut().find(|(_, player, ..)| **player == me.0) else { return };
    let (Some(file), hero) = (slot.world.clone(), read::<Save>(&slot.hero)) else { return };
    let land = read::<Save>(&file).moved();
    // A file from before heroes and worlds were apart holds both.
    let mut save = land.clone();
    save.take_hero(&hero);
    save.moved().give(&mut arms, &mut vitals);
    // Heart-seeds are the world's: theirs come out of the roster while they are here.
    roster.heroes.clone_from(&land.heroes);
    let id = hero.id;
    let seat = roster.seat(id, &hero.name);
    let (mut hearts, mut rests) = (0, None);
    if let Some(seated) = seat {
        hearts = std::mem::take(&mut seated.hearts);
        rests = seated.rests;
    }
    arms.hearts = hearts.min(HEARTS_LIMIT);
    land.lay(&mut regions, &mut luck);
    luck.resume_for(me.0, (hero.awaited.0, hero.awaited.1.min(SPARED)));
    let mastery = hero.feats.give();
    let carried = sylva_net::carried(&hero.grown, hero.bags as usize, roster.world);
    let name = sylva_net::named(&hero.name);
    commands.entity(entity).insert((Deepest(hero.deepest), mastery, hero.tree(roster.world), hero.book(&name), carried, Identity { id, name }, Fortune(hero.awaited.0, hero.awaited.1)));
    land.resume(&mut flasks, &mut beaten, &mut remnants);
    flasks.used = hero.flasks;
    // The land has risen since some lights were left: none stays inside the rock.
    for light in remnants.0.values_mut() {
        light.at.y = light.at.y.max(place.0.terrain.surface(light.at.x, light.at.z));
    }
    *tally = Tally { deaths: land.deaths, ended: land.ended };
    clock.played = if land.played.is_finite() { land.played.max(0.0) } else { 0.0 };
    let rests = rests.map(|(x, z)| RegionId::new(x, z)).filter(|id| *id != HOME && regions.reached.contains(id));
    if let Some(rests) = rests {
        body.at = Site::new(place.0.terrain, rests).spawn;
        vitals.return_to(body.at);
    } else if regions.reached.contains(&HOME) {
        // Whoever has been to the first tree no longer sets out from the start of the journey.
        body.at = place.0.home().spawn;
        vitals.return_to(body.at);
    }
    slot.last = (hero, Save { played: clock.played, ..land });
    slot.force = false;
}

type Kept<'a> = (&'a Player, &'a Arms, &'a Vitals, &'a Flasks, Option<&'a Mastery>, Option<&'a Identity>, Option<&'a Fortune>, Option<&'a Skills>, Option<&'a Deepest>, Option<&'a Delver>, Option<&'a Book>);

#[allow(clippy::too_many_arguments)]
fn keep(
    mut slot: ResMut<Slot>,
    me: Res<Me>,
    (beaten, remnants, tally, roster): (Res<Beaten>, Res<Remnants>, Res<Tally>, Res<Roster>),
    heroes: Query<Kept>,
    place: Res<Place>,
    luck: Res<Luck>,
    regions: Res<Regions>,
    clock: Res<Clock>,
    visiting: Option<Res<Visiting>>,
    trials: Option<Res<Trials>>,
) {
    let came = trials.as_ref().and_then(|trials| trials.came_with(me.0.0));
    let Some((_, arms, vitals, flasks, mastery, _, fortune, skills, deepest, delver, book)) = heroes.iter().find(|(player, ..)| **player == me.0) else { return };
    // A guest writes a hero only once the host has said where they are.
    if slot.world.is_none() && visiting.is_none() {
        return;
    }
    let force = std::mem::take(&mut slot.force);
    let world = visiting.as_ref().map_or(roster.world, |visiting| visiting.0);

    let mut hero = Save::of(arms, vitals).mastering(mastery).skilled(skills).booked(book).hero_part();
    let was = &slot.last.0;
    (hero.id, hero.name) = (was.id, was.name.clone());
    hero.flasks = flasks.used;
    let mut hero = hero.delving(deepest, delver).trying(came);
    hero.awaited = match slot.world {
        Some(_) => luck.awaited_for(me.0),
        None => fortune.map_or(was.awaited, |fortune| (fortune.0, fortune.1)),
    };
    hero.grown = was.grown.clone();
    hero.grown.retain(|(id, _)| *id != world);
    // Points have no most: how deep a seed grows is cut where it is used.
    let trees = Seed::ALL.map(|seed| regions.depth(me.0, seed).min(u8::MAX as usize) as u8);
    if trees.iter().any(|trees| *trees > 0) {
        hero.grown.push((world, trees));
    }
    hero.bounties = was.bounties.clone();
    hero.bounties.retain(|(id, _)| *id != world);
    let hunted = Seed::ALL.map(|seed| regions.bounties(me.0, seed).min(u8::MAX as usize) as u8);
    if hunted.iter().any(|hunted| *hunted > 0) {
        hero.bounties.push((world, hunted));
    }
    hero.bags = was.bags.max(arms.bags as u8);
    // Health waits for something gained, or for the end. So does a wait that only counts down:
    // its start and its end are written.
    let (health, spring) = (hero.health, hero.spring);
    if !force {
        hero.health = was.health;
        if (spring > 0.0) == (was.spring > 0.0) {
            hero.spring = was.spring;
        }
    }
    if force || hero != slot.last.0 {
        (hero.health, hero.spring) = (health, spring);
        if let Err(error) = write(&slot.hero, &hero) {
            warn!("could not save to {}: {error}", slot.hero.display());
        }
        slot.last.0 = hero;
    }

    let Some(file) = slot.world.clone() else { return };
    let mut there = roster.heroes.clone();
    for (_, arms, vitals, _, _, who, _, _, _, _, _) in &heroes {
        if let Some(seated) = who.and_then(|who| there.iter_mut().find(|seated| seated.id == who.id)) {
            sylva_net::note(seated, arms, vitals, &place, &regions);
        }
    }
    let mut land = Save::default().with(&regions, &luck).risking(flasks, &beaten, &remnants).counting(&tally).world_part();
    land.heroes = there;
    // The time alone is written once a minute.
    land.played = slot.last.1.played;
    if !force && land == slot.last.1 && (clock.played - land.played).abs() < 60.0 {
        return;
    }
    land.played = clock.played;
    if let Err(error) = write(&file, &land) {
        warn!("could not save to {}: {error}", file.display());
    }
    slot.last.1 = land;
}

#[cfg(test)]
mod tests {
    use super::*;
    use sylva_sim::roster::Carried;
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
    fn every_named_item_is_saved_and_loaded() {
        use sylva_sim::named::Named;
        let folder = folder("named");
        let file = folder.join("hero.ron");
        for named in Named::ALL {
            let (mut arms, vitals) = hero();
            let (knack, wear) = (
                match named {
                    Named::LateSting => Some(Knack::LateSting),
                    Named::RamsFall => Some(Knack::RamsFall),
                    Named::WanderingLight => Some(Knack::Wandering),
                    _ => None,
                },
                match named {
                    Named::LilyBoots => Some(Wear::LilyBoots),
                    Named::EggshellCloak => Some(Wear::EggshellCloak),
                    Named::LampHat => Some(Wear::LampHat),
                    _ => None,
                },
            );
            // One in use and one put by, so that both ways of writing it are read back.
            if let Some(knack) = knack {
                arms.gear = Gear { rank: Rank::Rare, power: 17, slots: 3, knack: Some(knack), ..arms.gear };
                arms.bag.push(arms.gear);
            }
            if let Some(wear) = wear {
                arms.outfit.put(Piece { charm: Some(Charm::Dew), ..Piece::plain(wear) });
                arms.folded = vec![Piece::plain(wear)];
            }
            // A shell that has been used stays used until a rest.
            arms.cracked = true;
            let save = Save::of(&arms, &vitals);
            write(&file, &save).unwrap();
            let (mut again, mut vitals) = hero();
            read::<Save>(&file).give(&mut again, &mut vitals);
            assert_eq!(Save::of(&again, &vitals), save, "{named:?}");
            assert_eq!((again.gear, again.outfit, again.bag.clone(), again.folded.clone(), again.cracked), (arms.gear, arms.outfit, arms.bag.clone(), arms.folded.clone(), true), "{named:?}");
        }
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn how_far_a_beast_was_followed_is_kept_and_old_saves_load() {
        let mut regions = Regions::default();
        regions.tracks.insert((2, -1), (2, false));
        regions.tracks.insert((-3, 0), (1, true));
        let text = ron::to_string(&Save::default().with(&regions, &Luck::new(1))).unwrap();
        let mut back = Regions::default();
        ron::from_str::<Save>(&text).unwrap().lay(&mut back, &mut Luck::new(1));
        assert_eq!(back.tracks, regions.tracks);
        // A save from before there were any says nothing of them.
        let old = ron::to_string(&Save::default()).unwrap().replace("tracks:[],", "");
        assert!(!old.contains("tracks"), "{old}");
        let mut back = Regions::default();
        ron::from_str::<Save>(&old).unwrap().lay(&mut back, &mut Luck::new(1));
        assert!(back.tracks.is_empty());
    }

    #[test]
    fn what_is_owed_is_kept() {
        let mut regions = Regions::default();
        let prize = Gift::Gear(Gear { rank: Rank::Rare, power: 17, slots: 3, ..Gear::worn(Weapon::Sword) });
        let hat = Gift::Wear(Piece::plain(Wear::SilkHat));
        regions.owed.insert(((1, 0), false, Some(3), 0), (hat, Vec3::new(1.0, 2.0, 3.0)));
        regions.owed.insert(((1, 0), false, Some(3), 2), (prize, Vec3::new(1.0, 2.0, 4.0)));
        regions.owed.insert(((0, 0), true, None, 0), (prize, Vec3::new(4.0, 5.0, 6.0)));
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

    /// The rules a save needs, without anybody playing. A new hero is made if there is none.
    fn game(folder: &Path) -> App {
        play(folder.join("hero.ron"), folder.join("world.ron"))
    }

    fn play(hero_file: PathBuf, world_file: PathBuf) -> App {
        if !hero_file.exists() {
            create(&hero_file, 41, "Wren").unwrap();
        }
        // Each world has an id of its own.
        let id = if world_file.ends_with("away.ron") { 10 } else { 9 };
        let (roster, me) = prepare(&hero_file, &world_file, id);
        let mut app = App::new();
        app.insert_resource(Slot::new(hero_file, Some(world_file)))
            .insert_resource(Place(sylva_worldgen::World::new(7)))
            .insert_resource(roster)
            .insert_resource(Me(me))
            .init_resource::<Luck>()
            .init_resource::<Regions>()
            .init_resource::<Beaten>()
            .init_resource::<Remnants>()
            .init_resource::<Tally>()
            .init_resource::<Clock>()
            .add_systems(Startup, move |mut commands: Commands| drop(commands.spawn((me, hero(), Body::new(Vec3::ZERO)))))
            .add_systems(PostStartup, (load, sylva_sim::wild::furnish).chain())
            .add_systems(Update, keep);
        app.update();
        app
    }

    #[test]
    fn a_second_game_starts_where_the_first_ended() {
        let folder = folder("games");
        let mut first = game(&folder);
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
    fn an_old_oak_is_not_written_into_the_save() {
        use sylva_sim::fight::{Fighter, Side};
        let folder = folder("old-oak");
        let file = folder.join("hero.ron");
        create(&file, 41, "Wren").unwrap();
        let mut tree = Skills::default();
        for skill in Skill::of(Skill::OldOak.branch()).filter(|skill| *skill != Skill::PunchingBag) {
            assert!(tree.take(skill, 23), "{skill:?}");
        }
        let taken = TABLE.iter().map(|(skill, ..)| *skill).filter(|skill| tree.has(*skill)).collect();
        write(&file, &Save { skills: taken, bounties: vec![(999, [23; 5])], ..read::<Save>(&file) }).unwrap();
        let visit = || {
            let mut app = game(&folder);
            let hero = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
            app.world_mut().entity_mut(hero).insert(Fighter::new(Side::Heroes));
            app.add_systems(Update, sylva_sim::skills::equip.before(keep));
            (0..3).for_each(|_| app.update());
            (app, hero)
        };
        // Whole, then hurt, but with more left than a hero without the oak could have.
        for left in [140.0, 120.0] {
            for _ in 0..3 {
                let (mut app, hero) = visit();
                let vitals = *app.world().get::<Vitals>(hero).unwrap();
                assert_eq!((vitals.health_most, vitals.health), (140.0, left));
                keep_now(app.world_mut());
                assert_eq!(read::<Save>(&file).health_most, 100.0);
                let brings = visitor(&file);
                assert_eq!((brings.health_most, brings.health), (100.0, left));
            }
            let (mut app, hero) = visit();
            app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 120.0;
            keep_now(app.world_mut());
        }
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn an_old_world_has_no_shrine_asleep_and_a_new_one_keeps_them() {
        let folder = folder("shrine");
        let file = folder.join("world.ron");
        create(&file, 41, "Wren").unwrap();
        let fresh = fs::read_to_string(&file).unwrap();
        assert!(!fresh.contains("shrines"), "as worlds were written before: {fresh}");
        assert!(read::<Save>(&file).shrines.is_empty());
        write(&file, &Save { shrines: vec![((2, -1), 4)], ..read::<Save>(&file) }).unwrap();
        assert_eq!(read::<Save>(&file).shrines, vec![((2, -1), 4)]);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_wait_of_second_spring_is_kept() {
        let folder = folder("spring");
        let file = folder.join("hero.ron");
        let mut first = game(&folder);
        let hero = first.world_mut().query_filtered::<Entity, With<Player>>().single(first.world()).unwrap();
        first.world_mut().entity_mut(hero).insert(Skills { spring: 77.0, ..default() });
        first.update();
        assert!(fs::read_to_string(&file).unwrap().contains("spring"), "written as it starts");
        first.world_mut().get_mut::<Skills>(hero).unwrap().spring = 70.0;
        let written = fs::read_to_string(&file).unwrap();
        first.update();
        assert_eq!(fs::read_to_string(&file).unwrap(), written, "counting down writes nothing");
        keep_now(first.world_mut());
        let mut second = game(&folder);
        assert_eq!(second.world_mut().query::<&Skills>().single(second.world()).unwrap().spring, 70.0);
        assert_eq!(visitor(&file).skills.spring, 70.0, "and it travels");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_flasks_of_a_trial_are_not_lost_by_leaving() {
        use sylva_sim::trials::Trial;
        let folder = folder("trial");
        let file = folder.join("hero.ron");
        let mut app = game(&folder);
        app.world_mut().query::<&mut Flasks>().single_mut(app.world_mut()).unwrap().used = 2;
        app.insert_resource(Trials { running: Some(Trial { region: HOME, hardships: 0, age: 1.0, heroes: vec![0], came: vec![(0, 1)] }) });
        keep_now(app.world_mut());
        assert_eq!(read::<Save>(&file).flasks, 1, "what was come with, not what the trial emptied");
        assert_eq!(visitor(&file).flasks, 1);
        // A guest writes the same, from what they are told.
        app.world_mut().remove_resource::<Slot>();
        app.insert_resource(Slot::new(file.clone(), None)).insert_resource(Visiting(77));
        app.world_mut().query::<&mut Flasks>().single_mut(app.world_mut()).unwrap().used = 3;
        keep_now(app.world_mut());
        assert_eq!(read::<Save>(&file).flasks, 1);
        app.world_mut().resource_mut::<Trials>().running = None;
        keep_now(app.world_mut());
        assert_eq!(read::<Save>(&file).flasks, 3);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn closing_the_game_heals_nothing() {
        let folder = folder("health");
        let file = folder.join("hero.ron");
        let health = |app: &mut App| app.world_mut().query::<&Vitals>().single(app.world()).unwrap().health;
        let hurt = |app: &mut App, left: f32| app.world_mut().query::<&mut Vitals>().single_mut(app.world_mut()).unwrap().health = left;
        let mut first = game(&folder);
        first.world_mut().query::<&mut Arms>().single_mut(first.world_mut()).unwrap().hearts = 1;
        first.update();
        let written = fs::read_to_string(&file).unwrap();
        hurt(&mut first, 30.0);
        first.update();
        assert_eq!(fs::read_to_string(&file).unwrap(), written, "a blow alone writes nothing");
        keep_now(first.world_mut());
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
        let land = convert(&folder.join("save.ron"), &folder.join("hero.ron"), 41, "Wren").unwrap();
        fs::write(folder.join("world.ron"), land).unwrap();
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

    #[test]
    fn a_hero_takes_their_things_to_another_world_and_leaves_the_worlds_things() {
        let folder = folder("travel");
        let (hero_file, home, away) = (folder.join("hero.ron"), folder.join("home.ron"), folder.join("away.ron"));
        let mut first = play(hero_file.clone(), home.clone());
        let world = first.world_mut();
        let mut arms = world.query::<&mut Arms>().single_mut(world).unwrap();
        arms.found.toggle(Seed::Ember);
        arms.bag.push(Gear { power: 14, ..Gear::worn(Weapon::Sword) });
        arms.hearts = 2;
        world.resource_mut::<Regions>().plant(HOME, Seed::Ember);
        first.update();
        let mut second = play(hero_file.clone(), away.clone());
        let world = second.world_mut();
        let arms = world.query::<&Arms>().single(world).unwrap();
        assert!(arms.found.has(Seed::Ember) && arms.bag.iter().any(|gear| gear.power == 14));
        assert_eq!((arms.hearts, world.resource::<Regions>().planted(HOME)), (0, None));
        // What grew at home stays grown.
        assert_eq!(world.query::<&Carried>().single(world).unwrap().grown[Seed::Ember as usize], 1);
        second.update();
        let mut third = play(hero_file, home);
        let world = third.world_mut();
        assert_eq!(world.query::<&Arms>().single(world).unwrap().hearts, 2, "they waited at home");
        assert_eq!(world.query::<&Carried>().single(world).unwrap().grown, [0; Seed::ALL.len()], "and are not counted twice");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_guest_writes_their_hero_and_no_world() {
        let folder = folder("guest");
        let file = folder.join("hero.ron");
        create(&file, 12, "Fern").unwrap();
        let mut app = App::new();
        app.insert_resource(Slot::new(file.clone(), None))
            .insert_resource(Place(sylva_worldgen::World::new(7)))
            .init_resource::<Roster>()
            .insert_resource(Me(Player(2)))
            .init_resource::<Luck>()
            .init_resource::<Regions>()
            .init_resource::<Beaten>()
            .init_resource::<Remnants>()
            .init_resource::<Tally>()
            .init_resource::<Clock>()
            .add_systems(Update, keep);
        let (mut arms, vitals) = hero();
        arms.found.toggle(Seed::Gale);
        arms.hearts = 1;
        app.world_mut().spawn((Player(2), arms, vitals, Fortune(4, 2)));
        app.update();
        assert!(hero_facts(&file).seeds == 0, "nothing before the host has spoken");
        app.insert_resource(Visiting(77));
        app.update();
        let kept = read::<Save>(&file);
        assert_eq!((kept.id, kept.name.as_str(), kept.found, kept.awaited), (12, "Fern", vec![Name::Gale], (4, 2)));
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1, "a guest wrote more than their hero");
        assert_eq!(kept.hearts, 0, "heart-seeds belong to the world");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn nothing_of_a_save_is_lost_between_hero_and_world() {
        let text = "(health_most: 160.0, health: Some(70.0), found: [Frost, Gale], hearts: 1, regions: [((1, 0), Frost)], reached: [(0, 0), (1, 0)], tamed: [(1, 0)], chests: [((1, 0), 2)], read: [(1, 0)], rests: [(1, 0)], rests_in: (1, 0), hunted: [(1, 0)], armed: [(1, 0)], awaited: (3, 4), played: 912.0, flasks: 2, beaten: [((0, 0), 3)], light: Some(((1.0, 2.0, 3.0), 30.0, 1)), deaths: 6, ended: true, feats: (done: 3, picks: [1], counts: [2]), victors: [((1, 0), 0)])";
        let old: Save = ron::from_str(text).unwrap();
        let (hero, land) = old.clone().split(8, "Ash");
        assert_eq!((hero.id, hero.health_most, hero.health, &hero.found, hero.awaited, hero.flasks, &hero.feats), (8, 160.0, Some(70.0), &old.found, (3, 4), 2, &Feats::of(&old.feats.give())));
        assert_eq!((&land.regions, &land.reached, &land.tamed, &land.chests, &land.victors), (&old.regions, &old.reached, &old.tamed, &old.chests, &old.victors));
        assert_eq!((&land.read, &land.rests, &land.hunted, &land.armed, &land.beaten, land.played, land.deaths, land.ended), (&old.read, &old.rests, &old.hunted, &old.armed, &old.beaten, 912.0, 6, true));
        assert_eq!(land.heroes, [Seated { id: 8, seat: 0, name: "Ash".into(), rests: Some((1, 0)), hearts: 1, stood: None }]);
        assert_eq!(land.lights, [(0, (1.0, 2.0, 3.0), 30.0, 1)]);
    }
}
