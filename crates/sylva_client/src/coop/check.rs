//! `sylva --monkey coop`: the real game and a second copy with nothing to draw, on this computer,
//! with random keys. First the game is the guest, then it is the host, and the guest leaves and
//! comes back. Now and then the host holds still, and both sides are compared.

use super::{hosting, looking};
use crate::{menu::{Menu, Page}, settings::{Do, Settings}};
use bevy::{app::ScheduleRunnerPlugin, input::InputSystems, prelude::*, render::render_resource::TextureFormat, time::TimeUpdateStrategy};
use std::{process::Command, time::{Duration, Instant}};
use sylva_net::{Left, Me, Visitor, check};
use sylva_sim::{Body, Intent, Place, Player, SimSystems, arms::{Seed, Weapon}, fight::Vitals, foe::Foe, spell::SAP_MOST};
use sylva_worldgen::noise::hash;

const FRAME: Duration = Duration::from_nanos(16_666_667);
/// Seconds of play between two comparisons, and how long the keys rest and the host holds still.
const BETWEEN: u32 = 6 * 60;
const RESTS: u32 = 60;
const HOLDS: u32 = 40;
/// Comparisons of a visit.
const GUEST_ROUNDS: u32 = 4;
const HOST_ROUNDS: u32 = 2;

/// The two halves, each in a process of its own: an app is built to be a host or a guest.
pub fn run() {
    let exe = std::env::current_exe().expect("this program has a path");
    for half in ["coop-guest", "coop-host"] {
        let done = Command::new(&exe).args(["--monkey", half]).status().expect("the game starts again");
        if !done.success() {
            eprintln!("{half} failed");
            std::process::exit(1);
        }
    }
    println!("still together");
}

/// Set while the host of this window is held still to be compared.
#[derive(Resource)]
struct Held;

#[derive(Default)]
struct Other {
    app: Option<App>,
    /// The same fight without network, and the time each takes.
    alone: Option<App>,
    cost: (Duration, Duration, u32),
    /// Kilobytes a second received and sent by the guest, summed, and how many times.
    traffic: (f64, f64, u32),
    port: u16,
    frame: u32,
    visit: u32,
    clock: Option<Instant>,
}

fn visitor() -> Visitor {
    let mut brings = Visitor::default();
    brings.arms.gear.slots = 3;
    brings.arms.gear.kind = Weapon::Staff;
    for seed in [Seed::Frost, Seed::Ember, Seed::Thorn] {
        brings.arms.found.toggle(seed);
        brings.arms.plant(seed);
    }
    brings.health_most = 200.0;
    brings
}

pub fn play(hosts: bool) {
    let plugins = DefaultPlugins.set(AssetPlugin { file_path: crate::assets_dir().to_string_lossy().into_owned(), ..default() });
    let mut app = App::new();
    app.add_plugins(crate::capture::headless(plugins));
    let mut other = Other::default();
    app.insert_resource(Me(Player(0)));
    if hosts {
        app.add_plugins(sylva_sim::SimPlugin);
        other.port = sylva_net::host(&mut app, 0, check::SEED).expect("a free port");
        hosting(&mut app);
        app.configure_sets(FixedUpdate, SimSystems.run_if(not(resource_exists::<Held>)));
    } else {
        let (server, port) = check::server();
        other.port = port;
        other.app = Some(server);
        other.alone = Some(check::alone());
        sylva_net::join(&mut app, &format!("127.0.0.1:{port}"), visitor()).expect("an address");
        looking(&mut app);
    }
    let open = crate::journey::Open { slot: None, seed: if hosts { check::SEED } else { crate::journey::FIRST_SEED } };
    crate::game(&mut app, open, crate::chart::ChartPlugin { file: None, keeps: false }, crate::settings::SettingsPlugin { remembered: false, keeps: false });
    app.add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO))
        .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME));
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(Image::new_target_texture(64, 64, TextureFormat::Rgba8UnormSrgb, None));
    app.add_systems(PostStartup, move |mut commands: Commands, cameras: Query<Entity, With<Camera3d>>| {
        for camera in &cameras {
            commands.entity(camera).insert(bevy::camera::RenderTarget::from(target.clone()));
        }
    })
    .insert_non_send(other)
    // In place of the hands on the keyboard, after what reads the real one.
    .add_systems(PreUpdate, press.after(InputSystems));
    if hosts {
        app.add_systems(Last, drive_host);
    } else {
        app.add_systems(First, drive_guest);
    }
    let done = app.run();
    if done != AppExit::Success {
        std::process::exit(1);
    }
}

/// Where a visit is: the frame since the last comparison.
fn phase(frame: u32) -> u32 {
    frame % BETWEEN
}

/// Keys rest before the host holds still, and while it does.
fn resting(frame: u32) -> bool {
    phase(frame) >= BETWEEN - RESTS - HOLDS
}

fn holding(frame: u32) -> bool {
    phase(frame) >= BETWEEN - HOLDS
}

fn press(other: NonSend<Other>, mut keys: ResMut<ButtonInput<KeyCode>>, mut mouse: ResMut<ButtonInput<MouseButton>>, settings: Res<Settings>, menu: Res<Menu>) {
    let tick = other.frame as i32;
    let dice = |salt: i32| hash(tick, salt, 61);
    keys.clear();
    mouse.clear();
    if resting(other.frame) {
        keys.release_all();
        // Out of whatever board is open.
        if menu.is_open() && tick % 4 == 0 {
            keys.press(KeyCode::Escape);
        }
        return;
    }
    for (i, (what, ..)) in Do::ALL.into_iter().enumerate() {
        let (key, salt) = (settings.key(what), i as i32 * 2);
        let often = match what {
            Do::Bag | Do::Map => 0.002,
            Do::Ahead => 0.08,
            Do::Light | Do::Heavy | Do::Spell1 | Do::Spell2 | Do::Spell3 => 0.08,
            _ => 0.02,
        };
        if keys.pressed(key) && dice(salt) < 0.06 {
            keys.release(key);
        } else if dice(salt + 1) < often {
            keys.press(key);
        }
    }
    let menus = [KeyCode::Escape, KeyCode::Enter, KeyCode::ArrowDown, KeyCode::ArrowUp, KeyCode::ArrowLeft, KeyCode::ArrowRight];
    for (i, key) in menus.into_iter().enumerate() {
        keys.release(key);
        // Anywhere but on the way out of the game.
        let safe = key != KeyCode::Enter || menu.page != Some(Page::Pause) || menu.focus < 2;
        if safe && dice(60 + i as i32) < if menu.is_open() { 0.1 } else { 0.0 } {
            keys.press(key);
        }
    }
    if menu.page == Some(Page::Pause) && menu.focus >= 2 {
        keys.release(KeyCode::Space);
        keys.clear_just_pressed(KeyCode::Space);
    }
}

/// Keys of a hero that nothing draws: walks, rolls, jumps and strikes.
fn wander(world: &mut World, who: Player, frame: u32) {
    let rests = resting(frame);
    let mut heroes = world.query::<(&Player, &mut Intent)>();
    let Some((_, mut key)) = heroes.iter_mut(world).find(|(player, _)| **player == who) else { return };
    let dice = |salt: i32| hash(frame as i32, who.0 as i32, salt);
    let walk = Vec2::from_angle(hash((frame / 40) as i32, who.0 as i32, 18) * std::f32::consts::TAU);
    *key = if rests { default() } else {
        Intent {
            walk: walk * 0.6, face: Some(walk), look: Some(walk),
            attack: dice(1) < 0.07, heavy: dice(2) < 0.02, roll: dice(3) < 0.01, jump: dice(4) < 0.01,
            cast: (dice(5) < 0.03).then(|| (dice(6) * 3.0) as u8), ..default()
        }
    };
}

/// Now and then both heroes are put beside a foe, so that there is a fight to see, and their
/// sap comes back.
fn stir(world: &mut World, frame: u32) {
    let mut heroes = world.query_filtered::<&mut Vitals, With<Player>>();
    if frame % 90 == 0 {
        heroes.iter_mut(world).for_each(|mut vitals| vitals.sap = SAP_MOST);
    }
    if frame % 240 != 60 {
        return;
    }
    let foes: Vec<Vec3> = world.query_filtered::<&Body, With<Foe>>().iter(world).map(|body| body.at).collect();
    let Some(&at) = foes.get((hash(frame as i32, 3, 9) * foes.len() as f32) as usize) else { return };
    let ground = world.resource::<Place>().0.floor(at.x + 2.5, at.z + 1.0, at.y);
    let spot = Vec3::new(at.x + 2.5, ground + 0.1, at.z + 1.0);
    let mut bodies = world.query::<(&Player, &mut Body)>();
    for (player, mut body) in bodies.iter_mut(world) {
        *body = Body::new(spot + Vec3::X * player.0 as f32);
    }
}

fn heroes(world: &mut World) -> usize {
    world.query::<&Player>().iter(world).count()
}

/// Both sides must tell the same, and every press of the guest must have been used once.
fn compare(host: &mut World, guest: &mut World, sent: u64, when: &str) -> bool {
    let wrong = check::differences(host, guest);
    let used = sylva_net::presses(host);
    let foes = host.query::<&Foe>().iter(host).count();
    println!("{when}: {} heroes, {foes} foes, {used} presses used of {sent} sent, {} differences", heroes(host), wrong.len());
    for line in wrong.iter().take(8) {
        println!("  {line}");
    }
    wrong.is_empty() && used == sent && heroes(host) == 2
}

/// One frame of the game lasts a tick, as when it is played.
fn pace(other: &mut Other) {
    let start = *other.clock.get_or_insert_with(Instant::now);
    std::thread::sleep((start + FRAME * other.frame).saturating_duration_since(Instant::now()));
}

/// The window is the guest, the host is beside it.
fn drive_guest(world: &mut World) {
    let mut other = world.remove_non_send::<Other>().expect("put there");
    pace(&mut other);
    let mut host = other.app.take().expect("put there");
    let joined = world.resource::<Me>().0 != Player(u8::MAX);
    let end = BETWEEN * GUEST_ROUNDS;
    if !joined {
        host.update();
        assert!(other.clock.expect("set").elapsed() < Duration::from_secs(10), "never joined");
    } else if other.frame < end {
        other.frame += 1;
        let frame = other.frame;
        if holding(frame) {
            // Held, but not stopped: what it last saw must still be told.
            host.world_mut().insert_resource(check::Held);
            host.update();
        } else {
            host.world_mut().remove_resource::<check::Held>();
            wander(host.world_mut(), Player(0), frame);
            stir(host.world_mut(), frame);
            let before = Instant::now();
            host.update();
            other.cost.0 += before.elapsed();
            let alone = other.alone.as_mut().expect("put there");
            wander(alone.world_mut(), Player(0), frame);
            wander(alone.world_mut(), Player(1), frame);
            stir(alone.world_mut(), frame);
            let before = Instant::now();
            alone.update();
            other.cost.1 += before.elapsed();
            other.cost.2 += 1;
            let (received, sent) = sylva_net::traffic(world);
            other.traffic.0 += received / 1000.0;
            other.traffic.1 += sent / 1000.0;
            other.traffic.2 += 1;
        }
        if phase(frame) == BETWEEN - 1 {
            let sent = sylva_net::presses(world);
            if !compare(host.world_mut(), world, sent, &format!("guest, {} s", frame / 60)) {
                world.write_message(AppExit::error());
            }
        }
        if frame == end {
            let (with, without, frames) = other.cost;
            let ms = |time: Duration| time.as_secs_f64() * 1000.0 / frames as f64;
            println!("Host frame: {:.3} ms of rules and network with the guest, {:.3} ms of rules alone.", ms(with), ms(without));
            let samples = other.traffic.2.max(1) as f64;
            println!("The guest receives {:.1} kB/s and sends {:.1} kB/s.", other.traffic.0 / samples, other.traffic.1 / samples);
            sylva_net::stop(host.world_mut());
        }
    } else {
        other.frame += 1;
        host.update();
        if let Some(left) = world.get_resource::<Left>() {
            println!("The host left: {}", left.0);
            world.write_message(if left.0 == "The host ended the game." { AppExit::Success } else { AppExit::error() });
        } else if other.frame > end + 120 {
            println!("The guest did not hear the host leave");
            world.write_message(AppExit::error());
        }
    }
    other.app = Some(host);
    world.insert_non_send(other);
}

/// The window is the host, the guest comes, leaves and comes again.
fn drive_host(world: &mut World) {
    let mut other = world.remove_non_send::<Other>().expect("put there");
    pace(&mut other);
    let end = BETWEEN * HOST_ROUNDS;
    match other.app.take() {
        None if other.frame == 0 || other.frame > end + 30 => {
            if other.visit == 2 {
                println!("The guest left twice, and the host plays on.");
                world.write_message(AppExit::Success);
            } else {
                assert_eq!(heroes(world), 1, "a guest's hero stayed behind");
                // Presses of those who left go with them.
                other.app = Some(check::visitor(other.port, visitor()));
                (other.frame, other.visit) = (1, other.visit + 1);
                other.clock = None;
                world.remove_resource::<Held>();
            }
        }
        None => other.frame += 1,
        Some(mut guest) => {
            other.frame += 1;
            let frame = other.frame;
            let me = guest.world().resource::<Me>().0;
            wander(guest.world_mut(), me, frame);
            if holding(frame) {
                world.insert_resource(Held);
            } else {
                world.remove_resource::<Held>();
                stir(world, frame);
            }
            guest.update();
            if me == Player(u8::MAX) {
                other.frame = 1;
            }
            if phase(frame) == BETWEEN - 1 {
                let sent = sylva_net::presses(guest.world_mut());
                if !compare(world, guest.world_mut(), sent, &format!("host, visit {}, {} s", other.visit, frame / 60)) {
                    world.write_message(AppExit::error());
                }
            }
            if frame < end {
                other.app = Some(guest);
            } else {
                sylva_net::leave(guest.world_mut());
                guest.update();
            }
        }
    }
    world.insert_non_send(other);
}
