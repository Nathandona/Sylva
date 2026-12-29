//! The gifts of the Roots: one out of three after each room, for the run only. They work from what
//! the fight already tells (who was struck, what was dodged, cast or set off), so that they stack
//! with any weapon, seed and skill. Some are far too strong together, and that is the point.

use super::{Deep, Delve, Delver, Knot};
use crate::{
    Body, Player,
    arms::{Arms, Attack, Seed, Seeds},
    fight::{BLEEDING, Fighter, Side, Struck, Vitals},
    foe::Foe,
    magic::Blast,
    risk::{Flasks, Revived},
    skills::Skills,
    spell::{Dodged, Field, Reacted, Spelled},
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;
use std::collections::HashMap;
use sylva_worldgen::noise::hash;

/// Every gift. Its place in this list is its place in `Delver::boons`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Boon {
    Edge,
    Glass,
    Momentum,
    Frenzy,
    LastStand,
    Backstab,
    Executioner,
    Giantslayer,
    Forked,
    Echo,
    Kindling,
    Brambles,
    Stars,
    Wake,
    Afterimage,
    Resound,
    Reaction,
    Crown,
    Winter,
    Leech,
    Harvest,
    Bark,
    Aegis,
    Spines,
    Phoenix,
    Gourd,
    Dew,
    Tireless,
    Well,
    Sapstorm,
    Swift,
    Company,
}

impl Boon {
    pub const ALL: [Boon; 32] = [
        Boon::Edge, Boon::Glass, Boon::Momentum, Boon::Frenzy, Boon::LastStand, Boon::Backstab, Boon::Executioner, Boon::Giantslayer,
        Boon::Forked, Boon::Echo, Boon::Kindling, Boon::Brambles, Boon::Stars, Boon::Wake, Boon::Afterimage, Boon::Resound,
        Boon::Reaction, Boon::Crown, Boon::Winter, Boon::Leech, Boon::Harvest, Boon::Bark, Boon::Aegis, Boon::Spines,
        Boon::Phoenix, Boon::Gourd, Boon::Dew, Boon::Tireless, Boon::Well, Boon::Sapstorm, Boon::Swift, Boon::Company,
    ];

    /// How many times it can be taken.
    pub fn most(self) -> u8 {
        match self {
            Boon::Swift | Boon::Executioner | Boon::Afterimage => 1,
            Boon::Phoenix | Boon::Wake | Boon::Crown | Boon::Winter | Boon::Dew | Boon::Aegis => 2,
            Boon::Gourd => u8::MAX,
            _ => 3,
        }
    }
}

/// Damage added to every blow.
pub const EDGE: f32 = 0.2;
/// What Glass adds to the blows given, and to those taken.
pub const GLASS: (f32, f32) = (0.6, 0.35);
/// Added for each kill of the last seconds, and how many count.
const MOMENTUM: f32 = 0.08;
const MOMENTS: f32 = 6.0;
const LASTS: f32 = 8.0;
/// Added for each blow landed without being hurt, up to this many.
const FRENZY: f32 = 0.03;
const FRENZIED: u32 = 15;
/// Added under this share of health.
const LAST: (f32, f32) = (0.6, 0.35);
const BACKSTAB: f32 = 0.6;
/// The ordinary fall under this share of their health, and the tough take this much more.
const EXECUTES: (f32, f32) = (0.2, 0.3);
const GIANTS: f32 = 0.4;
/// The share of a blow that goes on to another, and how far that one may stand.
const FORKS: f32 = 0.4;
const FORK_REACH: f32 = 5.0;
/// Every so many blows, one strikes twice.
const ECHOES: u32 = 4;
/// Every so many blows, fire falls.
const FALLS: u32 = 6;
/// What the blasts of gifts do, before the might of the weapon.
const KINDLES: f32 = 26.0;
const STARS: f32 = 40.0;
const WAKES: f32 = 22.0;
const RESOUNDS: f32 = 30.0;
const REACTS: (f32, f32) = (34.0, 30.0);
const CROWN: (f32, f32, f32) = (7.0, 3.0, 1.0);
const WINTER: f32 = 3.5;
const FREEZES: (f32, f32) = (1.8, 4.5);
const LEECH: f32 = 0.06;
const HARVEST: f32 = 0.05;
const BARK: f32 = 0.2;
/// Seconds between two skins of the Aegis, shorter when taken twice.
const AEGIS: f32 = 12.0;
const SPINES: f32 = 1.5;
const PHOENIX: f32 = 0.5;
const BREATH: f32 = 30.0;
const WELL: f32 = 0.3;
const SAPSTORM: f32 = 14.0;
const COMPANY: f32 = 0.12;
const COMPANY_REACH: f32 = 10.0;
const DICE: i32 = 1201;

/// What a gift remembers between two ticks. Only the host needs it.
#[derive(Clone, Debug, Default)]
pub(crate) struct State {
    momentum: f32,
    moment: f32,
    frenzy: u32,
    hits: u32,
    aegis: f32,
    crown: f32,
    rolled: bool,
    pub(super) down: bool,
    lives: u8,
    /// Flasks to fill now, and after the next room.
    fill: bool,
    room: u32,
}

impl Delver {
    pub fn count(&self, boon: Boon) -> u8 {
        self.boons[boon as usize]
    }

    pub fn has(&self, boon: Boon) -> bool {
        self.count(boon) > 0
    }

    /// The gifts taken, with how many times.
    pub fn taken(&self) -> impl Iterator<Item = (Boon, u8)> + '_ {
        Boon::ALL.into_iter().filter(|boon| self.has(*boon)).map(|boon| (boon, self.count(boon)))
    }

    pub fn take(&mut self, boon: Boon) {
        self.boons[boon as usize] = self.boons[boon as usize].saturating_add(1);
        self.state.fill |= boon == Boon::Gourd;
        self.offer = None;
    }
}

/// Three different gifts for the hero who came `index`th, from the number of the run and the depth:
/// the same for anyone who plays that run.
pub fn offer(number: u32, depth: u32, index: usize, delver: &Delver) -> [Boon; 3] {
    let mut open: Vec<Boon> = Boon::ALL.into_iter().filter(|boon| delver.count(*boon) < boon.most()).collect();
    std::array::from_fn(|i| {
        // With next to everything taken, there is always another gourd.
        if open.is_empty() {
            return Boon::Gourd;
        }
        let which = (hash(number as i32, depth as i32 * 16 + index as i32 * 4 + i as i32, DICE) * open.len() as f32) as usize;
        open.remove(which % open.len())
    })
}

fn seeded(seed: Seed) -> Seeds {
    let mut seeds = Seeds::default();
    seeds.toggle(seed);
    seeds
}

/// What works by itself as time goes.
#[allow(clippy::type_complexity)]
pub(crate) fn sustain(
    mut commands: Commands,
    time: Res<Time>,
    delve: Res<Delve>,
    mut heroes: Query<(Entity, &mut Delver, &Body, &mut Vitals, &mut Fighter, &mut Flasks, &Arms), With<Player>>,
    mut foes: Query<(&Body, &mut Fighter, &Vitals), (With<Deep>, Without<Player>, Without<Knot>)>,
) {
    let dt = time.delta_secs();
    let Some(run) = &delve.run else { return };
    for (who, mut delver, body, mut vitals, mut fighter, mut flasks, arms) in &mut heroes {
        // Only what the host alone keeps changes here: nothing to tell the guests.
        let delver = delver.bypass_change_detection();
        if std::mem::take(&mut delver.state.fill) {
            flasks.fill();
        }
        if delver.state.room != run.depth {
            delver.state.room = run.depth;
            (0..delver.count(Boon::Dew)).for_each(|_| flasks.refill());
        }
        delver.state.moment = (delver.state.moment - dt).max(0.0);
        if delver.state.moment == 0.0 {
            delver.state.momentum = 0.0;
        }
        if vitals.is_down() {
            delver.state.frenzy = 0;
            continue;
        }
        if delver.has(Boon::Tireless) {
            vitals.stamina = (vitals.stamina + BREATH * delver.count(Boon::Tireless) as f32 * dt).min(vitals.stamina_most);
        }
        if delver.has(Boon::Swift) {
            fighter.boons.swift = fighter.boons.swift.max(0.1);
        }
        if delver.has(Boon::Aegis) {
            delver.state.aegis -= dt;
            if delver.state.aegis <= 0.0 && fighter.boons.stops == 0.0 {
                delver.state.aegis = AEGIS / delver.count(Boon::Aegis) as f32;
                fighter.boons.stops = f32::MAX;
            }
        }
        let rolling = body.roll > 0.0;
        if delver.has(Boon::Wake) && rolling && !delver.state.rolled {
            commands.spawn(Blast::new(who, Side::Heroes, seeded(Seed::Ember), body.at, WAKES * delver.count(Boon::Wake) as f32 * arms.might()));
        }
        delver.state.rolled = rolling;
        let crown = delver.count(Boon::Crown) as f32;
        delver.state.crown -= dt;
        let burns = crown > 0.0 && delver.state.crown <= 0.0;
        if burns {
            delver.state.crown = CROWN.2;
        }
        let winter = delver.count(Boon::Winter) as f32;
        if crown == 0.0 && winter == 0.0 {
            continue;
        }
        for (there, mut foe, alive) in &mut foes {
            if alive.is_down() {
                continue;
            }
            let away = there.at.distance(body.at);
            if away < WINTER + winter - 1.0 && winter > 0.0 {
                foe.marks.dozy = foe.marks.dozy.max(0.2);
                foe.chill = foe.chill.max(0.2);
            }
            if burns && away < CROWN.1 {
                commands.spawn(Blast::new(who, Side::Heroes, seeded(Seed::Ember), there.at, CROWN.0 * crown * arms.might()));
            }
        }
    }
}

/// The share added to the blows of a hero, as things stand.
fn might(delver: &Delver, vitals: &Vitals, friends: usize) -> f32 {
    let n = |boon| delver.count(boon) as f32;
    let weak = vitals.health < vitals.health_most * LAST.1;
    EDGE * n(Boon::Edge)
        + GLASS.0 * n(Boon::Glass)
        + MOMENTUM * n(Boon::Momentum) * delver.state.momentum
        + FRENZY * n(Boon::Frenzy) * delver.state.frenzy as f32
        + if weak { LAST.0 * n(Boon::LastStand) } else { 0.0 }
        + COMPANY * n(Boon::Company) * friends.max(1) as f32
}

type Fighting<'w, 's> = Query<'w, 's, (Entity, &'static mut Body, &'static mut Fighter, &'static mut Vitals, Option<&'static mut Delver>, Option<&'static Arms>, Option<&'static Foe>, Option<&'static Skills>, Has<Knot>, Has<Player>)>;

/// What the gifts have decided of this tick, to be done once everything was read.
#[derive(Default)]
struct Tally {
    /// Who is hurt, by how much, and by whom.
    harm: Vec<(Entity, f32, Entity)>,
    /// Who is healed. Below zero, a share of all their health.
    heal: Vec<(Entity, f32)>,
    /// Those whose loss was counted already.
    done: std::collections::HashSet<Entity>,
}

/// What answers the blows of this tick, the dodges, the spells and what they set off. It works from
/// the health that was lost, so that it counts every way of hurting.
#[allow(clippy::too_many_arguments)]
pub(crate) fn react(
    mut commands: Commands,
    delve: Res<Delve>,
    mut everyone: Fighting,
    mut struck: MessageReader<Struck>,
    mut dodged: MessageReader<Dodged>,
    mut spelled: MessageReader<Spelled>,
    mut reacted: MessageReader<Reacted>,
    mut revived: MessageReader<Revived>,
    mut seen: Local<HashMap<Entity, f32>>,
) {
    let hits: Vec<Struck> = struck.read().copied().collect();
    let dodges: Vec<Dodged> = dodged.read().copied().collect();
    let spells: Vec<Spelled> = spelled.read().copied().collect();
    let reactions: Vec<Reacted> = reacted.read().copied().collect();
    let helps: Vec<Revived> = revived.read().copied().collect();
    if delve.run.is_none() {
        seen.clear();
        return;
    }
    // Who stands where, and what each lost since the last tick.
    let mut lost: HashMap<Entity, f32> = HashMap::new();
    let mut foes: Vec<(Entity, Vec3, bool)> = Vec::new();
    let mut friends: Vec<(Entity, Vec3)> = Vec::new();
    for (who, body, fighter, vitals, delver, _, foe, _, knot, hero) in &everyone {
        let health = vitals.health.max(0.0);
        if let Some(before) = seen.insert(who, health)
            && before > health
        {
            lost.insert(who, before - health);
        }
        if hero && delver.is_some() {
            friends.push((who, body.at));
        } else if !hero && !fighter.decoy && health > 0.0 && sylva_worldgen::roots::within(body.at.xz()) {
            foes.push((who, body.at, knot || foe.is_some_and(|foe| foe.0.guards()) ));
        }
    }
    let mut tally = Tally::default();
    for hit in &hits {
        let dealt = lost.get(&hit.victim).copied().unwrap_or(0.0);
        let ours = |who: Entity| friends.iter().any(|(friend, _)| *friend == who);
        if ours(hit.by) && !ours(hit.victim) {
            struck_by_run(&mut commands, &mut everyone, hit, dealt, &foes, &friends, &mut tally);
        } else if ours(hit.victim) && dealt > 0.0 && tally.done.insert(hit.victim) {
            taken_by_run(&mut everyone, hit, dealt, &mut tally);
        }
    }
    for dodge in &dodges {
        slipped(&mut commands, &mut everyone, dodge, &foes);
    }
    for told in &spells {
        after_spell(&mut commands, &mut everyone, told);
    }
    for told in &reactions {
        after_reaction(&mut commands, &mut everyone, told);
    }
    for help in &helps {
        if let Ok((.., Some(mut delver), _, _, _, _, _)) = everyone.get_mut(help.by) {
            delver.row.helped = delver.row.helped.saturating_add(1);
        }
    }
    hurt_and_heal(&mut commands, &mut everyone, tally, &mut seen);
    rise(&mut everyone);
}

/// A blow of a hero of the run landed.
fn struck_by_run(commands: &mut Commands, everyone: &mut Fighting, hit: &Struck, dealt: f32, foes: &[(Entity, Vec3, bool)], friends: &[(Entity, Vec3)], tally: &mut Tally) {
    let at = everyone.get(hit.victim).map(|(_, body, ..)| body.at).ok();
    let Some(at) = at else { return };
    let near = friends.iter().filter(|(who, there)| *who != hit.by && there.distance(at) < COMPANY_REACH).count();
    let tough = foes.iter().any(|(who, _, tough)| *who == hit.victim && *tough);
    let share = everyone.get(hit.victim).map_or(1.0, |(_, _, _, vitals, ..)| vitals.health / vitals.health_most);
    let first = tally.done.insert(hit.victim);
    let Ok((_, _, _, vitals, Some(mut delver), Some(arms), ..)) = everyone.get_mut(hit.by) else { return };
    if first {
        delver.row.dealt = delver.row.dealt.saturating_add(dealt.round() as u32);
    }
    if hit.deadly {
        delver.row.kills = delver.row.kills.saturating_add(1);
        delver.state.momentum = (delver.state.momentum + 1.0).min(MOMENTS);
        delver.state.moment = LASTS;
    }
    let boons = delver.boons;
    let n = |boon: Boon| boons[boon as usize] as f32;
    let mut extra = might(&delver, &vitals, near);
    if hit.behind {
        extra += BACKSTAB * n(Boon::Backstab);
    }
    if tough {
        extra += GIANTS * n(Boon::Giantslayer);
    }
    if delver.has(Boon::Executioner) && share < EXECUTES.0 {
        if tough {
            extra += EXECUTES.1;
        } else {
            tally.harm.push((hit.victim, f32::MAX, hit.by));
        }
    }
    if first && dealt > 0.0 {
        let mut more = dealt * extra;
        delver.state.frenzy = (delver.state.frenzy + 1).min(FRENZIED);
        // Blasts do not count towards the next, or one would call the next for ever.
        if hit.attack != Attack::Blast {
            delver.state.hits += 1;
            if delver.has(Boon::Echo) && delver.state.hits.is_multiple_of(ECHOES) {
                more += dealt * (1.0 + extra) * n(Boon::Echo);
            }
            if delver.has(Boon::Stars) && delver.state.hits.is_multiple_of(FALLS) {
                commands.spawn(Blast::new(hit.by, Side::Heroes, seeded(Seed::Ember), at, STARS * n(Boon::Stars) * arms.might()));
            }
        }
        tally.harm.push((hit.victim, more, hit.by));
        if delver.has(Boon::Forked) {
            let next = foes.iter().filter(|(who, there, _)| *who != hit.victim && there.distance(at) < FORK_REACH).min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)));
            if let Some((next, there, _)) = next {
                tally.harm.push((*next, dealt * (1.0 + extra) * FORKS * n(Boon::Forked), hit.by));
                // The light that jumped shows where it went.
                commands.write_message(Struck { by: hit.by, victim: *next, at: *there + Vec3::Y, towards: (there.xz() - at.xz()).normalize_or(Vec2::Y), attack: Attack::Bolt, seeds: seeded(Seed::Bloom), deadly: false, behind: false });
                tally.done.insert(*next);
            }
        }
        tally.heal.push((hit.by, (dealt + more) * LEECH * n(Boon::Leech)));
    }
    if hit.deadly {
        if delver.has(Boon::Kindling) {
            commands.spawn(Blast::new(hit.by, Side::Heroes, seeded(Seed::Ember), at, KINDLES * n(Boon::Kindling) * arms.might()));
        }
        if delver.has(Boon::Brambles) {
            let way = Vec2::from_angle(delver.row.kills as f32 * 2.4) * 1.6;
            let (from, to) = (at - Vec3::new(way.x, 0.0, way.y), at + Vec3::new(way.x, 0.0, way.y));
            commands.spawn(Field::brambles(hit.by, from, to, n(Boon::Brambles) * arms.might()));
        }
        let (sap, harvest) = (SAPSTORM * n(Boon::Sapstorm), HARVEST * n(Boon::Harvest));
        if harvest > 0.0 {
            tally.heal.extend(friends.iter().filter(|(_, there)| there.distance(at) < COMPANY_REACH * 2.0).map(|(who, _)| (*who, -harvest)));
        }
        if let Ok((_, _, _, mut vitals, ..)) = everyone.get_mut(hit.by) {
            vitals.draw(sap);
        }
    }
}

/// A hero of the run was struck.
fn taken_by_run(everyone: &mut Fighting, hit: &Struck, dealt: f32, tally: &mut Tally) {
    let Ok((_, _, _, mut vitals, Some(delver), Some(arms), ..)) = everyone.get_mut(hit.victim) else { return };
    let n = |boon| delver.count(boon) as f32;
    let change = dealt * (GLASS.1 * n(Boon::Glass) - (BARK * n(Boon::Bark)).min(0.6));
    if vitals.health > 0.0 {
        // A gift never takes the last of it: only a blow does.
        vitals.health = (vitals.health - change).max(1.0).min(vitals.health_most);
    }
    if delver.has(Boon::Spines) && hit.by != hit.victim {
        let back = dealt * SPINES * n(Boon::Spines) * arms.might().max(1.0);
        tally.harm.push((hit.by, back, hit.victim));
        if let Ok((_, _, mut fighter, ..)) = everyone.get_mut(hit.by) {
            fighter.cut(Some(hit.victim), BLEEDING);
        }
    }
    if let Ok((.., Some(mut delver), _, _, _, _, _)) = everyone.get_mut(hit.victim) {
        delver.state.frenzy = 0;
    }
}

/// A perfect dodge.
fn slipped(commands: &mut Commands, everyone: &mut Fighting, dodge: &Dodged, foes: &[(Entity, Vec3, bool)]) {
    let Ok((_, body, _, _, Some(delver), Some(arms), ..)) = everyone.get(dodge.by) else { return };
    if !delver.has(Boon::Afterimage) {
        return;
    }
    let (at, might) = (body.at, arms.might());
    commands.spawn(Blast::new(dodge.by, Side::Heroes, seeded(Seed::Frost), at, KINDLES * 0.5 * might));
    for (who, there, _) in foes {
        if there.distance(at) < FREEZES.1
            && let Ok((_, _, mut fighter, ..)) = everyone.get_mut(*who)
            && !fighter.tough
        {
            fighter.marks.frozen = FREEZES.0;
            fighter.held = FREEZES.0;
        }
    }
}

/// A spell was cast.
fn after_spell(commands: &mut Commands, everyone: &mut Fighting, told: &Spelled) {
    let Ok((_, _, _, mut vitals, Some(delver), Some(arms), _, skills, ..)) = everyone.get_mut(told.by) else { return };
    if delver.has(Boon::Well) {
        let back = told.spell.cost(skills.map_or(0, |skills| skills.taken)) * WELL * delver.count(Boon::Well) as f32;
        vitals.sap = (vitals.sap + back).min(crate::spell::SAP_MOST);
    }
    if delver.has(Boon::Resound) {
        let mut blast = Blast::new(told.by, Side::Heroes, seeded(told.seed), told.at, RESOUNDS * delver.count(Boon::Resound) as f32 * arms.might());
        blast.fuse = 0.7;
        commands.spawn(blast);
    }
}

/// Two spells reacted.
fn after_reaction(commands: &mut Commands, everyone: &mut Fighting, told: &Reacted) {
    let at = told.victim.and_then(|who| everyone.get(who).ok()).map(|(_, body, ..)| body.at);
    let Ok((_, _, _, mut vitals, Some(delver), Some(arms), ..)) = everyone.get_mut(told.by) else { return };
    let n = delver.count(Boon::Reaction) as f32;
    if n > 0.0 && let Some(at) = at {
        vitals.draw(REACTS.1 * n);
        commands.spawn(Blast::new(told.by, Side::Heroes, seeded(Seed::Ember), at, REACTS.0 * n * arms.might()));
    }
}

/// What the gifts themselves hurt and heal.
fn hurt_and_heal(commands: &mut Commands, everyone: &mut Fighting, tally: Tally, seen: &mut HashMap<Entity, f32>) {
    for (victim, amount, by) in tally.harm {
        let Ok((_, body, _, mut vitals, ..)) = everyone.get_mut(victim) else { continue };
        if vitals.health <= 0.0 || amount <= 0.0 {
            continue;
        }
        vitals.health = (vitals.health - amount).max(vitals.floor);
        vitals.calm = 0.0;
        seen.insert(victim, vitals.health.max(0.0));
        if vitals.health <= 0.0 {
            // It fell to a gift: told like any other blow that kills.
            commands.write_message(Struck { by, victim, at: body.at + Vec3::Y, towards: Vec2::Y, attack: Attack::Blast, seeds: Seeds::default(), deadly: true, behind: false });
        }
    }
    for (who, amount) in tally.heal {
        let Ok((_, _, _, mut vitals, ..)) = everyone.get_mut(who) else { continue };
        // Below zero, a share of all one's health.
        let amount = if amount < 0.0 { -amount * vitals.health_most } else { amount };
        if !vitals.is_down() && amount > 0.0 {
            vitals.heal(amount);
        }
    }
}

fn rise(everyone: &mut Fighting) {
    // Rising from the ashes.
    for (_, _, mut fighter, mut vitals, delver, ..) in everyone {
        let Some(mut delver) = delver else { continue };
        if vitals.is_down() && delver.state.lives < delver.count(Boon::Phoenix) {
            delver.state.lives += 1;
            (vitals.health, vitals.down, vitals.arriving) = (vitals.health_most * PHOENIX, 0.0, crate::fight::ARRIVAL);
            *fighter = Fighter::new(fighter.side);
        }
    }
}
