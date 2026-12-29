//! A player made of numbers, to measure difficulty while nobody can play. It sees what a person
//! sees (`Sight`: places, which blow is being wound up and since when, its own bars), thinks as
//! slowly as one, makes mistakes, and only writes an `Intent`. `bout.rs` lets it fight.

use crate::{
    Intent,
    arms::{Attack, Seed, Shape, Weapon},
    forest::{self, Tell},
    shield, skills::Spell, spell,
    spells::{hail, meteor},
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use std::collections::HashMap;

const DT: f32 = 1.0 / 60.0;
/// Nobody sees anything sooner than this.
const FASTEST: f32 = 0.15;
/// Seconds after letting go of the shield in which nothing else is pressed.
const SETTLES: f32 = 0.1;
/// A shot from closer than this is met as its owner lets go.
const POINT_BLANK: f32 = 4.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skill {
    New,
    Usual,
    Good,
}

/// What sets one player apart from another. Times in seconds.
#[derive(Clone, Copy, Debug)]
pub struct Hands {
    /// From a sign to knowing what it is: mean and spread.
    reacts: (f32, f32),
    /// Share of blows answered the wrong way.
    wrong: f32,
    /// Spread of the timing around the right moment.
    timing: f32,
    /// How long before the blow lands a roll or a jump is aimed.
    early: f32,
    /// Share of health under which a flask is wanted.
    drinks: f32,
    /// Stamina kept for a roll.
    spares: f32,
    /// Share of the chances to cast that are taken, each second.
    casts: f32,
    /// Every one of this many attacks is heavy.
    heavy: u32,
    /// Seconds of hesitation between two attacks, at most.
    dawdles: f32,
    /// How long before the blow lands a shield is raised: late enough is a parry.
    guards: f32,
    /// How long the shield stays up once the blow has passed.
    lingers: f32,
}

/// A known blow that is on its way to the hero.
#[derive(Clone, Copy)]
struct Coming<'a> {
    foe: &'a Seen,
    attack: Attack,
    /// Seconds before it lands, and how long it keeps hurting.
    left: f32,
    lasts: f32,
    /// From the foe to the hero, and the same of length one.
    gap: Vec2,
    away: Vec2,
}

/// A blow walked out of.
fn step_blow(blow: &Coming, read: &mut Read, intent: &mut Intent, acting: &mut bool) {
    let Coming { foe, attack, left, gap, away, .. } = *blow;
    let way = match attack {
        // Aside from the line it rolls along.
        Attack::Tumble | Attack::Butt => {
            let across = foe.forward.perp();
            across * if across.dot(gap) >= 0.0 { 1.0 } else { -1.0 }
        }
        // Into the gap between two lines of roots, straight ahead or an eighth over.
        Attack::Quake | Attack::Upheaval => {
            let angle = foe.forward.angle_to(gap);
            let eighth = std::f32::consts::TAU / 8.0;
            let off = angle - (angle / eighth).round() * eighth;
            let around = away.perp() * -off.signum();
            if gap.length() < 3.2 { away } else if off.abs() * gap.length() > 0.35 { around } else { Vec2::ZERO }
        }
        _ => away,
    };
    if (intent.walk == Vec2::ZERO || !*acting) && left < 1.2 {
        (intent.walk, intent.run) = (way, true);
        *acting = true;
    }
    // Too late to walk: roll.
    let clear = matches!(attack, Attack::Scour) && gap.length() > 3.0 || matches!(attack, Attack::Quake | Attack::Upheaval) && way == Vec2::ZERO;
    if !read.done && left < 0.15 - read.slip && !clear && !matches!(attack, Attack::Quake | Attack::Upheaval) && !(matches!(attack, Attack::Tumble | Attack::Butt) && gap.perp_dot(foe.forward).abs() > 1.4) {
        (intent.roll, intent.walk) = (true, way);
        read.done = true;
    }
}

/// A blow that is safest from close up.
fn close_in(early: f32, blow: &Coming, read: &mut Read, intent: &mut Intent, acting: &mut bool) {
    let Coming { attack, left, gap, away, .. } = *blow;
    let out = gap.length() - (forest::safe_within(attack) - 0.7);
    if out > 0.0 {
        (intent.walk, intent.run) = (-away, true);
        // Too far to run in: through it.
        if !read.done && out / 7.0 > left && left < early - read.slip {
            intent.roll = true;
            read.done = true;
        }
    }
    *acting = true;
}

impl Skill {
    pub const ALL: [Skill; 3] = [Skill::New, Skill::Usual, Skill::Good];

    pub fn name(self) -> &'static str {
        match self {
            Skill::New => "new",
            Skill::Usual => "usual",
            Skill::Good => "good",
        }
    }

    pub fn hands(self) -> Hands {
        match self {
            Skill::New => Hands { reacts: (0.45, 0.12), wrong: 0.35, timing: 0.13, early: 0.22, drinks: 0.3, spares: 0.0, casts: 0.15, heavy: 8, dawdles: 0.25, guards: 0.45, lingers: 0.5 },
            Skill::Usual => Hands { reacts: (0.32, 0.08), wrong: 0.15, timing: 0.08, early: 0.18, drinks: 0.5, spares: 28.0, casts: 1.5, heavy: 4, dawdles: 0.12, guards: 0.27, lingers: 0.15 },
            Skill::Good => Hands { reacts: (0.25, 0.05), wrong: 0.04, timing: 0.045, early: 0.11, drinks: 0.55, spares: 25.0, casts: 20.0, heavy: 3, dawdles: 0.03, guards: 0.14, lingers: 0.05 },
        }
    }
}

/// The hero, as they see themselves.
#[derive(Clone, Debug)]
pub struct Me {
    pub at: Vec3,
    pub weapon: Weapon,
    pub health: f32,
    pub health_most: f32,
    pub stamina: f32,
    pub sap: f32,
    pub swing: Option<Attack>,
    pub since: f32,
    pub rolling: bool,
    pub can_roll: bool,
    pub flasks: u8,
    pub drinking: bool,
    /// The spells on the three keys, and what was taken in the skill tree.
    pub spells: [Option<Spell>; 3],
    pub skills: u64,
    /// Where breath only comes back to who stands still.
    pub winded: bool,
}

/// One enemy, as seen.
#[derive(Clone, Debug)]
pub struct Seen {
    pub who: Entity,
    pub at: Vec3,
    /// Way it looks.
    pub forward: Vec2,
    pub health: f32,
    pub health_share: f32,
    pub swing: Option<Attack>,
    pub since: f32,
    /// How much faster than usual its swing goes: anger shows.
    pub rate: f32,
    /// Where a leap comes down.
    pub lands: Option<Vec3>,
    /// On its knees, frozen, open after a dodge, flinching, bleeding.
    pub down: bool,
    pub frozen: bool,
    pub open: bool,
    pub reels: bool,
    pub bleeds: bool,
    /// Mending or calling: to be stopped first.
    pub casting: bool,
}

/// A shot, a burst about to go off, or a line of roots, all of enemies.
#[derive(Clone, Copy, Debug)]
pub enum Danger {
    Shot { id: Entity, at: Vec3, way: Vec2, speed: f32 },
    Burst { at: Vec3, fuse: f32 },
    /// The ground that rises under a hero: unlike a burst, it is now and then not seen.
    Ground { id: Entity, at: Vec3, fuse: f32 },
    /// A stroke or a spell of the Gardener over the hero: how long until it lands, whether a jump
    /// goes over it, and the way out of it.
    Stroke { id: Entity, fuse: f32, low: bool, out: Vec2 },
    Roots { from: Vec3, way: Vec2, reached: f32, length: f32 },
    /// The clouds close: stay this close to the middle.
    Clouds { middle: Vec3, radius: f32 },
    /// A wall of roots, to be jumped.
    Wall { home: Vec3, way: Vec2, from: f32, to: f32 },
}

#[derive(Clone, Debug)]
pub struct Sight {
    pub me: Me,
    pub foes: Vec<Seen>,
    pub dangers: Vec<Danger>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Reply {
    Roll,
    Jump,
    /// Walk this way, running.
    Step,
    /// Walk in, under a ring.
    In,
    /// Behind the shield.
    Guard,
    /// Did not understand it.
    Nothing,
}

/// What was made of one blow.
#[derive(Clone, Copy, Debug)]
struct Read {
    attack: Attack,
    since: f32,
    /// Seconds from its start until it is understood.
    after: f32,
    age: f32,
    reply: Reply,
    /// Added to the time of the answer: a mistake of the hands.
    slip: f32,
    side: f32,
    done: bool,
}

pub struct Player {
    pub skill: Skill,
    hands: Hands,
    dice: u32,
    reads: HashMap<Entity, Read>,
    shots: HashMap<Entity, Read>,
    /// Seconds left of hesitation, of a jump held, and of a step away.
    waits: f32,
    jumping: f32,
    /// Attacks made.
    made: u32,
    target: Option<Entity>,
    /// Seconds left of holding a heavy attack back.
    holds: f32,
    /// Seconds left of keeping the shield up. It runs a little past nothing, so that the hero
    /// lets go and strikes back before doing anything else.
    guard: f32,
}

impl Player {
    pub fn new(skill: Skill, dice: u32) -> Self {
        let mut player = Self { skill, hands: skill.hands(), dice: dice.wrapping_mul(2654435761) | 1, reads: HashMap::new(), shots: HashMap::new(), waits: 0.0, jumping: 0.0, made: 0, target: None, holds: 0.0, guard: -SETTLES };
        (0..4).for_each(|_| {
            player.roll();
        });
        player
    }

    fn roll(&mut self) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        (self.dice >> 8) as f32 / (1 << 24) as f32
    }

    /// A normal throw around 0, of this spread.
    fn spread(&mut self, much: f32) -> f32 {
        let (a, b) = (self.roll().max(1e-6), self.roll());
        (-2.0 * a.ln()).sqrt() * (b * std::f32::consts::TAU).cos() * much
    }

    fn delay(&mut self) -> f32 {
        let (mean, sd) = self.hands.reacts;
        (mean + self.spread(sd)).max(FASTEST)
    }

    /// The answer a blow asks for, and now and then another one.
    fn answer(&mut self, attack: Attack, weapon: Weapon) -> (Reply, f32) {
        let knight = weapon == Weapon::Sword;
        let right = match forest::tell(attack) {
            // Whatever a shield can stop, a knight stops.
            _ if knight && forest::blockable(attack) => Reply::Guard,
            Some(Tell::Sweep) => Reply::Jump,
            Some(Tell::Ring) => Reply::In,
            _ => match attack {
                // Long or narrow: stepping aside is enough.
                Attack::Tumble | Attack::Butt => Reply::Step,
                Attack::Quake | Attack::Upheaval | Attack::Scour => Reply::Step,
                Attack::Puff | Attack::Stamp | Attack::Dazzle => Reply::Step,
                _ => Reply::Roll,
            },
        };
        let slip = self.spread(self.hands.timing);
        if self.roll() >= self.hands.wrong {
            return (right, slip);
        }
        // Wrong: not seen for what it is, too early, or the other move.
        match (self.roll() * 3.0) as u32 {
            0 => (Reply::Nothing, slip),
            1 => (if matches!(right, Reply::Jump | Reply::Guard) { right } else { Reply::Roll }, -0.45),
            _ => (
                match right {
                    // Trusts the shield against what it cannot stop.
                    Reply::Roll | Reply::Jump if knight => Reply::Guard,
                    Reply::Jump => Reply::Step,
                    Reply::Roll if weapon != Weapon::Daggers => Reply::Jump,
                    _ => Reply::Nothing,
                },
                slip,
            ),
        }
    }

    /// Seconds from the start of a blow to the moment it can first touch.
    fn lands_at(attack: Attack) -> f32 {
        let blow = attack.blow();
        blow.windup + if attack.leaps() { blow.strike * 0.85 } else { (blow.strike * 0.4).min(0.06) }
    }

    /// Takes in what enemies wind up.
    fn read(&mut self, sight: &Sight) {
        self.reads.retain(|who, _| sight.foes.iter().any(|foe| foe.who == *who && foe.swing.is_some()));
        for foe in &sight.foes {
            let Some(attack) = foe.swing.filter(|a| !matches!(a, Attack::Wake | Attack::Spell)) else {
                self.reads.remove(&foe.who);
                continue;
            };
            match self.reads.get_mut(&foe.who) {
                Some(read) if read.attack == attack && foe.since >= read.since => {
                    read.since = foe.since;
                    read.age += DT;
                }
                before => {
                    // The second of a pair is half expected.
                    let paired = before.is_some() || matches!(attack, Attack::Respit | Attack::Redart | Attack::Backswing);
                    let after = self.delay() * if paired { 0.8 } else { 1.0 };
                    let (reply, slip) = self.answer(attack, sight.me.weapon);
                    let side = if self.roll() < 0.5 { 1.0 } else { -1.0 };
                    self.reads.insert(foe.who, Read { attack, since: foe.since, after, age: DT, reply, slip, side, done: false });
                }
            }
        }
        self.shots.retain(|id, _| sight.dangers.iter().any(|d| matches!(d, Danger::Shot { id: other, .. } if other == id)));
        for danger in &sight.dangers {
            let Danger::Shot { id, .. } = *danger else { continue };
            if let Some(read) = self.shots.get_mut(&id) {
                read.age += DT;
            } else {
                // It was seen being aimed: half the time is enough.
                let after = self.delay() * 0.6;
                let slip = self.spread(self.hands.timing);
                let side = if self.roll() < 0.5 { 1.0 } else { -1.0 };
                let reply = if self.roll() < self.hands.wrong { Reply::Nothing } else { Reply::Roll };
                self.shots.insert(id, Read { attack: Attack::Spit, since: 0.0, after, age: DT, reply, slip, side, done: false });
            }
        }
    }

    /// Whether a blow of this one, as far as understood, could reach the hero.
    fn threatens(foe: &Seen, attack: Attack, me: Vec3) -> bool {
        let gap = me.xz().distance(foe.at.xz());
        let blow = attack.blow();
        match blow.shape {
            _ if attack.leaps() => foe.lands.is_some_and(|at| at.xz().distance(me.xz()) < 3.4),
            _ if attack == Attack::Tumble => gap < 12.0,
            _ if attack == Attack::Butt => gap < 8.5,
            _ if attack == Attack::Dart => gap < 5.5,
            Shape::Arc { reach, .. } => gap < reach + blow.lunge * blow.strike + 1.2 && gap > forest::safe_within(attack) - 0.2,
            Shape::Shot { .. } => false,
            Shape::Roots { long, .. } => gap < long + 1.0,
        }
    }

    /// What the body does about the blows that are coming. `None` when there is nothing to do yet.
    /// Also returns in how long the next known blow lands.
    fn defend(&mut self, sight: &Sight, intent: &mut Intent) -> (bool, f32) {
        let me = sight.me.at.xz();
        let mut soonest = f32::MAX;
        let mut acting = false;
        let good = self.skill != Skill::New;

        for foe in &sight.foes {
            let Some(mut read) = self.reads.get(&foe.who).copied() else { continue };
            // A wide shot let go up close is too quick to see: the shield goes up to the one
            // who is winding it up.
            let point_blank = match read.attack.blow().shape {
                Shape::Shot { speed, .. } if read.reply == Reply::Guard && me.distance(foe.at.xz()) < POINT_BLANK => Some(me.distance(foe.at.xz()) / speed),
                _ => None,
            };
            if read.age < read.after || point_blank.is_none() && !Self::threatens(foe, read.attack, sight.me.at) {
                continue;
            }
            let attack = read.attack;
            let left = (Self::lands_at(attack) - foe.since) / foe.rate + point_blank.unwrap_or(0.0);
            let lasts = attack.blow().strike;
            if left < -lasts {
                continue;
            }
            let gap = me - foe.at.xz();
            let away = gap.normalize_or(Vec2::X);
            if left > -0.05 && read.reply != Reply::Nothing {
                soonest = soonest.min(left.max(0.0));
            }
            // Whoever knows better does not take on a shield what it has no breath for.
            let cost = shield::COSTS.0 + shield::COSTS.1 * attack.blow().damage;
            let blow = Coming { foe, attack, left, lasts, gap, away };
            let reply = match read.reply {
                Reply::Guard if good && sight.me.stamina < cost && self.guard <= 0.0 => Reply::Roll,
                reply => reply,
            };
            match reply {
                Reply::Guard => self.guard_blow(&blow, &mut read, intent, &mut acting),
                Reply::Roll => self.roll_blow(sight, &blow, &mut read, intent, &mut acting),
                Reply::Jump => self.jump_blow(sight, &blow, &mut read, intent, &mut acting),
                Reply::Step => step_blow(&blow, &mut read, intent, &mut acting),
                Reply::In => close_in(self.hands.early, &blow, &mut read, intent, &mut acting),
                Reply::Nothing => {}
            }
            self.reads.insert(foe.who, read);
        }

        self.defend_dangers(sight, intent, &mut soonest, &mut acting);
        // Getting away lets the shield down.
        if intent.roll || intent.jump || intent.run {
            self.guard = self.guard.min(0.0);
        }
        (acting || self.guard > -SETTLES, soonest)
    }

    /// A blow met with the shield.
    fn guard_blow(&mut self, blow: &Coming, read: &mut Read, intent: &mut Intent, acting: &mut bool) {
        let Coming { left, lasts, away, .. } = *blow;
        if !read.done && left <= self.hands.guards - read.slip && left > -0.05 {
            if self.guard <= 0.0 {
                intent.heavy = true;
            }
            self.guard = self.guard.max(left.max(0.0) + lasts + self.hands.lingers).max(shield::LEAST);
            read.done = true;
        }
        if read.done {
            (intent.face, intent.look) = (Some(-away), Some(-away));
            *acting = true;
        }
    }

    /// A blow rolled through.
    fn roll_blow(&mut self, sight: &Sight, blow: &Coming, read: &mut Read, intent: &mut Intent, acting: &mut bool) {
        let Coming { foe, attack, left, gap, away, .. } = *blow;
        let me = sight.me.at.xz();
        let early = self.hands.early;
        let daggers = sight.me.weapon == Weapon::Daggers;
        let good = self.skill != Skill::New;
        if !read.done && left <= early - read.slip {
            let from = foe.lands.map_or(away, |at| (me - at.xz()).normalize_or(away));
            let way = (from + from.perp() * read.side).normalize_or(from);
            // Daggers may go straight through instead, and come out behind.
            if daggers && good && gap.length() < 5.0 && !attack.leaps() && sight.me.stamina > 30.0 && sight.me.swing.is_none() {
                intent.heavy = true;
                intent.face = Some(-away);
            } else {
                (intent.roll, intent.walk) = (true, way);
            }
            read.done = true;
            *acting = true;
        }
    }

    /// A blow jumped over.
    fn jump_blow(&mut self, sight: &Sight, blow: &Coming, read: &mut Read, intent: &mut Intent, acting: &mut bool) {
        let left = blow.left;
        let early = self.hands.early;
        // Pressed until the feet leave: a swing of one's own may be in the way.
        if left <= early + 0.1 - read.slip && (!read.done || sight.me.swing.is_some()) && left > -0.1 {
            intent.jump = true;
            self.jumping = 0.4;
            read.done = sight.me.swing.is_none();
            *acting = true;
        }
    }

    /// What flies, what lies on the ground and what walls in.
    fn defend_dangers(&mut self, sight: &Sight, intent: &mut Intent, soonest: &mut f32, acting: &mut bool) {
        let me = sight.me.at.xz();
        let early = self.hands.early;
        // Several at once leave no room to step into.
        // Whoever misread the quake does not see its lines coming either.
        let misread = self.reads.values().any(|read| matches!(read.attack, Attack::Quake | Attack::Upheaval) && read.reply != Reply::Step);
        let spread = sight.dangers.iter().filter(|d| matches!(d, Danger::Shot { .. })).count() >= 3;
        for danger in &sight.dangers {
            match *danger {
                Danger::Shot { id, at, way, speed } => {
                    let Some(mut read) = self.shots.get(&id).copied() else { continue };
                    let gap = me - at.xz();
                    let along = gap.dot(way);
                    let off = gap.perp_dot(way).abs();
                    if read.age < read.after || read.reply == Reply::Nothing || along < 0.0 || off > 1.0 {
                        continue;
                    }
                    // It touches before its middle arrives.
                    let left = (along - 0.75).max(0.0) / speed;
                    *soonest = soonest.min(left);
                    let pushes = self.skill == Skill::Good && sight.me.weapon == Weapon::Staff;
                    if sight.me.weapon == Weapon::Sword {
                        if !read.done && left < self.hands.guards - read.slip {
                            if self.guard <= 0.0 {
                                intent.heavy = true;
                            }
                            self.guard = self.guard.max(left + self.hands.lingers).max(shield::LEAST);
                            read.done = true;
                        }
                        if read.done {
                            (intent.face, intent.look) = (Some(-way), Some(-way));
                            *acting = true;
                        }
                    } else if pushes && sight.me.swing.is_none() {
                        if !read.done && left < 0.27 - read.slip {
                            intent.attack = true;
                            intent.face = Some(-way);
                            read.done = true;
                        }
                        *acting = true;
                    } else if !read.done {
                        let aside = way.perp() * if way.perp().dot(gap) >= 0.0 { 1.0 } else { -1.0 };
                        if left > 0.35 && !spread {
                            (intent.walk, intent.run) = (aside, true);
                            *acting = true;
                        } else if left < early + 0.05 - read.slip {
                            // Through a spread, not across it.
                            (intent.roll, intent.walk) = (true, if spread { -way } else { aside });
                            read.done = true;
                            *acting = true;
                        }
                    }
                    self.shots.insert(id, read);
                }
                Danger::Ground { id, at, fuse } => {
                    let gap = me - at.xz();
                    // Decided once for each, and now and then not seen.
                    let seen = (id.to_bits().wrapping_mul(2654435761) % 1000) as f32 >= 1000.0 * self.hands.wrong;
                    if seen && gap.length() < 2.9 && fuse < 1.2 - self.hands.reacts.0 {
                        (intent.walk, intent.run) = (gap.normalize_or(Vec2::X), true);
                        *acting = true;
                        *soonest = soonest.min(fuse);
                    }
                }
                Danger::Stroke { id, fuse, low, out } => {
                    let seen = (id.to_bits().wrapping_mul(2654435761) % 1000) as f32 >= 1000.0 * self.hands.wrong;
                    if seen && fuse < 1.4 - self.hands.reacts.0 {
                        *soonest = soonest.min(fuse);
                        if low {
                            if fuse < 0.25 {
                                intent.jump = true;
                                self.jumping = 0.4;
                            }
                        } else {
                            (intent.walk, intent.run) = (out, true);
                        }
                        *acting = true;
                    }
                }
                Danger::Burst { at, fuse } => {
                    let gap = me - at.xz();
                    if gap.length() < 2.9 && fuse < 1.2 - self.hands.reacts.0 {
                        (intent.walk, intent.run) = (gap.normalize_or(Vec2::X), true);
                        *acting = true;
                        *soonest = soonest.min(fuse);
                    }
                }
                Danger::Roots { from, way, reached, length } => {
                    let gap = me - from.xz();
                    let along = gap.dot(way);
                    let off = way.perp_dot(gap);
                    if along > reached - 0.3 && along < length && off.abs() < 1.15 && self.skill != Skill::New && !misread {
                        (intent.walk, intent.run) = (way.perp() * off.signum(), true);
                        *acting = true;
                    }
                }
                Danger::Clouds { middle, radius } => {
                    let back = middle.xz() - me;
                    if back.length() > radius - 1.0 {
                        (intent.walk, intent.run) = (back.normalize_or(Vec2::X), true);
                        *acting = true;
                    }
                }
                Danger::Wall { home, way, from, to } => {
                    let gap = me - home.xz();
                    let along = gap.dot(way);
                    if (from..to).contains(&along) && way.perp_dot(gap).abs() < 1.3 {
                        intent.jump = true;
                        self.jumping = 0.4;
                    }
                }
            }
        }
    }

    /// Who to go for: casters first for those who know, else the closest, without hopping about.
    fn choose<'a>(&mut self, sight: &'a Sight) -> Option<&'a Seen> {
        let me = sight.me.at.xz();
        let worth = |foe: &Seen| {
            let mut far = me.distance(foe.at.xz());
            if self.skill != Skill::New {
                far -= if foe.casting { 8.0 } else { 0.0 };
                far -= (1.0 - foe.health_share) * 2.0;
            }
            far - if self.target == Some(foe.who) { 1.5 } else { 0.0 }
        };
        let best = sight.foes.iter().min_by(|a, b| worth(a).total_cmp(&worth(b)));
        self.target = best.map(|foe| foe.who);
        best
    }

    /// The key of a spell worth casting now, if any.
    fn spell(&mut self, sight: &Sight, foe: &Seen, soonest: f32) -> Option<u8> {
        let me = &sight.me;
        let gap = me.at.xz().distance(foe.at.xz());
        if me.swing.is_some() || gap > 10.0 || foe.swing == Some(Attack::Wake) {
            return None;
        }
        if self.skill != Skill::New && soonest < 0.7 {
            return None;
        }
        if self.roll() >= self.hands.casts * DT {
            return None;
        }
        let good = self.skill == Skill::Good;
        let daggers = me.weapon == Weapon::Daggers;
        let knight = me.weapon == Weapon::Sword;
        let hurt = me.health < me.health_most * 0.8;
        let crowd = sight.foes.iter().filter(|other| other.at.xz().distance(foe.at.xz()) < 3.5).count();
        let has = |seed| me.spells.contains(&Some(Spell::of(seed)));
        let price = |seed| Spell::of(seed).cost(me.skills);
        // How much this one is worth casting now.
        let worth = |spell: Spell| -> Option<f32> {
            if me.sap < spell.cost(me.skills) {
                return None;
            }
            // Those of the tree are used simply: when hurt, on a crowd, or where they reach.
            match spell {
                Spell::Swarm => return hurt.then_some(3.5),
                Spell::Sleeping => return (crowd > 1 && (!knight || gap < spell::RING)).then_some(1.5 + crowd as f32),
                Spell::Cinders => return (gap < if knight { 3.5 } else if daggers { 6.0 } else { 8.5 }).then_some(2.8),
                // Not on one that is almost done, nor where it would fall on the caster.
                Spell::Meteor => return (foe.health > 60.0 && (knight || gap > meteor::METEOR + 0.5)).then_some(4.0),
                Spell::Hail => return (!foe.frozen && (!daggers || gap < hail::HAIL) && (!knight || gap < spell::FAN - 1.0)).then_some(3.0),
                Spell::Double => return (gap < 9.0).then_some(2.0 + crowd as f32 * 0.5),
                Spell::Bark => return (hurt || gap < 4.0).then_some(2.6),
                Spell::Roots => return (crowd > 1).then_some(1.5 + crowd as f32),
                // The daggers come out behind one, the others go through several.
                Spell::Step => return (gap < 8.0 && (daggers || crowd > 1)).then_some(if daggers { 2.2 } else { 1.2 + crowd as f32 * 0.5 }),
                // Holds those around: worth most on several, and where they are.
                Spell::Updraft => return (if knight || daggers { gap < 2.5 } else { gap < 10.0 }).then_some(1.0 + crowd as f32),
                _ => {}
            }
            let much = match spell.seed() {
                Seed::Bloom => return hurt.then_some(3.0),
                Seed::Frost if foe.frozen => return None,
                Seed::Frost if daggers && gap > spell::PRISON => return None,
                Seed::Frost if knight && gap > spell::FAN - 1.0 => return None,
                Seed::Thorn if knight && gap > spell::RING + 0.5 => return None,
                Seed::Gale if knight && gap > spell::SWEEP - 0.5 => return None,
                Seed::Ember if knight && gap > 7.0 => return None,
                Seed::Frost => 2.0,
                Seed::Thorn if daggers && gap > 4.5 => return None,
                Seed::Thorn if foe.bleeds => return None,
                Seed::Thorn => 1.5,
                // Sets the bleeding or the wind alight.
                Seed::Ember if good && has(Seed::Thorn) && !daggers && !knight && !foe.bleeds && me.sap < price(Seed::Ember) + 20.0 => 1.0,
                Seed::Ember => 2.5,
                Seed::Gale => 1.5 + crowd as f32,
            };
            Some(much)
        };
        let best = me.spells.iter().enumerate().filter_map(|(slot, spell)| Some((slot, worth((*spell)?)? + self.hands.wrong))).max_by(|a, b| a.1.total_cmp(&b.1))?;
        Some(best.0 as u8)
    }

    /// One tick of thought.
    pub fn play(&mut self, sight: &Sight, intent: &mut Intent) {
        let me = &sight.me;
        self.read(sight);
        *intent = Intent::default();
        self.waits = (self.waits - DT).max(0.0);
        self.jumping = (self.jumping - DT).max(0.0);
        self.guard = (self.guard - DT).max(-SETTLES);

        let Some(foe) = self.choose(sight) else { return };
        let towards = (foe.at.xz() - me.at.xz()).normalize_or(Vec2::NEG_Y);
        let gap = me.at.xz().distance(foe.at.xz());
        intent.face = Some(towards);
        intent.look = Some(towards);

        let (defending, soonest) = self.defend(sight, intent);
        intent.jump_held = self.jumping > 0.0;
        self.holds = (self.holds - DT).max(0.0);
        intent.heavy_held = self.holds > 0.0 && !defending || self.guard > 0.0;

        // Stops to breathe while nothing comes.
        if me.winded && me.stamina < 35.0 && !defending && soonest > 1.0 && self.skill != Skill::New {
            return;
        }

        let daggers = me.weapon == Weapon::Daggers;
        let knight = me.weapon == Weapon::Sword;
        // Both stand close.
        let near = daggers || knight;
        let careful = self.skill != Skill::New;
        let open = foe.down || foe.open || foe.frozen || foe.reels;

        // Flasks: a person wants one below some share, and waits for a moment unless they are new.
        let low = me.health < me.health_most * self.hands.drinks && me.flasks > 0;
        if low && !defending {
            let closest = sight.foes.iter().map(|foe| me.at.xz().distance(foe.at.xz())).fold(f32::MAX, f32::min);
            let safe = !careful || closest > 6.0 || foe.down || soonest > 1.3 && foe.swing.is_some_and(|a| foe.since > a.blow().windup + a.blow().strike);
            if safe {
                intent.drink = true;
                intent.walk = -towards;
                return;
            }
            // Gets some room for it.
            intent.walk = -towards;
            intent.run = closest < 4.0;
            if closest < 3.0 && self.skill == Skill::Good && me.can_roll && me.stamina > 45.0 && me.swing.is_none() {
                intent.roll = true;
                return;
            }
        }
        if me.drinking {
            intent.walk = -towards;
            return;
        }
        if defending {
            return;
        }

        // Where to stand.
        let ready = me.stamina > self.hands.spares;
        if !low {
            let wants = if near {
                // Waits out of reach for breath.
                if careful && !ready && !open { 3.5 } else if knight { 1.8 } else { 1.5 }
            } else if self.skill == Skill::New {
                4.5
            } else {
                6.0
            };
            if gap > wants + if near { 0.3 } else { 2.0 } {
                intent.walk = towards;
                intent.run = gap > wants + 3.0;
            } else if gap < wants - if near { 1.0 } else { 2.0 } && (!near || !ready) {
                // Backs off round the side, so as not to end against a wall.
                intent.walk = (-towards + towards.perp() * 0.6).normalize();
            }
        }

        if let Some(slot) = self.spell(sight, foe, soonest) {
            intent.cast = Some(slot);
            return;
        }

        // Striking. A press during a swing waits for its turn.
        let free = me.swing.is_none_or(|a| a != Attack::Spell && me.since > a.blow().windup + a.blow().strike + a.blow().recover * 0.4);
        let in_reach = if daggers { gap < 3.0 } else if knight { gap < 3.2 } else { gap < 9.5 };
        if !free || self.waits > 0.0 || low && careful {
            return;
        }
        let heavy_turn = self.made % self.hands.heavy == self.hands.heavy - 1;
        let punish = self.skill == Skill::Good && (foe.down || foe.frozen);
        let dash = daggers && careful && (3.2..7.0).contains(&gap) && me.stamina > 55.0;
        // The heavy key of a knight is the shield, which `defend` raises.
        let heavy = !knight && (punish && me.stamina > 40.0 || heavy_turn && me.stamina > 45.0 || dash);
        if !(in_reach || dash) || !ready && !(open && me.stamina > 10.0) {
            return;
        }
        // Whether there is time to strike and still get away.
        if careful {
            let next = if knight {
                Attack::Cut
            } else if daggers {
                if heavy { Attack::Dash } else { Attack::Slash }
            } else if heavy {
                Attack::Roots
            } else {
                Attack::Bolt
            };
            let blow = next.blow();
            // A jump or a run has to wait until the swing is over, a roll does not.
            let held = self.reads.values().any(|read| !read.done && matches!(read.reply, Reply::Jump | Reply::In));
            let needs = blow.windup + blow.strike + if held { blow.recover } else if self.skill == Skill::Good { 0.1 } else { 0.0 };
            if soonest < needs && !open {
                return;
            }
        }
        if heavy {
            intent.heavy = true;
            // Held a little while nothing can answer.
            if punish && foe.down {
                self.holds = 0.8;
                intent.heavy_held = true;
            }
        } else {
            intent.attack = true;
        }
        self.made += 1;
        self.waits = self.roll() * self.hands.dawdles;
    }
}
