mod blades;
mod boulder;
mod camera;
mod capture;
mod cast;
mod cloth;
mod effects;
mod gifts;
mod hero;
mod hollow;
mod hud;
mod look;
mod magic;
mod meshing;
mod rest;
mod save;
mod scene;
mod seeds;
mod shatter;
mod thistle;
mod wanderer;

use bevy::{prelude::*, window::PresentMode};
use std::path::PathBuf;

/// Where biomes and shaders live: next to the game once shipped, in the repository before.
pub fn assets_dir() -> PathBuf {
    let shipped = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("assets")));
    shipped
        .filter(|dir| dir.is_dir())
        .unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets")))
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut motion = false;
    let folder = match args.next().as_deref() {
        Some(option @ ("--capture" | "--motion")) => {
            motion = option == "--motion";
            Some(PathBuf::from(args.next().unwrap_or("captures".into())))
        }
        Some(other) => {
            eprintln!("unknown option {other}. Usage: sylva [--capture <folder> | --motion <folder> [act...]]");
            std::process::exit(2);
        }
        None => None,
    };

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
                present_mode: PresentMode::AutoVsync,
                ..default()
            }),
            ..default()
        }));
    }
    app.add_plugins((
        sylva_sim::SimPlugin,
        look::LookPlugin,
        scene::ScenePlugin,
        camera::CameraPlugin,
        hero::HeroPlugin,
        (hollow::HollowPlugin, thistle::ThistlePlugin, boulder::BoulderPlugin, gifts::GiftPlugin),
        effects::EffectsPlugin,
        (magic::MagicPlugin, cast::CastPlugin, blades::BladesPlugin, rest::RestPlugin),
        hud::HudPlugin,
        shatter::ShatterPlugin,
    ));
    if folder.is_none() {
        app.add_plugins(save::SavePlugin);
    }
    if let Some(folder) = folder {
        if motion {
            app.insert_resource(capture::Acts(args.collect()));
            capture::install_motion(&mut app, folder);
        } else {
            capture::install(&mut app, folder);
        }
    }
    app.run();
}
