mod arena;
#[cfg(test)]
mod audit;
mod blades;
mod board;
mod boulder;
mod camera;
mod canyonfolk;
mod capture;
mod caravan;
mod shrine;
mod cast;
mod chart;
mod chest;
mod clipboard;
mod cloth;
mod clothes;
mod countries;
mod coop;
use sylva_net::Me;
mod damp;
mod detourviews;
mod effects;
mod endtry;
mod eye;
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
mod icons;
mod journey;
mod laws;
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
mod named;
mod names;
mod notice;
mod places;
mod poise;
mod relief;
mod remnant;
mod rest;
mod roles;
mod roots;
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
mod tower;
mod tracks;
mod trackviews;
mod trials;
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
    // The rules and the line are always there: a window may host, join and come home without
    // closing. The rules rest while it is a guest.
    app.add_plugins((sylva_sim::SimPlugin, sylva_net::plugin, coop::CoopPlugin, names::NamesPlugin, places::PlacesPlugin, named::NamedPlugin));
    app.add_plugins((
        look::LookPlugin,
        (scene::ScenePlugin { seed: open.seed }, journey::JourneyPlugin { open }, weather::WeatherPlugin, stream::StreamPlugin, skyfolk::SkyfolkPlugin, canyonfolk::CanyonfolkPlugin, damp::DampPlugin, mushroomfolk::MushroomfolkPlugin, fauna::FaunaPlugin, mist::MistPlugin, laws::FarPlugin, trials::TrialsPlugin),
        camera::CameraPlugin,
        hero::HeroPlugin,
        (hollow::HollowPlugin, thistle::ThistlePlugin, boulder::BoulderPlugin, gifts::GiftPlugin),
        effects::EffectsPlugin,
        (magic::MagicPlugin, cast::CastPlugin, blades::BladesPlugin, rest::RestPlugin, chest::ChestPlugin, grown::GrownPlugin, finds::FindsPlugin, caravan::CaravanPlugin, tower::TowerPlugin, tracks::TracksPlugin, shrine::ShrinePlugin),
        (hud::HudPlugin, board::BoardPlugin, eye::EyePlugin, menu::MenuPlugin, notice::NoticePlugin, tips::TipsPlugin, goal::GoalPlugin),
        (chart, relief::ReliefPlugin),
        settings,
        (shatter::ShatterPlugin, signs::SignsPlugin, arena::ArenaPlugin, row::RowPlugin, remnant::RemnantPlugin),
        (poise::PoisePlugin, roles::RolesPlugin, strider::StriderPlugin, spells::SpellsPlugin),
        (firsttree::FirstTreePlugin, finale::FinalePlugin, gardenerfolk::GardenerfolkPlugin, garden::GardenPlugin, bossbar::BossBarPlugin, glider::GliderPlugin, roots::RootsPlugin),
    ));
}

fn main() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    give_memory_back();
    // `None`: the two windows of `--monkey coop` are run from there, without a game here.
    let Some(Options { folder, motion, monkey, tried, walks, flashes, swaps, host, join, mut args, together }) = options() else { return };

    // A hero and a world are only kept in a game that is played: --try reads the last ones and
    // writes nothing, pictures and tests read none.
    if walks && std::env::var_os("XDG_DATA_HOME").is_none_or(|folder| folder.is_empty()) {
        eprintln!("--monkey title writes and erases heroes and worlds: set XDG_DATA_HOME to a folder with a copy of a save");
        std::process::exit(2);
    }
    let join = join.map(|address| match coop::way(&address) {
        Some(to @ sylva_net::Where::Direct(_)) => to,
        _ => {
            eprintln!("Could not join {address:?}. Use --join 127.0.0.1:{}.", sylva_net::PORT);
            std::process::exit(2)
        }
    });
    let real = folder.is_none() || walks;
    let plays = real && tried.is_none();
    let root = real.then(journey::root).flatten();
    if plays
        && let Some(root) = &root
        && let Err(error) = journey::migrate(root)
    {
        eprintln!("the old save could not be copied: {error}");
    }
    let (mut hero, mut world) = root.as_deref().filter(|_| tried.as_deref() != Some("new")).map_or((None, None), journey::last);
    // Hosting and joining from the command line need no screen to choose on.
    if let Some(root) = &root {
        let made = |result: std::io::Result<()>| result.map_err(|error| eprintln!("could not begin: {error}")).ok().map(|()| 1);
        if hero.is_none() && (host.is_some() || join.is_some()) {
            hero = made(journey::new_hero(root, 1, journey::suggest(journey::fresh_id())));
        }
        if world.is_none() && host.is_some() {
            world = made(journey::new_world(root, 1, journey::FIRST_SEED));
        }
    }
    // Pictures and tests can be taken in another world.
    let asked = std::env::var("SYLVA_SEED").ok().filter(|_| !real).and_then(|seed| seed.parse().ok());
    let seed = root.as_deref().zip(world).map_or(asked.unwrap_or(journey::FIRST_SEED), |(root, slot)| journey::card(root, journey::Shelf::Worlds, slot).seed);
    let open = journey::Open { hero, world, seed };
    let files = root.as_deref().and_then(|root| journey::files(root, open));
    let map = root.as_deref().zip(world).map(|(root, slot)| journey::map_file(root, slot));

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
    // Which player the hero of this window is: the seat they have in this world.
    let mut me = sylva_sim::Player(0);
    if let Some((hero, land)) = &files {
        let id = root.as_deref().zip(world).map_or(0, |(root, slot)| journey::card(root, journey::Shelf::Worlds, slot).id);
        let (roster, seat) = save::prepare(hero, land, id);
        app.insert_resource(roster);
        me = seat;
    }
    app.insert_resource(Me(me));
    if together {
        coop::picture(&mut app);
    }
    game(
        &mut app,
        open,
        chart::ChartPlugin { file: map, keeps: plays },
        settings::SettingsPlugin { remembered: folder.is_none(), keeps: true },
    );
    // Pictures are taken in silence. The monkey hears nothing, but what it would have heard is mixed and timed.
    if folder.is_none() || monkey.is_some() {
        app.add_plugins(sound::SoundPlugin { counted: monkey.is_some() });
    }
    if real {
        let played = Played { plays, root: root.clone(), files, hero };
        add_playing(&mut app, played, host, join, tried);
    }
    if let Some(folder) = folder {
        let tool = Tool { folder, together, walks, flashes, swaps, monkey, motion, root };
        add_tool(&mut app, tool, &mut args);
    }
    app.run();
}

/// What was asked on the command line.
struct Options {
    /// Where pictures go. Empty for the monkey, which keeps none.
    folder: Option<PathBuf>,
    motion: bool,
    monkey: Option<i32>,
    tried: Option<String>,
    walks: bool,
    flashes: bool,
    swaps: bool,
    host: Option<u16>,
    join: Option<String>,
    /// What was not read yet: the views or the acts.
    args: std::iter::Skip<std::env::Args>,
    /// Pictures of playing together.
    together: bool,
}

fn options() -> Option<Options> {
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
                Some("coop") => {
                    coop::check::run();
                    return None;
                }
                Some("coop-guest") => {
                    coop::check::play(false);
                    return None;
                }
                Some("coop-host") => {
                    coop::check::play(true);
                    return None;
                }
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
            eprintln!("unknown option {other}. Usage: sylva [--try named|roots|far|trial|glide|caravan|tower|tracks|shrine|ending|gardener|new|wild|frost|thorn|bloom|ember|gale|armor|spells|dusk|night|rain | --capture <folder> [frost|thorn|bloom|ember|gale|spells|dusk|night|rain] [view...] | --motion <folder> [act...] | --monkey [seed|title|flash|swap]]");
            std::process::exit(2);
        }
        None => None,
    };
    Some(Options { folder, motion, monkey, tried, walks, flashes, swaps, host, join, args, together })
}

/// What a game that is played starts from.
struct Played {
    /// Nothing is written of a game that is only tried.
    plays: bool,
    root: Option<PathBuf>,
    files: Option<(PathBuf, PathBuf)>,
    hero: Option<usize>,
}

/// Everything a real window has and pictures do not: chance, saves, the title screen, friends and
/// what `--try` sets up.
fn add_playing(app: &mut App, played: Played, host: Option<u16>, join: Option<sylva_net::Where>, tried: Option<String>) {
    let Played { plays, root, files, hero } = played;
    // Every game finds something else.
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |now| now.as_nanos() as u32);
    app.insert_resource(sylva_sim::loot::Luck::new(now));
    // Without the files, everything starts over, and they stay as they are.
    app.add_plugins(save::SavePlugin { keeps: plays, files });
    if plays {
        app.add_plugins(title::TitlePlugin { root: root.clone(), opens: host.is_none() });
    }
    if let Some(to) = join {
        app.insert_resource(coop::Session::asking(coop::Ask::Join { hero, to }));
    }
    if let Some(port) = host {
        app.add_systems(PostStartup, (move |world: &mut World| match sylva_net::host(world, Some(port)) {
            Ok(()) => println!("Hosting Sylva on UDP port {port}"),
            Err(error) => {
                eprintln!("Could not host the game: {error}");
                world.write_message(AppExit::error());
            }
        })
        .after(save::load));
    }
    if let Some(tried) = tried {
        match tried.as_str() {
            "glide" => app.add_systems(PostStartup, glider::try_out.after(save::load)),
            "caravan" => app.add_systems(PostStartup, detourviews::try_out("caravan").after(save::load)),
            "tower" => app.add_systems(PostStartup, detourviews::try_out("tower").after(save::load)),
            "tracks" => app.add_systems(PostStartup, trackviews::try_out.after(save::load)),
            "shrine" => app.add_systems(PostStartup, shrine::try_out.after(save::load)),
            "ending" | "gardener" => app.add_systems(PostStartup, endtry::try_out(tried == "gardener").after(save::load)),
            "far" => app.add_systems(PostStartup, laws::try_out.after(save::load)),
            "trial" => app.add_systems(PostStartup, trials::try_out.after(save::load)),
            "roots" => app.add_systems(PostStartup, roots::tries::try_out.after(save::load)),
            "named" => app.add_systems(PostStartup, named::try_out.after(save::load)),
            // A great place by its short name, or else a planted region.
            _ => match places::named(&tried) {
                Some(kind) => app.add_systems(PostStartup, places::try_out(kind).after(save::load)),
                None => app.add_systems(PostStartup, grown::try_out(&tried).after(save::load)),
            },
        };
    }
}

/// Which tool takes the game over: pictures, or a monkey of one kind or another.
struct Tool {
    folder: PathBuf,
    together: bool,
    walks: bool,
    flashes: bool,
    swaps: bool,
    monkey: Option<i32>,
    motion: bool,
    root: Option<PathBuf>,
}

fn add_tool(app: &mut App, tool: Tool, args: &mut std::iter::Skip<std::env::Args>) {
    let Tool { folder, together, walks, flashes, swaps, monkey, motion, root } = tool;
    if together {
        capture::install_bare(app, folder);
    } else if walks {
        title::walk::install(app, root.expect("checked above"));
    } else if flashes {
        flash::install(app);
    } else if swaps {
        swap::install(app);
    } else if let Some(seed) = monkey {
        monkey::install(app, seed);
    } else if motion {
        app.insert_resource(capture::Acts(args.collect()));
        capture::install_motion(app, folder);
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
            capture::install_bare(app, folder);
            endtry::install(app, rest);
        } else if let Some(place) = rest.iter().position(|word| word == "roots") {
            // So have the Roots: `sylva --capture <folder> roots [shot...]`.
            rest.remove(place);
            capture::install_bare(app, folder);
            roots::tries::install(app, rest);
        } else {
            capture::install(app, folder, rest);
        }
    }
}
