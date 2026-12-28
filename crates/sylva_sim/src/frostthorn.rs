//! The Frost and Thorn branches of the skill tree: who decides when, and who stands in front. Their
//! four new spells, the statue of ice, and what their boosts, changes and last powers leave on
//! friends and enemies. `spell.rs` and `newspells.rs` call in here.

use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;

use crate::{
    Body, Gait, Place, Player,
    answers::Answer,
    arms::{Arms, Seed, Weapon},
    book::{Combo, Deed},
    fight::{Fighter, Side, Struck, Vitals},
    newspells::{Aimed, Everyone},
    skills::{Skill, Spell},
    spell::{self, Field, Flies, Flight, Harm, Kind},
};

/// Long winter and Wide winter.
pub const LONG_WINTER: f32 = 1.2;
pub const WIDE_WINTER: f32 = 1.2;
/// Cold skin: how long after a Frost spell, and the share of each blow it takes away.
const COLD_SKIN: f32 = 4.0;
pub(crate) const COLD_EASES: f32 = 0.15;
/// Brittle: what the frozen suffer more.
pub(crate) const BRITTLE: f32 = 0.2;
/// Spreading cold: how far from the one shattered, and for how long they freeze.
pub const SPREADS: (f32, f32) = (3.0, 1.0);
/// Thin ice: how long it lies, what it takes from enemies and adds to heroes, and how wide it is
/// where a spell has no width of its own.
pub const ICE_LASTS: f32 = 5.0;
pub(crate) const ICE_SLOWS: f32 = 0.4;
pub(crate) const ICE_SPEEDS: f32 = 0.15;
/// Slows add up, and never stop anybody.
pub(crate) const SLOWEST: f32 = 0.15;
/// Patience: how much longer the tough are held, the most they ever are, and what their balance
/// takes each second of it.
const PATIENCE: f32 = 1.5;
pub(crate) const TOUGH_MOST: f32 = 1.2;
const PATIENCE_BALANCE: f32 = 12.0;
/// Hail: how wide, how long, what a stone hurts, how often one falls, which one freezes and for how
/// long.
pub const HAIL: f32 = 3.5;
pub const HAIL_LASTS: f32 = 4.0;
const HAIL_HURTS: f32 = 8.0;
pub const HAIL_EVERY: f32 = 0.5;
const HAIL_FREEZES: (u8, f32) = (3, 0.8);
/// Ice double: how long it stands, its health, how far its burst freezes and for how long, how far
/// off enemies come to it, how long the daggers are unseen and how far aside the sword puts it.
pub const DOUBLE_LASTS: f32 = 5.0;
const DOUBLE_HEALTH: f32 = 60.0;
pub const DOUBLE_BURSTS: f32 = 3.0;
const DOUBLE_FREEZES: f32 = 1.0;
pub(crate) const DRAWS: f32 = 14.0;
const UNSEEN: f32 = 1.5;
const BESIDE: f32 = 1.3;
/// Absolute zero: how far, how long, and the wait.
pub const ZERO: f32 = 4.0;
const ZERO_FREEZES: f32 = 1.2;
const ZERO_AGAIN: f32 = 8.0;
/// Ice billiards: the shove that sends the frozen sliding, how fast and how far they go, and what
/// whoever they strike suffers.
const SLIDES_FROM: f32 = 3.0;
const SLIDES: (f32, f32) = (12.0, 9.0);
const BILLIARD_HURTS: f32 = 45.0;

/// Long thorns and Old brambles: how much more bleeding hurts, how much longer and wider brambles are.
pub(crate) const LONG_THORNS: f32 = 0.25;
pub(crate) const OLD_BRAMBLES: (f32, f32) = (2.0, 1.25);
/// Bark and Hedge: how near the brambles, and the share of each blow they take away.
const BY_BRAMBLES: f32 = 3.0;
pub(crate) const BARK_EASES: f32 = 0.15;
pub(crate) const HEDGE_EASES: f32 = 0.15;
/// Hungry brambles: the share of what bleeding hurts that comes back.
pub(crate) const HUNGRY: f32 = 0.1;
/// Provoke: how long they hunt whoever grew what they touched.
const PROVOKED: f32 = 3.0;
/// Hooks: how hard whoever leaves is pulled back.
const HOOKS: f32 = 11.0;
/// Skin of bark: how long, and for the daggers, the share it takes away, and how far the sword
/// reaches friends.
pub const SKIN_OF_BARK: (f32, f32) = (6.0, 3.0);
pub(crate) const SKIN_EASES: f32 = 0.4;
pub const BARK_REACH: f32 = 5.0;
/// Grasping roots: how many, how far from where they meet (staff and daggers, then sword), how long
/// the pull and the hold take, how close to each other they end up, and how far from a hero.
pub const ROOTS_MOST: usize = 4;
pub const ROOTS: (f32, f32) = (5.0, 7.0);
pub const ROOTS_PULL: f32 = 0.3;
pub const ROOTS_HOLD: f32 = 0.8;
const ROOTS_APART: f32 = 0.7;
const AT_MY_FEET: f32 = 1.6;
/// Punching bag: the share that is stored, the most, how often it is given back, and how far.
pub(crate) const STORES: f32 = 0.5;
pub const STORED_MOST: f32 = 120.0;
const GIVES_BACK: f32 = 3.0;
/// For the book: this much given back in one blow.
const GREAT_BLOW: f32 = 300.0;
pub const PUNCH: f32 = 4.0;
/// Old oak: how near, the share of a friend's wounds it takes, and the health it adds.
const OAK: f32 = 10.0;
pub(crate) const OAK_TAKES: f32 = 0.25;
pub const OAK_HEALTH: f32 = 40.0;
/// How long a mark that is renewed every tick outlasts the last one.
const LINGERS: f32 = 0.15;
/// How long what only shows stays.
const SHOWS: f32 = 0.6;

/// A statue of ice that enemies take for the hero who made it. It is a body like any other, on the
/// side of the heroes, and bursts when it breaks.
#[derive(Component, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Double {
    #[entities]
    pub by: Entity,
    pub left: f32,
}

impl Fighter {
    /// How much longer this hero holds and slows.
    pub(crate) fn winter(&self) -> f32 {
        if self.knows(Skill::LongWinter) { LONG_WINTER } else { 1.0 }
    }

    /// How much wider Frost spells reach.
    pub fn wide_winter(&self) -> f32 {
        if self.knows(Skill::WideWinter) { WIDE_WINTER } else { 1.0 }
    }

    /// How much longer and wider brambles are.
    pub fn brambles(&self) -> (f32, f32) {
        if self.knows(Skill::OldBrambles) { OLD_BRAMBLES } else { (0.0, 1.0) }
    }

    /// How much more bleeding that this hero caused hurts.
    pub(crate) fn gashes(&self) -> f32 {
        if self.knows(Skill::LongThorns) { 1.0 + LONG_THORNS } else { 1.0 }
    }

    /// What is left of a blow once bark, hedge, cold and skin took their share. Shares of one kind
    /// add up.
    pub(crate) fn eased(&self) -> f32 {
        let boons = &self.boons;
        let mut less = 0.0;
        for (left, share) in [(boons.cold_skin, COLD_EASES), (boons.bark, BARK_EASES), (boons.hedge, HEDGE_EASES), (boons.skin_of_bark, SKIN_EASES)] {
            less += if left > 0.0 { share } else { 0.0 };
        }
        1.0 - less
    }

    /// What is left of a wound once an old oak has taken its share. Half of that goes into the
    /// punching bag.
    pub(crate) fn shares(&mut self, taken: f32) -> f32 {
        let passed = if self.boons.oak_left > 0.0 { taken * OAK_TAKES } else { 0.0 };
        self.boons.passed += passed;
        let taken = taken - passed;
        if self.knows(Skill::PunchingBag) {
            self.boons.stored = (self.boons.stored + taken * STORES).min(STORED_MOST);
        }
        taken
    }

    /// Whoever gives a blow to someone in a skin of bark bleeds.
    pub(crate) fn pricks(&mut self, by: Entity) {
        if self.boons.skin_of_bark > 0.0 {
            self.boons.pricked = Some(by);
        }
    }
}

/// Makes brambles stand longer for who has old ones. Their length is chosen where they are grown.
pub(crate) fn aged(mut field: Field, older: f32) -> Field {
    field.lasts += older;
    field
}

/// What casting a Frost spell leaves behind: cold skin on the caster and thin ice where it fell.
pub(crate) fn chilled(commands: &mut Commands, by: Entity, ice: (Vec3, f32), everyone: &mut Everyone) {
    let Ok((.., mut fighter, _)) = everyone.get_mut(by) else { return };
    if fighter.knows(Skill::ColdSkin) {
        fighter.boons.cold_skin = COLD_SKIN;
    }
    if fighter.knows(Skill::ThinIce) {
        commands.spawn(Field { half: ice.1, ..Field::new(Kind::Ice, by, ice.0, ICE_LASTS, 1.0) });
    }
}

/// Lets go of one of the spells of these two branches.
pub(crate) fn cast(commands: &mut Commands, place: &Place, spell: Spell, aim: &Aimed, everyone: &mut Everyone, gaits: &Query<&Gait>) -> Option<Flight> {
    let Aimed { by, weapon, from, forward, ahead, at, target, power } = *aim;
    let Ok((_, body, _, caster, _)) = everyone.get(by) else { return None };
    let (yaw, wide) = (body.yaw, caster.wide_winter());
    let flat = |way: Vec2| Vec3::new(way.x, 0.0, way.y);
    match spell {
        Spell::Hail => {
            let (middle, half) = match weapon {
                Weapon::Daggers => (from, HAIL * wide),
                Weapon::Sword => (from, spell::FAN * wide),
                _ => (at, HAIL * wide),
            };
            // The sword's falls in a fan before the hero, the daggers' goes where they go.
            let (fan, follows) = (weapon == Weapon::Sword, (weapon == Weapon::Daggers).then_some(by));
            commands.spawn(Field { half, way: ahead, burning: fan, on: follows, ..Field::new(Kind::Hail, by, middle, HAIL_LASTS + HAIL_EVERY / 4.0, power) });
            let ice = if fan { (from + flat(ahead) * half * 0.55, half * 0.5) } else { (middle, half) };
            chilled(commands, by, ice, everyone);
            None
        }
        Spell::Double => {
            let mut stands = match weapon {
                Weapon::Daggers => from,
                Weapon::Sword => from + flat(forward.perp()) * BESIDE,
                _ => at,
            };
            if weapon == Weapon::Sword && place.0.blocked(stands.xz(), 0.35) {
                stands = from;
            }
            stands.y = place.0.floor(stands.x, stands.z, stands.y + 0.5);
            let health = DOUBLE_HEALTH * if weapon == Weapon::Sword { 2.0 } else { 1.0 };
            let mut fighter = Fighter::new(Side::Heroes);
            fighter.decoy = true;
            commands.spawn((
                Double { by, left: DOUBLE_LASTS },
                Body { yaw, ..Body::new(stands) },
                Gait { walk: 0.0, run: 0.0, turn: 0.0, radius: 0.35 },
                fighter,
                Vitals::decoy(health, stands),
            ));
            if weapon == Weapon::Daggers
                && let Ok((.., mut fighter, _)) = everyone.get_mut(by)
            {
                fighter.boons.unseen = UNSEEN;
            }
            chilled(commands, by, (stands, DOUBLE_BURSTS * wide), everyone);
            None
        }
        Spell::Bark => {
            let mut wrapped = vec![by];
            let friends = everyone.iter().filter(|(who, _, _, fighter, vitals)| *who != by && fighter.side == Side::Heroes && !fighter.decoy && !vitals.is_down());
            match weapon {
                Weapon::Sword => wrapped.extend(friends.filter(|(_, body, ..)| body.at.distance(from) < BARK_REACH).map(|(who, ..)| who)),
                Weapon::Daggers => {}
                // The friend one looks at.
                _ => wrapped.extend(
                    friends
                        .map(|(who, body, ..)| (who, (body.at - from).xz()))
                        .filter(|(_, gap)| gap.length() < spell::FAR && ahead.angle_to(*gap).abs() < 0.4)
                        .min_by(|a, b| a.1.length().total_cmp(&b.1.length()))
                        .map(|(who, _)| who),
                ),
            }
            let long = if weapon == Weapon::Daggers { SKIN_OF_BARK.1 } else { SKIN_OF_BARK.0 };
            for hero in wrapped {
                let Ok((.., mut fighter, _)) = everyone.get_mut(hero) else { continue };
                (fighter.boons.skin_of_bark, fighter.boons.barked_by) = (long, Some(by));
                if weapon == Weapon::Daggers {
                    fighter.boons.stops = long;
                }
            }
            None
        }
        Spell::Roots => {
            let prey = target.and_then(|target| everyone.get(target).ok()).map(|(_, body, ..)| body.at);
            let (meet, reach) = match weapon {
                Weapon::Daggers => (prey.unwrap_or(at), ROOTS.0),
                Weapon::Sword => (from, ROOTS.1),
                _ => (at, ROOTS.0),
            };
            grasp(commands, place, by, meet, reach, weapon, forward, everyone, gaits);
            commands.spawn(Field { half: reach, way: forward, ..Field::new(Kind::Grasp, by, meet, ROOTS_PULL + ROOTS_HOLD, power) });
            // The daggers are pulled to their target, and stop just before it.
            let prey = prey.filter(|_| weapon == Weapon::Daggers)?;
            let short = prey - flat((prey - from).xz().normalize_or(forward)) * 1.1;
            Some(Flight { kind: Flies::Drawn, age: 0.0, left: ROOTS_PULL, from, to: short, target, power })
        }
        _ => None,
    }
}

/// Takes hold of the nearest few around `meet` and pulls them together. The tough are held where
/// they are, and the keeper of the garden is beyond any root.
#[allow(clippy::too_many_arguments)]
fn grasp(commands: &mut Commands, place: &Place, by: Entity, meet: Vec3, reach: f32, weapon: Weapon, forward: Vec2, everyone: &mut Everyone, gaits: &Query<&Gait>) {
    let mut near = spell::foes(everyone, gaits);
    near.retain(|(_, at, girth)| at.xz().distance(meet.xz()) < reach + girth && (at.y - meet.y).abs() < 2.5 && *girth < 1.5);
    near.sort_by(|a, b| a.1.distance(meet).total_cmp(&b.1.distance(meet)).then(a.0.cmp(&b.0)));
    let winter = everyone.get(by).map_or(1.0, |(.., fighter, _)| fighter.winter());
    let hold = ROOTS_HOLD * winter;
    for (i, (foe, at, _)) in near.into_iter().take(ROOTS_MOST).enumerate() {
        let Ok((_, mut body, _, mut fighter, _)) = everyone.get_mut(foe) else { continue };
        if fighter.waking() {
            continue;
        }
        if fighter.tough {
            fighter.held = hold.min(TOUGH_MOST);
        } else {
            fighter.held = ROOTS_PULL + hold;
            fighter.swing = None;
            body.shove = Vec2::ZERO;
            if fighter.answers == Answer::Heavy {
                fighter.answered += 1;
            } else {
                let turn = Vec2::from_angle(i as f32 * std::f32::consts::TAU / ROOTS_MOST as f32).rotate(forward);
                let mut to = if weapon == Weapon::Sword {
                    // Before the hero, not inside them.
                    meet + Vec3::new(turn.x, 0.0, turn.y) * AT_MY_FEET
                } else {
                    meet + Vec3::new(turn.x, 0.0, turn.y) * ROOTS_APART
                };
                to.y = at.y;
                if !place.0.blocked(to.xz(), 0.3) {
                    fighter.marks.hauled = Some((to, ROOTS_PULL));
                    fighter.marks.pulled = Some((by, ROOTS_PULL + spell::PULLED));
                }
            }
        }
        commands.spawn(Field { on: Some(foe), ..Field::new(Kind::Caught, by, at, ROOTS_PULL + hold.min(TOUGH_MOST), 1.0) });
    }
}

/// What a freeze that a hero causes carries with it.
pub(crate) struct Cold {
    pub long: f32,
    pub patience: f32,
    pub patient: bool,
    pub brittle: bool,
    pub billiard: bool,
}

pub(crate) fn cold_of(everyone: &Everyone, by: Entity) -> Cold {
    let knows = |skill| everyone.get(by).is_ok_and(|(.., fighter, _)| fighter.knows(skill));
    Cold {
        long: everyone.get(by).map_or(1.0, |(.., fighter, _)| fighter.winter()),
        patience: if knows(Skill::Patience) { PATIENCE } else { 1.0 },
        patient: knows(Skill::Patience),
        brittle: knows(Skill::Brittle),
        billiard: knows(Skill::IceBilliards),
    }
}

/// Freezes every enemy within `reach` of `at`.
fn freeze_around(at: Vec3, reach: f32, by: Entity, seconds: f32, standing: &[(Entity, Vec3, f32)], everyone: &mut Everyone) {
    for (foe, _) in spell::within(standing, at, reach) {
        spell::freeze(foe, by, seconds, false, everyone);
    }
}

/// How far a point is from the line of some brambles, on the ground.
fn off(field: &Field, at: Vec3) -> (f32, Vec3) {
    let gap = (at - field.at).xz();
    let along = field.way * gap.dot(field.way).clamp(-field.half, field.half);
    ((gap - along).length(), Vec3::new(field.at.x + along.x, at.y, field.at.z + along.y))
}

/// Long winter reaches what a frosted weapon slows and holds too.
pub fn linger(mut struck: MessageReader<Struck>, mut everyone: Query<&mut Fighter>) {
    for hit in struck.read().filter(|hit| hit.seeds.has(Seed::Frost)) {
        let long = everyone.get(hit.by).map_or(1.0, |fighter| fighter.winter());
        if long != 1.0
            && let Ok(mut fighter) = everyone.get_mut(hit.victim)
        {
            fighter.chill *= long;
            fighter.held *= long;
        }
    }
}

/// Everything that these two branches do as time passes, once the blows and spells of the tick are
/// known.
#[allow(clippy::too_many_arguments)]
pub fn tend(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    mut everyone: Everyone,
    arms: Query<&Arms>,
    gaits: Query<&Gait>,
    mut fields: Query<&mut Field>,
    mut doubles: Query<(Entity, &mut Double)>,
    mut news: MessageWriter<Struck>,
    mut deeds: MessageWriter<Deed>,
) {
    let dt = time.delta_secs();
    let standing = spell::foes(&everyone, &gaits);
    let might = |who: Entity| arms.get(who).map_or(1.0, |arms| arms.might() * arms.seeds.depth(Seed::Thorn));

    // What lies and falls in the world.
    let heroes: Vec<(Entity, Vec3)> = everyone
        .iter()
        .filter(|(.., fighter, vitals)| fighter.side == Side::Heroes && !fighter.decoy && !vitals.is_down())
        .map(|(who, body, ..)| (who, body.at))
        .collect();
    let mut hail = Vec::new();
    for mut field in &mut fields {
        let (by, at) = (field.by, field.at);
        match field.kind {
            Kind::Brambles => {
                let Ok((.., caster, _)) = everyone.get(by) else { continue };
                let (bark, hedge, provokes, hooks) = (caster.knows(Skill::Bark), caster.knows(Skill::Hedge), caster.knows(Skill::Provoke), caster.knows(Skill::Hooks));
                if bark || hedge {
                    for (hero, there) in &heroes {
                        if off(&field, *there).0 < BY_BRAMBLES && (there.y - at.y).abs() < 2.0
                            && let Ok((.., mut fighter, _)) = everyone.get_mut(*hero)
                        {
                            if bark && *hero == by {
                                fighter.boons.bark = LINGERS;
                            }
                            if hedge {
                                fighter.boons.hedge = LINGERS;
                            }
                        }
                    }
                }
                if !provokes && !hooks {
                    continue;
                }
                for (foe, there, girth) in &standing {
                    let (far, nearest) = off(&field, *there);
                    if far > spell::THICK + girth || (there.y - at.y).abs() > 2.0 {
                        continue;
                    }
                    let Ok((.., mut fighter, _)) = everyone.get_mut(*foe) else { continue };
                    if fighter.answers == Answer::Briar {
                        continue;
                    }
                    if provokes {
                        fighter.marks.provoked = Some((by, PROVOKED));
                    }
                    if hooks && !fighter.tough {
                        fighter.marks.snag = Some((nearest, LINGERS));
                    }
                }
            }
            Kind::Ice => {
                for (foe, _) in spell::within(&standing, at, field.half) {
                    if let Ok((.., mut fighter, _)) = everyone.get_mut(foe) {
                        fighter.marks.iced = LINGERS;
                    }
                }
                for (hero, there) in &heroes {
                    if there.xz().distance(at.xz()) < field.half && (there.y - at.y).abs() < 2.0
                        && let Ok((.., mut fighter, _)) = everyone.get_mut(*hero)
                    {
                        fighter.boons.skating = LINGERS;
                    }
                }
            }
            Kind::Caught => {
                if let Some((_, body, ..)) = field.on.and_then(|on| everyone.get(on).ok()) {
                    field.at = body.at;
                }
            }
            Kind::Hail => {
                if let Some((_, body, ..)) = field.on.and_then(|on| everyone.get(on).ok()) {
                    field.at = body.at;
                }
                // `spell::resolve` has already counted this tick.
                if (field.age / HAIL_EVERY).floor() > ((field.age - dt) / HAIL_EVERY).floor() {
                    hail.push((by, field.at, field.half, field.burning.then_some(field.way), field.power));
                }
            }
            _ => {}
        }
    }
    for (by, at, half, fan, power) in hail {
        for (foe, there) in spell::within(&standing, at, half) {
            let gap = (there - at).xz();
            if fan.is_some_and(|way| gap.length() > 1.0 && gap.angle_to(way).abs() > spell::FAN_HALF) {
                continue;
            }
            Harm::new(by, Seed::Frost, HAIL_HURTS * power).land(foe, &mut everyone, &mut news);
            let Ok((.., mut fighter, _)) = everyone.get_mut(foe) else { continue };
            if fighter.marks.hangs > 0.0
                && let Some(other) = fighter.marks.lifted_by.filter(|other| *other != by)
            {
                deeds.write(Deed::new(Combo::Snowglobe, [by, other], there));
            }
            fighter.marks.hailed = fighter.marks.hailed.wrapping_add(1);
            if fighter.marks.hailed % HAIL_FREEZES.0 == 0 {
                spell::freeze(foe, by, HAIL_FREEZES.1, false, &mut everyone);
            }
        }
    }

    // What is on people.
    let (mut spreads, mut zeros, mut pricked, mut punches, mut passed, mut knocks) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (who, mut body, _, mut fighter, vitals) in &mut everyone {
        let fighter = &mut *fighter;
        let marks = &mut fighter.marks;
        if let Some(by) = marks.spreads.take() {
            spreads.push((who, by, body.at));
        }
        if std::mem::take(&mut fighter.boons.zero) && fighter.skills & Skill::AbsoluteZero.bit() != 0 && fighter.boons.zero_wait == 0.0 {
            fighter.boons.zero_wait = ZERO_AGAIN;
            zeros.push((who, body.at));
        }
        if let Some(whom) = fighter.boons.pricked.take() {
            pricked.push((whom, fighter.boons.barked_by.unwrap_or(who)));
        }
        if std::mem::take(&mut fighter.boons.punch) && fighter.boons.stored > 0.0 {
            punches.push((who, body.at));
        }
        if fighter.boons.passed > 0.0 {
            passed.push((fighter.boons.oak, std::mem::take(&mut fighter.boons.passed)));
        }
        if vitals.is_down() {
            continue;
        }
        if marks.patient && marks.frozen > 0.0 && fighter.tough {
            fighter.balance.add(PATIENCE_BALANCE * dt);
        }
        if let Some((to, left)) = marks.hauled {
            let gap = (to - body.at).xz();
            body.shove = gap / left.max(dt);
            marks.hauled = (left > dt && gap.length() > 0.15).then_some((to, left - dt));
            if marks.hauled.is_none() {
                body.shove = Vec2::ZERO;
            }
        }
        // Whoever was touching brambles and no longer is, is pulled back.
        if let Some((hook, left)) = marks.snag {
            marks.snag = (left > dt).then_some((hook, left - dt));
            if marks.snag.is_none() && !marks.hooked {
                marks.hooked = true;
                body.shove = (hook - body.at).xz().normalize_or_zero() * HOOKS;
            }
        }
        // A frozen one that is thrown slides on, and knocks into the next.
        if let Some(by) = marks.billiard
            && marks.frozen > 0.0
            && !fighter.tough
        {
            if marks.slide.is_none() && !marks.rolled && body.shove.length() > SLIDES_FROM {
                marks.slide = Some((body.shove.normalize(), SLIDES.1));
                marks.rolled = true;
            }
            if let Some((way, far)) = marks.slide {
                body.shove = way * SLIDES.0;
                let girth = gaits.get(who).map_or(0.3, |gait| gait.radius);
                let into = standing.iter().find(|(other, at, wide)| {
                    let gap = (*at - body.at).xz();
                    *other != who && gap.length() < girth + wide + 0.3 && gap.normalize_or_zero().dot(way) > 0.3 && (at.y - body.at.y).abs() < 1.5
                });
                let wall = place.0.blocked(body.at.xz() + way * 0.4, girth);
                if let Some((other, ..)) = into {
                    knocks.push((*other, by, way, marks.chain_tally.saturating_add(1)));
                }
                let stops = into.is_some() || wall || far <= SLIDES.0 * dt;
                marks.slide = (!stops).then_some((way, far - SLIDES.0 * dt));
                if stops {
                    body.shove = Vec2::ZERO;
                }
            }
        }
    }
    for (who, by, at) in spreads {
        for (foe, _) in spell::within(&standing, at, SPREADS.0).filter(|(foe, _)| *foe != who) {
            spell::freeze(foe, by, SPREADS.1, false, &mut everyone);
            if let Ok((.., mut fighter, _)) = everyone.get_mut(foe) {
                fighter.marks.unspread = true;
            }
        }
        commands.spawn(Field { half: SPREADS.0, ..Field::new(Kind::Zero, by, at, SHOWS, 1.0) });
    }
    for (who, at) in zeros {
        freeze_around(at, ZERO, who, ZERO_FREEZES, &standing, &mut everyone);
        commands.spawn(Field { half: ZERO, ..Field::new(Kind::Zero, who, at, SHOWS, 1.0) });
    }
    for (other, by, way, tally) in knocks {
        if everyone.get(other).is_ok_and(|(.., fighter, _)| fighter.marks.rolled) {
            continue;
        }
        let power = arms.get(by).map_or(1.0, |arms| arms.might() * arms.seeds.depth(Seed::Frost));
        Harm::new(by, Seed::Frost, BILLIARD_HURTS * power).land(other, &mut everyone, &mut news);
        spell::freeze(other, by, spell::FROZEN, false, &mut everyone);
        if let Ok((.., mut fighter, _)) = everyone.get_mut(other)
            && !fighter.tough
        {
            (fighter.marks.slide, fighter.marks.rolled) = (Some((way, SLIDES.1)), true);
        }
        // Three set off by the first one.
        if let Ok((_, body, _, mut fighter, _)) = everyone.get_mut(other) {
            fighter.marks.chain_tally = tally;
            if tally == 3 {
                deeds.write(Deed::new(Combo::Billiards, [by, by], body.at));
            }
        }
    }
    for (whom, by) in pricked {
        let gashes = everyone.get(by).map_or(1.0, |(.., fighter, _)| fighter.gashes());
        let Ok((.., mut fighter, vitals)) = everyone.get_mut(whom) else { continue };
        if !vitals.is_down() && fighter.side == Side::Foes {
            fighter.marks.gashed(by, spell::GASH * might(by) * gashes);
        }
    }
    for (who, at) in punches {
        let stored = everyone.get(who).map_or(0.0, |(.., fighter, _)| fighter.boons.stored);
        let caught: Vec<(Entity, Vec3)> = spell::within(&standing, at, PUNCH).collect();
        if caught.is_empty() {
            continue;
        }
        let health = |who| everyone.get(who).map_or(0.0, |(.., vitals)| vitals.health.max(0.0));
        if caught.iter().map(|(foe, _)| health(*foe).min(stored * GIVES_BACK)).sum::<f32>() >= GREAT_BLOW {
            deeds.write(Deed::new(Combo::PunchingBag, [who, who], at));
        }
        for (foe, there) in caught {
            let towards = (there - at).xz().normalize_or_zero();
            Harm { towards, shove: 8.0, ..Harm::new(who, Seed::Thorn, stored * GIVES_BACK) }.land(foe, &mut everyone, &mut news);
        }
        if let Ok((.., mut fighter, _)) = everyone.get_mut(who) {
            fighter.boons.stored = 0.0;
        }
        commands.spawn(Field { half: PUNCH, ..Field::new(Kind::Thud, who, at, SHOWS, 1.0) });
    }
    for (oak, amount) in passed {
        let Some(Ok((.., mut vitals))) = oak.map(|oak| everyone.get_mut(oak)) else { continue };
        if !vitals.is_down() {
            vitals.health = (vitals.health - amount).max(vitals.floor);
            vitals.calm = 0.0;
        }
    }

    // Old oaks take in whoever is near, for the next blows.
    let oaks: Vec<(Entity, Vec3)> = heroes.iter().filter(|(who, _)| everyone.get(*who).is_ok_and(|(.., fighter, _)| fighter.knows(Skill::OldOak))).copied().collect();
    if !oaks.is_empty() {
        for (hero, at) in &heroes {
            let oak = oaks.iter().filter(|(oak, there)| oak != hero && there.distance(*at) < OAK).min_by(|a, b| a.1.distance(*at).total_cmp(&b.1.distance(*at)));
            if let (Some((oak, _)), Ok((.., mut fighter, _))) = (oak, everyone.get_mut(*hero)) {
                (fighter.boons.oak, fighter.boons.oak_left) = (Some(*oak), LINGERS);
            }
        }
    }

    // Statues of ice: broken or done, they burst.
    let mut newest: Vec<(Entity, Entity, f32)> = Vec::new();
    for (id, double) in &doubles {
        newest.push((id, double.by, double.left));
    }
    for (id, mut double) in &mut doubles {
        double.left -= dt;
        // One statue for each hero: an older one breaks when another is made.
        let older = newest.iter().any(|(other, by, left)| *other != id && *by == double.by && *left > double.left + dt);
        let Ok((_, body, _, _, vitals)) = everyone.get(id) else { continue };
        if double.left > 0.0 && !older && !vitals.is_down() {
            continue;
        }
        let (by, at) = (double.by, body.at);
        let wide = everyone.get(by).map_or(1.0, |(.., fighter, _)| fighter.wide_winter());
        freeze_around(at, DOUBLE_BURSTS * wide, by, DOUBLE_FREEZES, &standing, &mut everyone);
        commands.spawn(Field { half: DOUBLE_BURSTS * wide, ..Field::new(Kind::Shards, by, at, SHOWS, 1.0) });
        commands.entity(id).despawn();
    }
}

/// A hero who is unseen for a moment: nobody hunts them.
pub fn unseen(fighter: &Fighter) -> bool {
    fighter.boons.unseen > 0.0
}

/// Those the enemies may hunt: players, and statues of them.
pub(crate) type Heroes = Or<(With<Player>, With<Double>)>;

#[cfg(test)]
#[path = "frostthorn_tests.rs"]
mod tests;
