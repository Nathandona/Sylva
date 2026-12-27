//! A small arena for the tests of the rules of depth: a hero in an empty glade, and foes before them.

use crate::{
    Body, Intent, Place, Player, SimPlugin,
    arms::{Arms, Weapon},
    fight::{Fighter, Side, Vitals},
    foe::{Brain, foe},
    wild::Quiet,
};
use bevy_app::App;
use bevy_ecs::prelude::*;
use bevy_math::Vec3;
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use std::time::Duration;
use sylva_worldgen::{Dweller, World};

pub fn arena() -> (App, Entity, Vec3) {
    let mut app = App::new();
    let mut world = World::new(7);
    world.home_mut().lairs.clear();
    let spawn = world.home().spawn;
    app.insert_resource(Place(world))
        .insert_resource(Quiet)
        .add_plugins((TimePlugin, SimPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
    let hero = app
        .world_mut()
        .spawn((Player(0), Arms::new(Weapon::Staff), Body::new(spawn), Fighter::new(Side::Heroes), Vitals::hero(spawn)))
        .id();
    app.update();
    (app, hero, spawn)
}

/// A foe `gap` metres ahead of the spawn, which looks back at it.
pub fn facing(app: &mut App, spawn: Vec3, kind: Dweller, gap: f32) -> Entity {
    let home = spawn - Vec3::Z * gap;
    let foe = app.world_mut().spawn(foe(kind, home, 3)).id();
    app.world_mut().get_mut::<Body>(foe).unwrap().yaw = std::f32::consts::PI;
    foe
}

/// The same, which does nothing by itself.
pub fn dummy(app: &mut App, spawn: Vec3, kind: Dweller, gap: f32) -> Entity {
    let foe = facing(app, spawn, kind, gap);
    app.world_mut().entity_mut(foe).remove::<Brain>();
    foe
}

pub fn run(app: &mut App, ticks: usize) {
    (0..ticks).for_each(|_| app.update());
}

pub fn vitals(app: &App, who: Entity) -> Vitals {
    *app.world().get::<Vitals>(who).unwrap()
}

pub fn fighter(app: &App, who: Entity) -> &Fighter {
    app.world().get::<Fighter>(who).unwrap()
}

pub fn wish(app: &mut App, who: Entity, f: impl FnOnce(&mut Intent)) {
    f(&mut app.world_mut().get_mut::<Intent>(who).unwrap());
}
