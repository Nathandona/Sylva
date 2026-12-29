//! The Gale branch of the skill tree: who is never there. What its boosts and changes do, what a
//! Gale spell leaves on friends, and the two last powers. Its two new spells are in
//! `spells/step.rs` and `spells/updraft.rs`. `spell.rs` calls in here.

use bevy_ecs::prelude::*;
use bevy_math::{Vec3, Vec3Swizzles};
use bevy_time::Time;

use crate::{
    Gait,
    arms::{Arms, Seed},
    book::Deed,
    fight::{Fighter, Side, Struck, Vitals},
    newspells::Everyone,
    skills::Skill,
    spell::{self, Field, Harm, Kind},
    spells::updraft::{self, Spout},
};

/// Strong wind, Wide wind and Light feet: how much harder, how much wider, how much faster and for
/// how long.
pub const STRONG_WIND: f32 = 1.25;
pub const WIDE_WIND: f32 = 1.2;
pub const LIGHT_FEET: (f32, f32) = (0.10, 4.0);
/// Slipstream: how near the friends are, and how much faster they and the caster run for as long as
/// light feet last.
const SLIPSTREAM: (f32, f32) = (10.0, 0.10);
/// Tailwind: the rolls that cost nothing.
const TAILWIND: u8 = 2;
/// Hard walls: what a wall does more, and how much longer they are stunned.
pub(crate) const HARD_WALLS: (f32, f32) = (3.0, 0.6);
/// Carried fire: how long it clings and what it burns each second.
const BLAZE: (f32, f32) = (3.0, 8.0);
/// Storm: which hit in a row, how long a row waits for the next, the least between two that count,
/// how far the blade goes, half its width, what it hurts and how hard it throws.
pub const STORM_HIT: u8 = 5;
const ROW_WAITS: f32 = 3.0;
const ROW_APART: f32 = 0.15;
pub const BLADE: f32 = 10.0;
pub const BLADE_HALF: f32 = 1.3;
const BLADE_HURTS: f32 = 40.0;
const BLADE_THROWS: f32 = 8.0;
/// Eye of the storm: how many enemies and how near, how much faster one attacks, and the share of
/// its cost a roll keeps.
const EYE: (usize, f32) = (2, 5.0);
pub const EYE_HASTE: f32 = 0.25;
pub const EYE_ROLLS: f32 = 0.5;
const LINGERS: f32 = 0.15;
const SHOWS: f32 = 0.5;

impl Fighter {
    /// How much wider Gale spells reach.
    pub fn wide_wind(&self) -> f32 {
        if self.knows(Skill::WideWind) { WIDE_WIND } else { 1.0 }
    }

    /// How much faster an attack goes by.
    pub(crate) fn haste(&self) -> f32 {
        if self.boons.eye > 0.0 { 1.0 + EYE_HASTE } else { 1.0 }
    }

    /// Pays for a roll: nothing when the wind gave it, half in the eye of the storm.
    pub(crate) fn pays_roll(&mut self, vitals: &mut Vitals, cost: f32) {
        if self.boons.free_rolls > 0 {
            self.boons.free_rolls -= 1;
        } else {
            vitals.spend(cost * if self.boons.eye > 0.0 { EYE_ROLLS } else { 1.0 });
        }
    }
}

/// What casting any Gale spell leaves on the caster and their friends.
pub(crate) fn blown(by: Entity, everyone: &mut Everyone) {
    let Ok((_, body, _, mut fighter, _)) = everyone.get_mut(by) else { return };
    let at = body.at;
    if fighter.knows(Skill::LightFeet) {
        fighter.boons.light = LIGHT_FEET.1;
    }
    if fighter.knows(Skill::Tailwind) {
        fighter.boons.free_rolls = fighter.boons.free_rolls.max(TAILWIND);
    }
    if !fighter.knows(Skill::Slipstream) {
        return;
    }
    let mut near: Vec<Entity> = everyone
        .iter()
        .filter(|(who, body, _, fighter, vitals)| *who != by && fighter.side == Side::Heroes && !fighter.decoy && !vitals.is_down() && body.at.distance(at) < SLIPSTREAM.0)
        .map(|(who, ..)| who)
        .collect();
    // The speed is shared with the caster too. With nobody near, the free roll is theirs.
    let alone = near.is_empty();
    near.push(by);
    for hero in near {
        let Ok((.., mut fighter, _)) = everyone.get_mut(hero) else { continue };
        fighter.boons.slip = LIGHT_FEET.1;
        if hero != by || alone {
            fighter.boons.free_rolls = fighter.boons.free_rolls.max(1);
        }
    }
}

/// Carried fire: the cold, the fire and the bleeding of those a Gale spell touches pass on to the
/// others it touches. Nobody is held by it. A `wind` that stays gives each of these once to each.
pub(crate) fn carry(by: Entity, wind: Option<Entity>, touched: &[Entity], everyone: &mut Everyone) {
    if touched.len() < 2 || !everyone.get(by).is_ok_and(|(.., fighter, _)| fighter.knows(Skill::CarriedFire)) {
        return;
    }
    let (mut cold, mut fire) = (0.0f32, false);
    let mut bleeding = None;
    for foe in touched {
        let Ok((.., fighter, _)) = everyone.get(*foe) else { continue };
        let marks = &fighter.marks;
        cold = cold.max(fighter.chill).max(marks.frozen);
        fire |= marks.alight > 0.0 || marks.blaze > 0.0 || marks.seed.is_some();
        if let Some(wound) = marks.wound()
            && bleeding.is_none_or(|(_, rate)| wound.1 > rate)
        {
            bleeding = Some(wound);
        }
    }
    for foe in touched {
        let Ok((.., mut fighter, _)) = everyone.get_mut(*foe) else { continue };
        let marks = &mut fighter.marks;
        let mut first = |what| wind.is_none_or(|wind| marks.takes(wind, what));
        let (chills, burns, bleeds) = (cold > 0.0 && first(1), fire && first(2), bleeding.filter(|_| first(4)));
        if chills {
            fighter.chill = fighter.chill.max(cold);
        }
        if burns {
            (fighter.marks.blaze, fighter.marks.blaze_by) = (BLAZE.0, Some(by));
        }
        if let Some((cut_by, rate)) = bleeds {
            fighter.marks.gashed(cut_by, rate);
        }
    }
}

/// What a blaze that was carried burns each second.
pub(crate) fn blaze_hurts() -> f32 {
    BLAZE.1
}

/// Counts the hits in a row of those who have the Storm. A wound ends the row.
pub fn count(time: Res<Time>, mut struck: MessageReader<Struck>, mut fighters: Query<(&mut Fighter, &Vitals)>) {
    let dt = time.delta_secs();
    let mut hits: Vec<Entity> = Vec::new();
    for hit in struck.read() {
        // A spell's own blows do not count, or the blade would feed itself.
        if hit.attack != crate::arms::Attack::Spell && fighters.get(hit.victim).is_ok_and(|(fighter, _)| fighter.side == Side::Foes) && !hits.contains(&hit.by) {
            hits.push(hit.by);
        }
    }
    for (mut fighter, vitals) in &mut fighters {
        if fighter.side == Side::Heroes && vitals.calm < dt / 2.0 {
            fighter.boons.row = 0;
        }
    }
    for by in hits {
        let Ok((mut fighter, _)) = fighters.get_mut(by) else { continue };
        if !fighter.knows(Skill::Storm) || fighter.boons.row_wait > 0.0 {
            continue;
        }
        let boons = &mut fighter.boons;
        boons.row = if boons.row_left > 0.0 { boons.row + 1 } else { 1 };
        (boons.row_left, boons.row_wait) = (ROW_WAITS, ROW_APART);
        if boons.row >= STORM_HIT {
            (boons.row, boons.blade) = (0, true);
        }
    }
}

/// What the branch does as time passes: enemies hang in the columns, heroes glide on those of
/// others, the blades of the Storm fly and the eye of it opens.
#[allow(clippy::too_many_arguments)]
pub fn tend(
    mut commands: Commands,
    mut everyone: Everyone,
    arms: Query<&Arms>,
    gaits: Query<&Gait>,
    fields: Query<(Entity, &Field)>,
    mut news: MessageWriter<Struck>,
    mut deeds: MessageWriter<Deed>,
) {
    let standing = spell::foes(&everyone, &gaits);
    for (id, field) in &fields {
        if let Some(spout) = Spout::of(field) {
            updraft::lift(id, spout, &standing, &mut everyone, &mut deeds);
        }
    }

    let mut blades = Vec::new();
    for (who, body, _, mut fighter, vitals) in &mut everyone {
        if fighter.side != Side::Heroes || fighter.decoy || vitals.is_down() {
            continue;
        }
        if fighter.knows(Skill::EyeOfStorm) && standing.iter().filter(|(_, at, girth)| at.distance(body.at) < EYE.1 + girth).count() >= EYE.0 {
            fighter.boons.eye = LINGERS;
        }
        if std::mem::take(&mut fighter.boons.blade) {
            blades.push((who, body.at, body.forward(), fighter.wide_wind()));
        }
    }
    for (by, at, way, wide) in blades {
        let power = arms.get(by).map_or(1.0, |arms| arms.might() * arms.seeds.depth(Seed::Gale));
        for (foe, there) in spell::within(&standing, at + Vec3::new(way.x, 0.0, way.y) * BLADE / 2.0, BLADE / 2.0 + BLADE_HALF) {
            let gap = (there - at).xz();
            let along = gap.dot(way);
            if !(0.0..BLADE).contains(&along) || (gap - way * along).length() > BLADE_HALF * wide {
                continue;
            }
            Harm { towards: way, shove: BLADE_THROWS, ..Harm::new(by, Seed::Gale, BLADE_HURTS * power) }.land(foe, &mut everyone, &mut news);
        }
        commands.spawn(Field { way, half: BLADE, ..Field::new(Kind::Blade, by, at, SHOWS, power) });
    }
}

#[cfg(test)]
#[path = "gale_tests.rs"]
pub(crate) mod tests;
