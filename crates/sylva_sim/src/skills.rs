//! The skill tree (`docs/skills.md`): a branch for each seed. Planting gives points in the branch of
//! that seed, they are spent at a heart-tree, and three spells of those known hang on Q, E and R.
//! What a skill does lives where the thing it changes lives: they all ask `Fighter::knows`.

use bevy_ecs::prelude::*;

use crate::{
    Body, Intent, Place, Player,
    arms::{Arms, Seed},
    fight::{Fighter, Vitals},
    frostthorn::OAK_HEALTH,
    loot::REST_REACH,
    region::Regions,
    spell,
};

/// Points for each tree where a seed of this hero grows, and for the Wanted of such a region.
pub const PER_TREE: u16 = 3;
pub const PER_WANTED: u16 = 1;

/// What the Glass heart takes of the health and adds to every blow.
pub const GLASS_TAKES: f32 = 1.0 / 3.0;
pub const GLASS_GIVES: f32 = 0.4;

/// Seconds without a blow before the tree may change.
const OUT: f32 = 3.0;

/// Morning dew, Dry wood, Clear water, Rich soil and Thin air.
pub const CHEAPER: f32 = 10.0;

/// The rows of a branch below its free spell, from the first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Row {
    Boost,
    Change,
    Spell,
    Last,
}

impl Row {
    pub fn price(self) -> u16 {
        match self {
            Row::Boost => 1,
            Row::Change => 2,
            Row::Spell => 3,
            Row::Last => 5,
        }
    }

    /// Points that must be spent in the branch before this row opens.
    pub fn opens(self) -> u16 {
        match self {
            Row::Boost => 0,
            Row::Change => 2,
            Row::Spell => 5,
            Row::Last => 10,
        }
    }
}

/// Everything that is bought. Each is a bit of `Skills::taken`, in the order of `TABLE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Skill {
    DeepRoots,
    WidePetals,
    MorningDew,
    KindHands,
    Overflow,
    DrowsyPollen,
    SharedSap,
    SecondBloom,
    SwarmOfPetals,
    SleepingFlower,
    SecondSpring,
    BloodLotus,
    WhiteHeat,
    WideFire,
    DryWood,
    HotGround,
    Chain,
    Tinder,
    Sparks,
    Fever,
    TrailOfCinders,
    Meteor,
    GlassHeart,
    EndlessFuse,
    LongWinter,
    WideWinter,
    ClearWater,
    ColdSkin,
    Brittle,
    SpreadingCold,
    ThinIce,
    Patience,
    Hail,
    IceDouble,
    AbsoluteZero,
    IceBilliards,
    LongThorns,
    OldBrambles,
    RichSoil,
    Bark,
    HungryBrambles,
    Provoke,
    Hooks,
    Hedge,
    SkinOfBark,
    GraspingRoots,
    PunchingBag,
    OldOak,
    StrongWind,
    LightFeet,
    ThinAir,
    WideWind,
    Slipstream,
    Tailwind,
    HardWalls,
    CarriedFire,
    StepOfWind,
    Updraft,
    Storm,
    EyeOfStorm,
}

/// Each skill with its branch and its row. A branch is filled in by adding its lines here.
#[rustfmt::skip]
pub const TABLE: [(Skill, Seed, Row); 60] = [
    (Skill::DeepRoots, Seed::Bloom, Row::Boost), (Skill::WidePetals, Seed::Bloom, Row::Boost), (Skill::MorningDew, Seed::Bloom, Row::Boost), (Skill::KindHands, Seed::Bloom, Row::Boost),
    (Skill::Overflow, Seed::Bloom, Row::Change), (Skill::DrowsyPollen, Seed::Bloom, Row::Change), (Skill::SharedSap, Seed::Bloom, Row::Change), (Skill::SecondBloom, Seed::Bloom, Row::Change),
    (Skill::SwarmOfPetals, Seed::Bloom, Row::Spell), (Skill::SleepingFlower, Seed::Bloom, Row::Spell),
    (Skill::SecondSpring, Seed::Bloom, Row::Last), (Skill::BloodLotus, Seed::Bloom, Row::Last),
    (Skill::WhiteHeat, Seed::Ember, Row::Boost), (Skill::WideFire, Seed::Ember, Row::Boost), (Skill::DryWood, Seed::Ember, Row::Boost), (Skill::HotGround, Seed::Ember, Row::Boost),
    (Skill::Chain, Seed::Ember, Row::Change), (Skill::Tinder, Seed::Ember, Row::Change), (Skill::Sparks, Seed::Ember, Row::Change), (Skill::Fever, Seed::Ember, Row::Change),
    (Skill::TrailOfCinders, Seed::Ember, Row::Spell), (Skill::Meteor, Seed::Ember, Row::Spell),
    (Skill::GlassHeart, Seed::Ember, Row::Last), (Skill::EndlessFuse, Seed::Ember, Row::Last),
    (Skill::LongWinter, Seed::Frost, Row::Boost), (Skill::WideWinter, Seed::Frost, Row::Boost), (Skill::ClearWater, Seed::Frost, Row::Boost), (Skill::ColdSkin, Seed::Frost, Row::Boost),
    (Skill::Brittle, Seed::Frost, Row::Change), (Skill::SpreadingCold, Seed::Frost, Row::Change), (Skill::ThinIce, Seed::Frost, Row::Change), (Skill::Patience, Seed::Frost, Row::Change),
    (Skill::Hail, Seed::Frost, Row::Spell), (Skill::IceDouble, Seed::Frost, Row::Spell),
    (Skill::AbsoluteZero, Seed::Frost, Row::Last), (Skill::IceBilliards, Seed::Frost, Row::Last),
    (Skill::LongThorns, Seed::Thorn, Row::Boost), (Skill::OldBrambles, Seed::Thorn, Row::Boost), (Skill::RichSoil, Seed::Thorn, Row::Boost), (Skill::Bark, Seed::Thorn, Row::Boost),
    (Skill::HungryBrambles, Seed::Thorn, Row::Change), (Skill::Provoke, Seed::Thorn, Row::Change), (Skill::Hooks, Seed::Thorn, Row::Change), (Skill::Hedge, Seed::Thorn, Row::Change),
    (Skill::SkinOfBark, Seed::Thorn, Row::Spell), (Skill::GraspingRoots, Seed::Thorn, Row::Spell),
    (Skill::PunchingBag, Seed::Thorn, Row::Last), (Skill::OldOak, Seed::Thorn, Row::Last),
    (Skill::StrongWind, Seed::Gale, Row::Boost), (Skill::LightFeet, Seed::Gale, Row::Boost), (Skill::ThinAir, Seed::Gale, Row::Boost), (Skill::WideWind, Seed::Gale, Row::Boost),
    (Skill::Slipstream, Seed::Gale, Row::Change), (Skill::Tailwind, Seed::Gale, Row::Change), (Skill::HardWalls, Seed::Gale, Row::Change), (Skill::CarriedFire, Seed::Gale, Row::Change),
    (Skill::StepOfWind, Seed::Gale, Row::Spell), (Skill::Updraft, Seed::Gale, Row::Spell),
    (Skill::Storm, Seed::Gale, Row::Last), (Skill::EyeOfStorm, Seed::Gale, Row::Last),
];

impl Skill {
    pub fn branch(self) -> Seed {
        TABLE[self as usize].1
    }

    pub fn row(self) -> Row {
        TABLE[self as usize].2
    }

    pub fn bit(self) -> u64 {
        1 << self as u32
    }

    /// The spell this skill teaches.
    pub fn teaches(self) -> Option<Spell> {
        match self {
            Skill::SwarmOfPetals => Some(Spell::Swarm),
            Skill::SleepingFlower => Some(Spell::Sleeping),
            Skill::TrailOfCinders => Some(Spell::Cinders),
            Skill::Meteor => Some(Spell::Meteor),
            Skill::Hail => Some(Spell::Hail),
            Skill::IceDouble => Some(Spell::Double),
            Skill::SkinOfBark => Some(Spell::Bark),
            Skill::GraspingRoots => Some(Spell::Roots),
            Skill::StepOfWind => Some(Spell::Step),
            Skill::Updraft => Some(Spell::Updraft),
            _ => None,
        }
    }

    /// The skills of a branch, from the first row to the last.
    pub fn of(seed: Seed) -> impl Iterator<Item = Skill> {
        TABLE.iter().filter(move |(_, branch, _)| *branch == seed).map(|(skill, ..)| *skill)
    }
}

/// What can hang on a spell key: the spell a seed has from the start, or one that is learnt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Spell {
    Frost,
    Thorn,
    Bloom,
    Ember,
    Gale,
    Swarm,
    Sleeping,
    Cinders,
    Meteor,
    Hail,
    Double,
    Bark,
    Roots,
    Step,
    Updraft,
}

impl Spell {
    /// The free spell of a seed.
    pub fn of(seed: Seed) -> Self {
        match seed {
            Seed::Frost => Spell::Frost,
            Seed::Thorn => Spell::Thorn,
            Seed::Bloom => Spell::Bloom,
            Seed::Ember => Spell::Ember,
            Seed::Gale => Spell::Gale,
        }
    }

    pub fn seed(self) -> Seed {
        match self {
            Spell::Frost | Spell::Hail | Spell::Double => Seed::Frost,
            Spell::Thorn | Spell::Bark | Spell::Roots => Seed::Thorn,
            Spell::Bloom | Spell::Swarm | Spell::Sleeping => Seed::Bloom,
            Spell::Ember | Spell::Cinders | Spell::Meteor => Seed::Ember,
            Spell::Gale | Spell::Step | Spell::Updraft => Seed::Gale,
        }
    }

    /// The skill that teaches it. A seed's own spell needs none, only the seed.
    pub fn taught_by(self) -> Option<Skill> {
        TABLE.iter().map(|(skill, ..)| *skill).find(|skill| skill.teaches() == Some(self))
    }

    /// The sap it takes with these skills.
    pub fn cost(self, taken: u64) -> f32 {
        let whole = match self {
            Spell::Swarm | Spell::Cinders | Spell::Double | Spell::Bark => 45.0,
            Spell::Sleeping | Spell::Roots => 50.0,
            Spell::Hail => 55.0,
            Spell::Meteor => 90.0,
            Spell::Step => 30.0,
            Spell::Updraft => 45.0,
            _ => spell::cost(self.seed()),
        };
        let cheaper = match self.seed() {
            Seed::Bloom => taken & Skill::MorningDew.bit() != 0,
            Seed::Ember => taken & Skill::DryWood.bit() != 0,
            Seed::Frost => taken & Skill::ClearWater.bit() != 0,
            Seed::Thorn => taken & Skill::RichSoil.bit() != 0,
            Seed::Gale => taken & Skill::ThinAir.bit() != 0,
        };
        whole - if cheaper { CHEAPER } else { 0.0 }
    }
}

/// What a player asks of their tree and their keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Lesson {
    Take(Skill),
    /// Gives back a whole branch.
    Forget(Seed),
    /// Puts a spell on the key 0, 1 or 2, or leaves it empty.
    Bind(u8, Option<Spell>),
}

/// The skills a hero has taken, and what hangs on their keys.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Skills {
    /// One bit for each skill taken.
    pub taken: u64,
    pub keys: [Option<Spell>; 3],
    /// The seeds whose spell has been offered a key, one bit each.
    pub offered: u8,
    /// Points earned in other worlds, by branch. This world's are counted as they are.
    pub away: [u16; 5],
    /// Seconds before the Second spring can raise someone again.
    pub spring: f32,
}

impl Skills {
    pub fn has(&self, skill: Skill) -> bool {
        self.taken & skill.bit() != 0
    }

    /// What these skills add to the most health one has, or hold back of it.
    pub fn fit(&self, vitals: &mut Vitals) {
        vitals.cut_back(if self.has(Skill::GlassHeart) { GLASS_TAKES } else { 0.0 }, if self.has(Skill::OldOak) { OAK_HEALTH } else { 0.0 });
    }

    /// Points spent in a branch.
    pub fn spent(&self, seed: Seed) -> u16 {
        Skill::of(seed).filter(|skill| self.has(*skill)).map(|skill| skill.row().price()).sum()
    }

    /// Points earned in a branch, here and everywhere else. There is no most.
    pub fn points(&self, regions: &Regions, player: Player, seed: Seed) -> u16 {
        let here = regions.depth(player, seed) as u16 * PER_TREE + regions.bounties(player, seed) as u16 * PER_WANTED;
        self.away[seed as usize].saturating_add(here)
    }

    /// Why this cannot be taken now, if it cannot. Where one stands is asked apart.
    pub fn may_take(&self, skill: Skill, points: u16) -> Result<(), Not> {
        if self.has(skill) {
            return Err(Not::Taken);
        }
        if skill.row() == Row::Last && Skill::of(skill.branch()).any(|other| other.row() == Row::Last && self.has(other)) {
            return Err(Not::Other);
        }
        if self.spent(skill.branch()) < skill.row().opens() {
            return Err(Not::Closed);
        }
        if points < self.spent(skill.branch()) + skill.row().price() {
            return Err(Not::Points);
        }
        Ok(())
    }

    /// Whether this spell can hang on a key.
    pub fn knows(&self, spell: Spell, arms: &Arms) -> bool {
        match spell.taught_by() {
            Some(skill) => self.has(skill),
            None => arms.found.has(spell.seed()),
        }
    }

    pub fn take(&mut self, skill: Skill, points: u16) -> bool {
        let may = self.may_take(skill, points).is_ok();
        if may {
            self.taken |= skill.bit();
        }
        may
    }

    /// Gives back a whole branch, and takes its learnt spells off the keys.
    pub fn forget(&mut self, seed: Seed) {
        for skill in Skill::of(seed) {
            self.taken &= !skill.bit();
            for key in &mut self.keys {
                if skill.teaches().is_some() && *key == skill.teaches() {
                    *key = None;
                }
            }
        }
    }

    /// Puts a known spell on a key. One that was on another key changes places with it.
    pub fn bind(&mut self, key: usize, spell: Option<Spell>, arms: &Arms) -> bool {
        if key >= self.keys.len() || spell.is_some_and(|spell| !self.knows(spell, arms)) {
            return false;
        }
        if let Some(other) = spell.and_then(|spell| self.keys.iter().position(|held| *held == Some(spell))) {
            self.keys[other] = self.keys[key];
        }
        self.keys[key] = spell;
        true
    }

    /// The spell of a seed found for the first time takes an empty key by itself: the key of its
    /// seed in the weapon if it has one, which is also where older games had it.
    pub fn offer(&mut self, arms: &Arms) {
        let mut news: Vec<Seed> = Seed::ALL.into_iter().filter(|seed| arms.found.has(*seed) && self.offered & 1 << *seed as u8 == 0).collect();
        news.sort_by_key(|seed| arms.socket_of(*seed).unwrap_or(usize::MAX));
        for seed in news {
            self.offered |= 1 << seed as u8;
            if self.keys.contains(&Some(Spell::of(seed))) {
                continue;
            }
            let own = arms.socket_of(seed).filter(|key| *key < 3 && self.keys[*key].is_none());
            if let Some(key) = own.or_else(|| self.keys.iter().position(Option::is_none)) {
                self.keys[key] = Some(Spell::of(seed));
            }
        }
    }

    /// Drops whatever breaks a rule: a branch that was not earned, two last ones, an unknown spell.
    pub fn sound(&mut self, regions: &Regions, player: Player, arms: &Arms) {
        for seed in Seed::ALL {
            let mut again = Skills::default();
            let points = self.points(regions, player, seed);
            let mut wanted: Vec<Skill> = Skill::of(seed).filter(|skill| self.has(*skill)).collect();
            wanted.sort_by_key(|skill| skill.row());
            if wanted.iter().any(|skill| !again.take(*skill, points)) {
                self.forget(seed);
            }
        }
        for key in 0..self.keys.len() {
            if self.keys[key].is_some_and(|spell| !self.knows(spell, arms)) {
                self.keys[key] = None;
            }
        }
    }
}

/// Why a skill cannot be taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Not {
    Taken,
    /// The other of the two last ones was taken.
    Other,
    /// Its row is not open yet.
    Closed,
    Points,
}

impl Fighter {
    /// Whether this hero has taken a skill. Set by `equip`.
    pub fn knows(&self, skill: Skill) -> bool {
        self.skills & skill.bit() != 0
    }
}

/// Takes what is asked of the tree and the keys, if it may be, and puts on each hero what acts.
/// The tree changes by a heart-tree, out of a fight.
pub fn equip(
    place: Res<Place>,
    regions: Res<Regions>,
    mut heroes: Query<(&Player, &Body, &Arms, &mut Intent, &mut Fighter, &mut Vitals, &mut Skills)>,
) {
    for (player, body, arms, mut intent, mut fighter, mut vitals, mut skills) in &mut heroes {
        let mut now = *skills;
        now.offer(arms);
        if let Some(lesson) = intent.lesson.take() {
            let at_tree = body.at.distance(place.0.around(body.at).rest) < REST_REACH;
            if at_tree && body.quiet > OUT && !vitals.is_down() {
                match lesson {
                    Lesson::Take(skill) => {
                        let points = now.points(&regions, *player, skill.branch());
                        now.take(skill, points);
                    }
                    Lesson::Forget(seed) => now.forget(seed),
                    Lesson::Bind(key, spell) => {
                        now.bind(key as usize, spell, arms);
                    }
                }
            }
        }
        now.sound(&regions, *player, arms);
        if *skills != now {
            *skills = now;
        }
        (fighter.skills, fighter.spells) = (now.taken, now.keys);
        now.fit(&mut vitals);
    }
}

#[cfg(test)]
#[path = "skills_tests.rs"]
pub(crate) mod tests;
