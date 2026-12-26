//! The rules of the game. Runs on a fixed tick and never touches rendering or devices:
//! players send an `Intent`, the simulation decides what happens. A co-op server will run
//! this same crate, so nothing here may assume there is only one player.

pub mod movement;

use bevy_app::{App, FixedUpdate, Plugin};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3};
use bevy_time::{Fixed, Time};
use sylva_worldgen::Clearing;

pub const TICKS_PER_SECOND: f64 = 60.0;

pub struct SimPlugin;

impl Plugin for SimPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .add_systems(FixedUpdate, movement::step.in_set(SimSystems));
    }
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct SimSystems;

/// The place everyone is in.
#[derive(Resource)]
pub struct Place(pub Clearing);

/// Identifies whose body this is.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Player(pub u8);

/// What a player wants to do. The only thing a client may write.
#[derive(Component, Clone, Copy, Default, Debug)]
pub struct Intent {
    /// Direction on the ground (x, z), at most 1 long.
    pub walk: Vec2,
    pub run: bool,
    /// Presses stay set until a tick has used them, so none is lost between ticks.
    pub jump: bool,
    /// The jump key is still down: letting go early makes a lower jump.
    pub jump_held: bool,
    pub roll: bool,
}

#[derive(Component, Clone, Copy, Debug)]
#[require(Intent)]
pub struct Body {
    pub at: Vec3,
    /// Position one tick ago, for smooth drawing between ticks.
    pub before: Vec3,
    pub velocity: Vec3,
    /// Heading in radians, 0 looks towards -z.
    pub yaw: f32,
    pub grounded: bool,
    /// Seconds left in which a jump is still allowed after leaving the ground.
    pub footing: f32,
    /// Seconds left in which a jump asked for too early still counts.
    pub jump_asked: f32,
    /// Seconds left in the current roll.
    pub roll: f32,
    pub roll_rest: f32,
}

impl Body {
    pub fn new(at: Vec3) -> Self {
        Self {
            at,
            before: at,
            velocity: Vec3::ZERO,
            yaw: 0.0,
            grounded: true,
            footing: 0.0,
            jump_asked: 0.0,
            roll: 0.0,
            roll_rest: 0.0,
        }
    }

    pub fn forward(&self) -> Vec2 {
        Vec2::new(-self.yaw.sin(), -self.yaw.cos())
    }
}
