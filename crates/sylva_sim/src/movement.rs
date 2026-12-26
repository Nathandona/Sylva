use crate::{Body, Intent, Place};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3Swizzles};
use bevy_time::Time;
use std::f32::consts::{PI, TAU};
use sylva_worldgen::{
    Clearing,
    clearing::{CENTRE, EDGE},
};

const WALK: f32 = 4.2;
const RUN: f32 = 7.4;
const ROLL_SPEED: f32 = 9.5;
pub const ROLL_TIME: f32 = 0.55;
const ROLL_REST: f32 = 0.22;
const JUMP: f32 = 7.6;
const GRAVITY: f32 = 22.0;
const RADIUS: f32 = 0.32;
/// Highest ledge that can be walked up without jumping.
const STEP_UP: f32 = 0.55;

pub fn step(time: Res<Time>, place: Res<Place>, mut bodies: Query<(&mut Body, &mut Intent)>) {
    let dt = time.delta_secs();
    for (mut body, mut intent) in &mut bodies {
        advance(&mut body, &intent, &place.0, dt);
        intent.jump = false;
        intent.roll = false;
    }
}

fn advance(body: &mut Body, intent: &Intent, world: &Clearing, dt: f32) {
    body.before = body.at;
    let walk = intent.walk.clamp_length_max(1.0);

    body.roll = (body.roll - dt).max(0.0);
    body.roll_rest = (body.roll_rest - dt).max(0.0);
    if intent.roll && body.grounded && body.roll_rest == 0.0 {
        if walk.length_squared() > 0.01 {
            body.yaw = heading(walk);
        }
        body.roll = ROLL_TIME;
        body.roll_rest = ROLL_TIME + ROLL_REST;
    }

    let current = body.velocity.xz();
    let speed = if body.roll > 0.0 {
        // Fast at first, slower when getting back up.
        body.forward() * ROLL_SPEED * (0.55 + 0.45 * body.roll / ROLL_TIME)
    } else {
        if walk.length_squared() > 0.01 {
            body.yaw = turn_towards(body.yaw, heading(walk), 14.0 * dt);
        }
        let target = walk * if intent.run { RUN } else { WALK };
        let grip = if body.grounded { 14.0 } else { 3.5 };
        current.lerp(target, 1.0 - (-grip * dt).exp())
    };
    body.velocity.x = speed.x;
    body.velocity.z = speed.y;

    if intent.jump && body.grounded && body.roll == 0.0 {
        body.velocity.y = JUMP;
        body.grounded = false;
    }
    body.velocity.y -= GRAVITY * dt;

    // One axis at a time, so walls let you slide along them.
    for axis in [Vec2::X, Vec2::Y] {
        let next = body.at.xz() + axis * speed * dt;
        if floor(world, next, body.at.y) - body.at.y <= STEP_UP {
            body.at.x = next.x;
            body.at.z = next.y;
        }
    }
    let pushed = push_out(world, body.at.xz());
    if floor(world, pushed, body.at.y) - body.at.y <= STEP_UP {
        body.at.x = pushed.x;
        body.at.z = pushed.y;
    }

    let floor = floor(world, body.at.xz(), body.at.y);
    body.at.y += body.velocity.y * dt;
    // While walking downhill, stay glued to small steps instead of falling off each one.
    let snap = body.grounded && body.velocity.y <= 0.0 && body.at.y - floor < STEP_UP;
    if body.at.y <= floor || snap {
        body.at.y = floor;
        body.velocity.y = 0.0;
        body.grounded = true;
    } else {
        body.grounded = false;
    }
}

fn floor(world: &Clearing, p: Vec2, feet: f32) -> f32 {
    [(0.0, 0.0), (RADIUS, 0.0), (-RADIUS, 0.0), (0.0, RADIUS), (0.0, -RADIUS)]
        .into_iter()
        .map(|(x, z)| world.floor(p.x + x * 0.7, p.y + z * 0.7, feet))
        .fold(f32::MIN, f32::max)
}

fn push_out(world: &Clearing, mut p: Vec2) -> Vec2 {
    for solid in &world.solids {
        let reach = solid.radius + RADIUS;
        let away = p - solid.at;
        if away.length_squared() < reach * reach {
            p = solid.at + away.normalize_or(Vec2::X) * reach;
        }
    }
    CENTRE + (p - CENTRE).clamp_length_max(EDGE)
}

fn heading(direction: Vec2) -> f32 {
    (-direction.x).atan2(-direction.y)
}

fn turn_towards(from: f32, to: f32, amount: f32) -> f32 {
    let gap = (to - from + PI).rem_euclid(TAU) - PI;
    from + gap * (1.0 - (-amount).exp())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn walks_from_the_spawn_through_the_heart_tree() {
        let world = Clearing::new(7);
        let mut body = Body::new(world.spawn);
        let mut crossed_bridge = false;
        for _ in 0..60 * 30 {
            let z = body.at.z - 1.0;
            let to = Vec2::new(world.terrain.path_x(z), z) - body.at.xz();
            let intent = Intent { walk: to.normalize_or_zero(), ..Default::default() };
            advance(&mut body, &intent, &world, DT);
            crossed_bridge |= body.at.y > world.bridge.y + 1.4;
            if body.at.z < world.heart_tree.z - 2.0 {
                break;
            }
        }
        assert!(crossed_bridge, "never got onto the bridge");
        assert!(body.at.z < world.heart_tree.z, "stopped at {}", body.at);
    }

    #[test]
    fn jumps_and_lands() {
        let world = Clearing::new(7);
        let mut body = Body::new(world.spawn);
        let start = body.at.y;
        advance(&mut body, &Intent { jump: true, ..Default::default() }, &world, DT);
        assert!(!body.grounded);
        let mut top = start;
        for _ in 0..90 {
            advance(&mut body, &Intent::default(), &world, DT);
            top = top.max(body.at.y);
        }
        assert!(top - start > 1.0);
        assert!(body.grounded && (body.at.y - start).abs() < 0.01);
    }

    #[test]
    fn trunks_are_solid() {
        let world = Clearing::new(7);
        let trunk = world.solids[0];
        let start = trunk.at + Vec2::new(0.0, trunk.radius + 2.0);
        let y = world.terrain.surface(start.x, start.y);
        let mut body = Body::new(bevy_math::Vec3::new(start.x, y, start.y));
        for _ in 0..120 {
            let intent = Intent { walk: Vec2::NEG_Y, ..Default::default() };
            advance(&mut body, &intent, &world, DT);
            assert!(body.at.xz().distance(trunk.at) > trunk.radius + RADIUS - 0.01);
        }
    }
}
