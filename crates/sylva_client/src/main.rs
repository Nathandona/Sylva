mod arena;
#[cfg(test)]
mod audit;
mod blades;
mod board;
mod boulder;
mod camera;
mod canyonfolk;
mod capture;
mod cast;
mod chart;
mod chest;
mod cloth;
mod clothes;
mod countries;
mod coop;
use sylva_net::Me;
mod damp;
mod effects;
mod endtry;
mod fauna;
mod finale;
mod bossbar;
mod garden;
mod gardenerfolk;
mod gardenermarks;
mod finds;
mod firsttree;
mod fade;
mod flash;
mod flask;
mod gifts;
mod glider;
mod goal;
mod grown;
mod heights;
mod hero;
mod hollow;
mod hud;
mod journey;
mod letters;
mod look;
mod magic;
mod lineup;
mod menu;
mod meshing;
mod mist;
mod mixer;
mod monkey;
mod swap;
mod mushroomfolk;
mod music;
mod notice;
mod poise;
mod relief;
mod remnant;
mod rest;
mod roles;
mod row;
mod save;
mod scene;
mod seeds;
mod settings;
mod shatter;
mod signs;
mod skyfolk;
mod sound;
mod spells;
mod stage;
mod stream;
mod strider;
mod synth;
mod thistle;
mod tips;
mod title;
mod titles;
mod wanderer;
mod weather;
mod words;

use bevy::{prelude::*, window::PresentMode};
use std::path::PathBuf;

/// Where biomes and shaders live: next to the game once shipped, in the repository before.
pub fn assets_dir() -> PathBuf {
    let shipped = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("assets")));
    shipped
        .filter(|dir| dir.is_dir())
        .unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets")))
}

/// Land is built and thrown away on every core as one walks. Left alone, glibc keeps what was freed
/// for later, and the game takes half a gigabyte more than it needs.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn give_memory_back() {
    unsafe extern "C" {
        fn mallopt(what: i32, value: i32) -> i32;
    }
    const TRIM_THRESHOLD: i32 = -1;
    const MMAP_THRESHOLD: i32 = -3;
    // SAFETY: called before any other thread exists, with options that glibc documents.
    unsafe {
        mallopt(TRIM_THRESHOLD, 1 << 20);
        mallopt(MMAP_THRESHOLD, 1 << 18);
    }
}

/// Everything of the game that draws and listens, whoever runs the rules.
fn game(app: &mut App, open: journey::Open, chart: chart::ChartPlugin, settings: settings::SettingsPlugin) {
    app.add_plugins((
        look::LookPlugin,
        (scene::ScenePlugin { seed: open.seed }, journey::JourneyPlugin { open }, weather::WeatherPlugin, stream::StreamPlugin, skyfolk::SkyfolkPlugin, canyonfolk::CanyonfolkPlugin, damp::DampPlugin, mushroomfolk::MushroomfolkPlugin, fauna::FaunaPlugin, mist::MistPlugin),
        camera::CameraPlugin,
        hero::HeroPlugin,
        (hollow::HollowPlugin, thistle::ThistlePlugin, boulder::BoulderPlugin, gifts::GiftPlugin),
        effects::EffectsPlugin,
        (magic::MagicPlugin, cast::CastPlugin, blades::BladesPlugin, rest::RestPlugin, chest::ChestPlugin, grown::GrownPlugin, finds::FindsPlugin),
        (hud::HudPlugin, board::BoardPlugin, menu::MenuPlugin, notice::NoticePlugin, tips::TipsPlugin, goal::GoalPlugin),
        (chart, relief::ReliefPlugin),
        settings,
        (shatter::ShatterPlugin, signs::SignsPlugin, arena::ArenaPlugin, row::RowPlugin, remnant::RemnantPlugin),
        (poise::PoisePlugin, roles::RolesPlugin, strider::StriderPlugin, spells::SpellsPlugin),
        (firsttree::FirstTreePlugin, finale::FinalePlugin, gardenerfolk::GardenerfolkPlugin, garden::GardenPlugin, bossbar::BossBarPlugin, glider::GliderPlugin),
    ));
}

fn main() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    give_memory_back();
    let together = std::env::args().nth(1).as_deref() == Some("--capture") && std::env::args().nth(3).as_deref() == Some("coop");
    let mut args = std::env::args().skip(1);
    let (mut motion, mut monkey, mut tried, mut walks, mut flashes, mut swaps) = (false, None, None, false, false, false);
    let (mut host, mut join) = (None, None);
    let folder = match args.next().as_deref() {
        Some(option @ ("--capture" | "--motion")) => {
            motion = option == "--motion";
            Some(PathBuf::from(args.next().unwrap_or("captures".into())))
        }
        Some("--monkey") => {
            let which = args.next();
            match which.as_deref() {
                Some("coop") => return coop::check::run(),
                Some("coop-guest") => return coop::check::play(false),
                Some("coop-host") => return coop::check::play(true),
                _ => {}
            }
            walks = which.as_deref() == Some("title");
            flashes = which.as_deref() == Some("flash");
            swaps = which.as_deref() == Some("swap");
            monkey = Some(which.and_then(|seed| seed.parse().ok()).unwrap_or(1));
            Some(PathBuf::new())
        }
        Some("--host") => {
            host = Some(args.next().map_or(Ok(sylva_net::PORT), |port| port.parse()).unwrap_or_else(|_| {
                eprintln!("Use --host followed by a UDP port.");
                std::process::exit(2)
            }));
            None
        }
        Some("--join") => {
            join = Some(args.next().unwrap_or_default());
            None
        }
        Some("--try") => {
            tried = Some(args.next().unwrap_or_default());
            None
        }
        Some(other) => {
            eprintln!("unknown option {other}. Usage: sylva [--try glide|ending|gardener|new|wild|frost|thorn|bloom|ember|gale|armor|spells|dusk|night|rain | --capture <folder> [frost|thorn|bloom|ember|gale|spells|dusk|night|rain] [view...] | --motion <folder> [act...] | --monkey [seed|title|flash|swap]]");
            std::process::exit(2);
        }
        None => None,
    };

    // A journey is only kept in a game that is played: --try reads the last one and writes nothing,
    // pictures and tests read none.
    if walks && std::env::var_os("XDG_DATA_HOME").is_none_or(|folder| folder.is_empty()) {
        eprintln!("--monkey title writes and erases journeys: set XDG_DATA_HOME to a folder with a copy of a save");
        std::process::exit(2);
    }
    let real = folder.is_none() || walks;
    let plays = real && tried.is_none() && join.is_none();
    let root = real.then(journey::root).flatten();
    if plays
        && let Some(root) = &root
        && let Err(error) = journey::migrate(root)
    {
        eprintln!("the old save could not be copied into a journey: {error}");
    }
    let slot = root.as_deref().filter(|_| tried.as_deref() != Some("new")).and_then(journey::last);
    let slot = if host.is_some() && slot.is_none() && let Some(root) = &root {
        journey::begin(root, 1, journey::FIRST_SEED).map_err(|err| eprintln!("Could not start the host journey: {err}")).ok().map(|_| 1)
    } else { slot };
    let journey_file = |file: fn(&std::path::Path, usize) -> PathBuf| root.as_deref().zip(slot).map(|(root, slot)| file(root, slot));
    // Before the first save of all, the one of old is read where it lies.
    let saved = journey_file(journey::save_file).or_else(|| (tried.as_deref() != Some("new") && !plays).then(|| save::file("save.ron")).flatten());
    let map = journey_file(journey::map_file).or_else(|| (tried.as_deref() != Some("new") && !plays).then(|| save::file("map.ron")).flatten());
    // Pictures and tests can be taken in another world.
    let asked = std::env::var("SYLVA_SEED").ok().filter(|_| !real).and_then(|seed| seed.parse().ok());
    // A guest reads their hero from their journey, and then has none to write into.
    let open = journey::Open { slot: slot.filter(|_| join.is_none()), seed: root.as_deref().zip(slot).map_or(asked.unwrap_or(journey::FIRST_SEED), |(root, slot)| journey::seed(root, slot)) };

    let plugins = DefaultPlugins.set(AssetPlugin {
        file_path: assets_dir().to_string_lossy().into_owned(),
        ..default()
    });
    let mut app = App::new();
    if folder.is_some() {
        app.add_plugins(capture::headless(plugins));
    } else {
        app.add_plugins(plugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Sylva".into(),
                // How a Linux desktop finds the icon: see `assets/icon/install.sh`.
                name: Some("sylva".into()),
                present_mode: PresentMode::AutoVsync,
                ..default()
            }),
            ..default()
        }));
    }
    app.insert_resource(Me(sylva_sim::Player(0)));
    if together {
        coop::picture(&mut app);
    } else if let Some(address) = &join {
        if let Err(err) = sylva_net::join(&mut app, address, save::visiting(saved.as_deref())) {
            eprintln!("Could not join {address}: {err}. Use --join 127.0.0.1:47631.");
            return;
        }
        coop::visiting(&mut app);
    } else {
        app.add_plugins(sylva_sim::SimPlugin);
        if let Some(port) = host {
            match sylva_net::host(&mut app, port, open.seed) {
                Ok(port) => {
                    println!("Hosting Sylva on UDP port {port}");
                    if let sylva_net::link::Line::Open { code: Some(code), .. } = app.world().resource::<sylva_net::link::Line>() {
                        println!("Code to join: {code}");
                    }
                    coop::hosting(&mut app);
                }
                Err(err) => { eprintln!("Could not host the game: {err}"); return }
            }
        }
    }
    game(
        &mut app,
        open,
        chart::ChartPlugin { file: map.filter(|_| real && join.is_none()), keeps: plays },
        settings::SettingsPlugin { remembered: folder.is_none(), keeps: join.is_none() },
    );
    // Pictures are taken in silence. The monkey hears nothing, but what it would have heard is mixed and timed.
    if folder.is_none() || monkey.is_some() {
        app.add_plugins(sound::SoundPlugin { counted: monkey.is_some() });
    }
    if real {
        // Every game finds something else.
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |now| now.as_nanos() as u32);
        app.insert_resource(sylva_sim::loot::Luck::new(now));
        // Without the save, everything starts over, and the save stays as it is.
        if join.is_none() && tried.as_deref() != Some("new") {
            app.add_plugins(save::SavePlugin { keeps: plays, file: saved });
        }
        if plays {
            app.add_plugins(title::TitlePlugin { root: root.clone(), opens: host.is_none() });
        }
        if let Some(tried) = tried {
            match tried.as_str() {
                "glide" => app.add_systems(PostStartup, glider::try_out.after(save::load)),
                "ending" | "gardener" => app.add_systems(PostStartup, endtry::try_out(tried == "gardener").after(save::load)),
                _ => app.add_systems(PostStartup, grown::try_out(&tried).after(save::load)),
            };
        }
    }
    if let Some(folder) = folder {
        if together {
            capture::install_bare(&mut app, folder);
        } else if walks {
            title::walk::install(&mut app, root.expect("checked above"));
        } else if flashes {
            flash::install(&mut app);
        } else if swaps {
            swap::install(&mut app);
        } else if let Some(seed) = monkey {
            monkey::install(&mut app, seed);
        } else if motion {
            app.insert_resource(capture::Acts(args.collect()));
            capture::install_motion(&mut app, folder);
        } else {
            let mut rest: Vec<String> = args.collect();
            if let Some(place) = rest.iter().position(|word| ["wild", "spells", "frost", "thorn", "bloom", "ember", "gale", "dusk", "night", "rain"].contains(&word.as_str())) {
                app.add_systems(PostStartup, grown::try_out(&rest.remove(place)));
            }
            if rest.iter().any(|word| word.starts_with("title")) {
                app.add_plugins(title::TitlePlugin { root: None, opens: false });
            }
            // The end has pictures of its own: `sylva --capture <folder> ending [shot...]`.
            if let Some(place) = rest.iter().position(|word| word == "ending") {
                rest.remove(place);
                capture::install_bare(&mut app, folder);
                endtry::install(&mut app, rest);
            } else {
                capture::install(&mut app, folder, rest);
            }
        }
    }
    app.run();
}
