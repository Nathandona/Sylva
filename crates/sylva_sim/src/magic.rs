//! What leaves the staff and lives on its own: seeds of light, and roots in the ground.

use crate::{
    mastery::Perk,
    Body, Gait, Place,
    arms::{Arms, Attack, CHARGED, Knack, Seed, Seeds, Shape},
    fight::{CARRIES, Everyone, Fighter, Side, Struck, Wound},
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;
use std::f32::consts::TAU;

/// How sharply a shot follows its target, in radians per second.
const FOLLOWS: f32 = 3.5;
const ROOT_WIDTH: f32 = 0.7;
/// How far above or below where they left the roots still reach.
pub(crate) const ROOT_HEIGHT: f32 = 2.5;
/// Seconds during which roots hurt as they come out.
const WAVE: f32 = 0.22;
/// How long roots stay out, and how long they stay in bloom.
const ROOTS_LAST: f32 = 1.4;
const BLOOM_LASTS: f32 = 5.0;
const BLOOM_HEALS: f32 = 5.0;
/// Angle between the three parts of what a thorn seed splits, and the share of the blow each keeps.
const SPLIT: f32 = 0.3;
const SPLIT_SHARE: f32 = 0.45;
const QUAKE_LINES: usize = 8;
/// Where the gusts of a roar go.
const ROAR: [f32; 5] = [-0.96, -0.48, 0.0, 0.48, 0.96];
/// And the coals of a whirl.
const COALS: [f32; 3] = [-0.35, 0.0, 0.35];
/// How many enemies a shot with a gale seed goes through, and what it keeps of its strength each time.
const THROUGH: usize = 3;
const KEEPS: f32 = 0.75;

#[derive(Component, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Shot {
    #[entities]
    by: Entity,
    pub side: Side,
    pub attack: Attack,
    pub seeds: Seeds,
    knack: Option<Knack>,
    damage: f32,
    pub at: Vec3,
    pub before: Vec3,
    pub way: Vec3,
    #[serde(skip)]
    target: Option<Entity>,
    left: f32,
    #[serde(skip)]
    struck: Vec<Entity>,
    /// The number of the attack, if it is the weapon itself.
    swing: Option<u32>,
    /// How much faster than its attack it flies.
    haste: f32,
    returned: bool,
}

/// How much faster a shot flies once sent back, and how much harder it hits.
const RETURNS: f32 = 1.8;
const RETURN_HURTS: f32 = 1.5;

impl Shot {
    pub(crate) fn by(&self) -> Entity {
        self.by
    }

    /// Changes side, and goes home to whoever let it go.
    pub(crate) fn send_back(&mut self, by: Entity, side: Side, home: Vec3) {
        self.target = Some(self.by);
        (self.by, self.side) = (by, side);
        self.way = (home - self.at).normalize_or(-self.way);
        self.damage *= RETURN_HURTS;
        self.haste = RETURNS;
        // Far enough to get there, however far it came.
        self.left = self.at.distance(home) + 8.0;
        self.swing = None;
        self.returned = true;
        self.struck.clear();
    }
}

/// A line of roots that opens in the ground, from its caster outwards.
#[derive(Component, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Roots {
    #[entities]
    by: Entity,
    pub side: Side,
    pub attack: Attack,
    pub seeds: Seeds,
    knack: Option<Knack>,
    damage: f32,
    speed: f32,
    charge: f32,
    swing: Option<u32>,
    pub from: Vec3,
    pub way: Vec2,
    pub length: f32,
    pub reached: f32,
    pub age: f32,
    #[serde(skip)]
    struck: Vec<Entity>,
}

impl Roots {
    pub fn lasts(&self) -> f32 {
        if self.seeds.has(Seed::Bloom) { BLOOM_LASTS } else { ROOTS_LAST }
    }
}

/// A shot that ended without touching anyone.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Fizzled {
    pub at: Vec3,
    pub side: Side,
    pub seeds: Seeds,
}

/// Lets go of what `attack` makes. `charge` goes from 0 to 1.
pub fn cast(commands: &mut Commands, by: Entity, body: &Body, fighter: &Fighter, arms: &Arms, attack: Attack) {
    let blow = attack.blow();
    let (seeds, knack) = (arms.seeds, arms.gear.knack);
    let (angles, share): (&[f32], f32) =
        if seeds.has(Seed::Thorn) { (&[-SPLIT, 0.0, SPLIT], SPLIT_SHARE) } else { (&[0.0], 1.0) };
    // The elder wakes the ground all around, with gaps to stand in.
    let share = share * if seeds.has(Seed::Thorn) { seeds.depth(Seed::Thorn) } else { 1.0 };
    let around: Vec<f32> = (0..QUAKE_LINES).map(|i| (i as f32 - 0.5) * TAU / QUAKE_LINES as f32).collect();
    let (angles, share) = match attack {
        Attack::Quake | Attack::Upheaval => (&around[..], 1.0),
        Attack::Roar | Attack::Shards | Attack::Scales => (&ROAR[..], 1.0),
        Attack::Coals => (&COALS[..], 1.0),
        _ => (angles, share),
    };
    // Foes do not guide their shots, so stepping aside is enough.
    let target = fighter.target.filter(|_| fighter.side == Side::Heroes);
    let forward = body.forward();
    let far = arms.outfit.reaches();
    for angle in angles {
        let way = Vec2::from_angle(*angle).rotate(forward);
        match blow.shape {
            Shape::Arc { .. } => {}
            Shape::Shot { range, .. } => {
                let at = body.at + Vec3::new(forward.x, 0.0, forward.y) * 1.1 + Vec3::Y * if matches!(attack, Attack::Spit | Attack::Twin | Attack::Respit | Attack::Gust | Attack::Roar | Attack::WindCut | Attack::Coals | Attack::Shards | Attack::Scales) { 0.9 } else { 1.5 };
                commands.spawn(Shot {
                    by,
                    side: fighter.side,
                    attack,
                    seeds,
                    knack,
                    damage: blow.damage * share * arms.might() * fighter.force * fighter.marks.weak(),
                    at,
                    before: at,
                    way: Vec3::new(way.x, 0.0, way.y),
                    target,
                    left: range * far,
                    struck: Vec::new(),
                    // The blade of wind comes with a cut that drew its own.
                    swing: (attack != Attack::WindCut).then_some(fighter.swings),
                    haste: 1.0,
                    returned: false,
                });
            }
            Shape::Roots { short, long, speed } => {
                commands.spawn(Roots {
                    by,
                    side: fighter.side,
                    attack,
                    speed,
                    seeds,
                    knack,
                    damage: blow.damage * arms.might() * fighter.force * fighter.marks.weak() * (1.0 + (CHARGED * fighter.charge)) * share,
                    charge: fighter.charge,
                    swing: Some(fighter.swings),
                    from: body.at,
                    way,
                    length: far * (short + (long - short) * fighter.charge) * if seeds.has(Seed::Gale) { CARRIES } else { 1.0 },
                    reached: 0.4,
                    age: 0.0,
                    struck: Vec::new(),
                });
            }
        }
    }
}

/// Ice that a frozen dash leaves in the ground behind it. It holds whoever was crossed.
pub fn freeze_path(commands: &mut Commands, by: Entity, side: Side, seeds: Seeds, from: Vec3, way: Vec2, length: f32) {
    commands.spawn(Roots {
        by,
        side,
        attack: Attack::Roots,
        seeds,
        knack: None,
        damage: 4.0,
        speed: 26.0,
        charge: 0.0,
        swing: None,
        from,
        way,
        length,
        reached: 0.4,
        age: 0.0,
        struck: Vec::new(),
    });
}

/// Seconds between what sets it off and the blast itself, so that both are seen.
const FUSE: f32 = 0.09;

/// Fire that is let out once, all around, by an ember seed or by the ground where ember grows.
#[derive(Component, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Blast {
    #[entities]
    by: Entity,
    /// Whose friends it spares, if anyone's.
    side: Option<Side>,
    seeds: Seeds,
    pub at: Vec3,
    damage: f32,
    pub fuse: f32,
    /// The ground glows until it goes off.
    warned: bool,
}

impl Blast {
    pub fn new(by: Entity, side: Side, seeds: Seeds, at: Vec3, damage: f32) -> Self {
        Self { by, side: Some(side), seeds, at, damage, fuse: FUSE, warned: false }
    }

    /// Spares its own side, and leaves time to get away.
    pub fn warned(by: Entity, side: Side, seeds: Seeds, at: Vec3, damage: f32, fuse: f32) -> Self {
        Self { by, side: Some(side), seeds, at, damage, fuse, warned: true }
    }

    /// Spares nobody, and leaves time to get away.
    pub fn wild(by: Entity, at: Vec3, damage: f32, fuse: f32) -> Self {
        Self { by, side: None, seeds: Seeds::default(), at, damage, fuse, warned: true }
    }

    pub fn warns(&self) -> bool {
        self.warned
    }
}

/// A blast that just went off.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Burst {
    pub at: Vec3,
    pub strong: bool,
}

pub fn burst(
    mut commands: Commands,
    time: Res<Time>,
    mut blasts: Query<(Entity, &mut Blast)>,
    mut everyone: Everyone,
    gaits: Query<&Gait>,
    mut news: MessageWriter<Struck>,
    mut bursts: MessageWriter<Burst>,
) {
    let Shape::Arc { reach, .. } = Attack::Blast.blow().shape else { return };
    for (entity, mut blast) in &mut blasts {
        blast.fuse -= time.delta_secs();
        if blast.fuse > 0.0 {
            continue;
        }
        commands.entity(entity).despawn();
        bursts.write(Burst { at: blast.at, strong: blast.damage > 10.0 });
        for (victim, mut body, _, mut fighter, mut vitals) in &mut everyone {
            let girth = gaits.get(victim).map_or(0.3, |gait| gait.radius);
            let gap = body.at - blast.at;
            let side = blast.side.unwrap_or(if fighter.side == Side::Heroes { Side::Foes } else { Side::Heroes });
            if gap.xz().length() > reach + girth || gap.y.abs() > 2.5 || !fighter.can_be_hurt_by(side, &body, &vitals) {
                continue;
            }
            let towards = gap.xz().normalize_or(-body.forward());
            let wound = Wound { by: blast.by, attack: Attack::Blast, seeds: blast.seeds, knack: None, damage: blast.damage, towards, girth, swing: None };
            let told = wound.land(victim, &mut body, &mut fighter, &mut vitals);
            news.write(told);
            if let Some(damage) = wound.blasts(&told) {
                commands.spawn(Blast::new(blast.by, side, blast.seeds, body.at, damage));
            }
        }
    }
}

pub fn fly(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    mut shots: Query<(Entity, &mut Shot)>,
    mut everyone: Everyone,
    gaits: Query<&Gait>,
    mut news: MessageWriter<Struck>,
    mut fizzled: MessageWriter<Fizzled>,
) {
    let dt = time.delta_secs();
    for (entity, mut shot) in &mut shots {
        let blow = shot.attack.blow();
        let Shape::Shot { speed, .. } = blow.shape else { continue };
        shot.before = shot.at;
        let target = shot.target.and_then(|target| everyone.get(target).ok());
        match target.filter(|(_, _, _, _, vitals)| !vitals.is_down()).map(|(_, body, ..)| body.at + Vec3::Y) {
            Some(chest) => {
                let wanted = (chest - shot.at).normalize_or(shot.way);
                let angle = shot.way.angle_between(wanted);
                let turn = if angle > 0.001 { (FOLLOWS * dt / angle).min(1.0) } else { 1.0 };
                // Once past its target it goes straight on.
                if angle < 1.4 {
                    shot.way = shot.way.lerp(wanted, turn).normalize_or(shot.way);
                }
            }
            None => {
                // Follows the slope of the ground.
                let over = place.0.floor(shot.at.x, shot.at.z, shot.at.y) + 1.2;
                shot.at.y += (over - shot.at.y) * (4.0 * dt);
            }
        }
        let speed = speed * shot.haste;
        let step = shot.way * speed * dt;
        shot.at += step;
        shot.left -= speed * dt;

        let wide = match shot.attack {
            Attack::GreatBolt => 0.35,
            Attack::Gust | Attack::Roar | Attack::WindCut => 0.55,
            Attack::Coals | Attack::Shards | Attack::Scales => 0.4,
            _ => 0.2,
        };
        let perks = everyone.get(shot.by).map_or(0, |(_, _, _, fighter, _)| fighter.perks);
        let has = |perk: Perk| perks & 1 << perk as u32 != 0;
        let (mut healed, mut reaped) = (0.0, 0.0);
        let mut hit = false;
        let mut hit_one = false;
        for (victim, mut body, _, mut fighter, mut vitals) in &mut everyone {
            let girth = gaits.get(victim).map_or(0.3, |gait| gait.radius);
            let gap = body.at - shot.at;
            let touches = gap.xz().length() < girth + wide && (-2.1..0.2).contains(&gap.y);
            if !touches || shot.struck.contains(&victim) {
                continue;
            }
            if !fighter.can_be_hurt_by(shot.side, &body, &vitals) {
                fighter.slips(shot.by, shot.side, &body, &vitals, true);
                continue;
            }
            let wound = Wound { by: shot.by, attack: shot.attack, seeds: shot.seeds, knack: shot.knack, damage: shot.damage, towards: shot.way.xz().normalize_or(Vec2::Y), girth, swing: shot.swing };
            let told = wound.land(victim, &mut body, &mut fighter, &mut vitals);
            news.write(told);
            healed = wound.heals(&told);
            reaped = wound.reaps(&told);
            if let Some(damage) = wound.blasts(&told) {
                commands.spawn(Blast::new(shot.by, shot.side, shot.seeds, body.at, damage));
            }
            shot.struck.push(victim);
            hit_one = true;
            let through = shot.seeds.has(Seed::Gale) || shot.attack == Attack::GreatBolt && has(Perk::Pierce);
            hit = !through || shot.struck.len() == THROUGH;
            if shot.returned && has(Perk::Burst) {
                commands.spawn(Blast::new(shot.by, shot.side, shot.seeds, body.at, shot.damage));
            }
            shot.damage *= KEEPS;
            shot.target = None;
            break;
        }
        if let Ok((_, _, _, mut fighter, mut vitals)) = everyone.get_mut(shot.by) {
            vitals.win_back(healed);
            vitals.heal(reaped);
            if hit_one && let Some(swing) = shot.swing {
                fighter.taps(&mut vitals, swing, shot.attack);
            }
        }
        let at = shot.at;
        let blocked = place.0.floor(at.x, at.z, at.y + 0.3) > at.y - 0.05
            || place.0.blocked(at.xz(), 0.0);
        if hit || blocked || shot.left <= 0.0 {
            if !hit {
                fizzled.write(Fizzled { at, side: shot.side, seeds: shot.seeds });
            }
            commands.entity(entity).despawn();
        }
    }
}

pub fn spread(
    mut commands: Commands,
    time: Res<Time>,
    mut roots: Query<(Entity, &mut Roots)>,
    mut everyone: Everyone,
    gaits: Query<&Gait>,
    mut news: MessageWriter<Struck>,
) {
    let dt = time.delta_secs();
    for (entity, mut line) in &mut roots {
        line.age += dt;
        line.reached = (line.reached + line.speed * dt).min(line.length);
        if line.age > line.lasts() {
            commands.entity(entity).despawn();
            continue;
        }
        let (mut healed, mut reaped) = (0.0, 0.0);
        let mut touched = 0;
        for (someone, mut body, _, mut fighter, mut vitals) in &mut everyone {
            let girth = gaits.get(someone).map_or(0.3, |gait| gait.radius);
            let gap = body.at - line.from;
            let (along, across) = (gap.xz().dot(line.way), gap.xz().perp_dot(line.way).abs());
            if !(0.0..line.reached + girth).contains(&along) || across > ROOT_WIDTH + girth || gap.y.abs() > ROOT_HEIGHT {
                continue;
            }
            if line.seeds.has(Seed::Bloom) && fighter.side == line.side && !vitals.is_down() {
                vitals.win_back(BLOOM_HEALS * line.seeds.depth(Seed::Bloom) * dt);
            }
            // They hurt where they come out, not once they stand there: whoever lets the wave pass is safe.
            let growing = line.age * line.speed + 0.4 - along < line.speed * WAVE;
            if !growing || line.struck.contains(&someone) {
                continue;
            }
            if !fighter.can_be_hurt_by(line.side, &body, &vitals) {
                fighter.slips(line.by, line.side, &body, &vitals, false);
                continue;
            }
            line.struck.push(someone);
            let wound = Wound { by: line.by, attack: line.attack, seeds: line.seeds, knack: line.knack, damage: line.damage, towards: line.way, girth, swing: line.swing };
            let told = wound.land(someone, &mut body, &mut fighter, &mut vitals);
            news.write(told);
            healed += wound.heals(&told);
            reaped += wound.reaps(&told);
            touched += 1;
            if let Some(damage) = wound.blasts(&told) {
                commands.spawn(Blast::new(line.by, line.side, line.seeds, body.at, damage));
            }
            // Thrown in the air, unless ice holds them down.
            if !line.seeds.has(Seed::Frost) && !fighter.tough {
                body.velocity.y = 5.5 + 3.0 * line.charge;
                body.grounded = false;
            }
        }
        if let Ok((_, _, _, mut fighter, mut vitals)) = everyone.get_mut(line.by) {
            vitals.win_back(healed);
            vitals.heal(reaped);
            if let Some(swing) = line.swing {
                for _ in 0..touched {
                    fighter.taps(&mut vitals, swing, line.attack);
                }
            }
        }
    }
}
