//! What someone fights with. The kind of weapon decides the attacks, seeds planted in it change them.
//!
//! To add a weapon: a `Weapon`, its line in `Weapon::attack`, and a `Blow` for each new `Attack`.
//! Seeds act where a blow lands or takes shape, so they work with every weapon.

use crate::{
    clouds, forest, fungal,
    wear::{Outfit, Piece, Spot, Wear},
};
use bevy_ecs::prelude::*;
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Weapon {
    /// The mage's.
    Staff,
    /// The assassin's: a pair.
    Daggers,
    /// The knight's: a sword and a shield.
    Sword,
    /// The hollow's.
    Claws,
    /// The thistle's.
    Thorns,
    /// The boulder's: all of itself.
    Stone,
    /// The elder's.
    Elder,
    /// The stalker's.
    Talons,
    /// Those of the clouds: the crane's, the ram's, the bell's and the lion's.
    Beak,
    Horns,
    Chime,
    Mane,
    /// Those of the canyon: the scorpion's, the lizard's, the whirl's and the mantis's.
    Pincers,
    Jaws,
    Brazier,
    Scythes,
    /// Those of the mushroom hollow: the puffball's, the shellcap's, the glimmer's and the moth's.
    Spores,
    Shell,
    Lure,
    Wings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Seed {
    /// Slows, and holds in place.
    Frost,
    /// Splits in three.
    Thorn,
    /// Gives health back.
    Bloom,
    /// Bursts, and burns whoever is close.
    Ember,
    /// Goes through, and throws back.
    Gale,
}

/// How much stronger a seed is once it grows in one heart-tree, in two, and so on. Each one adds
/// less than the one before, so that several seeds are worth planting.
pub const DEEPER: [f32; 5] = [1.0, 1.25, 1.4, 1.5, 1.55];

impl Seed {
    pub const ALL: [Seed; 5] = [Seed::Frost, Seed::Thorn, Seed::Bloom, Seed::Ember, Seed::Gale];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Seeds {
    has: [bool; Seed::ALL.len()],
    /// In how many heart-trees each of them grows: it is stronger in every weapon.
    deep: [u8; Seed::ALL.len()],
}

impl Seeds {
    pub fn has(self, seed: Seed) -> bool {
        self.has[seed as usize]
    }

    pub fn toggle(&mut self, seed: Seed) {
        self.has[seed as usize] ^= true;
    }

    pub fn deepen(&mut self, seed: Seed, trees: usize) {
        self.deep[seed as usize] = trees.min(DEEPER.len() - 1) as u8;
    }

    /// In how many heart-trees it grows, as far as that matters.
    pub fn trees(self, seed: Seed) -> usize {
        self.deep[seed as usize] as usize
    }

    /// How much more a seed does once it grows in a heart-tree.
    pub fn depth(self, seed: Seed) -> f32 {
        DEEPER[self.trees(seed)]
    }
}

/// How well a weapon is made. It shows on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Rank {
    Worn,
    Fine,
    Rare,
}

/// What a rare weapon does by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Knack {
    /// The third hit of a chain freezes on the spot.
    Winter,
    /// Hurts more those who are nearly dead.
    Reaper,
    /// Charges twice as fast.
    Spring,
    /// Each kill gives health back.
    Harvest,
    /// Attacks cost half as much breath.
    Breath,
    /// The five that only a planted region gives, one for each seed (`reasons.rs`).
    /// Heavy attacks freeze on the spot.
    Rime,
    /// The third hit of a chain makes bleed.
    Barbed,
    /// The third hit of a chain gives health back.
    Nectar,
    /// Hurts much more those whose balance is broken.
    Sunder,
    /// The third hit of a chain throws back.
    Squall,
    /// Those of the named weapons, which only great places give (`named.rs`).
    LateSting,
    RamsFall,
    Wandering,
}

impl Knack {
    /// Those any rare weapon may have.
    pub const ALL: [Knack; 5] = [Knack::Winter, Knack::Reaper, Knack::Spring, Knack::Harvest, Knack::Breath];

    /// The one of the weapon that grows where this seed is planted, and nowhere else.
    pub fn grown(seed: Seed) -> Self {
        match seed {
            Seed::Frost => Knack::Rime,
            Seed::Thorn => Knack::Barbed,
            Seed::Bloom => Knack::Nectar,
            Seed::Ember => Knack::Sunder,
            Seed::Gale => Knack::Squall,
        }
    }
}

/// What sets a weapon apart from others of its power.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Temper {
    /// Attacks are faster.
    Swift,
    /// Heavy attacks hurt more.
    Heavy,
    /// Attacks cost less stamina.
    Light,
    /// The third hit in a row hurts more.
    Keen,
}

impl Temper {
    pub const ALL: [Temper; 4] = [Temper::Swift, Temper::Heavy, Temper::Light, Temper::Keen];

    /// The least and the most it can be, in percent.
    pub fn range(self) -> (u32, u32) {
        match self {
            Temper::Swift => (5, 20),
            Temper::Heavy => (10, 35),
            Temper::Light => (10, 35),
            Temper::Keen => (15, 50),
        }
    }
}

/// Power of a weapon that hurts exactly as much as `Attack::blow` says, and the most there is.
pub const PLAIN: u32 = 10;
pub const POWER_LIMIT: u32 = 60;
pub const SLOTS_LIMIT: usize = 3;

/// One weapon, as found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Gear {
    pub kind: Weapon,
    pub rank: Rank,
    pub power: u32,
    /// How many seeds it holds.
    pub slots: usize,
    pub knack: Option<Knack>,
    /// How much, in percent. Every weapon that is found has one.
    pub temper: Option<(Temper, u32)>,
}

impl Gear {
    pub fn worn(kind: Weapon) -> Self {
        Self { kind, rank: Rank::Worn, power: PLAIN, slots: 1, knack: None, temper: None }
    }

    pub(crate) fn tempered(&self, temper: Temper) -> f32 {
        self.temper.filter(|(kind, _)| *kind == temper).map_or(0.0, |(_, much)| much as f32 / 100.0)
    }

    /// How fast its attacks are.
    pub fn speed(&self) -> f32 {
        1.0 + self.tempered(Temper::Swift)
    }

    /// Share of the usual stamina that its attacks cost.
    pub fn effort(&self) -> f32 {
        (1.0 - self.tempered(Temper::Light)) * if self.knack == Some(Knack::Breath) { 0.5 } else { 1.0 }
    }

    /// How hard one of its attacks hits, besides its power.
    pub fn hits(&self, heavy: bool, last: bool) -> f32 {
        1.0 + if heavy { self.tempered(Temper::Heavy) } else if last { self.tempered(Temper::Keen) } else { 0.0 }
    }
}

/// How many things a bag holds: weapons of the kind in hand, and clothes that are not worn. The
/// heart-tree keeps as many weapons of each other kind.
pub const BAG: usize = 24;
/// The guardian of each new region gives a larger one, this many times.
pub const BAG_MORE: usize = 6;
pub const BAGS: usize = 4;

/// One of the things a hero has, by its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Own {
    /// A weapon that is not in hand.
    Gear(usize),
    /// Something to wear, folded in the bag.
    Folded(usize),
    Worn(Spot),
}

#[derive(Component, Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Arms {
    pub gear: Gear,
    /// The others, each in its place. Those of the kind in hand are carried, the rest is kept by
    /// the heart-tree.
    pub bag: Vec<Gear>,
    /// The last one held before changing to another kind: it waits at the heart-tree.
    pub rested: Option<Gear>,
    /// Seeds planted in the weapon, among those found.
    pub seeds: Seeds,
    pub found: Seeds,
    /// Carries a heart-seed, which waits to be planted in a heart-tree.
    pub hearts: u32,
    pub outfit: Outfit,
    /// Clothes that are not worn. They share the bag with the weapons.
    pub folded: Vec<Piece>,
    /// Larger bags received so far.
    pub bags: usize,
    /// The eggshell cloak has shut since the last rest (`named.rs`).
    #[serde(default)]
    pub cracked: bool,
    /// The socket of each, for those that are planted.
    sockets: [usize; Seed::ALL.len()],
}

impl Arms {
    pub fn new(weapon: Weapon) -> Self {
        Self { gear: Gear::worn(weapon), bag: Vec::new(), rested: None, seeds: Seeds::default(), found: Seeds::default(), hearts: 0, outfit: Outfit::default(), folded: Vec::new(), bags: 0, cracked: false, sockets: std::array::from_fn(|i| i) }
    }

    /// What a hero sets out with.
    pub fn hero() -> Self {
        Self { bag: vec![Gear::worn(Weapon::Daggers), Gear::worn(Weapon::Sword)], ..Self::new(Weapon::Staff) }
    }

    pub fn weapon(&self) -> Weapon {
        self.gear.kind
    }

    /// The weapon of another kind that was held last.
    pub fn other(&self) -> Option<usize> {
        let other = |gear: &Gear| gear.kind != self.gear.kind;
        self.bag.iter().position(|gear| other(gear) && Some(*gear) == self.rested).or_else(|| self.bag.iter().rposition(other))
    }

    fn count(&self, kind: Weapon) -> usize {
        self.bag.iter().filter(|gear| gear.kind == kind).count()
    }

    /// How much the bag holds.
    pub fn room(&self) -> usize {
        BAG + BAG_MORE * self.bags.min(BAGS)
    }

    /// Clothes always leave with the hero, so there must be room for them beside any kind of weapon.
    pub fn has_room(&self, kind: Weapon) -> bool {
        self.count(kind) + self.folded.len() < self.room()
    }

    pub fn has_room_for_clothes(&self) -> bool {
        self.bag.iter().map(|gear| self.count(gear.kind)).max().unwrap_or(0) + self.folded.len() < self.room()
    }

    /// Everything to wear, on or in the bag.
    pub fn clothes(&self) -> impl Iterator<Item = Piece> {
        Spot::ALL.into_iter().filter_map(|spot| self.outfit.at(spot)).chain(self.folded.iter().copied())
    }

    /// The best one owned of this kind.
    pub fn best(&self, wear: Wear) -> Option<Piece> {
        self.clothes().filter(|piece| piece.wear == wear).max_by_key(|piece| (piece.gain, piece.charm.is_some()))
    }

    /// Takes a piece that was found, and puts it on at once if nothing else is worn there.
    pub fn receive(&mut self, piece: Piece) {
        if self.outfit.at(piece.wear.spot()).is_none() {
            self.outfit.put(piece);
        } else {
            self.folded.push(piece);
        }
    }

    /// Puts on a piece of the bag. What was worn there takes its place.
    pub fn put_on(&mut self, which: usize) {
        let Some(piece) = self.folded.get(which) else { return };
        match self.outfit.put(*piece) {
            Some(old) => self.folded[which] = old,
            None => drop(self.folded.remove(which)),
        }
    }

    pub fn take_off(&mut self, spot: Spot) {
        if self.has_room_for_clothes() {
            self.folded.extend(self.outfit.take(spot));
        }
    }

    /// Seeds in the weapon, in the order of their keys.
    pub fn planted(&self) -> impl Iterator<Item = Seed> {
        let mut all: Vec<Seed> = Seed::ALL.into_iter().filter(|seed| self.seeds.has(*seed)).collect();
        all.sort_by_key(|seed| self.sockets[*seed as usize]);
        all.into_iter()
    }

    /// The socket a seed is in, which is also its key: 0, 1 or 2.
    pub fn socket_of(&self, seed: Seed) -> Option<usize> {
        self.seeds.has(seed).then(|| self.sockets[seed as usize])
    }

    pub fn in_socket(&self, socket: usize) -> Option<Seed> {
        Seed::ALL.into_iter().find(|seed| self.socket_of(*seed) == Some(socket))
    }

    /// Plants a seed that was found in the first free socket, or takes it out. A full weapon gives
    /// up the last one.
    pub fn plant(&mut self, seed: Seed) {
        if self.seeds.has(seed) {
            self.seeds.toggle(seed);
            return;
        }
        let free = (0..self.gear.slots).find(|socket| self.in_socket(*socket).is_none());
        self.place(seed, free.unwrap_or(self.gear.slots.saturating_sub(1)));
    }

    /// Puts a seed that was found in this very socket. If it was in another one, the two seeds
    /// trade places.
    pub fn place(&mut self, seed: Seed, socket: usize) {
        if !self.found.has(seed) || socket >= self.gear.slots {
            return;
        }
        let was = self.socket_of(seed);
        if let Some(other) = self.in_socket(socket).filter(|other| *other != seed) {
            match was {
                Some(was) => self.sockets[other as usize] = was,
                None => self.seeds.toggle(other),
            }
        }
        if was.is_none() {
            self.seeds.toggle(seed);
        }
        self.sockets[seed as usize] = socket;
    }

    /// Another weapon may hold fewer: what has no socket any more moves to a free one, or out.
    fn fit(&mut self) {
        let over: Vec<Seed> = self.planted().filter(|seed| self.sockets[*seed as usize] >= self.gear.slots).collect();
        for seed in over {
            match (0..self.gear.slots).find(|socket| self.in_socket(*socket).is_none()) {
                Some(free) => self.sockets[seed as usize] = free,
                None => self.seeds.toggle(seed),
            }
        }
    }

    /// Takes a weapon out of the bag and puts the one in hand in its place.
    pub fn hold(&mut self, which: usize) {
        if let Some(place) = self.bag.get_mut(which) {
            std::mem::swap(place, &mut self.gear);
            if place.kind != self.gear.kind {
                self.rested = Some(*place);
            }
            self.fit();
        }
    }

    /// Nobody may be left without one weapon of each kind they had. Clothes can all go.
    pub fn may_toss(&self, own: Own) -> bool {
        match own {
            Own::Gear(which) => self.bag.get(which).is_some_and(|gear| self.gear.kind == gear.kind || self.count(gear.kind) > 1),
            Own::Folded(which) => which < self.folded.len(),
            Own::Worn(spot) => self.outfit.at(spot).is_some(),
        }
    }

    /// How much harder than plain it hits.
    pub fn might(&self) -> f32 {
        self.gear.power as f32 / PLAIN as f32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Attack {
    /// Seeds of light, one after the other. The third is larger.
    Bolt,
    SecondBolt,
    GreatBolt,
    /// Staff swept around, to push back who comes too close.
    Push,
    /// Roots that run through the ground. Longer when charged.
    Roots,
    /// Two quick cuts, one from each side, then both blades at once.
    Slash,
    BackSlash,
    CrossCut,
    /// Straight through the enemy, untouchable, to come out behind them. Further when charged.
    Dash,
    /// The hollow's swipe.
    Claw,
    /// One thorn, slow enough to be seen coming.
    Spit,
    /// A long roll, straight ahead. Trees stop it.
    Tumble,
    /// The elder's swipe, and the roots it wakes all around.
    GreatClaw,
    Quake,
    /// The stalker's: a second swipe, from the other side, and a long leap onto its prey.
    Rake,
    Pounce,
    /// What an ember seed sets off where something lands.
    Blast,
    /// A blade of wind that leaves the last cut of daggers with a gale seed.
    WindCut,
    /// The crane's dart, the ram's charge, and the bell's slow gust.
    Dart,
    Butt,
    Gust,
    /// Five gusts at once, with room between them.
    Roar,
    /// The scorpion's claws, and the tail that waits before it falls.
    Pincer,
    Sting,
    /// The lizard's bite, and its way under the ground to come up somewhere else.
    Snap,
    Burrow,
    /// Three coals thrown by a whirl, and the ring of grit around it.
    Coals,
    Scour,
    /// The mantis: a scythe and the other one, a leap, five shards, and the whole ground.
    Scythe,
    Backswing,
    Stoop,
    Shards,
    Upheaval,
    /// Those of the mushroom hollow: see `fungal.rs`. `Spores` is the bite of a cloud.
    Puff,
    Lob,
    Spores,
    Clamp,
    Stamp,
    Dazzle,
    Tendril,
    Buffet,
    Swoop,
    Scales,
    Downpour,
    /// The second attacks of those of the forest, and what the elder does once angry: see
    /// `forest.rs`. `Wake` is the change itself, of the elder and of the lion.
    Reap,
    Fell,
    Twin,
    Respit,
    Bristle,
    Stomp,
    Maul,
    Lash,
    Crush,
    Wake,
    /// Those of the clouds: see `clouds.rs`.
    Peck,
    Redart,
    Wingsweep,
    Trample,
    Toll,
    Halo,
    Swat,
    /// The second strike of a Late Sting, and the landing of Ram's Fall (`named.rs`).
    Echo,
    Landing,
    /// The gesture of a spell. It does nothing by itself: see `spell.rs`.
    Spell,
    /// The knight's three cuts, then what letting the shield go strikes with: see `shield.rs`.
    Cut,
    BackCut,
    Cleave,
    Riposte,
    Bash,
    /// A blow that a shield stopped. It does nothing, and nothing a wound sets off follows it.
    Warded,
    /// What the Gardener's strokes and spells do to a hero (see `gardener.rs`).
    Hex,
}

/// What an attack does once it is let go.
#[derive(Clone, Copy, Debug)]
pub enum Shape {
    /// Touches everyone within `reach` metres and `half` of an angle, in radians.
    Arc { reach: f32, half: f32 },
    /// Flies `range` metres.
    Shot { range: f32, speed: f32 },
    /// Runs `short` metres through the ground, or `long` when charged.
    Roots { short: f32, long: f32, speed: f32 },
}

/// Times in seconds, speeds in metres per second.
pub struct Blow {
    pub windup: f32,
    pub strike: f32,
    pub recover: f32,
    pub shape: Shape,
    pub damage: f32,
    pub shove: f32,
    /// Speed of the step forward while striking.
    pub lunge: f32,
    /// Share of walking speed left while attacking.
    pub glide: f32,
    pub stamina: f32,
    pub freeze: f32,
    /// Makes the victim flinch.
    pub staggers: bool,
    /// Nothing stands firm against it.
    pub breaks: bool,
    /// Seconds it can be held back to grow. At most it hurts this much more: `CHARGED`.
    pub charge: f32,
}

pub const CHARGED: f32 = 1.2;

impl Blow {
    /// Reach and half angle of what touches around.
    pub(crate) fn arc(&self) -> Option<(f32, f32)> {
        match self.shape {
            Shape::Arc { reach, half } => Some((reach, half)),
            _ => None,
        }
    }
}

impl Weapon {
    /// Those a hero may hold. A new one needs a line here.
    pub const HELD: [Weapon; 3] = [Weapon::Staff, Weapon::Daggers, Weapon::Sword];

    /// `step` counts the light attacks of a chain. `close` when an enemy is within arm's reach.
    pub fn attack(self, heavy: bool, step: u8, close: bool) -> Attack {
        match (self, heavy) {
            (Weapon::Claws, _) => Attack::Claw,
            (Weapon::Thorns, _) => Attack::Spit,
            (Weapon::Stone, _) => Attack::Tumble,
            (Weapon::Talons, true) => Attack::Pounce,
            (Weapon::Talons, false) => if step == 1 { Attack::Rake } else { Attack::Claw },
            (Weapon::Elder, false) => Attack::GreatClaw,
            (Weapon::Elder, true) => Attack::Quake,
            (Weapon::Beak, _) => Attack::Dart,
            (Weapon::Horns, _) => Attack::Butt,
            (Weapon::Chime, _) => Attack::Gust,
            (Weapon::Mane, false) => Attack::GreatClaw,
            (Weapon::Mane, true) if close => Attack::Roar,
            (Weapon::Mane, true) => Attack::Pounce,
            (Weapon::Pincers, false) => Attack::Pincer,
            (Weapon::Pincers, true) => Attack::Sting,
            (Weapon::Jaws, false) => Attack::Snap,
            (Weapon::Jaws, true) => Attack::Burrow,
            (Weapon::Brazier, false) => Attack::Coals,
            (Weapon::Brazier, true) => Attack::Scour,
            (Weapon::Scythes, false) => Attack::Scythe,
            (Weapon::Scythes, true) => Attack::Stoop,
            (Weapon::Spores, false) => Attack::Puff,
            (Weapon::Spores, true) => Attack::Lob,
            (Weapon::Shell, false) => Attack::Clamp,
            (Weapon::Shell, true) => Attack::Stamp,
            (Weapon::Lure, false) => Attack::Dazzle,
            (Weapon::Lure, true) => Attack::Tendril,
            (Weapon::Wings, false) => Attack::Buffet,
            (Weapon::Wings, true) => Attack::Swoop,
            (Weapon::Sword, true) => Attack::Bash,
            (Weapon::Sword, false) => [Attack::Cut, Attack::BackCut, Attack::Cleave][step as usize % 3],
            (Weapon::Daggers, true) => Attack::Dash,
            (Weapon::Daggers, false) => [Attack::Slash, Attack::BackSlash, Attack::CrossCut][step as usize % 3],
            (Weapon::Staff, true) => Attack::Roots,
            (Weapon::Staff, false) if close => Attack::Push,
            (Weapon::Staff, false) => [Attack::Bolt, Attack::SecondBolt, Attack::GreatBolt][step as usize % 3],
        }
    }
}

impl Attack {
    #[rustfmt::skip]
    pub fn blow(self) -> &'static Blow {
        const RANGE: f32 = 10.0;
        match self {
            Attack::Reap | Attack::Fell | Attack::Twin | Attack::Respit | Attack::Bristle | Attack::Stomp | Attack::Maul | Attack::Lash | Attack::Crush | Attack::Wake => forest::blow(self),
            Attack::Peck | Attack::Redart | Attack::Wingsweep | Attack::Trample | Attack::Toll | Attack::Halo | Attack::Swat => clouds::blow(self),
            Attack::Puff | Attack::Lob | Attack::Spores | Attack::Clamp | Attack::Stamp | Attack::Dazzle | Attack::Tendril | Attack::Buffet | Attack::Swoop | Attack::Scales | Attack::Downpour => fungal::blow(self),
            Attack::Bolt => &Blow {
                windup: 0.15, strike: 0.08, recover: 0.24, shape: Shape::Shot { range: RANGE, speed: 17.0 }, damage: 7.0,
                shove: 1.2, lunge: 0.0, glide: 0.6, stamina: 7.0, freeze: 0.03, staggers: false, breaks: false, charge: 0.0,
            },
            Attack::SecondBolt => &Blow {
                windup: 0.13, strike: 0.08, recover: 0.24, shape: Shape::Shot { range: RANGE, speed: 17.0 }, damage: 7.0,
                shove: 1.2, lunge: 0.0, glide: 0.6, stamina: 7.0, freeze: 0.03, staggers: false, breaks: false, charge: 0.0,
            },
            Attack::GreatBolt => &Blow {
                windup: 0.28, strike: 0.10, recover: 0.40, shape: Shape::Shot { range: RANGE, speed: 15.0 }, damage: 14.0,
                shove: 5.0, lunge: 0.0, glide: 0.35, stamina: 11.0, freeze: 0.07, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Push => &Blow {
                windup: 0.14, strike: 0.12, recover: 0.26, shape: Shape::Arc { reach: 2.2, half: 1.4 }, damage: 6.0,
                shove: 13.0, lunge: 1.5, glide: 0.0, stamina: 10.0, freeze: 0.05, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Roots => &Blow {
                windup: 0.34, strike: 0.10, recover: 0.42, shape: Shape::Roots { short: 5.0, long: 9.0, speed: 17.0 }, damage: 20.0,
                shove: 5.0, lunge: 0.0, glide: 0.3, stamina: 28.0, freeze: 0.09, staggers: true, breaks: true, charge: 0.9,
            },
            Attack::Cut | Attack::BackCut => &Blow {
                windup: 0.20, strike: 0.11, recover: 0.30, shape: Shape::Arc { reach: 2.2, half: 1.45 }, damage: 11.0,
                shove: 2.0, lunge: 3.5, glide: 0.35, stamina: 7.0, freeze: 0.06, staggers: false, breaks: false, charge: 0.0,
            },
            Attack::Cleave => &Blow {
                windup: 0.30, strike: 0.12, recover: 0.40, shape: Shape::Arc { reach: 2.5, half: 1.2 }, damage: 23.0,
                shove: 6.0, lunge: 5.0, glide: 0.25, stamina: 11.0, freeze: 0.09, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Riposte => &Blow {
                windup: 0.12, strike: 0.12, recover: 0.34, shape: Shape::Arc { reach: 2.6, half: 0.8 }, damage: 40.0,
                shove: 4.0, lunge: 9.0, glide: 0.0, stamina: 10.0, freeze: 0.11, staggers: true, breaks: true, charge: 0.0,
            },
            Attack::Bash => &Blow {
                windup: 0.15, strike: 0.12, recover: 0.36, shape: Shape::Arc { reach: 2.2, half: 1.3 }, damage: 22.0,
                shove: 13.0, lunge: 8.0, glide: 0.0, stamina: 12.0, freeze: 0.10, staggers: true, breaks: true, charge: 0.0,
            },
            Attack::Echo => &Blow {
                windup: 0.0, strike: 0.0, recover: 0.0, shape: Shape::Shot { range: 0.0, speed: 0.0 }, damage: 0.0,
                shove: 2.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.04, staggers: false, breaks: false, charge: 0.0,
            },
            Attack::Landing => &Blow {
                windup: 0.0, strike: 0.0, recover: 0.0, shape: Shape::Shot { range: 0.0, speed: 0.0 }, damage: 0.0,
                shove: 8.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.08, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Warded => &Blow {
                windup: 0.0, strike: 0.0, recover: 0.0, shape: Shape::Shot { range: 0.0, speed: 0.0 }, damage: 0.0,
                shove: 0.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.0, staggers: false, breaks: false, charge: 0.0,
            },
            Attack::Slash | Attack::BackSlash => &Blow {
                windup: 0.09, strike: 0.10, recover: 0.17, shape: Shape::Arc { reach: 1.7, half: 1.2 }, damage: 7.0,
                shove: 0.6, lunge: 6.0, glide: 0.5, stamina: 5.0, freeze: 0.035, staggers: false, breaks: false, charge: 0.0,
            },
            Attack::CrossCut => &Blow {
                windup: 0.17, strike: 0.11, recover: 0.30, shape: Shape::Arc { reach: 1.9, half: 1.3 }, damage: 14.0,
                shove: 3.5, lunge: 9.0, glide: 0.3, stamina: 8.0, freeze: 0.07, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Dash => &Blow {
                windup: 0.16, strike: 0.17, recover: 0.28, shape: Shape::Arc { reach: 0.9, half: PI }, damage: 14.0,
                shove: 0.0, lunge: 24.0, glide: 0.3, stamina: 24.0, freeze: 0.05, staggers: false, breaks: false, charge: 0.6,
            },
            Attack::Blast => &Blow {
                windup: 0.0, strike: 0.0, recover: 0.0, shape: Shape::Arc { reach: 2.3, half: PI }, damage: 0.0,
                shove: 5.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.03, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::WindCut => &Blow {
                windup: 0.0, strike: 0.0, recover: 0.0, shape: Shape::Shot { range: 7.0, speed: 18.0 }, damage: 8.0,
                shove: 3.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.03, staggers: false, breaks: false, charge: 0.0,
            },
            Attack::Dart => &Blow {
                windup: 0.60, strike: 0.24, recover: 0.95, shape: Shape::Arc { reach: 1.0, half: 0.9 }, damage: 16.0,
                shove: 7.0, lunge: 15.0, glide: 0.0, stamina: 0.0, freeze: 0.06, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Butt => &Blow {
                windup: 0.85, strike: 0.62, recover: 1.10, shape: Shape::Arc { reach: 0.9, half: 1.1 }, damage: 15.0,
                shove: 19.0, lunge: 12.0, glide: 0.0, stamina: 0.0, freeze: 0.09, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Gust => &Blow {
                windup: 0.85, strike: 0.10, recover: 0.90, shape: Shape::Shot { range: 14.0, speed: 8.5 }, damage: 9.0,
                shove: 15.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.05, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Roar => &Blow {
                windup: 1.20, strike: 0.14, recover: 1.20, shape: Shape::Shot { range: 13.0, speed: 10.0 }, damage: 16.0,
                shove: 17.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.07, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Pincer => &Blow {
                windup: 0.65, strike: 0.14, recover: 0.85, shape: Shape::Arc { reach: 2.0, half: 1.1 }, damage: 15.0,
                shove: 6.0, lunge: 4.5, glide: 0.0, stamina: 0.0, freeze: 0.06, staggers: true, breaks: false, charge: 0.0,
            },
            // The tail stays up for a long time, then falls all at once.
            Attack::Sting => &Blow {
                windup: 1.15, strike: 0.14, recover: 1.15, shape: Shape::Arc { reach: 3.0, half: 0.45 }, damage: 24.0,
                shove: 8.0, lunge: 2.0, glide: 0.0, stamina: 0.0, freeze: 0.09, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Snap => &Blow {
                windup: 0.55, strike: 0.18, recover: 0.80, shape: Shape::Arc { reach: 1.4, half: 0.8 }, damage: 13.0,
                shove: 6.0, lunge: 9.0, glide: 0.0, stamina: 0.0, freeze: 0.05, staggers: true, breaks: false, charge: 0.0,
            },
            // A leap under the ground: it only hurts where it comes out.
            Attack::Burrow => &Blow {
                windup: 0.70, strike: 1.00, recover: 1.20, shape: Shape::Arc { reach: 1.9, half: PI }, damage: 22.0,
                shove: 9.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.08, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Coals => &Blow {
                windup: 0.80, strike: 0.10, recover: 0.80, shape: Shape::Shot { range: 13.0, speed: 9.0 }, damage: 10.0,
                shove: 4.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.05, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Scour => &Blow {
                windup: 0.90, strike: 0.20, recover: 1.00, shape: Shape::Arc { reach: 2.5, half: PI }, damage: 14.0,
                shove: 14.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.06, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Scythe => &Blow {
                windup: 0.85, strike: 0.16, recover: 0.80, shape: Shape::Arc { reach: 3.4, half: 1.2 }, damage: 24.0,
                shove: 10.0, lunge: 5.0, glide: 0.0, stamina: 0.0, freeze: 0.10, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Backswing => &Blow {
                windup: 0.55, strike: 0.16, recover: 1.00, shape: Shape::Arc { reach: 3.4, half: 1.2 }, damage: 24.0,
                shove: 10.0, lunge: 5.0, glide: 0.0, stamina: 0.0, freeze: 0.10, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Stoop => &Blow {
                windup: 1.00, strike: 0.60, recover: 1.20, shape: Shape::Arc { reach: 2.6, half: PI }, damage: 28.0,
                shove: 11.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.10, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Shards => &Blow {
                windup: 1.10, strike: 0.14, recover: 1.10, shape: Shape::Shot { range: 14.0, speed: 10.5 }, damage: 14.0,
                shove: 9.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.06, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Upheaval => &Blow {
                windup: 1.30, strike: 0.14, recover: 1.10, shape: Shape::Roots { short: 11.0, long: 11.0, speed: 9.0 }, damage: 20.0,
                shove: 5.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.08, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Hex => &Blow {
                windup: 0.0, strike: 0.1, recover: 0.0, shape: Shape::Arc { reach: 1.0, half: PI }, damage: 0.0,
                shove: 6.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.05, staggers: true, breaks: false, charge: 0.0,
            },
            // The range is what a spell is aimed within.
            Attack::Spell => &Blow {
                windup: 0.30, strike: 0.35, recover: 0.20, shape: Shape::Shot { range: 11.0, speed: 0.0 }, damage: 0.0,
                shove: 0.0, lunge: 0.0, glide: 0.3, stamina: 0.0, freeze: 0.0, staggers: false, breaks: false, charge: 0.0,
            },
            Attack::Claw => &Blow {
                windup: 0.70, strike: 0.14, recover: 0.80, shape: Shape::Arc { reach: 2.0, half: 1.0 }, damage: 18.0,
                shove: 7.0, lunge: 5.5, glide: 0.0, stamina: 0.0, freeze: 0.07, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Spit => &Blow {
                windup: 0.75, strike: 0.10, recover: 0.70, shape: Shape::Shot { range: 15.0, speed: 10.0 }, damage: 12.0,
                shove: 4.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.05, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Tumble => &Blow {
                windup: 0.90, strike: 1.10, recover: 1.30, shape: Shape::Arc { reach: 0.8, half: 1.4 }, damage: 24.0,
                shove: 11.0, lunge: 10.5, glide: 0.0, stamina: 0.0, freeze: 0.08, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Rake => &Blow {
                windup: 0.42, strike: 0.13, recover: 0.95, shape: Shape::Arc { reach: 2.2, half: 1.0 }, damage: 18.0,
                shove: 8.0, lunge: 7.0, glide: 0.0, stamina: 0.0, freeze: 0.07, staggers: true, breaks: false, charge: 0.0,
            },
            // The leap is the strike. It only hurts where it lands.
            Attack::Pounce => &Blow {
                windup: 0.95, strike: 0.55, recover: 1.15, shape: Shape::Arc { reach: 2.3, half: PI }, damage: 26.0,
                shove: 10.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.09, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::GreatClaw => &Blow {
                windup: 0.90, strike: 0.16, recover: 0.85, shape: Shape::Arc { reach: 3.5, half: 1.2 }, damage: 26.0,
                shove: 11.0, lunge: 5.0, glide: 0.0, stamina: 0.0, freeze: 0.10, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Quake => &Blow {
                windup: 1.25, strike: 0.14, recover: 1.10, shape: Shape::Roots { short: 12.0, long: 12.0, speed: 9.0 }, damage: 26.0,
                shove: 5.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.08, staggers: true, breaks: false, charge: 0.0,
            },
        }
    }

    /// The strike is a leap, over or under the ground.
    pub fn leaps(self) -> bool {
        matches!(self, Attack::Pounce | Attack::Burrow | Attack::Stoop | Attack::Swoop)
    }

    pub fn is_dagger(self) -> bool {
        matches!(self, Attack::Slash | Attack::BackSlash | Attack::CrossCut | Attack::Dash)
    }

    pub fn is_sword(self) -> bool {
        matches!(self, Attack::Cut | Attack::BackCut | Attack::Cleave | Attack::Riposte | Attack::Bash)
    }

    /// The heavy blow of a hero: it breaks shields and fills the balance bar.
    pub fn is_heavy(self) -> bool {
        matches!(self, Attack::Roots | Attack::Dash | Attack::Riposte | Attack::Bash | Attack::Landing)
    }

    /// The third of a chain.
    pub fn ends_chain(self) -> bool {
        matches!(self, Attack::GreatBolt | Attack::CrossCut | Attack::Cleave)
    }

    /// Whether the weapon itself touches the enemy.
    pub fn is_swing(self) -> bool {
        matches!(self.blow().shape, Shape::Arc { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seed_stays_on_its_key() {
        let mut arms = Arms::hero();
        arms.plant(Seed::Frost);
        assert_eq!(arms.planted().count(), 0, "not found yet");
        Seed::ALL.into_iter().for_each(|seed| arms.found.toggle(seed));
        arms.gear.slots = 3;
        [Seed::Bloom, Seed::Frost, Seed::Thorn].into_iter().for_each(|seed| arms.plant(seed));
        let keys = |arms: &Arms| [0, 1, 2].map(|socket| arms.in_socket(socket));
        assert_eq!(keys(&arms), [Some(Seed::Bloom), Some(Seed::Frost), Some(Seed::Thorn)]);
        // Taken out, it leaves its key empty, and the others stay on theirs.
        arms.plant(Seed::Bloom);
        assert_eq!(keys(&arms), [None, Some(Seed::Frost), Some(Seed::Thorn)]);
        // Two seeds trade places, and one that comes from outside takes the place of the other.
        arms.place(Seed::Thorn, 1);
        assert_eq!(keys(&arms), [None, Some(Seed::Thorn), Some(Seed::Frost)]);
        arms.place(Seed::Gale, 2);
        assert_eq!(keys(&arms), [None, Some(Seed::Thorn), Some(Seed::Gale)]);
        arms.place(Seed::Gale, 3);
        assert_eq!(arms.socket_of(Seed::Gale), Some(2), "there is no fourth");
        // The daggers in the bag only hold one: the first moves in, the other has no room.
        arms.hold(0);
        assert_eq!((arms.weapon(), arms.gear.slots), (Weapon::Daggers, 1));
        assert_eq!(keys(&arms), [Some(Seed::Thorn), None, None]);
        // Full: the last one gives way.
        arms.plant(Seed::Ember);
        assert_eq!(arms.planted().collect::<Vec<_>>(), [Seed::Ember]);
    }

    #[test]
    fn the_last_weapon_of_a_kind_stays() {
        let mut arms = Arms::hero();
        assert!(!arms.may_toss(Own::Gear(0)));
        arms.bag.push(Gear::worn(Weapon::Staff));
        arms.bag.push(Gear::worn(Weapon::Daggers));
        arms.bag.push(Gear::worn(Weapon::Sword));
        assert!(arms.may_toss(Own::Gear(0)) && arms.may_toss(Own::Gear(1)) && !arms.may_toss(Own::Gear(9)));
    }

    #[test]
    fn clothes_and_weapons_share_the_bag() {
        let mut arms = Arms::hero();
        let hats = [20, 30, 40].map(|gain| Piece { gain, ..Piece::plain(Wear::SilkHat) });
        hats.into_iter().for_each(|hat| arms.receive(hat));
        assert_eq!((arms.outfit.at(Spot::Hat), arms.folded.as_slice()), (Some(hats[0]), &hats[1..]));
        assert_eq!(arms.best(Wear::SilkHat), Some(hats[2]));
        // Changes places with the one that is worn.
        arms.put_on(1);
        assert_eq!((arms.outfit.at(Spot::Hat), arms.folded.as_slice()), (Some(hats[2]), &[hats[1], hats[0]][..]));
        while arms.has_room(Weapon::Staff) {
            arms.bag.push(Gear::worn(Weapon::Staff));
        }
        // A pair of daggers and a sword among them wait at the heart-tree.
        assert_eq!(arms.bag.len() - 2 + arms.folded.len(), BAG);
        arms.take_off(Spot::Hat);
        assert!(!arms.has_room_for_clothes() && arms.outfit.wears(Wear::SilkHat), "a full bag");
        arms.folded.pop();
        arms.take_off(Spot::Hat);
        assert!(!arms.outfit.wears(Wear::SilkHat) && arms.folded.contains(&hats[2]));
        // A larger one has room again, and there is a largest.
        assert!(!arms.has_room_for_clothes());
        arms.bags = 1;
        assert!(arms.has_room_for_clothes() && arms.room() == BAG + BAG_MORE);
        arms.bags = 99;
        assert_eq!(arms.room(), BAG + BAG_MORE * BAGS);
    }
}
