use crate::{
    Body, Gait, Intent, Place,
    arms::Attack,
    clouds::Tide,
    fight::{Fighter, Side, Struck, Vitals},
    forest::Spoke,
    spells::updraft::{HANGS_AT, Spout},
    gardener::Gardener,
    glide,
    spell::Field,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;
use std::f32::consts::{PI, TAU};
use crate::named::LILY_PACE;
use sylva_worldgen::{GreatKind, World, first_tree::ARENA_AT, terrain::WATER_LEVEL, world::HEADROOM};

/// Speed when diving into a roll, and when getting back up.
const ROLL_SPEED: (f32, f32) = (7.6, 4.4);
pub const ROLL_TIME: f32 = 0.8;
const ROLL_REST: f32 = 0.12;
const JUMP: f32 = 8.2;
/// Rising is light and falling is heavy, so a jump does not float.
const GRAVITY_UP: f32 = 26.0;
const GRAVITY_CUT: f32 = 52.0;
const GRAVITY_DOWN: f32 = 38.0;
const TOP_FALL: f32 = 24.0;
/// How far a soft cap throws whoever lands on it, over its own top: the same from any height.
pub const SPRING_HIGH: f32 = 6.5;
/// Speed at which a column of wind throws whoever jumps in it, how little they weigh after that, how
/// fast they come down at most, and how much faster than running they fly.
const SOARS: f32 = 14.5;
const GLIDES: f32 = 13.0;
const GLIDE_FALL: f32 = 7.0;
const FLIES: f32 = 1.35;
/// How late or how early a jump may be pressed around leaving or touching the ground.
const LATE_JUMP: f32 = 0.1;
const EARLY_JUMP: f32 = 0.12;
/// How well feet hold on ice, compared to 14 on the ground, and how fast a push fades there.
const ICE_GRIP: f32 = 2.4;
const ICE_FADES: f32 = 3.5;
/// Anyone wider than this is not pushed about.
const HEAVY: f32 = 1.5;
/// Highest ledge that can be walked up without jumping.
const STEP_UP: f32 = 0.55;
/// Nobody careful goes down more than this at once.
const DROP: f32 = 2.2;
const LOOKS: f32 = 0.9;
/// This close to the walls of an arena, one is in it.
const PEN: f32 = 20.0;

/// How fast feet lose the speed of a landing, on the ground and in the air.
const RUNS_OUT: f32 = 2.2;
const SAILS: f32 = 0.6;

#[allow(clippy::too_many_arguments)]
pub fn step(
    time: Res<Time>,
    place: Res<Place>,
    mut bodies: Query<(Entity, &mut Body, &mut Intent, &Gait, Option<&Fighter>, Option<&mut Vitals>)>,
    mut struck: MessageReader<Struck>,
    (tides, spokes, keepers): (Query<&Tide>, Query<&Spoke>, Query<(), With<Gardener>>),
    fields: Query<&Field>,
) {
    let spouts: Vec<Spout> = fields.iter().filter_map(Spout::of).collect();
    let dt = time.delta_secs();
    let fought: Vec<Entity> = struck.read().flat_map(|hit| [hit.by, hit.victim]).collect();
    for (who, mut body, mut intent, gait, fighter, mut vitals) in &mut bodies {
        if body.freeze > 0.0 {
            body.freeze -= dt;
            body.before = body.at;
            continue;
        }
        // Enemies know where the ground ends, unless they charge or someone throws them.
        let careful = fighter.is_some_and(|fighter| fighter.side == Side::Foes && !(fighter.striking() && matches!(fighter.swing, Some(Attack::Butt | Attack::Tumble))));
        let careful = careful && body.grounded && body.shove.length_squared() < 4.0;
        let hero = fighter.is_none_or(|fighter| fighter.side == Side::Heroes);
        if hero {
            glide::stride(&mut body, &intent, fighter, fought.contains(&who), dt);
        }
        // A closed arena has no way over its walls.
        let here = body.at.xz();
        let penned = tides.iter().any(|tide| tide.home.xz().distance(here) < PEN)
            || spokes.iter().any(|spoke| spoke.stands() && spoke.home.xz().distance(here) < PEN)
            || sylva_worldgen::roots::within(here)
            || !keepers.is_empty() && place.0.terrain.last().at(ARENA_AT, 0.0).distance(here) < PEN * 2.0;
        // A column of air: jumps go far in it and the glider rises. Not in a closed arena, whose
        // walls it would carry one over.
        let stood = body.grounded;
        let held = spouts.iter().find(|spout| hero && !penned && spout.holds(body.at));
        body.spout = held.map(|spout| (spout.at.xz(), spout.top()));
        if held.is_some() {
            body.lifts = true;
        }
        if let Some(fighter) = fighter.filter(|fighter| fighter.marks.hangs > 0.0) {
            hang(&mut body, fighter.marks.hangs, &place.0, gait.radius, dt);
        } else if !hero || !glide::lead(&mut body, &intent, gait, &place.0, fighter, vitals.as_deref_mut(), penned, dt) {
            advance(&mut body, &intent, gait, &place.0, careful, dt);
        }
        // A soft cap throws up a hero who comes down on it or steps onto it. A blow never does.
        let struck = fighter.is_some_and(|fighter| fighter.flinch > 0.0) || vitals.as_ref().is_some_and(|vitals| vitals.is_down());
        if hero && body.grounded && !struck && (!stood || intent.walk.length_squared() > 0.09) && place.0.soft(body.at).is_some() {
            spring(&mut body);
        }
        intent.jump = false;
        intent.roll = false;
    }
}

/// Straight up, to a height that is always the same: one steers from there as in a jump.
fn spring(body: &mut Body) {
    let up = (2.0 * GRAVITY_UP * SPRING_HIGH).sqrt();
    (body.velocity, body.shove, body.driven) = (Vec3::Y * up, Vec2::ZERO, None);
    (body.grounded, body.gliding, body.borne, body.coasting, body.sprung) = (false, false, false, false, true);
    (body.footing, body.jump_asked, body.roll, body.strides) = (0.0, 0.0, 0.0, 0.0);
}

/// An enemy that hangs in a column of air: up to its height and there, until it lets go.
fn hang(body: &mut Body, left: f32, world: &World, radius: f32, dt: f32) {
    body.before = body.at;
    (body.velocity, body.shove, body.grounded) = (Vec3::ZERO, Vec2::ZERO, false);
    let under = floor(world, body.at.xz(), body.at.y, radius);
    // Down softly at the very end.
    let wanted = under + HANGS_AT * (left / 0.25).min(1.0);
    body.at.y = raised(world, body.at, radius, (wanted - body.at.y) * (1.0 - (-8.0 * dt).exp())).max(under);
}

/// People do not stand inside each other. A roll or a dash slips past. Nobody is pushed into a
/// wall, which would leave them standing on top of it.
pub fn keep_apart(place: Res<Place>, mut bodies: Query<(&mut Body, &Gait, &Vitals, Option<&Fighter>)>) {
    let give = |body: &mut Body, radius: f32, by: Vec2| {
        let next = body.at.xz() + by;
        if floor(&place.0, next, body.at.y, radius) - body.at.y <= STEP_UP {
            (body.at.x, body.at.z) = (next.x, next.y);
        }
    };
    let mut pairs = bodies.iter_combinations_mut();
    while let Some([(mut a, gait_a, alive_a, does_a), (mut b, gait_b, alive_b, does_b)]) = pairs.fetch_next() {
        let gap = b.at.xz() - a.at.xz();
        let room = gait_a.radius + gait_b.radius;
        let apart = gap.length_squared() >= room * room || (a.at.y - b.at.y).abs() > 1.5 || [does_a, does_b].into_iter().flatten().any(Fighter::weightless);
        let dashes = [does_a, does_b].into_iter().flatten().any(Fighter::dashing);
        if apart || dashes || a.roll > 0.0 || b.roll > 0.0 || alive_a.is_down() || alive_b.is_down() {
            continue;
        }
        let push = gap.normalize_or(Vec2::X) * (room - gap.length());
        // Nobody moves a colossus: whoever leans on it gives way alone.
        let gives = match (gait_a.radius > HEAVY, gait_b.radius > HEAVY) {
            (true, false) => 0.0,
            (false, true) => 1.0,
            _ => 0.5,
        };
        give(&mut a, gait_a.radius, -push * gives);
        give(&mut b, gait_b.radius, push * (1.0 - gives));
    }
}

pub(crate) fn advance(body: &mut Body, intent: &Intent, gait: &Gait, world: &World, careful: bool, dt: f32) {
    body.before = body.at;
    let walk = intent.walk.clamp_length_max(1.0);

    body.roll = (body.roll - dt).max(0.0);
    body.roll_rest = (body.roll_rest - dt).max(0.0);
    if intent.roll && body.can_roll() {
        if walk.length_squared() > 0.01 {
            body.yaw = heading(walk);
        }
        body.coasting = false;
        body.roll = ROLL_TIME;
        body.roll_rest = ROLL_TIME + ROLL_REST;
    }

    let current = body.velocity.xz();
    let on_ice = body.grounded && !body.rooted && world.on_ice(body.at.x, body.at.z, body.at.y);
    let speed = if body.roll > 0.0 {
        let (dive, rise) = ROLL_SPEED;
        body.forward() * (rise + (dive - rise) * body.roll / ROLL_TIME) * body.rolls
    } else if let Some(driven) = body.driven {
        // Nobody stops at once on ice. Only an attack that leaps does as it wants.
        if on_ice && driven.length() < current.length() { current.lerp(driven, 1.0 - (-ICE_GRIP * dt).exp()) } else { driven }
    } else {
        let ahead = if intent.run && walk.length_squared() > 0.01 { walk } else { intent.face.unwrap_or(walk) };
        if ahead.length_squared() > 0.01 {
            body.yaw = turn_towards(body.yaw, heading(ahead), gait.turn * dt);
        }
        let stride = if intent.run { glide::stride_pace(body) } else { 1.0 };
        let target = walk * if intent.run { gait.run * stride } else { gait.walk } * body.pace * if body.borne { FLIES } else { 1.0 };
        body.coasting &= current.length() > gait.run * stride + 0.5;
        let grip = if on_ice { ICE_GRIP } else if body.coasting { if body.grounded { RUNS_OUT } else { SAILS } } else if body.grounded { 14.0 } else { 5.0 };
        current.lerp(target, 1.0 - (-grip * dt).exp())
    };
    body.velocity.x = speed.x;
    body.velocity.z = speed.y;
    let speed = speed + body.shove;
    body.shove *= (-if on_ice { ICE_FADES } else { 9.0 } * dt).exp();

    body.footing = if body.grounded { LATE_JUMP } else { (body.footing - dt).max(0.0) };
    body.jump_asked = if intent.jump { EARLY_JUMP } else { (body.jump_asked - dt).max(0.0) };
    if body.jump_asked > 0.0 && body.footing > 0.0 && body.roll == 0.0 && body.driven.is_none() {
        body.borne = body.lifts;
        body.velocity.y = if body.lifts { SOARS } else { JUMP };
        body.grounded = false;
        body.footing = 0.0;
        body.jump_asked = 0.0;
    }
    let gravity = match body.velocity.y {
        _ if body.borne => GLIDES,
        v if v <= 0.0 => GRAVITY_DOWN,
        // Thrown by a soft cap, held jump or not.
        _ if body.sprung => GRAVITY_UP,
        _ if intent.jump_held => GRAVITY_UP,
        _ => GRAVITY_CUT,
    };
    body.velocity.y = (body.velocity.y - gravity * dt).max(if body.borne { -GLIDE_FALL } else { -TOP_FALL });
    // Told again at every tick, by the wind itself.
    body.lifts = false;

    // One axis at a time, so walls let you slide along them.
    for axis in [Vec2::X, Vec2::Y] {
        let next = body.at.xz() + axis * speed * dt;
        let rises = floor(world, next, body.at.y, gait.radius) - body.at.y <= STEP_UP;
        // The rim is a slope of small steps, so they look a little further than their feet.
        let ahead = body.at.xz() + axis * (axis.dot(speed).signum() * LOOKS);
        if rises && !(careful && floor(world, ahead, body.at.y, gait.radius) - body.at.y < -DROP) {
            body.at.x = next.x;
            body.at.z = next.y;
        }
    }
    let pushed = push_out(world, body.at.xz(), body.at.y, gait.radius);
    if floor(world, pushed, body.at.y, gait.radius) - body.at.y <= STEP_UP {
        body.at.x = pushed.x;
        body.at.z = pushed.y;
    }

    let ground = floor(world, body.at.xz(), body.at.y, gait.radius);
    // Lily boots: a pad opens on the water under whoever goes fast enough, and they sink when not.
    let water = body.lily && ground < WATER_LEVEL && on_water(world, body.at.xz());
    let runs = body.velocity.xz().length() > LILY_PACE && body.at.y > WATER_LEVEL - STEP_UP;
    let floor = if water && runs { WATER_LEVEL } else { ground };
    let wanted = body.velocity.y * dt;
    let up = raised(world, body.at, gait.radius, wanted);
    if up < body.at.y + wanted {
        body.velocity.y = 0.0;
    }
    body.at.y = up;
    // While walking downhill, stay glued to small steps instead of falling off each one.
    let snap = body.grounded && body.velocity.y <= 0.0 && body.at.y - floor < STEP_UP && !(water && !runs);
    if body.at.y <= floor || snap {
        body.at.y = floor;
        body.velocity.y = 0.0;
        body.grounded = true;
        body.borne = false;
        body.sprung = false;
    } else {
        body.grounded = false;
    }
}

/// The share of cloud past which what lies under the water level is open air (`terrain.rs`).
const VOID_SHARE: f32 = 0.55;

/// Water that lily boots find: that of the land, not that of a temple, which has its own. Land lies
/// below the water in the void under the clouds too, and only the share of cloud tells them apart:
/// lakes go down past 2 m, and above that share the land has no water at all.
pub fn on_water(world: &World, p: Vec2) -> bool {
    let temple = |site: &sylva_worldgen::Site| site.great.as_ref().is_some_and(|great| great.kind == GreatKind::Temple && great.covers(p, 0.0));
    world.terrain.surface(p.x, p.y) < WATER_LEVEL && world.terrain.shape(p.x, p.y).clouds <= VOID_SHARE && !world.sites().any(temple)
}

/// A guest is told where their hero stands in whole steps of a few millimetres. One who rests
/// against a wall can be rounded into it, and would be predicted standing on top: they are put back
/// out. The host's hero never is inside.
pub fn unbury(world: &World, body: &mut Body, radius: f32) {
    let out = |p: Vec2| floor(world, p, body.at.y, radius) - body.at.y <= STEP_UP;
    if !body.grounded || body.climbing.is_some() || out(body.at.xz()) {
        return;
    }
    let ways = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y, Vec2::ONE, Vec2::NEG_ONE, Vec2::new(1.0, -1.0), Vec2::new(-1.0, 1.0)];
    for far in [0.004, 0.008] {
        if let Some(p) = ways.map(|way| body.at.xz() + way * far).into_iter().find(|p| out(*p)) {
            (body.at.x, body.at.z) = (p.x, p.y);
            return;
        }
    }
}

pub(crate) fn floor(world: &World, p: Vec2, feet: f32, radius: f32) -> f32 {
    around(p, radius).map(|p| world.floor(p.x, p.y, feet)).fold(f32::MIN, f32::max)
}

/// The height of feet at `at` once they went up by `by`, or as far as the rock overhead lets them.
/// Anything that rises goes through here: a head in the rock of an island counts as standing on it.
pub(crate) fn raised(world: &World, at: Vec3, radius: f32, by: f32) -> f32 {
    let wanted = at.y + by;
    if by <= 0.0 {
        return wanted;
    }
    let over = around(at.xz(), radius).filter_map(|p| world.ceiling(p.x, p.y, at.y)).fold(f32::MAX, f32::min);
    wanted.min((over - HEADROOM - 0.01).max(at.y))
}

/// Whether some of what one would take hold of there offers no hold.
pub(crate) fn sheer(world: &World, p: Vec2, radius: f32) -> bool {
    around(p, radius).any(|p| world.sheer(p))
}

fn around(p: Vec2, radius: f32) -> impl Iterator<Item = Vec2> {
    [(0.0, 0.0), (radius, 0.0), (-radius, 0.0), (0.0, radius), (0.0, -radius)].into_iter().map(move |(x, z)| p + Vec2::new(x, z) * 0.7)
}

fn push_out(world: &World, mut p: Vec2, feet: f32, radius: f32) -> Vec2 {
    for solid in world.solids(p).iter().chain(world.beasts()) {
        if feet < solid.top - 0.1 && solid.touches(p, radius) {
            p = solid.at + (p - solid.at).normalize_or(Vec2::X) * (solid.reach(p) + radius);
        }
    }
    p
}

pub fn heading(direction: Vec2) -> f32 {
    (-direction.x).atan2(-direction.y)
}

pub fn turn_towards(from: f32, to: f32, amount: f32) -> f32 {
    let gap = (to - from + PI).rem_euclid(TAU) - PI;
    from + gap * (1.0 - (-amount).exp())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn walks_from_the_spawn_through_the_heart_tree() {
        let world = World::new(7);
        let mut body = Body::new(world.home().spawn);
        let mut crossed_bridge = false;
        for _ in 0..60 * 30 {
            let z = body.at.z - 1.0;
            let to = Vec2::new(world.terrain.path_x(z), z) - body.at.xz();
            let intent = Intent { walk: to.normalize_or_zero(), ..Default::default() };
            advance(&mut body, &intent, &Gait::default(), &world, false, DT);
            crossed_bridge |= body.at.y > world.home().bridge.unwrap().y + 1.4;
            if body.at.z < world.home().heart_tree.z - 2.0 {
                break;
            }
        }
        assert!(crossed_bridge, "never got onto the bridge");
        assert!(body.at.z < world.home().heart_tree.z, "stopped at {}", body.at);
    }

    #[test]
    fn jumps_and_lands() {
        let world = World::new(7);
        let mut body = Body::new(world.home().spawn);
        let start = body.at.y;
        let mut leap = |jump_held| {
            advance(&mut body, &Intent { jump: true, jump_held, ..Default::default() }, &Gait::default(), &world, false, DT);
            assert!(!body.grounded);
            let mut top = start;
            for _ in 0..90 {
                advance(&mut body, &Intent { jump_held, ..Default::default() }, &Gait::default(), &world, false, DT);
                top = top.max(body.at.y);
            }
            assert!(body.grounded && (body.at.y - start).abs() < 0.01);
            top - start
        };
        let (long, short) = (leap(true), leap(false));
        assert!(long > 1.0, "only {long} m high");
        assert!(short > 0.4 && short < long * 0.7, "a tap gives {short} m, holding {long} m");
    }

    #[test]
    fn a_jump_pressed_just_before_landing_counts() {
        let world = World::new(7);
        let mut body = Body::new(world.home().spawn);
        body.at.y += 0.1;
        body.grounded = false;
        advance(&mut body, &Intent { jump: true, ..Default::default() }, &Gait::default(), &world, false, DT);
        assert!(!body.grounded && body.velocity.y < 0.0);
        let jumped = (0..7).any(|_| {
            advance(&mut body, &Intent::default(), &Gait::default(), &world, false, DT);
            body.velocity.y > 0.0
        });
        assert!(jumped);
    }

    #[test]
    fn a_frozen_stream_carries_and_slides() {
        let mut world = World::new(7);
        let (x, z) = (12.0, world.terrain.stream_z(12.0));
        let glide = |world: &World| {
            let mut body = Body::new(bevy_math::Vec3::new(x, world.floor(x, z, 1.0), z));
            let go = Intent { walk: Vec2::X, run: true, ..Default::default() };
            (0..30).for_each(|_| advance(&mut body, &go, &Gait::default(), world, false, DT));
            let from = body.at;
            (0..60).for_each(|_| advance(&mut body, &Intent::default(), &Gait::default(), world, false, DT));
            (body.at.y, body.at.distance(from))
        };
        let (wet, stops) = glide(&world);
        world.freeze(sylva_worldgen::HOME);
        let (dry, slides) = glide(&world);
        assert!(dry > wet + 0.2, "stands at {dry}, waded at {wet}");
        assert!(slides > stops * 2.0 && slides < 3.0, "slides {slides} m, stops in {stops} m");
        // Both banks can still be climbed.
        for way in [Vec2::Y, Vec2::NEG_Y] {
            let mut body = Body::new(bevy_math::Vec3::new(x, world.floor(x, z, 1.0), z));
            let go = Intent { walk: way, ..Default::default() };
            (0..180).for_each(|_| advance(&mut body, &go, &Gait::default(), &world, false, DT));
            assert!(body.at.y > 0.2, "stuck at {}", body.at);
        }
    }

    #[test]
    fn trunks_are_solid() {
        let world = World::new(7);
        let trunk = world.home().solids[0];
        let start = trunk.at + Vec2::new(0.0, trunk.radius + 2.0);
        let y = world.terrain.surface(start.x, start.y);
        let mut body = Body::new(bevy_math::Vec3::new(start.x, y, start.y));
        for _ in 0..120 {
            let intent = Intent { walk: Vec2::NEG_Y, ..Default::default() };
            advance(&mut body, &intent, &Gait::default(), &world, false, DT);
            assert!(body.at.xz().distance(trunk.at) > trunk.radius + Gait::default().radius - 0.01);
        }
    }
}
