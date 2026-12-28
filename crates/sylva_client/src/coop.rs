//! A visit never opens a save or a chart for writing.
use crate::{journey, menu::Menu, notice::{Notice, Notices}, scene, stream};
pub mod check;
use bevy::{ecs::system::RunSystemOnce, prelude::*};
use sylva_net::{Left, Received, Seed};
use sylva_sim::Place;

pub fn visiting(app: &mut App) {
    looking(app);
    // Whoever closes the game says goodbye, so that the host does not wait for them.
    app.add_systems(Last, (sylva_net::leave.run_if(on_message::<AppExit>), return_home));
}

/// A guest's window, without the way back to the title screen.
fn looking(app: &mut App) {
    app.add_systems(PreUpdate, (arrive.after(Received).run_if(resource_added::<Seed>), rest.after(crate::menu::MenuSystems)));
}

fn arrive(world: &mut World) {
    let seed = world.resource::<Seed>().0;
    world.resource_mut::<journey::Open>().seed = seed;
    stream::restart(world, sylva_worldgen::Terrain { seed });
    let plants = world.resource::<Place>().0.home().placements.clone();
    stream::plant(world, plants);
    let old: Vec<_> = world.query_filtered::<Entity, With<journey::Bound>>().iter(world).collect();
    for entity in old { let _ = world.try_despawn(entity); }
    world.run_system_once(scene::bridge).unwrap();
    world.run_system_once(crate::rest::grow).unwrap();
    world.resource_mut::<Notices>().waiting.push_front(Notice::Guest);
}

// Start a clean title with the local journey and the normal simulation.
// No guest entities, remote resources or network schedules survive the visit.
fn return_home(world: &mut World) {
    if !world.resource::<Menu>().leave && !world.contains_resource::<Left>() { return }
    let message = world.get_resource::<Left>().map_or("You left the host's world.", |left| left.0);
    sylva_net::leave(world);
    if let Ok(exe) = std::env::current_exe() {
        let mut title = std::process::Command::new(exe);
        title.env("SYLVA_RETURN", message);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            error!("Could not return to the title screen: {}", title.exec());
        }
        #[cfg(not(unix))]
        if let Err(err) = title.spawn() { error!("Could not return to the title screen: {err}"); }
    }
    world.write_message(AppExit::Success);
}

/// A real guest view, including the first exchange of the seed and the
/// conversion from server entities to the ones that own the drawn limbs.
pub fn picture(app: &mut App) {
    use bevy::{render::view::screenshot::{Screenshot, save_to_disk}, time::TimeUpdateStrategy};
    use sylva_sim::{Body, Player};
    let (server, port) = sylva_net::check::server();
    sylva_net::join(app, &format!("127.0.0.1:{port}"), default()).unwrap();
    looking(app);
    app.insert_non_send(server)
        .insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / 60.0)))
        .add_systems(First, |mut server: NonSendMut<App>| {
            server.update();
            let world = server.world_mut();
            let mut heroes = world.query::<(&Player, &mut Body)>();
            if heroes.iter(world).count() == 2 {
                let at = world.resource::<Place>().0.home().steps[0].at;
                for (player, mut body) in heroes.iter_mut(world) {
                    let side = if player.0 == 0 { 1.5 } else { 0.0 };
                    body.at = at + Vec3::new(side, 0.0, 2.0 - side * 0.5);
                    body.before = body.at;
                }
            }
        })
        .add_systems(Update, |mut commands: Commands, capture: Res<crate::capture::Capture>,
            heroes: Query<(), With<crate::hero::Hero>>, mut frame: Local<u32>, mut exit: MessageWriter<AppExit>| {
            if heroes.iter().count() != 2 { return }
            *frame += 1;
            let file = capture.folder.join("coop.png");
            if *frame == 1 { let _ = std::fs::remove_file(&file); }
            if *frame == 100 {
                commands.spawn(Screenshot::image(capture.target.clone())).observe(save_to_disk(file.clone()));
            }
            // It is written from another thread: not before it is there.
            if *frame > 125 && (file.exists() || *frame > 1000) { exit.write(AppExit::Success); }
        });
}

pub fn hosting(app: &mut App) {
    app.add_systems(PreUpdate, (sylva_net::stop.run_if(resource_added::<journey::AtTitle>), rest.after(crate::menu::MenuSystems)))
        // Whoever closes the game says goodbye, or the guests would wait for it.
        .add_systems(Last, sylva_net::stop.run_if(on_message::<AppExit>));
}

/// The last held direction must not keep a hero walking through an open bag.
fn rest(menu: Res<Menu>, me: Res<crate::Me>, mut heroes: Query<(&sylva_sim::Player, &mut sylva_sim::Intent)>) {
    if !menu.is_open() { return }
    if let Some((_, mut key)) = heroes.iter_mut().find(|(player, _)| **player == me.0) {
        key.walk = Vec2::ZERO;
        key.run = false;
        key.heavy_held = false;
        key.jump_held = false;
        key.face = None;
    }
}
