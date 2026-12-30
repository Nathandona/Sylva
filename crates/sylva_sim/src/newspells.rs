//! What the skills of a branch add to spells: what they leave on heroes for a while, and how a heal
//! or a blow of a spell grows, with the boosts and changes of Bloom and Ember. The spells that are
//! learnt are in `spells/`. `spell.rs` calls in here.

use bevy_ecs::prelude::*;
use bevy_math::Vec3;
use bevy_time::Time;

use crate::{
    Body, Player,
    arms::{Seed, Weapon},
    book::{Combo, Deed, UNTOUCHED},
    gale::LIGHT_FEET,
    fight::{ARRIVAL, Fighter, Side, Vitals},
    group::NEAR,
    risk::Flasks,
    frostthorn::ICE_SPEEDS,
    skills::{GLASS_GIVES, Skill, Skills, Spell},
    spell,
    spells::swarm::SWIFT_PACE,
};

/// Deep roots, Wide petals, White heat, Wide fire.
pub(crate) const DEEP_ROOTS: f32 = 1.25;
pub(crate) const WIDE_PETALS: f32 = 1.25;
pub(crate) const WHITE_HEAT: f32 = 0.15;
pub(crate) const WIDE_FIRE: f32 = 1.2;
/// Overflow: the most a skin of petals holds, and how long it stays.
pub const SKIN: f32 = 30.0;
const SKIN_LASTS: f32 = 8.0;
/// Drowsy pollen: what is left of their blows, and for how long.
pub(crate) const DROWSY_HITS: f32 = 0.8;
pub const DROWSY: f32 = 4.0;
const SHARED_SAP: f32 = 15.0;
const SECOND_BLOOM: (f32, f32) = (12.0, 12.0);
/// Second spring: how near, the share of health they rise with, and the wait.
const SPRING_REACH: f32 = 15.0;
const SPRING_SHARE: f32 = 0.5;
pub const SPRING_AGAIN: f32 = 120.0;
pub(crate) const BLOOD_REACH: f32 = 6.0;
/// Ember: hot ground each second, the explosion of one killed, the sparks of an explosion.
pub(crate) const HOT_GROUND: f32 = 6.0;
pub(crate) const CHAIN: (f32, f32) = (30.0, 2.5);
pub(crate) const TINDER: f32 = 3.0;
pub(crate) const SPARKS: (f32, f32, f32) = (0.3, 1.6, 2.2);
pub(crate) const SPARK_FLIES: f32 = 0.3;
const FEVER_UNDER: f32 = 0.35;
const FEVER: f32 = 0.5;
pub(crate) const FUSE_SAP: f32 = 30.0;
pub(crate) const FUSE_FOES: usize = 3;
pub(crate) const FUSE_AGAIN: f32 = 4.0;
/// What spells left for a while on a hero.
#[derive(Clone, Copy, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Boons {
    /// A skin of petals that takes blows first, and the seconds it has left.
    pub skin: f32,
    skin_left: f32,
    /// Seconds left of running faster.
    pub swift: f32,
    /// Seconds left of Light feet, and of the speed a Slipstream shares.
    pub light: f32,
    pub slip: f32,
    /// Rolls that cost nothing.
    pub free_rolls: u8,
    /// Seconds left in the eye of the storm, and in which the next dive hurts more.
    pub eye: f32,
    pub dive: f32,
    /// Hits in a row, how long the row waits, the wait before another counts, and whether the
    /// blade of the Storm is due.
    pub(crate) row: u8,
    #[serde(skip)]
    pub(crate) row_left: f32,
    #[serde(skip)]
    pub(crate) row_wait: f32,
    #[serde(skip)]
    pub(crate) blade: bool,
    /// For the book: the quiet before the last blow, health drunk this tick, and from whom.
    #[serde(skip)]
    pub(crate) untouched: f32,
    #[serde(skip)]
    pub(crate) leeched: f32,
    #[serde(skip)]
    pub(crate) leeched_from: Option<Entity>,
    /// Seconds left in which the next blow is stopped.
    pub stops: f32,
    /// Seconds left of the shell of an eggshell cloak, and the health it holds (`named.rs`).
    pub shelled: f32,
    pub(crate) shell_floor: f32,
    /// Seconds left of leaving cinders behind, and where the last were.
    pub(crate) trail: f32,
    #[serde(skip)]
    pub(crate) trail_at: Vec3,
    /// Who already had sap from this cast.
    #[serde(skip)]
    fed: [Option<Entity>; 4],
    /// Seconds left of cold skin, of bark by one's own brambles, of the shelter of a hedge, of a
    /// skin of bark and of running on thin ice.
    pub cold_skin: f32,
    pub bark: f32,
    pub hedge: f32,
    pub skin_of_bark: f32,
    pub skating: f32,
    /// Who gave the skin of bark, and who has just struck it.
    #[serde(skip)]
    pub(crate) barked_by: Option<Entity>,
    #[serde(skip)]
    pub(crate) pricked: Option<Entity>,
    /// Seconds left in which nobody hunts this hero.
    pub unseen: f32,
    /// A perfect dodge or a parry asks for the Absolute zero, and the wait before the next.
    #[serde(skip)]
    pub(crate) zero: bool,
    #[serde(skip)]
    pub(crate) zero_wait: f32,
    /// What the Punching bag holds, and whether a heavy attack has just left to give it back.
    pub stored: f32,
    #[serde(skip)]
    pub(crate) punch: bool,
    /// Whose old oak is near, for how long still, and what went to it.
    #[serde(skip)]
    pub(crate) oak: Option<Entity>,
    #[serde(skip)]
    pub(crate) oak_left: f32,
    #[serde(skip)]
    pub(crate) passed: f32,
}

impl Boons {
    pub(crate) fn pass(&mut self, dt: f32) {
        for timer in [
            &mut self.skin_left, &mut self.swift, &mut self.stops, &mut self.shelled, &mut self.cold_skin, &mut self.bark, &mut self.hedge,
            &mut self.skin_of_bark, &mut self.skating, &mut self.unseen, &mut self.zero_wait, &mut self.oak_left,
            &mut self.light, &mut self.slip, &mut self.eye, &mut self.dive, &mut self.row_left, &mut self.row_wait,
        ] {
            *timer = (*timer - dt).max(0.0);
        }
        if self.skin_left == 0.0 {
            self.skin = 0.0;
        }
    }

    pub(crate) fn pace(&self) -> f32 {
        let wind = if self.light > 0.0 { LIGHT_FEET.0 } else { 0.0 } + if self.slip > 0.0 { LIGHT_FEET.0 } else { 0.0 };
        1.0 + if self.swift > 0.0 { SWIFT_PACE - 1.0 } else { 0.0 } + if self.skating > 0.0 { ICE_SPEEDS } else { 0.0 } + wind
    }

    /// Health won back from bleeding or from a Blood lotus, kept for the book.
    pub(crate) fn drinks(&mut self, health: f32, from: Entity) {
        if health > 0.0 {
            (self.leeched, self.leeched_from) = (self.leeched + health, Some(from));
        }
    }

    /// What is left of a blow once the skin has taken what it can.
    pub(crate) fn soak(&mut self, damage: f32) -> f32 {
        let taken = self.skin.min(damage.max(0.0));
        self.skin -= taken;
        damage - taken
    }
}

impl Fighter {
    /// What the Glass heart adds to every blow.
    pub(crate) fn glass(&self) -> f32 {
        if self.knows(Skill::GlassHeart) { 1.0 + GLASS_GIVES } else { 1.0 }
    }

    /// How much wider and longer Bloom spells are.
    pub(crate) fn petals(&self) -> f32 {
        if self.knows(Skill::WidePetals) { WIDE_PETALS } else { 1.0 }
    }

    /// How much wider the explosions of spells are.
    pub(crate) fn fires(&self) -> f32 {
        if self.knows(Skill::WideFire) { WIDE_FIRE } else { 1.0 }
    }

    /// What the spells of this seed do, compared to a plain hero. Shares of one kind add up.
    pub(crate) fn heft(&self, seed: Seed, vitals: &Vitals) -> f32 {
        let mut more = if self.knows(Skill::GlassHeart) { GLASS_GIVES } else { 0.0 };
        if seed == Seed::Ember {
            more += if self.knows(Skill::WhiteHeat) { WHITE_HEAT } else { 0.0 };
            let low = vitals.health < vitals.health_most * FEVER_UNDER;
            more += if low && self.knows(Skill::Fever) { FEVER } else { 0.0 };
        }
        1.0 + more
    }
}

impl Spell {
    /// Whether it needs somebody to be put on: the daggers' mark and seed.
    pub fn needs_someone(self, weapon: Weapon) -> bool {
        weapon == Weapon::Daggers && matches!(self, Spell::Bloom | Spell::Ember | Spell::Roots)
    }
}

pub(crate) type Everyone<'w, 's> = crate::fight::Everyone<'w, 's>;

/// Living heroes within `reach` of `at`, the most wounded first.
pub(crate) fn wounded(everyone: &Everyone, at: Vec3, reach: f32) -> Vec<(Entity, Vec3)> {
    let mut near: Vec<(Entity, Vec3, f32)> = everyone
        .iter()
        .filter(|(_, body, _, fighter, vitals)| fighter.side == Side::Heroes && !fighter.decoy && !vitals.is_down() && body.at.distance(at) < reach)
        .map(|(hero, body, _, _, vitals)| (hero, body.at, vitals.health / vitals.health_most))
        .collect();
    near.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)));
    near.into_iter().map(|(hero, at, _)| (hero, at)).collect()
}

/// A heal that a Bloom spell of `by` gives to `target`, with all that `by` added to it.
pub(crate) fn mend(everyone: &mut Everyone, by: Entity, target: Entity, amount: f32) {
    let Ok((_, _, _, caster, _)) = everyone.get(by) else { return };
    let (deep, overflows, bleeds, shares) = (caster.knows(Skill::DeepRoots), caster.knows(Skill::Overflow), caster.knows(Skill::BloodLotus), caster.knows(Skill::SharedSap));
    let amount = amount * if deep { DEEP_ROOTS } else { 1.0 };
    let Ok((_, at, _, mut fighter, mut vitals)) = everyone.get_mut(target) else { return };
    if vitals.is_down() || amount <= 0.0 {
        return;
    }
    let at = at.at;
    let before = vitals.health;
    vitals.heal(amount);
    let healed = vitals.health - before;
    let over = amount - healed;
    if overflows && over > 0.0 {
        (fighter.boons.skin, fighter.boons.skin_left) = ((fighter.boons.skin + over).min(SKIN), SKIN_LASTS);
    }
    if bleeds && healed > 0.0 {
        fighter.boons.drinks(healed, by);
        fighter.marks.blood += healed;
        fighter.marks.blood_by = Some(by);
    }
    // Sap for a healed friend, or for oneself with nobody near.
    let alone = || !everyone.iter().any(|(other, body, _, fighter, vitals)| other != by && fighter.side == Side::Heroes && !fighter.decoy && !vitals.is_down() && body.at.distance(at) < NEAR);
    if !shares || target == by && !alone() {
        return;
    }
    let Ok((_, _, _, mut caster, _)) = everyone.get_mut(by) else { return };
    let fed = &mut caster.boons.fed;
    if fed.contains(&Some(target)) {
        return;
    }
    let Some(free) = fed.iter_mut().find(|place| place.is_none()) else { return };
    *free = Some(target);
    if let Ok((.., mut vitals)) = everyone.get_mut(target) {
        vitals.sap = (vitals.sap + SHARED_SAP).min(spell::SAP_MOST);
    }
}

/// Every spell that is cast starts anew: who was given sap, and the Second bloom.
pub(crate) fn begin(everyone: &mut Everyone, by: Entity) {
    let Ok((_, body, _, mut fighter, _)) = everyone.get_mut(by) else { return };
    fighter.boons.fed = [None; 4];
    let (at, blooms) = (body.at, fighter.knows(Skill::SecondBloom));
    if blooms && let Some((hero, _)) = wounded(everyone, at, SECOND_BLOOM.0).first().copied() {
        mend(everyone, by, hero, SECOND_BLOOM.1);
    }
}

/// Second spring: a hero who falls close to one who has it rises at once, themselves included.
pub fn spring(time: Res<Time>, mut heroes: Query<(Entity, &Body, &mut Fighter, &mut Vitals, &Flasks, &mut Skills), With<Player>>, mut deeds: MessageWriter<Deed>) {
    let dt = time.delta_secs();
    let mut springs = Vec::new();
    for (who, body, fighter, _, _, mut skills) in &mut heroes {
        if skills.spring > 0.0 {
            skills.spring = (skills.spring - dt).max(0.0);
        } else if fighter.knows(Skill::SecondSpring) {
            springs.push((who, body.at));
        }
    }
    let fallen: Vec<(Entity, Vec3)> = heroes
        .iter()
        .filter(|(.., vitals, flasks, _)| vitals.is_down() && vitals.down == 0.0 && flasks.fell.is_none())
        .map(|(who, body, ..)| (who, body.at))
        .collect();
    for (who, at) in fallen {
        let Some(place) = springs.iter().position(|(_, spring)| spring.distance(at) < SPRING_REACH) else { continue };
        let by = springs.swap_remove(place).0;
        if let Ok((.., mut skills)) = heroes.get_mut(by) {
            skills.spring = SPRING_AGAIN;
        }
        let Ok((_, _, mut fighter, mut vitals, ..)) = heroes.get_mut(who) else { continue };
        if fighter.boons.untouched >= UNTOUCHED {
            deeds.write(Deed::new(Combo::Coward, [who, by], at));
        }
        vitals.health = vitals.health_most * SPRING_SHARE;
        (vitals.calm, vitals.arriving) = (0.0, ARRIVAL);
        let kept = (fighter.skills, fighter.spells);
        *fighter = Fighter::new(fighter.side);
        (fighter.skills, fighter.spells) = kept;
    }
}
