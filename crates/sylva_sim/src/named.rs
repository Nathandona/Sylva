//! The named items: each great place gives one, with a rule that nothing else in the game has.
//! What a place gives is looked up from `Design::short`, so that a place added later gives its item
//! with no other change. The three weapons are rare weapons with a knack of their own
//! (`Knack::LateSting`...), the three pieces of clothing are `Wear`s that are never found anywhere
//! else (`Wear::NAMED`). Their words are in `words.rs` and their looks and sounds in the client.
//!
//! `to add a named item`: see AGENTS.md.

use crate::{
    Body, Gait, Place, Player,
    arms::{Arms, Attack, CHARGED, Gear, Knack, Rank, Seeds, Shape},
    balance,
    fight::{Everyone, Fighter, Side, Struck, Vitals, Wound},
    group::Fight,
    loot::{Gift, Luck},
    magic,
    mastery::Perk,
    risk::Rested,
    spell::Dodged,
    wear::{Piece, Wear},
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;

/// Late Sting: how long after a heavy attack it strikes again, and with what share of its strength.
pub const STINGS_AFTER: f32 = 1.0;
pub const STING: f32 = 1.0 / 3.0;
/// Half the width of what strikes again along a dash and along roots.
const DASHED: f32 = 1.0;
const ROOTED: f32 = 0.9;
/// Eggshell cloak: the share of health that shuts the shell, what a deadly blow leaves, how long
/// nothing hurts, and how much more stamina rolls cost under it.
pub const SHELL_AT: f32 = 0.25;
pub const SHELL_LEFT: f32 = 1.0;
pub const SHELL_LASTS: f32 = 2.0;
pub const SHELL_ROLLS: f32 = 1.5;
/// Lily boots: how much shorter a roll goes, and how fast one must move for a pad to hold.
pub const LILY_ROLL: f32 = 0.75;
pub const LILY_PACE: f32 = 2.0;
/// Lamp hat: how far it shows chests and hidden ways, and how much further off enemies notice.
pub const LAMP_SHOWS: f32 = 40.0;
pub const LAMP_SEEN: f32 = 1.5;
/// Ram's Fall: from how high a landing strikes at all, from how high it is a whole heavy attack, and
/// how far around.
pub const FALL_LEAST: f32 = 2.0;
pub const FALL_WHOLE: f32 = 12.0;
pub const FALL_REACH: f32 = 3.0;
/// Wandering Light: how long the light draws foes, what share of a heavy attack its burst is, and the
/// wait before the next one.
pub const LIGHT_LASTS: f32 = 2.0;
pub const LIGHT_BURSTS: f32 = 0.5;
pub const LIGHT_EVERY: f32 = 6.0;
/// Further than this in one tick is not walking: a waystone, a fall into the clouds, a temple's water.
const LEAPT: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Named {
    LateSting,
    LilyBoots,
    EggshellCloak,
    LampHat,
    RamsFall,
    WanderingLight,
}

/// Which great place gives what, by its short name.
const PLACES: [(&str, Named); 6] = [
    ("fort", Named::LateSting),
    ("temple", Named::LilyBoots),
    ("nest", Named::EggshellCloak),
    ("mine", Named::LampHat),
    ("bridge", Named::RamsFall),
    ("mushroom", Named::WanderingLight),
];

impl Named {
    pub const ALL: [Named; 6] = [Named::LateSting, Named::LilyBoots, Named::EggshellCloak, Named::LampHat, Named::RamsFall, Named::WanderingLight];

    pub fn of_place(short: &str) -> Option<Named> {
        PLACES.iter().find(|(place, _)| *place == short).map(|(_, named)| *named)
    }

    /// The knack of a named weapon.
    pub fn knack(self) -> Option<Knack> {
        match self {
            Named::LateSting => Some(Knack::LateSting),
            Named::RamsFall => Some(Knack::RamsFall),
            Named::WanderingLight => Some(Knack::Wandering),
            _ => None,
        }
    }

    /// The named piece of clothing.
    pub fn wear(self) -> Option<Wear> {
        match self {
            Named::LilyBoots => Some(Wear::LilyBoots),
            Named::EggshellCloak => Some(Wear::EggshellCloak),
            Named::LampHat => Some(Wear::LampHat),
            _ => None,
        }
    }

    pub fn of_knack(knack: Knack) -> Option<Named> {
        Named::ALL.into_iter().find(|named| named.knack() == Some(knack))
    }

    pub fn of_wear(wear: Wear) -> Option<Named> {
        Named::ALL.into_iter().find(|named| named.wear() == Some(wear))
    }

    /// Whether this hero has it: on, in hand, in the bag or kept by the heart-tree.
    pub fn had(self, arms: &Arms) -> bool {
        match (self.knack(), self.wear()) {
            (Some(knack), _) => arms.bag.iter().chain([&arms.gear]).any(|gear| gear.knack == Some(knack)),
            (_, Some(wear)) => arms.best(wear).is_some(),
            _ => false,
        }
    }

    /// Whether this thing is it.
    pub fn is(self, gift: &Gift) -> bool {
        match gift {
            Gift::Gear(gear) => gear.knack.is_some() && gear.knack == self.knack(),
            Gift::Wear(piece) => Some(piece.wear) == self.wear(),
            _ => false,
        }
    }

    /// What a place that gives it leaves a hero who does not have it. A weapon is of the kind in
    /// hand, rare, with three sockets, the power of the region and a temper like any other.
    pub(crate) fn gift(self, arms: &Arms, far: u32, luck: &mut Luck) -> Gift {
        match (self.knack(), self.wear()) {
            (Some(knack), _) => Gift::Gear(Gear { kind: arms.weapon(), rank: Rank::Rare, knack: Some(knack), ..luck.find(1.0, far) }),
            (_, Some(wear)) => Gift::Wear(Piece::plain(wear)),
            _ => unreachable!("a named item is a weapon or clothing"),
        }
    }

    /// Brings the named weapon of a hero up to this power, if that is more. Says nothing of clothes,
    /// whose gain never changes.
    pub(crate) fn raise(self, arms: &mut Arms, power: u32) {
        let Some(knack) = self.knack() else { return };
        for gear in arms.bag.iter_mut().chain([&mut arms.gear]).chain(arms.rested.iter_mut()) {
            if gear.knack == Some(knack) {
                gear.power = gear.power.max(power);
            }
        }
    }
}

/// What a named item does, for those who show it.
#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Chime {
    /// A Late Sting waits, from `at` to `to`.
    Waits,
    /// It strikes again.
    Stings,
    /// An eggshell shuts.
    Shell,
    /// A wandering light is left, and bursts.
    Lit,
    Burst,
    /// Ram's Fall lands, at this share of a whole heavy attack.
    Lands(f32),
}

/// It is a thing that lasts a moment, not a message: a message would take a place among the
/// entities of every world, and change the order of all fights.
#[derive(Component, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Chimed {
    #[entities]
    pub by: Entity,
    pub at: Vec3,
    pub to: Vec3,
    pub chime: Chime,
}

/// How long a chime stays to be heard, by a guest too.
const HEARD: f32 = 0.5;

/// Time left to a chime.
#[derive(Component)]
pub(crate) struct Fades(f32);

fn chime(commands: &mut Commands, by: Entity, at: Vec3, to: Vec3, chime: Chime) {
    commands.spawn((Chimed { by, at, to, chime }, Fades(HEARD)));
}

pub(crate) fn fade(mut commands: Commands, time: Res<Time>, mut chimes: Query<(Entity, &mut Fades)>) {
    for (entity, mut left) in &mut chimes {
        left.0 -= time.delta_secs();
        if left.0 <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

/// The second strike of a Late Sting, on its way.
#[derive(Component, Debug)]
pub struct Echo {
    by: Entity,
    from: Vec3,
    to: Vec3,
    radius: f32,
    damage: f32,
    left: f32,
    told: bool,
    height: Height,
}

/// Which of those under an echo it reaches, as the blow it follows did.
#[derive(Clone, Copy, Debug)]
enum Height {
    /// Those about as high as where the swing was made.
    Swing,
    /// Those as high as roots go.
    Roots,
    /// Those who stand on the ground it follows, up a slope as down it.
    Ground,
}

/// The light a perfect dodge leaves, which foes go for. It is a body that nothing can hurt.
#[derive(Component, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Wanderlight {
    #[entities]
    pub by: Entity,
    pub left: f32,
    damage: f32,
}

/// What a hero's named items keep in mind, which no guest needs.
#[derive(Component, Debug, Default)]
pub struct Kept {
    wait: f32,
    glided: bool,
    peak: f32,
    last: Vec3,
}

/// Called when a heavy attack of a Late Sting leaves: it will strike again where it struck.
pub(crate) fn leave(commands: &mut Commands, by: Entity, body: &Body, fighter: &Fighter, arms: &Arms, attack: Attack, dash: (Vec3, f32)) {
    if arms.gear.knack != Some(Knack::LateSting) {
        return;
    }
    let blow = attack.blow();
    let ahead = Vec3::new(body.forward().x, 0.0, body.forward().y);
    let far = arms.outfit.reaches();
    let (from, to, radius, charged, height) = match (attack, blow.shape) {
        (Attack::Dash, _) => (dash.0, dash.0 + ahead * dash.1, DASHED, 1.0 + fighter.charge, Height::Ground),
        (_, Shape::Roots { short, long, .. }) => {
            let length = far * (short + (long - short) * fighter.charge) * if arms.seeds.has(crate::arms::Seed::Gale) { crate::fight::CARRIES } else { 1.0 };
            (body.at, body.at + ahead * length, ROOTED, 1.0 + CHARGED * fighter.charge, Height::Roots)
        }
        // A riposte that sweeps all round strikes all round again.
        (Attack::Riposte, Shape::Arc { reach, .. }) if fighter.has(Perk::Whirl) => (body.at, body.at, reach * far, 1.0, Height::Swing),
        (_, Shape::Arc { reach, .. }) => (body.at, body.at + ahead * reach * far * 0.6, reach * far * 0.55, 1.0, Height::Swing),
        _ => return,
    };
    // `force` already holds what the weapon and the clothes add to this swing (`numbers::force`).
    let damage = blow.damage * arms.might() * fighter.force * fighter.marks.weak() * charged * STING;
    commands.spawn(Echo { by, from, to, radius, damage, left: STINGS_AFTER, told: false, height });
}

/// How far above or below a blow of a named item still reaches, as a swing does.
const LEVEL: f32 = 1.7;

#[cfg(test)]
impl Kept {
    /// As if a glide had brought the hero down to `from`.
    pub(crate) fn glided_to(&mut self, from: Vec3) {
        (self.glided, self.peak, self.last) = (true, from.y, from);
    }
}

/// How far a point is from the segment of an echo, seen from above.
fn off(from: Vec2, to: Vec2, p: Vec2) -> f32 {
    let along = to - from;
    let share = ((p - from).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(from + along * share)
}

/// Strikes what stands within reach, as a blow of `by` which sets off nothing but what `seeds` do.
/// Returns those it felled or hurt.
#[allow(clippy::too_many_arguments)]
fn smite(
    by: Entity,
    attack: Attack,
    seeds: Seeds,
    damage: f32,
    level: impl Fn(Vec3) -> bool,
    reaches: impl Fn(Vec3, f32) -> Option<Vec2>,
    everyone: &mut Everyone,
    gaits: &Query<&Gait>,
    news: &mut MessageWriter<Struck>,
    commands: &mut Commands,
) -> (Vec<Entity>, f32) {
    let (mut struck, mut healed) = (Vec::new(), 0.0);
    for (victim, mut body, _, mut fighter, mut vitals) in everyone.iter_mut() {
        let girth = gaits.get(victim).map_or(0.3, |gait| gait.radius);
        if !level(body.at) || !fighter.can_be_hurt_by(Side::Heroes, &body, &vitals) {
            continue;
        }
        let Some(towards) = reaches(body.at, girth) else { continue };
        let wound = Wound { by, attack, seeds, knack: None, damage, towards, girth, swing: None };
        let told = wound.land(victim, &mut body, &mut fighter, &mut vitals);
        news.write(told);
        healed += wound.heals(&told);
        if let Some(damage) = wound.blasts(&told) {
            commands.spawn(magic::Blast::new(by, Side::Heroes, seeds, body.at, damage));
        }
        struck.push(victim);
    }
    (struck, healed)
}

/// The second strikes of Late Stings.
pub(crate) fn echoes(
    mut commands: Commands,
    time: Res<Time>,
    mut echoes: Query<(Entity, &mut Echo)>,
    place: Res<Place>,
    mut everyone: Everyone,
    gaits: Query<&Gait>,
    mut news: MessageWriter<Struck>,
) {
    for (entity, mut echo) in &mut echoes {
        let (from, to, radius) = (echo.from, echo.to, echo.radius);
        if !echo.told {
            echo.told = true;
            chime(&mut commands, echo.by, from, to, Chime::Waits);
        }
        echo.left -= time.delta_secs();
        if echo.left > 0.0 {
            continue;
        }
        let way = (to - from).xz().normalize_or(Vec2::Y);
        let reaches = |at: Vec3, girth: f32| (off(from.xz(), to.xz(), at.xz()) < radius + girth).then_some(way);
        let height = echo.height;
        let level = |at: Vec3| match height {
            Height::Swing => (at.y - from.y).abs() <= LEVEL,
            Height::Roots => (at.y - from.y).abs() <= magic::ROOT_HEIGHT,
            Height::Ground => {
                let along = to.xz() - from.xz();
                let share = ((at.xz() - from.xz()).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
                let under = from.xz() + along * share;
                (at.y - place.0.floor(under.x, under.y, at.y)).abs() <= LEVEL
            }
        };
        smite(echo.by, Attack::Echo, Seeds::default(), echo.damage, level, reaches, &mut everyone, &gaits, &mut news, &mut commands);
        chime(&mut commands, echo.by, from, to, Chime::Stings);
        commands.entity(entity).despawn();
    }
}

/// Gives whoever takes up a named weapon what it keeps in mind. Nobody else gets it: a part added
/// to a hero changes the order they are taken in.
pub(crate) fn ready(mut commands: Commands, new: Query<(Entity, &Body, &Arms), (With<Player>, Without<Kept>)>) {
    for (hero, body, arms) in &new {
        if matches!(arms.gear.knack, Some(Knack::RamsFall | Knack::Wandering)) {
            commands.entity(hero).insert(Kept { peak: body.at.y, last: body.at, ..Kept::default() });
        }
    }
}

/// The wandering lights: left by a perfect dodge, they burst when their time is up.
pub(crate) fn lights(
    mut commands: Commands,
    time: Res<Time>,
    mut dodged: MessageReader<Dodged>,
    mut heroes: Query<(&mut Kept, &Arms, &Body), With<Player>>,
    mut lights: Query<(Entity, &mut Wanderlight, &Body), Without<Player>>,
) {
    let dt = time.delta_secs();
    for (mut kept, ..) in &mut heroes {
        kept.wait = (kept.wait - dt).max(0.0);
    }
    for (entity, mut light, body) in &mut lights {
        light.left -= dt;
        if light.left > 0.0 {
            continue;
        }
        commands.spawn(magic::Blast::new(light.by, Side::Heroes, Seeds::default(), body.at, light.damage));
        chime(&mut commands, light.by, body.at, body.at, Chime::Burst);
        commands.entity(entity).despawn();
    }
    for dodge in dodged.read() {
        let Ok((mut kept, arms, body)) = heroes.get_mut(dodge.by) else { continue };
        if arms.gear.knack != Some(Knack::Wandering) || kept.wait > 0.0 {
            continue;
        }
        kept.wait = LIGHT_EVERY;
        let at = body.at;
        let damage = arms.weapon().attack(true, 0, false).blow().damage * arms.might() * LIGHT_BURSTS;
        let mut fighter = Fighter::new(Side::Heroes).untouchable();
        fighter.decoy = true;
        commands.spawn((
            Wanderlight { by: dodge.by, left: LIGHT_LASTS, damage },
            Body::new(at),
            Gait { walk: 0.0, run: 0.0, turn: 0.0, radius: 0.0 },
            fighter,
            Vitals::decoy(1.0, at),
        ));
        chime(&mut commands, dodge.by, at, at, Chime::Lit);
    }
}

/// Ram's Fall: a landing from a glide strikes all around.
#[allow(clippy::too_many_arguments)]
pub(crate) fn falls(
    mut commands: Commands,
    mut heroes: Query<(Entity, &mut Kept), With<Player>>,
    arms: Query<&Arms>,
    fights: Query<&Fight>,
    mut everyone: Everyone,
    gaits: Query<&Gait>,
    mut news: MessageWriter<Struck>,
) {
    for (hero, mut kept) in &mut heroes {
        let Ok((_, body, _, fighter, vitals)) = everyone.get(hero) else { continue };
        let (at, gliding, grounded, climbs) = (body.at, body.gliding, body.grounded, body.climbing.is_some() || body.mantle > 0.0);
        let force = fighter.force * fighter.marks.weak();
        let gone = vitals.is_down() || vitals.arriving > 0.0;
        let leapt = at.distance(kept.last) > LEAPT;
        kept.last = at;
        if leapt || gone || climbs {
            (kept.glided, kept.peak) = (false, at.y);
            continue;
        }
        kept.glided |= gliding;
        if !grounded {
            kept.peak = kept.peak.max(at.y);
            continue;
        }
        let height = kept.peak - at.y;
        let glided = std::mem::take(&mut kept.glided);
        kept.peak = at.y;
        let Ok(arms) = arms.get(hero) else { continue };
        if !glided || height < FALL_LEAST || arms.gear.knack != Some(Knack::RamsFall) {
            continue;
        }
        let share = (height / FALL_WHOLE).min(1.0);
        let heavy = arms.weapon().attack(true, 0, false).blow();
        let damage = heavy.damage * arms.might() * force * share;
        let reaches = |there: Vec3, girth: f32| {
            let gap = there.xz() - at.xz();
            (gap.length() < FALL_REACH + girth).then_some(gap.normalize_or(Vec2::Y))
        };
        let (struck, healed) = smite(hero, Attack::Landing, arms.seeds, damage, |there: Vec3| (there.y - at.y).abs() <= LEVEL, reaches, &mut everyone, &gaits, &mut news, &mut commands);
        for foe in struck {
            if let Ok((_, _, _, mut fighter, _)) = everyone.get_mut(foe)
                && (fighter.tough || fighter.guard.shield)
                && !fighter.waking()
            {
                fighter.balance.add(balance::HEAVY * share / fights.get(foe).map_or(1.0, Fight::bar));
            }
        }
        if let Ok((.., mut vitals)) = everyone.get_mut(hero) {
            vitals.win_back(healed);
        }
        chime(&mut commands, hero, at, at, Chime::Lands(share));
    }
}

/// The eggshell cloak: nothing hurts while the shell is shut, and it shuts once for each rest.
pub(crate) fn shells(
    mut commands: Commands,
    mut rested: MessageReader<Rested>,
    mut heroes: Query<(Entity, &Body, &mut Arms, &mut Fighter, &mut Vitals), With<Player>>,
) {
    for rest in rested.read() {
        if let Ok((_, _, mut arms, ..)) = heroes.get_mut(rest.who)
            && arms.cracked
        {
            arms.cracked = false;
        }
    }
    for (hero, body, mut arms, mut fighter, mut vitals) in &mut heroes {
        if fighter.boons.shelled <= 0.0 {
            continue;
        }
        if !arms.cracked {
            arms.cracked = true;
            chime(&mut commands, hero, body.at, body.at, Chime::Shell);
        }
        // Whatever reached them by another way than a blow is undone.
        fighter.boons.shell_floor = fighter.boons.shell_floor.max(vitals.health);
        if vitals.health < fighter.boons.shell_floor {
            vitals.health = fighter.boons.shell_floor;
        }
    }
}

#[cfg(test)]
#[path = "named_tests.rs"]
mod tests;
