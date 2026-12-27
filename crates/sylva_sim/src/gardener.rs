//! The Gardener, who keeps the First Tree and wants a garden where nothing changes. It fights in
//! three phases, one for each of the three seeds planted most, with hostile and announced versions
//! of their spells. Its own garden can be turned against it: whatever catches it leaves it open.
//! Its own weapon is a pair of great shears, with three blows of different timing.

use crate::{
    Body, Gait, Intent, Place, Player,
    arms::{Arms, Attack, Seed, Seeds, Weapon},
    balance::{Balance, REACTION},
    fight::{Fighter, Side, Struck, Vitals, Wound},
    foe::Foe,
    forest::Turned,
    region::Regions,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;
use std::f32::consts::{PI, TAU};
use sylva_worldgen::{
    Dweller, RegionId,
    first_tree::{ARENA, ARENA_AT, ground_at},
    noise::hash,
};

/// Health for one hero, and what each further one adds. More heroes also mean more spells.
pub const HEALTH: f32 = 3300.0;
pub const PER_HERO: f32 = 2000.0;
/// A hero this close to the middle of the arena wakes it. With nobody left in the arena it starts
/// over, after this long.
pub const WAKES: f32 = 16.0;
const FORGETS: f32 = 2.0;
/// The quiet between two phases, while the arena changes. Nothing can be hurt.
pub const PAUSE: f32 = 4.5;
/// Seconds between two spells, in each phase, for one hero. Each further hero takes a share off.
const EVERY: [f32; 3] = [7.0, 6.0, 5.2];
const HASTE: f32 = 0.12;
/// Seconds between two blows of the shears, at least and how much more at most.
const REST: (f32, f32) = (0.8, 0.9);
/// From how close it cuts, and from how far it leaps.
const CUTS: f32 = 3.4;
const FELLS: (f32, f32) = (4.0, 8.5);
const FELL_REST: f32 = 6.0;
/// How long it stands open once its own garden caught it.
pub const STAGGER: f32 = 2.6;

/// Frost: a ring that closes. How wide, how long it warns, what it hurts and how long it holds.
/// One that caught nobody stays as a block of ice.
pub const PRISON: f32 = 2.6;
const PRISON_WARNS: f32 = 1.2;
const PRISON_HURTS: f32 = 18.0;
const PRISON_HOLDS: f32 = 1.1;
pub const BLOCK: f32 = 1.0;
const BLOCK_LASTS: f32 = 7.0;
/// Thorn: half the length of a wall of brambles, how close one touches it, its warning and life.
pub const WALL: f32 = 4.5;
pub const THICK: f32 = 0.8;
const WALL_WARNS: f32 = 0.95;
const WALL_LASTS: f32 = 5.0;
const WALL_HURTS: f32 = 10.0;
/// Bloom: a lotus that drinks. Health it takes each second and gives to the Gardener.
pub const LOTUS: f32 = 2.6;
const LOTUS_WARNS: f32 = 1.1;
const LOTUS_LASTS: f32 = 5.5;
const LOTUS_DRINKS: f32 = 9.0;
/// Ember: fire that falls. It hurts the Gardener too, and much more.
pub const FIRE: f32 = 3.0;
const FIRE_WARNS: f32 = 1.3;
const FIRE_HURTS: f32 = 26.0;
/// Gale: a whirl that crosses the arena. A push of the staff turns it back.
pub const WHIRL: f32 = 1.6;
const WHIRL_WARNS: f32 = 0.9;
const WHIRL_LASTS: f32 = 4.0;
const WHIRL_SPEED: f32 = 5.0;
const WHIRL_HURTS: f32 = 14.0;
/// What each way of turning the garden against it takes from it.
pub const SHATTERS: f32 = 140.0;
pub const SCORCHES: f32 = 120.0;
pub const TANGLES: f32 = 90.0;
pub const WILTS: f32 = 120.0;
pub const SLAMS: f32 = 110.0;
/// A block of ice shatters on a Gardener this close to it.
const SPLINTERS: f32 = 8.0;

/// The three seeds of the fight: the most planted first, ties to the most recent. With fewer than
/// three kinds planted, those found fill in, then they come again.
pub fn phases(regions: &Regions, found: Seeds, first: RegionId) -> [Seed; 3] {
    let order: Vec<Seed> = regions.in_order().filter(|(id, _)| *id != first).map(|(_, seed)| seed).collect();
    let mut planted: Vec<(Seed, usize, usize)> = Seed::ALL
        .into_iter()
        .filter_map(|seed| Some((seed, order.iter().filter(|other| **other == seed).count(), order.iter().rposition(|other| *other == seed)?)))
        .collect();
    planted.sort_by(|a, b| (b.1, b.2).cmp(&(a.1, a.2)));
    let mut seeds: Vec<Seed> = planted.into_iter().map(|(seed, ..)| seed).collect();
    let more: Vec<Seed> = Seed::ALL.into_iter().filter(|seed| found.has(*seed) && !seeds.contains(seed)).collect();
    seeds.extend(more);
    if seeds.is_empty() {
        seeds = vec![Seed::Frost, Seed::Ember, Seed::Gale];
    }
    std::array::from_fn(|i| seeds[i % seeds.len()])
}

#[derive(Component, Debug)]
pub struct Gardener {
    /// 0, 1 or 2.
    pub phase: usize,
    pub seeds: [Seed; 3],
    /// Seconds left of the quiet between two phases.
    pub pause: f32,
    /// How much longer it stands open, for the client.
    pub caught: f32,
    spell: f32,
    rest: f32,
    fell: f32,
    casts: i32,
    heroes: usize,
}

impl Gardener {
    pub fn seed(&self) -> Seed {
        self.seeds[self.phase]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HexKind {
    Prison,
    Ice,
    Wall,
    Lotus,
    Fire,
    Whirl,
}

impl HexKind {
    pub fn seed(self) -> Seed {
        match self {
            HexKind::Prison | HexKind::Ice => Seed::Frost,
            HexKind::Wall => Seed::Thorn,
            HexKind::Lotus => Seed::Bloom,
            HexKind::Fire => Seed::Ember,
            HexKind::Whirl => Seed::Gale,
        }
    }
}

/// A spell of the Gardener in the arena. It is told on the ground for `warns` seconds, then lives
/// for `lasts` more.
#[derive(Component, Debug)]
pub struct Hex {
    pub kind: HexKind,
    pub by: Entity,
    pub at: Vec3,
    /// Which way a wall runs, or a whirl goes.
    pub way: Vec2,
    pub age: f32,
    pub warns: f32,
    pub lasts: f32,
    /// Those it already caught.
    struck: Vec<Entity>,
    /// What a lotus gave the Gardener.
    fed: f32,
}

impl Hex {
    pub fn new(kind: HexKind, by: Entity, at: Vec3, way: Vec2) -> Self {
        let (warns, lasts) = match kind {
            HexKind::Prison => (PRISON_WARNS, 0.4),
            HexKind::Ice => (0.0, BLOCK_LASTS),
            HexKind::Wall => (WALL_WARNS, WALL_LASTS),
            HexKind::Lotus => (LOTUS_WARNS, LOTUS_LASTS),
            HexKind::Fire => (FIRE_WARNS, 0.4),
            HexKind::Whirl => (WHIRL_WARNS, WHIRL_LASTS),
        };
        Self { kind, by, at, way, age: 0.0, warns, lasts, struck: Vec::new(), fed: 0.0 }
    }

    /// How far it reaches from its middle, or from its line.
    pub fn radius(&self) -> f32 {
        match self.kind {
            HexKind::Prison => PRISON,
            HexKind::Ice => BLOCK,
            HexKind::Wall => THICK,
            HexKind::Lotus => LOTUS,
            HexKind::Fire => FIRE,
            HexKind::Whirl => WHIRL,
        }
    }

    /// Still being told: nothing has happened yet.
    pub fn warning(&self) -> bool {
        self.age < self.warns
    }

    /// How far a point is from the middle, or from the line of a wall.
    pub fn off(&self, p: Vec2) -> f32 {
        let gap = p - self.at.xz();
        if self.kind == HexKind::Wall { (gap - self.way * gap.dot(self.way).clamp(-WALL, WALL)).length() } else { gap.length() }
    }
}

/// Where the arena is, and whether a point is in it.
fn middle(place: &Place) -> Vec2 {
    place.0.terrain.last().at(ARENA_AT, 0.0)
}

/// Wakes it, starts it over, chooses what it does, and leads its phases.
#[allow(clippy::too_many_arguments)]
pub fn tend(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    regions: Res<Regions>,
    heroes: Query<(&Body, &Vitals, &Arms), With<Player>>,
    mut keepers: Query<(Entity, &mut Gardener, &mut Intent, &mut Body, &mut Fighter, &mut Vitals), Without<Player>>,
    hexes: Query<Entity, With<Hex>>,
    mut alone: Local<f32>,
    mut news: MessageWriter<Turned>,
) {
    let dt = time.delta_secs();
    let land = place.0.terrain;
    let first = land.first_tree();
    let centre = middle(&place);
    let present: Vec<Vec3> = heroes.iter().filter(|(body, vitals, _)| !vitals.is_down() && body.at.xz().distance(centre) < ARENA + 3.0).map(|(body, ..)| body.at).collect();
    *alone = if present.is_empty() { *alone + dt } else { 0.0 };

    if keepers.is_empty() {
        let near = present.iter().any(|at| at.xz().distance(centre) < WAKES);
        if near && !regions.tamed.contains(&first) && crate::ending::progress(&regions, first).open() {
            let count = heroes.iter().count().max(1);
            let found = heroes.iter().fold(Seeds::default(), |mut all, (.., arms)| {
                Seed::ALL.into_iter().filter(|seed| arms.found.has(*seed) && !all.has(*seed)).collect::<Vec<_>>().into_iter().for_each(|seed| all.toggle(seed));
                all
            });
            let at = ground_at(&land, land.last().at(ARENA_AT - 9.0, 0.0));
            let axis = land.last().axis;
            commands.spawn(gardener(at, (-axis.x).atan2(-axis.y), count, phases(&regions, found, first)));
        }
        return;
    }

    for (me, mut keeper, mut intent, body, mut fighter, mut vitals) in &mut keepers {
        if vitals.is_down() {
            vitals.never_returns();
            hexes.iter().for_each(|hex| commands.entity(hex).despawn());
            keeper.pause = 0.0;
            continue;
        }
        if *alone > FORGETS {
            commands.entity(me).despawn();
            hexes.iter().for_each(|hex| commands.entity(hex).despawn());
            continue;
        }
        keeper.caught = (keeper.caught - dt).max(0.0);
        // Down to the floor of a phase: all is still, and the next seed takes the arena.
        if keeper.pause == 0.0 && keeper.phase < 2 && vitals.health <= vitals.floor + 0.5 {
            keeper.phase += 1;
            keeper.pause = PAUSE;
            // Said as for any guardian that changes.
            news.write(Turned { boss: me, kind: Dweller::Gardener, at: body.at });
            keeper.spell = 2.5;
            vitals.floor = vitals.health_most * (2 - keeper.phase) as f32 / 3.0;
            vitals.arriving = PAUSE;
            hexes.iter().for_each(|hex| commands.entity(hex).despawn());
            keeper.caught = 0.0;
            // It stands up for the change, whatever it was doing.
            fighter.balance = Balance::default();
            fighter.flinch = 0.0;
        }
        keeper.pause = (keeper.pause - dt).max(0.0);
        intent.walk = Vec2::ZERO;
        intent.run = false;
        intent.face = None;
        if keeper.pause > 0.0 || fighter.flinch > 0.0 {
            continue;
        }
        let here = body.at.xz();
        let Some(prey) = present.iter().map(|at| at.xz()).min_by(|a, b| a.distance(here).total_cmp(&b.distance(here))) else { continue };
        let gap = prey - here;
        let (far, ahead) = (gap.length(), gap.normalize_or_zero());
        intent.face = Some(ahead);
        keeper.spell = (keeper.spell - dt).max(0.0);
        keeper.rest = (keeper.rest - dt).max(0.0);
        keeper.fell = (keeper.fell - dt).max(0.0);
        if fighter.swing.is_some() {
            continue;
        }
        let casts = keeper.casts;
        let dice = |salt: i32| hash(casts, salt, land.seed + 920);
        if keeper.spell == 0.0 {
            // The gesture, then the ground tells where.
            (intent.attack, intent.art) = (true, Some(Attack::Tend));
            keeper.spell = EVERY[keeper.phase] / (1.0 + HASTE * (keeper.heroes - 1) as f32);
            keeper.casts += 1;
            keeper.rest = keeper.rest.max(0.9);
            cast(&mut commands, &place, me, keeper.seed(), here, &present, keeper.casts);
            continue;
        }
        let blow = if keeper.rest > 0.0 {
            None
        } else if far < CUTS {
            Some(if dice(1) < 0.55 { Attack::Snip } else { Attack::Sweep })
        } else if (FELLS.0..FELLS.1).contains(&far) && keeper.fell == 0.0 {
            keeper.fell = FELL_REST;
            Some(Attack::Cleave)
        } else {
            None
        };
        if let Some(attack) = blow {
            (intent.attack, intent.art) = (true, Some(attack));
            keeper.casts += 1;
            keeper.rest = REST.0 + REST.1 * dice(2) + attack.blow().windup + attack.blow().recover;
        } else if far > CUTS - 0.6 {
            // Unhurried, but never far behind.
            let mut way = ahead;
            if here.distance(centre) > ARENA - 2.5 && ahead.dot(centre - here) < 0.0 {
                way = (centre - here).normalize_or_zero();
            }
            intent.walk = way;
            intent.run = far > 9.0;
        }
    }
}

/// The spell of one seed, a little different for each hero.
fn cast(commands: &mut Commands, place: &Place, by: Entity, seed: Seed, from: Vec2, heroes: &[Vec3], casts: i32) {
    let land = place.0.terrain;
    let centre = middle(place);
    let mut put = |kind, at: Vec2, way: Vec2| {
        let at = centre + (at - centre).clamp_length_max(ARENA - 1.0);
        commands.spawn(Hex::new(kind, by, ground_at(&land, at), way));
    };
    for (i, hero) in heroes.iter().enumerate() {
        let prey = hero.xz();
        let towards = (prey - from).normalize_or(Vec2::Y);
        let turn = |salt: i32| Vec2::from_angle(hash(casts * 7 + i as i32, salt, land.seed + 921) * TAU);
        match seed {
            Seed::Frost => {
                put(HexKind::Prison, prey, Vec2::X);
                put(HexKind::Prison, prey + turn(1) * (PRISON * 2.1), Vec2::X);
            }
            // Across the way between them, and another behind.
            Seed::Thorn => {
                put(HexKind::Wall, from.lerp(prey, 0.55), towards.perp());
                put(HexKind::Wall, prey + towards * 3.0, towards.perp());
            }
            Seed::Bloom => {
                put(HexKind::Lotus, prey, Vec2::X);
                put(HexKind::Lotus, from + turn(2) * 2.5, Vec2::X);
            }
            Seed::Ember => {
                put(HexKind::Fire, prey, Vec2::X);
                put(HexKind::Fire, prey + turn(3) * 4.5, Vec2::X);
                put(HexKind::Fire, from + turn(4) * 3.0, Vec2::X);
            }
            Seed::Gale => {
                for spread in [-0.45, 0.45] {
                    let way = Vec2::from_angle(spread).rotate(towards);
                    put(HexKind::Whirl, from + way * 2.0, way);
                }
            }
        }
    }
}

/// A new Gardener for so many heroes.
pub fn gardener(at: Vec3, yaw: f32, heroes: usize, seeds: [Seed; 3]) -> impl Bundle {
    let health = HEALTH + PER_HERO * heroes.saturating_sub(1) as f32;
    let mut vitals = Vitals::foe(at, health, f32::INFINITY);
    vitals.floor = health * 2.0 / 3.0;
    (
        Foe(Dweller::Gardener),
        Gardener { phase: 0, seeds, pause: 0.0, caught: 0.0, spell: 4.0, rest: 1.5, fell: 3.0, casts: 0, heroes: heroes.max(1) },
        Body { yaw, ..Body::new(at) },
        Gait { walk: 2.9, run: 5.0, turn: 5.0, radius: 0.75 },
        Arms::new(Weapon::Claws),
        Fighter::new(Side::Foes).tough(true),
        vitals,
    )
}

fn only(seed: Seed) -> Seeds {
    let mut seeds = Seeds::default();
    seeds.toggle(seed);
    seeds
}

/// Whether the weapon of this hero sweeps over a point right now with a heavy attack: the roots of
/// the staff run far, the dash of the daggers goes through.
fn heavy_over(body: &Body, fighter: &Fighter, at: Vec2, radius: f32) -> bool {
    let Some(attack) = fighter.swing.filter(|attack| matches!(attack, Attack::Roots | Attack::Dash) && fighter.striking()) else { return false };
    let gap = at - body.at.xz();
    let (ahead, aside) = (gap.dot(body.forward()), gap.perp_dot(body.forward()).abs());
    let reach = if attack == Attack::Roots { 9.5 } else { 5.0 };
    (-1.5..reach + radius).contains(&ahead) && aside < radius + 1.2
}

/// What the garden does to whom it catches, the Gardener included.
#[allow(clippy::too_many_arguments)]
pub fn hexes(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    mut hexes: Query<(Entity, &mut Hex)>,
    mut everyone: Query<(Entity, &mut Body, &mut Fighter, &mut Vitals, &Gait, Option<&mut Gardener>)>,
    mut news: MessageWriter<Struck>,
) {
    let dt = time.delta_secs();
    let land = place.0.terrain;
    let centre = middle(&place);
    for (entity, mut hex) in &mut hexes {
        let fresh = hex.age < hex.warns && hex.age + dt >= hex.warns || hex.age == 0.0 && hex.warns == 0.0;
        hex.age += dt;
        if hex.warning() {
            continue;
        }
        let live = hex.age - hex.warns;
        if hex.kind == HexKind::Whirl {
            let step = hex.way * WHIRL_SPEED * dt;
            let next = hex.at.xz() + step;
            if next.distance(centre) < ARENA {
                hex.at = ground_at(&land, next);
            }
        }
        // What the heroes do to it.
        let mut burst = None;
        for (who, body, fighter, vitals, ..) in &everyone {
            if fighter.side != Side::Heroes || vitals.is_down() {
                continue;
            }
            match hex.kind {
                HexKind::Ice | HexKind::Lotus if heavy_over(body, fighter, hex.at.xz(), hex.radius()) => burst = Some(who),
                // Sent back, like a shot.
                HexKind::Whirl if fighter.swing == Some(Attack::Push) && fighter.striking() && body.at.xz().distance(hex.at.xz()) < 2.4 + WHIRL => {
                    let home = everyone.iter().find_map(|(other, body, .., keeper)| (other == hex.by && keeper.is_some()).then_some(body.at.xz()));
                    if let Some(home) = home {
                        hex.way = (home - hex.at.xz()).normalize_or(-hex.way);
                        hex.age = hex.warns + 0.6;
                        burst = None;
                    }
                }
                _ => {}
            }
        }
        // Those it catches.
        let strikes = match hex.kind {
            HexKind::Prison | HexKind::Fire => fresh,
            HexKind::Wall | HexKind::Whirl => true,
            HexKind::Lotus | HexKind::Ice => false,
        };
        let (mut caught, mut drunk) = (false, 0.0);
        for (victim, mut body, mut fighter, mut vitals, gait, keeper) in &mut everyone {
            let reach = hex.radius() + gait.radius * 0.5;
            let inside = hex.off(body.at.xz()) < reach && (body.at.y - hex.at.y).abs() < 2.5 && !vitals.is_down() && vitals.arriving == 0.0;
            if fighter.side == Side::Heroes {
                if !inside {
                    continue;
                }
                let once = hex.struck.contains(&victim);
                if hex.kind == HexKind::Lotus {
                    if !fighter.can_be_hurt_by(Side::Foes, &body, &vitals) {
                        continue;
                    }
                    let taken = (LOTUS_DRINKS * dt).min(vitals.health);
                    vitals.health -= taken;
                    vitals.calm = 0.0;
                    drunk += taken;
                    continue;
                }
                if !strikes || once {
                    continue;
                }
                if !fighter.can_be_hurt_by(Side::Foes, &body, &vitals) {
                    fighter.slips(hex.by, Side::Foes, &body, &vitals, true);
                    continue;
                }
                let damage = match hex.kind {
                    HexKind::Prison => PRISON_HURTS,
                    HexKind::Fire => FIRE_HURTS,
                    HexKind::Wall => WALL_HURTS,
                    _ => WHIRL_HURTS,
                };
                let away = (body.at.xz() - hex.at.xz()).normalize_or(-body.forward());
                let towards = if hex.kind == HexKind::Whirl { hex.way } else { away };
                let wound = Wound { by: hex.by, attack: Attack::Hex, seeds: only(hex.kind.seed()), knack: None, damage, towards, girth: gait.radius, swing: None };
                news.write(wound.land(victim, &mut body, &mut fighter, &mut vitals));
                if hex.kind == HexKind::Prison {
                    fighter.held = PRISON_HOLDS;
                    fighter.swing = None;
                    body.shove = Vec2::ZERO;
                }
                hex.struck.push(victim);
                caught = true;
                continue;
            }
            // The Gardener in its own garden.
            let Some(mut keeper) = keeper else { continue };
            if !inside || hex.struck.contains(&victim) {
                continue;
            }
            let (damage, seed) = match hex.kind {
                HexKind::Fire if fresh => (SCORCHES, Seed::Ember),
                // Its own wall only tangles it once it stands, and a whirl only on its way back or across.
                HexKind::Wall if live > 0.3 => (TANGLES, Seed::Thorn),
                HexKind::Whirl if live > 0.9 => (SLAMS, Seed::Gale),
                _ => continue,
            };
            hex.struck.push(victim);
            catch(victim, hex.by, damage, seed, &mut body, &mut fighter, &mut vitals, &mut keeper, &mut news);
        }
        if drunk > 0.0 {
            hex.fed += drunk;
            if let Ok((.., mut vitals, _, _)) = everyone.get_mut(hex.by) {
                vitals.heal(drunk);
            }
        }
        // Shattered ice and cut lotuses reach the Gardener.
        if let Some(by) = burst {
            let damage = if hex.kind == HexKind::Ice { SHATTERS } else { WILTS.max(hex.fed) };
            let reach = if hex.kind == HexKind::Ice { SPLINTERS } else { LOTUS + 2.0 };
            if let Ok((_, mut body, mut fighter, mut vitals, _, Some(mut keeper))) = everyone.get_mut(hex.by)
                && body.at.xz().distance(hex.at.xz()) < reach
                && vitals.arriving == 0.0
            {
                catch(hex.by, by, damage, hex.kind.seed(), &mut body, &mut fighter, &mut vitals, &mut keeper, &mut news);
            }
            commands.entity(entity).despawn();
            continue;
        }
        // A prison that caught nobody stays as ice.
        if hex.kind == HexKind::Prison && fresh && !caught {
            commands.spawn(Hex::new(HexKind::Ice, hex.by, hex.at, hex.way));
            commands.entity(entity).despawn();
            continue;
        }
        if live >= hex.lasts {
            commands.entity(entity).despawn();
        }
    }
}

/// The garden turns on its keeper: it is hurt and stands open.
#[allow(clippy::too_many_arguments)]
fn catch(victim: Entity, by: Entity, damage: f32, seed: Seed, body: &mut Body, fighter: &mut Fighter, vitals: &mut Vitals, keeper: &mut Gardener, news: &mut MessageWriter<Struck>) {
    // As a reaction would: it counts towards bringing it to its knees.
    let damage = fighter.marks.suffer(by, damage) * fighter.balance.hurts();
    vitals.health = (vitals.health - damage).max(vitals.floor);
    fighter.balance.add(REACTION);
    vitals.calm = 0.0;
    fighter.flinch = STAGGER;
    fighter.swing = None;
    fighter.marks.open = STAGGER;
    keeper.caught = STAGGER;
    body.freeze = 0.08;
    news.write(Struck { by, victim, at: body.at + Vec3::Y * 2.0, towards: Vec2::from_angle(body.yaw - PI / 2.0), attack: Attack::Spell, seeds: only(seed), deadly: vitals.is_down(), behind: false });
}
