//! Crossing the world: a glider that every hero carries, the rising air that holds it up, hands
//! on the rock of a cliff, and a stride that grows on a long run. `movement.rs` asks here first.

use crate::{
    Body, Gait, Intent,
    fight::{Fighter, Vitals},
    movement::{floor, heading, raised, sheer},
};
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::{PI, TAU};
use sylva_worldgen::{Biome, World};

/// How high above the floor a jump pressed in the air opens the glider, in metres.
pub const OPEN_HIGH: f32 = 0.8;
/// Speed a glider opens at, at least, and the most it still climbs when opened on the way up.
const OPEN_SPEED: f32 = 7.0;
const OPEN_RISE: f32 = 4.0;
/// Level flight: its speed and how fast it sinks.
pub const CRUISE: f32 = 11.0;
const SINK: f32 = 2.0;
/// The most and the least a glider flies at.
pub const TOP: f32 = 20.0;
const LEAST: f32 = 4.5;
/// Under this it stalls: it sinks faster, but never drops.
const STALL: f32 = 6.0;
const STALL_SINK: f32 = 3.5;
/// How fast a dive falls, and the most a pull climbs when very fast.
const DIVE_SINK: f32 = 10.0;
const FAST_SINK: f32 = 5.0;
const CLIMB: f32 = 13.0;
/// How fast the glider takes up what is asked of it. This is its weight in the hands.
const RESPONSE: f32 = 3.5;
/// A pull answers faster than the rest.
const SNAPS: f32 = 2.5;
/// Height is traded for speed as if things weighed this much.
const WEIGHT: f32 = 10.0;
/// Share of it that a pull at speed is spared, and what pulling back costs on top once slow.
const CLEAN: f32 = 0.7;
const BRAKE: f32 = 30.0;
/// Turning at cruise, in radians a second.
const TURN: f32 = 95.0 * PI / 180.0;
/// Rising in a draft, how far under its top it eases off, and how it draws to the middle.
const RISE: f32 = 6.0;
const EASES: f32 = 8.0;
const DRAWS: f32 = 0.4;
const DRAWN_MOST: f32 = 2.5;
/// How high the wind of a Gale region holds a glider above the ground.
const GALE_HIGH: f32 = 14.0;
/// Above this much air under the feet, trunks are far below.
pub const TREETOPS: f32 = 9.0;

/// A wall worth climbing rises this much above the feet.
const WALL: f32 = 1.2;
/// How long one pushes against it on foot before taking hold.
const TAKES_HOLD: f32 = 0.15;
/// Climbing speed, up and down and sideways, and stamina it takes a second.
const CLIMBS: f32 = 2.6;
const SIDLES: f32 = 2.0;
const COSTS: f32 = 11.0;
/// Too tired to take hold, under this much stamina.
const TOO_TIRED: f32 = 10.0;
/// No taking hold again for this long after letting go.
const UNCLUNG: f32 = 0.4;
/// The edge is this close above the feet when one pulls over it, how long that takes, and how far in
/// it ends.
const LIP: f32 = 0.75;
const PULLS: f32 = 0.3;
const PULLS_IN: f32 = 0.8;
/// Leaping away from the wall: backwards and up.
const LEAPS: (f32, f32) = (6.0, 6.0);

/// Running this long with no blow given or taken makes the stride grow, over this long, up to this.
pub const STRIDE_AFTER: f32 = 2.5;
const STRIDE_EASE: f32 = 1.5;
pub const STRIDE: f32 = 1.4;
pub const NO_FIGHT: f32 = 5.0;

/// How much faster than a run this body strides.
pub fn stride_pace(body: &Body) -> f32 {
    let t = ((body.strides - STRIDE_AFTER) / STRIDE_EASE).clamp(0.0, 1.0);
    1.0 + (STRIDE - 1.0) * t * t * (3.0 - 2.0 * t)
}

/// Counts the run. A fight, a wound or a stop loses it at once, a roll or a jump keeps it.
pub fn stride(body: &mut Body, intent: &Intent, fighter: Option<&Fighter>, struck: bool, dt: f32) {
    let busy = fighter.is_some_and(|f| f.swing.is_some() || f.flinch > 0.0 || f.held > 0.0);
    body.quiet = if struck { 0.0 } else { (body.quiet + dt).min(NO_FIGHT) };
    let runs = intent.run && intent.walk.length_squared() > 0.25;
    if busy || body.quiet < NO_FIGHT {
        body.strides = 0.0;
    } else if body.roll > 0.0 || !body.grounded {
        // Held as it is.
    } else if runs {
        body.strides = (body.strides + dt).min(STRIDE_AFTER + STRIDE_EASE);
    } else {
        body.strides = 0.0;
    }
}

/// What the keys ask, seen from the camera: ahead (1) or back (-1), and right (1) or left (-1).
fn keys(body: &Body, intent: &Intent, ahead: Option<Vec2>) -> Vec2 {
    let look = ahead.or(intent.look).unwrap_or_else(|| body.forward()).normalize_or(body.forward());
    let right = Vec2::new(-look.y, look.x);
    // A diagonal counts in full both ways.
    (Vec2::new(intent.walk.dot(right), intent.walk.dot(look)) * 1.42).clamp(Vec2::NEG_ONE, Vec2::ONE)
}

fn angle(to: f32, from: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

fn ramp(from: f32, to: f32, x: f32) -> f32 {
    ((x - from) / (to - from)).clamp(0.0, 1.0)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn height(world: &World, body: &Body, radius: f32) -> f32 {
    body.at.y - floor(world, body.at.xz(), body.at.y, radius)
}

/// Moves a hero who glides or climbs, or who starts to. Says whether it did: if not, they walk.
/// `penned` is true in a closed arena, where the walls are not a way out.
#[allow(clippy::too_many_arguments)]
pub fn lead(body: &mut Body, intent: &Intent, gait: &Gait, world: &World, fighter: Option<&Fighter>, mut vitals: Option<&mut Vitals>, penned: bool, dt: f32) -> bool {
    body.unclung = (body.unclung - dt).max(0.0);
    let down = vitals.as_ref().is_some_and(|v| v.is_down() || v.arriving > 0.0);
    let hurt = fighter.is_some_and(|f| f.flinch > 0.0 || f.held > 0.0);
    let acts = intent.roll || intent.attack || intent.heavy || fighter.is_some_and(|f| f.wants_to_act() || f.swing.is_some() || f.flight.is_some());

    if body.mantle > 0.0 {
        body.before = body.at;
        pull_over(body, world, gait, dt);
        return true;
    }
    if body.climbing.is_some() {
        if down || hurt || intent.roll || fighter.is_some_and(Fighter::wants_roll) || penned {
            let_go(body);
        } else {
            body.before = body.at;
            climb(body, intent, gait, world, vitals.as_deref_mut(), dt);
            return true;
        }
    }
    if body.gliding && (down || hurt || acts || intent.jump) {
        // Folded: the air keeps what speed there was, and the hero falls.
        (body.gliding, body.coasting, body.jump_asked) = (false, true, 0.0);
        return false;
    }
    let free = !down && !hurt && !acts && body.roll == 0.0 && body.driven.is_none();

    // Into a wall, on foot or in the air.
    let way = intent.walk.normalize_or_zero();
    let tired = vitals.as_ref().is_some_and(|v| v.stamina < TOO_TIRED);
    let pushes = free && !tired && !penned && body.unclung == 0.0 && intent.walk.length_squared() > 0.25 && walled(world, body, gait.radius, way);
    body.pushing = if pushes { body.pushing + dt } else { 0.0 };
    if pushes && (!body.grounded || body.pushing >= TAKES_HOLD) {
        body.before = body.at;
        (body.climbing, body.gliding, body.coasting, body.borne) = (Some(way), false, false, false);
        (body.velocity, body.shove, body.jump_asked, body.footing) = (Vec3::ZERO, Vec2::ZERO, 0.0, 0.0);
        body.yaw = heading(way);
        return true;
    }

    // Opened by a jump in the air, or by itself at the top of a throw by the wind.
    let asked = intent.jump && body.footing == 0.0;
    let thrown = body.borne && body.velocity.y < 1.5 && height(world, body, gait.radius) > 2.5;
    if !body.gliding && free && !body.grounded && (asked || thrown) && height(world, body, gait.radius) > OPEN_HIGH {
        let flat = body.velocity.xz();
        if flat.length() > 2.0 {
            body.yaw = heading(flat);
        } else if let Some(look) = intent.look {
            body.yaw = heading(look);
        }
        let speed = flat.length().max(OPEN_SPEED);
        let way = body.forward() * speed;
        body.velocity = Vec3::new(way.x, body.velocity.y.min(OPEN_RISE), way.y);
        (body.gliding, body.borne, body.jump_asked, body.driven) = (true, false, 0.0, None);
        body.before = body.at;
        fly(body, intent, gait, world, dt);
        return true;
    }
    if body.gliding {
        body.before = body.at;
        fly(body, intent, gait, world, dt);
        return true;
    }
    false
}

/// Whether walking this way is stopped by a wall that hands can take.
fn walled(world: &World, body: &Body, radius: f32, way: Vec2) -> bool {
    let rise = |far: f32| floor(world, body.at.xz() + way * far, body.at.y, radius) - body.at.y;
    rise(0.15) > 0.55 && rise(radius + 0.3) > WALL && way.dot(body.forward()) > 0.3 && !sheer(world, body.at.xz() + way * (radius + 0.3), radius)
}

fn let_go(body: &mut Body) {
    (body.climbing, body.unclung, body.mantle, body.pushing) = (None, UNCLUNG, 0.0, 0.0);
}

fn climb(body: &mut Body, intent: &Intent, gait: &Gait, world: &World, vitals: Option<&mut Vitals>, dt: f32) {
    let Some(into) = body.climbing else { return };
    // Told again at every tick, by the wind itself.
    body.lifts = false;
    if intent.jump {
        let_go(body);
        let away = -into * LEAPS.0;
        body.velocity = Vec3::new(away.x, LEAPS.1, away.y);
        body.yaw = heading(-into);
        (body.coasting, body.grounded, body.footing, body.jump_asked) = (true, false, 0.0, 0.0);
        return;
    }
    if let Some(vitals) = vitals {
        vitals.spend(COSTS * dt);
        if vitals.stamina <= 0.0 {
            let_go(body);
            body.velocity = Vec3::ZERO;
            return;
        }
    }
    let asked = keys(body, intent, Some(into));
    let right = Vec2::new(-into.y, into.x);
    let free = |p: Vec2, feet: f32| floor(world, p, feet, gait.radius) - feet <= 0.1;
    let beside = body.at.xz() + right * asked.x * SIDLES * dt;
    if free(beside, body.at.y) {
        (body.at.x, body.at.z) = (beside.x, beside.y);
    }
    // Keeps against the face, which leans away here and there.
    let closer = body.at.xz() + into * dt;
    if free(closer, body.at.y) {
        (body.at.x, body.at.z) = (closer.x, closer.y);
    }
    // Along the face onto one that offers no hold.
    if sheer(world, body.at.xz() + into * (gait.radius + 0.15), gait.radius) {
        let_go(body);
        body.velocity = Vec3::ZERO;
        return;
    }
    let edge = [0.15, 0.6].map(|far| floor(world, body.at.xz() + into * (gait.radius + far), body.at.y, gait.radius)).into_iter().fold(f32::MIN, f32::max);
    if edge - body.at.y <= LIP {
        // Over the top, or past the end of the wall.
        if edge - body.at.y > -0.5 && asked.y >= 0.0 {
            (body.mantle, body.lip) = (PULLS, edge);
        } else {
            let_go(body);
        }
        body.velocity = Vec3::ZERO;
        return;
    }
    let rises = if asked.y.abs() > 0.3 { CLIMBS * asked.y.signum() } else { 0.0 };
    body.velocity = Vec3::new(right.x * asked.x * SIDLES, rises, right.y * asked.x * SIDLES);
    body.at.y = raised(world, body.at, gait.radius, rises * dt);
    body.yaw = heading(into);
    body.grounded = false;
    let under = floor(world, body.at.xz(), body.at.y, gait.radius);
    if body.at.y <= under {
        body.at.y = under;
        body.grounded = true;
        // Down again: walking takes over.
        if rises < 0.0 {
            let_go(body);
        }
    }
}

/// Up over the edge, then a step onto it.
fn pull_over(body: &mut Body, world: &World, gait: &Gait, dt: f32) {
    let into = body.climbing.unwrap_or_else(|| body.forward());
    let left = body.mantle.max(dt);
    let gap = body.lip + 0.02 - body.at.y;
    body.at.y += gap * (dt / (left * 0.5).max(dt)).min(1.0);
    if body.at.y > body.lip - 0.15 {
        let step = into * PULLS_IN / (PULLS * 0.6) * dt;
        body.at.x += step.x;
        body.at.z += step.y;
    }
    body.velocity = Vec3::ZERO;
    body.mantle = (body.mantle - dt).max(0.0);
    if body.mantle == 0.0 {
        body.at.y = floor(world, body.at.xz(), body.at.y.max(body.lip), gait.radius);
        body.grounded = true;
        let_go(body);
    }
}

/// The draft that holds this point, if any.
pub fn draft_at(world: &World, p: Vec3) -> Option<sylva_worldgen::drafts::Draft> {
    let rooms = world.room().into_iter().flat_map(|room| &room.drafts);
    world.sites().flat_map(|site| &site.drafts).chain(rooms).find(|draft| draft.holds(p)).copied()
}

/// The model: height and speed are one purse. Nose down fills it with speed, nose up spends it, and
/// the air takes a little all the time. Only rising air adds to it.
fn fly(body: &mut Body, intent: &Intent, gait: &Gait, world: &World, dt: f32) {
    let asked = keys(body, intent, None);
    let speed = body.velocity.xz().length().clamp(LEAST, TOP);
    let rate = TURN * (CRUISE / speed).clamp(0.6, 1.25);
    // A and D bank. Left alone, the glider comes round to where the eyes look.
    if asked.x.abs() > 0.3 {
        body.yaw -= asked.x.signum() * rate * dt;
    } else if let Some(look) = intent.look {
        let gap = angle(heading(look), body.yaw);
        body.yaw += (gap * 3.0).clamp(-rate, rate) * dt;
    }

    let (dive, pull) = (asked.y.max(0.0), (-asked.y).max(0.0));
    let slow = 1.0 - ramp(STALL, CRUISE - 2.0, speed);
    let level = -lerp(SINK, STALL_SINK, slow);
    let up = lerp(-STALL_SINK, CLIMB, ramp(STALL, TOP - 2.0, speed));
    // Near the top speed a dive flattens: there is no more speed to buy with height.
    let steep = lerp(DIVE_SINK, FAST_SINK, ramp(TOP - 5.0, TOP, speed));
    let mut wanted = lerp(lerp(level, -steep, dive), up, pull);

    let draft = draft_at(world, body.at);
    // A column made by a spell rises like any other.
    let spout = body.spout.filter(|_| draft.is_none());
    let rises = draft
        .map(|draft| draft.top)
        .or(spout.map(|(_, top)| top))
        .map(|top| RISE * ((top - body.at.y) / EASES).clamp(0.1, 1.0))
        .or_else(|| (body.lifts && height(world, body, gait.radius) < GALE_HIGH).then_some(RISE));
    if let Some(rises) = rises {
        wanted = rises;
    }
    body.lifts = false;
    let vertical = body.velocity.y + (wanted - body.velocity.y) * (1.0 - (-(RESPONSE + SNAPS * pull) * dt).exp());
    let pushed = match rises {
        // Carried: the speed drifts to the cruise.
        Some(_) => (CRUISE - speed) * 0.3,
        None => {
            let drag = WEIGHT * SINK * (speed / CRUISE) * (1.0 - CLEAN * pull * (1.0 - slow));
            -(WEIGHT * vertical + drag + BRAKE * pull * slow) / speed
        }
    };
    let speed = (speed + pushed * dt).clamp(LEAST, TOP);
    let flat = body.forward() * speed;
    body.velocity = Vec3::new(flat.x, vertical, flat.y);

    let mut drift = Vec2::ZERO;
    if let Some(middle) = draft.map(|draft| draft.at.xz()).or(spout.map(|(middle, _)| middle)) {
        drift = ((middle - body.at.xz()) * DRAWS).clamp_length_max(DRAWN_MOST);
    }
    let moves = flat + drift + body.shove;
    body.shove *= (-9.0 * dt).exp();
    let high = height(world, body, gait.radius);
    let mut stopped = false;
    for axis in [Vec2::X, Vec2::Y] {
        let next = body.at.xz() + axis * moves * dt;
        if floor(world, next, body.at.y, gait.radius) - body.at.y <= 0.55 {
            (body.at.x, body.at.z) = (next.x, next.y);
        } else {
            stopped = true;
        }
    }
    if stopped {
        body.velocity.x *= 0.9;
        body.velocity.z *= 0.9;
    }
    if high < TREETOPS {
        for solid in world.solids(body.at.xz()) {
            if body.at.y < solid.top - 0.1 && solid.touches(body.at.xz(), gait.radius) {
                let at = solid.at + (body.at.xz() - solid.at).normalize_or(Vec2::X) * (solid.reach(body.at.xz()) + gait.radius);
                (body.at.x, body.at.z) = (at.x, at.y);
            }
        }
    }
    body.at.y = raised(world, body.at, gait.radius, vertical * dt);
    body.footing = 0.0;
    body.grounded = false;
    let under = floor(world, body.at.xz(), body.at.y, gait.radius);
    if body.at.y <= under {
        // Down, still running: the hero runs out of it.
        body.at.y = under;
        (body.velocity.y, body.grounded, body.gliding, body.coasting) = (0.0, true, false, true);
    }
}

/// A cliff and the way into it: ground that stands 3.5 to 8 m above where one is, with room before
/// it. For the tests of climbing, and for its pictures.
pub fn cliff(world: &World) -> (Vec3, Vec2) {
    let land = world.terrain;
    for i in 0..400_000 {
        let p = Vec2::from_angle(i as f32 * 2.4) * (60.0 + i as f32 * 0.004);
        let way = Vec2::from_angle((i % 4) as f32 * std::f32::consts::FRAC_PI_2);
        let h = |far: f32| land.surface(p.x + way.x * far, p.y + way.y * far);
        let foot = h(0.0);
        let flat = (0..6).all(|k| (h(-(k as f32) * 0.3) - foot).abs() < 0.3);
        let wall = h(1.2) - foot > 3.5 && h(1.2) - foot < 8.0 && (h(2.5) - h(1.2)).abs() < 1.0 && (h(4.0) - h(1.2)).abs() < 1.5;
        let side = way.perp();
        let wide = [-1.0, 1.0].into_iter().all(|s| (land.surface(p.x + way.x * 1.2 + side.x * s, p.y + way.y * 1.2 + side.y * s) - h(1.2)).abs() < 1.0);
        // The great caps of the hollow only grow once the world is followed: they would be in the way.
        if foot > 0.5 && flat && wall && wide && land.biome(land.region(p)) != Biome::Hollow && !(-2..=4).any(|k| world.blocked(p + way * k as f32, 1.0)) {
            return (Vec3::new(p.x, foot, p.y), way);
        }
    }
    panic!("no cliff");
}

#[cfg(test)]
mod tests;
