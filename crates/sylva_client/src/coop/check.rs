//! `sylva --monkey coop`: the real game and a second copy with nothing to draw, on this computer,
//! with random keys. First the game is the guest: it wins something in the other's world, goes
//! home, comes back and is sent home when that world closes. Then it is the host, and the guest
//! leaves and comes back. Now and then the host holds still, and both sides are compared. Heroes
//! and worlds are real files, in a folder of their own that is thrown away.

use super::{Ask, Session};
use crate::{journey, menu::{Menu, Page}, save, settings::{Do, Settings}};
use bevy::{app::ScheduleRunnerPlugin, input::InputSystems, prelude::*, render::render_resource::TextureFormat, time::TimeUpdateStrategy};
use std::{path::PathBuf, process::Command, time::{Duration, Instant}};
use sylva_net::{Identity, Line, Loss, Me, Visiting, Visitor, Where, check};
use sylva_sim::{Body, Intent, Place, Player, SimSystems, arms::{Arms, Seed, Weapon}, fight::Vitals, foe::Foe, spell::SAP_MOST};
use sylva_worldgen::noise::hash;

const FRAME: Duration = Duration::from_nanos(16_666_667);
/// Seconds of play between two comparisons, and how long the keys rest and the host holds still.
const BETWEEN: u32 = 6 * 60 + 30;
/// A foe far from every guest is told of every 45 ticks, and drawn a little in the past: any shorter
/// and its last steps are taken for a difference.
const RESTS: u32 = 60;
const HOLDS: u32 = 70;
/// Comparisons of a visit.
const GUEST_ROUNDS: u32 = 2;
const HOST_ROUNDS: u32 = 2;

/// The two halves, each in a process of its own, with a folder of saves of its own.
pub fn run() {
    let exe = std::env::current_exe().expect("this program has a path");
    for half in ["coop-guest", "coop-host"] {
        let folder = std::env::temp_dir().join(format!("sylva-{half}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let done = Command::new(&exe).args(["--monkey", half]).env("XDG_DATA_HOME", &folder).env("APPDATA", &folder).status().expect("the game starts again");
        let _ = std::fs::remove_dir_all(&folder);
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
    /// Frames spent waiting for the other side.
    waited: u32,
    /// The hero and the world of this window, on disk.
    files: (PathBuf, PathBuf),
    /// One's own world as it was on the way out: a visit must not change it.
    own: Option<Vec<u8>>,
}

/// What the host of a visit gives its guest, to be found again at home.
const WON: [Seed; 3] = [Seed::Frost, Seed::Ember, Seed::Thorn];

fn visitor() -> Visitor {
    let mut brings = Visitor::default();
    brings.arms.gear.slots = 3;
    brings.arms.gear.kind = Weapon::Staff;
    for seed in WON {
        brings.arms.found.toggle(seed);
        brings.arms.plant(seed);
    }
    brings.health_most = 200.0;
    brings
}

pub fn play(hosts: bool) {
    // Never the real saves.
    let root = journey::root().filter(|root| root.starts_with(std::env::temp_dir())).expect("run `--monkey coop`, which gives each half a folder of its own");
    let made = journey::new_hero(&root, 1, "Monkey").and_then(|()| journey::new_world(&root, 1, journey::FIRST_SEED));
    made.expect("a hero and a world");
    let seed = journey::card(&root, journey::Shelf::Worlds, 1).seed;
    let open = journey::Open { hero: Some(1), world: Some(1), seed };
    let files = journey::files(&root, open).expect("both were just made");

    let plugins = DefaultPlugins.set(AssetPlugin { file_path: crate::assets_dir().to_string_lossy().into_owned(), ..default() });
    let mut app = App::new();
    app.add_plugins(crate::capture::headless(plugins));
    let (roster, seat) = save::prepare(&files.0, &files.1, journey::card(&root, journey::Shelf::Worlds, 1).id);
    // Nothing of a check goes to the internet.
    app.insert_resource(sylva_net::link::Ways { internet: false, ..default() });
    app.insert_resource(roster).insert_resource(Me(seat));
    let mut other = Other { files: files.clone(), ..default() };
    if hosts {
        app.configure_sets(FixedUpdate, SimSystems.run_if(not(resource_exists::<Held>)));
    } else {
        let (server, port) = check::server();
        other.port = port;
        other.app = Some(server);
        other.alone = Some(check::alone());
    }
    crate::game(&mut app, open, crate::chart::ChartPlugin { file: None, keeps: false }, crate::settings::SettingsPlugin { remembered: false, keeps: false });
    app.add_plugins((save::SavePlugin { keeps: true, files: Some(files) }, ScheduleRunnerPlugin::run_loop(Duration::ZERO)))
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
        app.add_systems(PostStartup, (|world: &mut World| {
            sylva_net::host(world, Some(0)).expect("a free port");
            let Line::Open { port, .. } = world.resource::<Line>() else { panic!("the world is not open") };
            let port = *port;
            world.non_send_mut::<Other>().port = port;
        })
        .after(save::load))
        .add_systems(Last, drive_host);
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
    // Not opened to more friends, nor closed.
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

/// The hero of the guest, as the host has them.
fn guest_of(host: &mut World) -> Option<Mut<'_, Arms>> {
    host.query_filtered::<(&Player, &mut Arms), With<Identity>>().iter_mut(host).find(|(player, _)| player.0 != 0).map(|(_, arms)| arms)
}

fn found(arms: &Arms) -> bool {
    WON.iter().all(|seed| arms.found.has(*seed))
}

/// The window is the guest, the host is beside it.
fn drive_guest(world: &mut World) {
    let mut other = world.remove_non_send::<Other>().expect("put there");
    pace(&mut other);
    let mut host = other.app.take().expect("put there");
    let there = world.contains_resource::<Visiting>();
    let end = BETWEEN * GUEST_ROUNDS;
    let ask = |world: &mut World, ask: Ask| world.resource_mut::<Session>().ask = Some(ask);
    let fail = |world: &mut World, why: &str| {
        println!("{why}");
        world.write_message(AppExit::error());
    };
    let join = Ask::Join { hero: Some(1), to: Where::Direct(([127, 0, 0, 1], other.port).into()) };
    // The stages: 0 sets out, 1 first visit, 2 on the way home, 3 second visit, 5 the line is cut,
    // 4 the world closes.
    match other.visit {
        0 => {
            ask(world, join);
            (other.visit, other.frame) = (1, 0);
        }
        1 | 3 if !there && other.frame == 0 => {
            host.update();
            other.waited += 1;
            if other.waited > 600 {
                fail(world, "never got in");
            }
        }
        visit @ (1 | 3) => {
            if other.frame == 0 {
                (other.waited, other.clock) = (0, None);
                if visit == 1 {
                    other.own = std::fs::read(&other.files.1).ok();
                }
            }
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
            if frame == 30 {
                match guest_of(host.world_mut()) {
                    Some(mut arms) if visit == 1 => {
                        arms.gear = visitor().arms.gear.clone();
                        for seed in WON {
                            if !arms.found.has(seed) {
                                arms.found.toggle(seed);
                                arms.plant(seed);
                            }
                        }
                    }
                    Some(arms) if !found(&arms) => fail(world, "the guest came back without what they had won"),
                    Some(_) => println!("guest: came back with what was won"),
                    None => fail(world, "the host has no hero for the guest"),
                }
            }
            if phase(frame) == BETWEEN - 1 {
                let sent = sylva_net::presses(world);
                if !compare(host.world_mut(), world, sent, &format!("guest, visit {}, {} s", visit / 2 + 1, frame / 60)) {
                    world.write_message(AppExit::error());
                }
            }
            if frame == end {
                (other.visit, other.frame, other.waited) = (visit + 1, 0, 0);
                if visit == 1 {
                    ask(world, Ask::GoHome);
                } else {
                    let (with, without, frames) = other.cost;
                    let ms = |time: Duration| time.as_secs_f64() * 1000.0 / frames as f64;
                    println!("Host frame: {:.3} ms of rules and network with the guest, {:.3} ms of rules alone.", ms(with), ms(without));
                    let samples = other.traffic.2.max(1) as f64;
                    println!("The guest receives {:.1} kB/s and sends {:.1} kB/s.", other.traffic.0 / samples, other.traffic.1 / samples);
                    // As if the line had gone: the window is to find its way back by itself.
                    other.visit = 5;
                    world.insert_resource(Line::Lost(Loss::Cut));
                }
            }
        }
        5 => {
            host.update();
            other.waited += 1;
            let boarded = world.resource::<Menu>().page == Some(Page::Lost);
            if other.waited == 2 && !boarded {
                fail(world, "a cut line was not told");
            }
            let back = !boarded && there && *world.resource::<Line>() == Line::Joined;
            if other.waited > 2 && back && heroes(host.world_mut()) == 2 {
                if guest_of(host.world_mut()).is_some_and(|arms| found(&arms)) {
                    println!("guest: found the way back after the line was cut");
                    sylva_net::close(host.world_mut());
                    (other.visit, other.waited) = (4, 0);
                } else {
                    fail(world, "came back from a cut line without what they had");
                }
            } else if other.waited > 1800 {
                fail(world, "never found the way back");
            }
        }
        visit => {
            host.update();
            other.waited += 1;
            // A moment for the news to travel.
            if other.waited > 30 && !there {
                let kept = save::visitor(&other.files.0);
                if !found(&kept.arms) {
                    fail(world, "what was won is not in the hero's file");
                } else if std::fs::read(&other.files.1).ok() != other.own {
                    fail(world, "a visit wrote into one's own world");
                } else if visit == 2 {
                    assert_eq!(heroes(host.world_mut()), 1, "a guest's hero stayed behind");
                    println!("guest: home, with what was won in the hero's file and nothing in the world");
                    ask(world, join);
                    (other.visit, other.frame, other.waited) = (3, 0, 0);
                } else {
                    println!("guest: sent home when the world closed");
                    world.write_message(AppExit::Success);
                }
            } else if other.waited > 600 {
                fail(world, "never got home");
            }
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
                sylva_net::close(world);
                save::keep_now(world);
                let seats = save::prepare(&other.files.0, &other.files.1, 0).0.heroes.len();
                assert_eq!(seats, 2, "the guest has one place in the world, however often they come");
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
                sylva_net::close(guest.world_mut());
                guest.update();
            }
        }
    }
    world.insert_non_send(other);
}
