//! The Frost and Thorn branches of the skill tree: who decides when, and who stands in front. What
//! their boosts, changes and last powers leave on friends and enemies. Their four new spells are in
//! `spells/` (hail, double, bark, grasp). `spell.rs` calls in here.

use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;

use crate::{
    Gait, Place, Player,
    answers::Answer,
    arms::{Arms, Seed},
    book::{Combo, Deed},
    fight::{Fighter, Side, Struck},
    newspells::Everyone,
    skills::Skill,
    spell::{self, Field, Harm, Kind},
    spells::{
        bark::{self, SKIN_EASES},
        double::{self, Double},
        grasp, hail,
    },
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

/// How far a point is from the line of some brambles, on the ground.
fn off(field: &Field, at: Vec3) -> (f32, Vec3) {
    let gap = (at - field.at).xz();
    let along = field.way * gap.dot(field.way).clamp(-field.half, field.half);
    ((gap - along).length(), Vec3::new(field.at.x + along.x, at.y, field.at.z + along.y))
}

/// Long winter reaches what a frosted weapon slows and holds too: once, when the weapon sets it.
pub fn linger(mut everyone: Query<(Entity, &mut Fighter)>) {
    let set: Vec<(Entity, Entity, f32, f32)> = everyone.iter().filter_map(|(who, fighter)| fighter.marks.frosted.map(|(by, chill, held)| (who, by, chill, held))).collect();
    for (who, by, chill, held) in set {
        let long = everyone.get(by).map_or(1.0, |(_, fighter)| fighter.winter());
        let Ok((_, mut fighter)) = everyone.get_mut(who) else { continue };
        fighter.marks.frosted = None;
        if long != 1.0 {
            fighter.chill = fighter.chill.max(chill * long);
            if held > 0.0 {
                fighter.held = fighter.held.max(held * long);
            }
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

    // What lies and falls in the world.
    let heroes: Vec<(Entity, Vec3)> = everyone
        .iter()
        .filter(|(.., fighter, vitals)| fighter.side == Side::Heroes && !fighter.decoy && !vitals.is_down())
        .map(|(who, body, ..)| (who, body.at))
        .collect();
    let mut stones = Vec::new();
    for mut field in &mut fields {
        match field.kind {
            Kind::Brambles => bramble_skills(&field, &heroes, &standing, &mut everyone),
            Kind::Ice => thin_ice(&field, &heroes, &standing, &mut everyone),
            Kind::Caught => grasp::hold(&mut field, &everyone),
            Kind::Hail => stones.extend(hail::cloud(&mut field, &everyone, dt)),
            _ => {}
        }
    }
    for stone in stones {
        hail::hit(stone, &standing, &mut everyone, &mut news, &mut deeds);
    }

    // What is on people.
    let due = on_people(&mut everyone, &gaits, &place, &standing, dt);
    for (who, by, at) in due.spreads {
        spread(&mut commands, who, by, at, &standing, &mut everyone);
    }
    for (who, at) in due.zeros {
        absolute_zero(&mut commands, who, at, &standing, &mut everyone);
    }
    for knock in due.knocks {
        billiard(knock, &arms, &mut everyone, &mut news, &mut deeds);
    }
    for (whom, by) in due.pricked {
        bark::prick(whom, by, &mut everyone, &arms);
    }
    for (who, at) in due.punches {
        punch(&mut commands, who, at, &standing, &mut everyone, &mut news, &mut deeds);
    }
    for (oak, amount) in due.passed {
        pass_to_oak(oak, amount, &mut everyone);
    }

    take_in(&heroes, &mut everyone);
    double::burst(&mut commands, &mut doubles, &standing, &mut everyone, dt);
}

/// Bark and Hedge for the heroes near brambles, Provoke and Hooks for the enemies in them.
fn bramble_skills(field: &Field, heroes: &[(Entity, Vec3)], standing: &[(Entity, Vec3, f32)], everyone: &mut Everyone) {
    let (by, at) = (field.by, field.at);
    let Ok((.., caster, _)) = everyone.get(by) else { return };
    let (bark, hedge, provokes, hooks) = (caster.knows(Skill::Bark), caster.knows(Skill::Hedge), caster.knows(Skill::Provoke), caster.knows(Skill::Hooks));
    if bark || hedge {
        for (hero, there) in heroes {
            if off(field, *there).0 < BY_BRAMBLES && (there.y - at.y).abs() < 2.0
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
        return;
    }
    for (foe, there, girth) in standing {
        let (far, nearest) = off(field, *there);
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

/// Thin ice slows enemies and speeds heroes.
fn thin_ice(field: &Field, heroes: &[(Entity, Vec3)], standing: &[(Entity, Vec3, f32)], everyone: &mut Everyone) {
    let at = field.at;
    for (foe, _) in spell::within(standing, at, field.half) {
        if let Ok((.., mut fighter, _)) = everyone.get_mut(foe) {
            fighter.marks.iced = LINGERS;
        }
    }
    for (hero, there) in heroes {
        if there.xz().distance(at.xz()) < field.half && (there.y - at.y).abs() < 2.0
            && let Ok((.., mut fighter, _)) = everyone.get_mut(*hero)
        {
            fighter.boons.skating = LINGERS;
        }
    }
}

/// What was found on people, to be done once all have been looked at.
#[derive(Default)]
struct Due {
    spreads: Vec<(Entity, Entity, Vec3)>,
    zeros: Vec<(Entity, Vec3)>,
    pricked: Vec<(Entity, Entity)>,
    punches: Vec<(Entity, Vec3)>,
    passed: Vec<(Option<Entity>, f32)>,
    knocks: Vec<Knock>,
}

/// A sliding frozen one struck `other`: who sent it, which way, and how far down the chain.
struct Knock {
    other: Entity,
    by: Entity,
    way: Vec2,
    tally: u8,
}

/// Moves whoever these branches move, and gathers what their marks and boons set off.
fn on_people(everyone: &mut Everyone, gaits: &Query<&Gait>, place: &Place, standing: &[(Entity, Vec3, f32)], dt: f32) -> Due {
    let mut due = Due::default();
    for (who, mut body, _, mut fighter, vitals) in everyone {
        let fighter = &mut *fighter;
        let marks = &mut fighter.marks;
        if let Some(by) = marks.spreads.take() {
            due.spreads.push((who, by, body.at));
        }
        if std::mem::take(&mut fighter.boons.zero) && fighter.skills & Skill::AbsoluteZero.bit() != 0 && fighter.boons.zero_wait == 0.0 {
            fighter.boons.zero_wait = ZERO_AGAIN;
            due.zeros.push((who, body.at));
        }
        if let Some(whom) = fighter.boons.pricked.take() {
            due.pricked.push((whom, fighter.boons.barked_by.unwrap_or(who)));
        }
        if std::mem::take(&mut fighter.boons.punch) && fighter.boons.stored > 0.0 {
            due.punches.push((who, body.at));
        }
        if fighter.boons.passed > 0.0 {
            due.passed.push((fighter.boons.oak, std::mem::take(&mut fighter.boons.passed)));
        }
        if vitals.is_down() {
            continue;
        }
        if marks.patient && marks.frozen > 0.0 && fighter.tough {
            fighter.balance.add(PATIENCE_BALANCE * dt);
        }
        grasp::haul(marks, &mut body, dt);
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
                    due.knocks.push(Knock { other: *other, by, way, tally: marks.chain_tally.saturating_add(1) });
                }
                let stops = into.is_some() || wall || far <= SLIDES.0 * dt;
                marks.slide = (!stops).then_some((way, far - SLIDES.0 * dt));
                if stops {
                    body.shove = Vec2::ZERO;
                }
            }
        }
    }
    due
}

/// Spreading cold: a shattered one freezes those around.
fn spread(commands: &mut Commands, who: Entity, by: Entity, at: Vec3, standing: &[(Entity, Vec3, f32)], everyone: &mut Everyone) {
    for (foe, _) in spell::within(standing, at, SPREADS.0).filter(|(foe, _)| *foe != who) {
        spell::freeze(foe, by, SPREADS.1, false, everyone);
        if let Ok((.., mut fighter, _)) = everyone.get_mut(foe) {
            fighter.marks.unspread = true;
        }
    }
    commands.spawn(Field { half: SPREADS.0, ..Field::new(Kind::Zero, by, at, SHOWS, 1.0) });
}

fn absolute_zero(commands: &mut Commands, who: Entity, at: Vec3, standing: &[(Entity, Vec3, f32)], everyone: &mut Everyone) {
    for (foe, _) in spell::within(standing, at, ZERO) {
        spell::freeze(foe, who, ZERO_FREEZES, false, everyone);
    }
    commands.spawn(Field { half: ZERO, ..Field::new(Kind::Zero, who, at, SHOWS, 1.0) });
}

/// Ice billiards: the one struck by a sliding one is hurt, freezes and slides on.
fn billiard(knock: Knock, arms: &Query<&Arms>, everyone: &mut Everyone, news: &mut MessageWriter<Struck>, deeds: &mut MessageWriter<Deed>) {
    let Knock { other, by, way, tally } = knock;
    if everyone.get(other).is_ok_and(|(.., fighter, _)| fighter.marks.rolled) {
        return;
    }
    let power = arms.get(by).map_or(1.0, |arms| arms.might() * arms.seeds.depth(Seed::Frost));
    Harm::new(by, Seed::Frost, BILLIARD_HURTS * power).land(other, everyone, news);
    spell::freeze(other, by, spell::FROZEN, false, everyone);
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

/// The punching bag gives back what it stored, on all around.
fn punch(commands: &mut Commands, who: Entity, at: Vec3, standing: &[(Entity, Vec3, f32)], everyone: &mut Everyone, news: &mut MessageWriter<Struck>, deeds: &mut MessageWriter<Deed>) {
    let stored = everyone.get(who).map_or(0.0, |(.., fighter, _)| fighter.boons.stored);
    let caught: Vec<(Entity, Vec3)> = spell::within(standing, at, PUNCH).collect();
    if caught.is_empty() {
        return;
    }
    let health = |who| everyone.get(who).map_or(0.0, |(.., vitals)| vitals.health.max(0.0));
    if caught.iter().map(|(foe, _)| health(*foe).min(stored * GIVES_BACK)).sum::<f32>() >= GREAT_BLOW {
        deeds.write(Deed::new(Combo::PunchingBag, [who, who], at));
    }
    for (foe, there) in caught {
        let towards = (there - at).xz().normalize_or_zero();
        Harm { towards, shove: 8.0, ..Harm::new(who, Seed::Thorn, stored * GIVES_BACK) }.land(foe, everyone, news);
    }
    if let Ok((.., mut fighter, _)) = everyone.get_mut(who) {
        fighter.boons.stored = 0.0;
    }
    commands.spawn(Field { half: PUNCH, ..Field::new(Kind::Thud, who, at, SHOWS, 1.0) });
}

fn pass_to_oak(oak: Option<Entity>, amount: f32, everyone: &mut Everyone) {
    let Some(Ok((.., mut vitals))) = oak.map(|oak| everyone.get_mut(oak)) else { return };
    if !vitals.is_down() {
        vitals.health = (vitals.health - amount).max(vitals.floor);
        vitals.calm = 0.0;
    }
}

/// Old oaks take in whoever is near, for the next blows.
fn take_in(heroes: &[(Entity, Vec3)], everyone: &mut Everyone) {
    let oaks: Vec<(Entity, Vec3)> = heroes.iter().filter(|(who, _)| everyone.get(*who).is_ok_and(|(.., fighter, _)| fighter.knows(Skill::OldOak))).copied().collect();
    if oaks.is_empty() {
        return;
    }
    for (hero, at) in heroes {
        let oak = oaks.iter().filter(|(oak, there)| oak != hero && there.distance(*at) < OAK).min_by(|a, b| a.1.distance(*at).total_cmp(&b.1.distance(*at)));
        if let (Some((oak, _)), Ok((.., mut fighter, _))) = (oak, everyone.get_mut(*hero)) {
            (fighter.boons.oak, fighter.boons.oak_left) = (Some(*oak), LINGERS);
        }
    }
}

/// A hero who is unseen for a moment: nobody hunts them.
pub fn unseen(fighter: &Fighter) -> bool {
    fighter.boons.unseen > 0.0
}

/// Those the enemies may hunt: players, and statues of them.
pub(crate) type Heroes = Or<(With<Player>, With<Double>, With<crate::named::Wanderlight>)>;

#[cfg(test)]
#[path = "frostthorn_tests.rs"]
pub(crate) mod tests;
