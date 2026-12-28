//! The Gale branch of the skill tree: who is never there. Its two new spells, the column of air
//! that enemies hang in and heroes ride, what a Gale spell leaves on friends, and the two last
//! powers. `spell.rs`, `movement.rs` and `glide.rs` call in here.

use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;

use crate::{
    Gait, Place,
    answers::Answer,
    arms::{Arms, Seed, Weapon},
    book::{Combo, Deed},
    fight::{Fighter, Side, Struck, Vitals},
    movement::{floor, heading},
    newspells::{Aimed, Everyone},
    skills::{Skill, Spell},
    spell::{self, Field, Flies, Flight, Harm, Kind},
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
/// Step of wind: how far, how long it takes, how steep a fall it stops short of, what the gust of
/// the staff lasts, how wide the sword's is, what it does and how hard it throws.
pub const STEP: f32 = 8.0;
pub const STEP_TIME: f32 = 0.22;
const STEP_DROP: f32 = 3.0;
const STAYS: f32 = 1.5;
pub const CROSSES: f32 = 1.6;
const CROSS_HURTS: f32 = 20.0;
const CROSS_THROWS: f32 = 14.0;
/// How far behind their target the daggers end.
const BEHIND: f32 = 1.3;
/// Updraft: how wide, how long it rises, how high it reaches, how long enemies hang in it and how
/// high, how long the daggers' next dive waits and what it adds.
pub const UPDRAFT: f32 = 1.5;
pub const UPDRAFT_LASTS: f32 = 5.0;
pub const UPDRAFT_HIGH: f32 = 9.0;
pub const HANGS: f32 = 1.2;
pub const HANGS_AT: f32 = 1.2;
const DIVE_WAITS: f32 = 10.0;
pub(crate) const DIVE_MORE: f32 = 0.5;
/// The speed that throws the daggers up in their own column, some four metres.
const RISE: f32 = 20.0;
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
/// others it touches. Nobody is held by it.
pub(crate) fn carry(by: Entity, touched: &[Entity], everyone: &mut Everyone) {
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
        fighter.chill = fighter.chill.max(cold);
        if fire {
            (fighter.marks.blaze, fighter.marks.blaze_by) = (BLAZE.0, Some(by));
        }
        if let Some((cut_by, rate)) = bleeding {
            fighter.marks.gashed(cut_by, rate);
        }
    }
}

/// What a blaze that was carried burns each second.
pub(crate) fn blaze_hurts() -> f32 {
    BLAZE.1
}

/// How far one gets running straight from `from`: a wall, a trunk or a drop stops the step short.
pub fn clear_run(place: &Place, from: Vec3, way: Vec2, far: f32, radius: f32) -> f32 {
    let (mut gone, mut feet) = (0.0, from.y);
    while gone < far {
        let next = (gone + 0.4f32).min(far);
        let p = from.xz() + way * next;
        let ground = floor(&place.0, p, feet, radius);
        if ground - feet > 0.55 || feet - ground > STEP_DROP || place.0.blocked(p, radius) {
            break;
        }
        (gone, feet) = (next, ground);
    }
    gone
}

/// Lets go of the two spells of this branch.
pub(crate) fn cast(commands: &mut Commands, place: &Place, spell: Spell, aim: &Aimed, everyone: &mut Everyone) -> Option<Flight> {
    let Aimed { by, weapon, from, ahead, at, target, power, .. } = *aim;
    let Ok((_, body, _, caster, _)) = everyone.get(by) else { return None };
    let (wide, radius) = (caster.wide_wind(), 0.32);
    let mut yaw = body.yaw;
    let leaves = match spell {
        Spell::Step => {
            let prey = target.filter(|_| weapon == Weapon::Daggers).and_then(|prey| everyone.get(prey).ok()).map(|(_, body, ..)| (body.at, body.forward()));
            let (way, far) = match prey {
                // Round to their back.
                Some((at, faces)) => {
                    let gap = (at - Vec3::new(faces.x, 0.0, faces.y) * BEHIND - from).xz();
                    (gap.normalize_or(ahead), gap.length().min(STEP))
                }
                None => (ahead, STEP),
            };
            yaw = heading(way);
            let gone = clear_run(place, from, way, far, radius);
            let to = from + Vec3::new(way.x, 0.0, way.y) * gone;
            if weapon == Weapon::Staff {
                commands.spawn(Field { half: spell::WHIRL * wide, ..Field::new(Kind::Whirlwind, by, from, STAYS, power) });
            }
            commands.spawn(Field { way: to.xz() - from.xz(), half: CROSSES * wide, ..Field::new(Kind::Stepped, by, from, SHOWS, power) });
            Some(Flight { kind: Flies::Step, age: 0.0, left: STEP_TIME, from, to, target, power })
        }
        Spell::Updraft => {
            let foot = if weapon == Weapon::Staff { at } else { from };
            let foot = foot.with_y(place.0.floor(foot.x, foot.z, foot.y + 0.5));
            commands.spawn(Field { half: UPDRAFT * wide, ..Field::new(Kind::Updraft, by, foot, UPDRAFT_LASTS, power) });
            None
        }
        _ => None,
    };
    let Ok((_, mut body, _, mut fighter, _)) = everyone.get_mut(by) else { return leaves };
    body.yaw = yaw;
    // The daggers rise first, and their next dive is harder.
    if spell == Spell::Updraft && weapon == Weapon::Daggers {
        (body.velocity.y, body.grounded, body.borne) = (RISE, false, false);
        fighter.boons.dive = DIVE_WAITS;
    }
    leaves
}

/// The end of a Step of wind: the daggers turn to their target, and the sword throws aside those it
/// went through.
pub(crate) fn stepped(by: Entity, flight: &Flight, weapon: Weapon, everyone: &mut Everyone, standing: &[(Entity, Vec3, f32)], news: &mut MessageWriter<Struck>) {
    let Ok((_, body, _, fighter, _)) = everyone.get(by) else { return };
    let (at, wide) = (body.at, fighter.wide_wind());
    if weapon == Weapon::Daggers
        && let Some(there) = flight.target.and_then(|target| everyone.get(target).ok()).map(|(_, body, ..)| body.at)
        && let Ok((_, mut body, ..)) = everyone.get_mut(by)
    {
        body.yaw = heading((there - at).xz().normalize_or(body.forward()));
    }
    if weapon != Weapon::Sword {
        return;
    }
    let line = (at - flight.from).xz();
    let (way, length) = (line.normalize_or_zero(), line.length());
    let mut crossed = Vec::new();
    for (foe, there) in spell::within(standing, (at + flight.from) / 2.0, length / 2.0 + CROSSES * wide) {
        let gap = (there - flight.from).xz();
        let off = gap - way * gap.dot(way).clamp(0.0, length);
        if off.length() > CROSSES * wide {
            continue;
        }
        // Off to whichever side of the way they stood.
        let side = way.perp() * if way.perp().dot(off) >= 0.0 { 1.0 } else { -1.0 };
        Harm { towards: side, shove: CROSS_THROWS, ..Harm::new(by, Seed::Gale, CROSS_HURTS * flight.power) }.land(foe, everyone, news);
        if let Ok((.., mut fighter, _)) = everyone.get_mut(foe)
            && !fighter.tough
        {
            fighter.marks.throw(by);
        }
        crossed.push(foe);
    }
    carry(by, &crossed, everyone);
}

/// Where a column of air made by a spell stands, how wide it is and how high it reaches.
#[derive(Clone, Copy, Debug)]
pub struct Spout {
    pub by: Entity,
    pub at: Vec3,
    pub radius: f32,
}

impl Spout {
    pub fn of(field: &Field) -> Option<Spout> {
        (field.kind == Kind::Updraft).then_some(Spout { by: field.by, at: field.at, radius: field.half })
    }

    pub fn top(&self) -> f32 {
        self.at.y + UPDRAFT_HIGH
    }

    pub fn holds(&self, p: Vec3) -> bool {
        (self.at.y - 0.5..self.top()).contains(&p.y) && self.at.xz().distance(p.xz()) < self.radius
    }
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
        let Some(spout) = Spout::of(field) else { continue };
        let mut caught = Vec::new();
        for (foe, _) in spell::within(&standing, spout.at, spout.radius) {
            let Ok((_, mut body, _, mut fighter, _)) = everyone.get_mut(foe) else { continue };
            caught.push(foe);
            if fighter.marks.hung == Some(id) || fighter.waking() {
                continue;
            }
            fighter.marks.hung = Some(id);
            if fighter.tough {
                // Too heavy to lift: they only wade through it.
                fighter.marks.dozy = fighter.marks.dozy.max(HANGS);
            } else if fighter.answers == Answer::Heavy {
                fighter.answered += 1;
            } else {
                (fighter.marks.hangs, fighter.marks.lifted_by) = (HANGS, Some(spout.by));
                fighter.held = fighter.held.max(HANGS);
                fighter.swing = None;
                body.shove = Vec2::ZERO;
            }
        }
        carry(spout.by, &caught, &mut everyone);
        for (who, body, _, fighter, vitals) in &everyone {
            if who != spout.by && fighter.side == Side::Heroes && !fighter.decoy && !vitals.is_down() && body.gliding && spout.holds(body.at) {
                deeds.write(Deed::new(Combo::BorrowedWings, [who, spout.by], body.at));
            }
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
