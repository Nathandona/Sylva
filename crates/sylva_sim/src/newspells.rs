//! What the skills of a branch add to spells: the spells that are learnt, what they leave on heroes
//! for a while, and how a heal or a blow of a spell grows. `spell.rs` calls in here.

use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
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
    spell::{self, Field, Flies, Flight, Kind},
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
const SPRING_AGAIN: f32 = 120.0;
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
/// Swarm of petals: how many heroes, how far, what each gets, and what the weapons add.
const SWARM: (usize, f32, f32) = (3, 14.0, 30.0);
const SWIFT: f32 = 3.0;
const SWIFT_PACE: f32 = 1.2;
const STOPS: f32 = 8.0;
const PETALS_FLY: f32 = 0.5;
/// Sleeping flower: how long the bud takes to open, how far it reaches, and for how long they sleep.
pub const BUD_OPENS: f32 = 1.2;
pub const BUD: f32 = 3.0;
const BUD_AT_HAND: f32 = 2.0;
pub const SLEEPS: f32 = 3.0;
pub(crate) const WAKES_HURT: f32 = 1.5;
pub(crate) const DOZY_PACE: f32 = 0.5;
/// Trail of cinders: the width of one patch, how long it burns, each second, and its shapes.
pub const CINDER: f32 = 0.9;
pub const CINDERS_LAST: f32 = 5.0;
pub(crate) const CINDERS_HURT: f32 = 14.0;
const CINDER_LINE: f32 = 9.0;
const CINDER_RING: (f32, usize) = (3.0, 12);
pub(crate) const CINDER_TRAIL: (f32, f32) = (4.0, 0.8);
/// Meteor: how long it falls, how far it reaches, what it does, what is left of it at the edge,
/// what it does to its caster, and how high the sword leaps with it.
pub const METEOR_FALLS: f32 = 2.0;
pub const METEOR: f32 = 5.0;
pub(crate) const METEOR_HURTS: f32 = 170.0;
pub(crate) const METEOR_EDGE: f32 = 0.5;
pub(crate) const METEOR_OWN: f32 = 40.0;
pub const LEAP_HIGH: f32 = 6.0;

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
            &mut self.skin_left, &mut self.swift, &mut self.stops, &mut self.cold_skin, &mut self.bark, &mut self.hedge,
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
fn wounded(everyone: &Everyone, at: Vec3, reach: f32) -> Vec<(Entity, Vec3)> {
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

/// Where a spell is cast from, and to.
pub(crate) struct Aimed {
    pub by: Entity,
    pub weapon: Weapon,
    pub from: Vec3,
    pub forward: Vec2,
    pub ahead: Vec2,
    pub at: Vec3,
    pub target: Option<Entity>,
    pub power: f32,
}

/// Lets go of a learnt spell. What it returns is a move of the hero that comes with it.
pub(crate) fn cast(commands: &mut Commands, spell: Spell, aim: &Aimed, everyone: &mut Everyone) -> Option<Flight> {
    let Aimed { by, weapon, from, forward, ahead, at, target, power } = *aim;
    let flight = |kind, left, to| Flight { kind, age: 0.0, left, from, to, target, power };
    match spell {
        Spell::Swarm => {
            let Ok((_, _, _, caster, _)) = everyone.get(by) else { return None };
            let reach = SWARM.1 * caster.petals();
            let near = wounded(everyone, from, reach);
            let mut reached: Vec<(Entity, Vec3, Vec3)> = near.iter().take(SWARM.0).map(|(hero, at)| (*hero, from, *at)).collect();
            // From the staff each swarm jumps once more. Alone, it comes back to the caster.
            if weapon == Weapon::Staff {
                let mut others: Vec<(Entity, Vec3)> = near.iter().skip(SWARM.0).copied().collect();
                if near.len() == 1 {
                    others = near.clone();
                }
                let jumps: Vec<(Entity, Vec3, Vec3)> = reached.iter().zip(others).map(|((_, _, start), (hero, at))| (hero, *start, at)).collect();
                reached.extend(jumps);
            }
            for (hero, start, end) in reached {
                mend(everyone, by, hero, SWARM.2 * power);
                if let Ok((_, _, _, mut fighter, _)) = everyone.get_mut(hero) {
                    match weapon {
                        Weapon::Daggers => fighter.boons.swift = SWIFT,
                        Weapon::Sword => fighter.boons.stops = STOPS,
                        _ => {}
                    }
                }
                let line = end - start;
                commands.spawn(Field { way: line.xz(), half: line.y, ..Field::new(Kind::Petals, by, start, PETALS_FLY, power) });
            }
            None
        }
        Spell::Sleeping => {
            let Ok((_, _, _, caster, _)) = everyone.get(by) else { return None };
            let (at, reach, opens) = match weapon {
                Weapon::Daggers => (from, BUD, BUD_OPENS),
                // A moment all the same, so that it is seen.
                Weapon::Sword => (from, BUD_AT_HAND, 0.1),
                _ => (at, BUD, BUD_OPENS),
            };
            commands.spawn(Field { half: reach * caster.petals(), ..Field::new(Kind::Bud, by, at, opens, power) });
            (weapon == Weapon::Daggers).then(|| flight(Flies::Back, spell::BACK.1, from))
        }
        Spell::Cinders => {
            let mut patch = |at: Vec3| drop(commands.spawn(Field::new(Kind::Cinders, by, at, CINDERS_LAST, power)));
            let flat = |way: Vec2| Vec3::new(way.x, 0.0, way.y);
            match weapon {
                Weapon::Daggers => {
                    patch(from);
                    if let Ok((_, _, _, mut fighter, _)) = everyone.get_mut(by) {
                        (fighter.boons.trail, fighter.boons.trail_at) = (CINDER_TRAIL.0, from);
                    }
                }
                Weapon::Sword => (0..CINDER_RING.1).for_each(|i| patch(from + flat(Vec2::from_angle(i as f32 / CINDER_RING.1 as f32 * std::f32::consts::TAU) * CINDER_RING.0))),
                _ => {
                    let patches = (CINDER_LINE / (CINDER * 1.5)).ceil() as usize;
                    (0..patches).for_each(|i| patch(from + flat(ahead) * (1.0 + i as f32 / (patches - 1) as f32 * (CINDER_LINE - 1.0))));
                }
            }
            None
        }
        Spell::Meteor => {
            let at = match (weapon, target) {
                (Weapon::Daggers, Some(foe)) => everyone.get(foe).map_or(at, |(_, body, ..)| body.at),
                (Weapon::Sword, _) if target.is_none() => from + Vec3::new(forward.x, 0.0, forward.y) * METEOR,
                _ => at,
            };
            let follows = target.filter(|_| weapon == Weapon::Daggers);
            // Whoever falls with it is not hurt by it.
            let spares = weapon == Weapon::Sword;
            commands.spawn(Field { on: follows, burning: spares, ..Field::new(Kind::Meteor, by, at, METEOR_FALLS, power) });
            spares.then(|| flight(Flies::Leap, METEOR_FALLS, at))
        }
        _ => None,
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
