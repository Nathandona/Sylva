//! `sylva --capture <folder>`: draws a few fixed views to image files without opening a
//! window, then measures the frame rate. Used to check the look after a change.

use crate::camera::Orbit;
use bevy::{
    app::ScheduleRunnerPlugin,
    camera::{RenderTarget, visibility::VisibleEntities},
    prelude::*,
    render::{
        render_resource::{TextureFormat, TextureUsages},
        view::screenshot::{Screenshot, save_to_disk},
    },
    time::TimeUpdateStrategy,
    window::ExitCondition,
    winit::WinitPlugin,
};
use std::{any::TypeId, path::PathBuf, time::Duration};
use sylva_sim::{Body, Intent, Place};

const SIZE: UVec2 = UVec2::new(1920, 1080);
const SETTLE: u32 = 45;
const MEASURE: u32 = 150;

struct View {
    name: &'static str,
    /// Where the hero stands (x, z).
    at: Vec2,
    yaw: f32,
    pitch: f32,
    distance: f32,
    walk: Vec2,
}

const VIEWS: &[View] = &[
    View { name: "1-spawn", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: 6.2, walk: Vec2::ZERO },
    View { name: "2-bridge", at: Vec2::new(-2.0, -9.5), yaw: -0.25, pitch: -0.06, distance: 6.2, walk: Vec2::new(0.0, -1.0) },
    View { name: "3-heart-tree", at: Vec2::new(2.0, -31.0), yaw: -0.05, pitch: 0.22, distance: 5.0, walk: Vec2::new(0.0, -0.6) },
    View { name: "4-face", at: Vec2::new(0.0, -4.0), yaw: 2.7, pitch: -0.12, distance: 3.2, walk: Vec2::new(0.0, 0.0) },
    View { name: "5-stream", at: Vec2::new(4.5, -12.6), yaw: -1.0, pitch: -0.3, distance: 6.5, walk: Vec2::ZERO },
];

#[derive(Resource)]
struct Capture {
    folder: PathBuf,
    target: Handle<Image>,
    view: usize,
    frame: u32,
    started: f64,
}

/// Plugins for a run without a window.
pub fn headless(plugins: bevy::app::PluginGroupBuilder) -> bevy::app::PluginGroupBuilder {
    plugins
        .set(WindowPlugin {
            primary_window: None,
            exit_condition: ExitCondition::DontExit,
            ..default()
        })
        .disable::<WinitPlugin>()
}

pub fn install(app: &mut App, folder: PathBuf) {
    std::fs::create_dir_all(&folder).expect("cannot create the capture folder");
    app.add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO));
    let mut image = Image::new_target_texture(SIZE.x, SIZE.y, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    app.insert_resource(Capture { folder, target, view: 0, frame: 0, started: 0.0 })
        .add_systems(PostStartup, aim_at_image)
        .add_systems(Update, run);
}

/// `sylva --motion <folder>`: the hero seen from the side, from behind and from the front, a few
/// frames apart, to judge an animation without playing.
pub fn install_motion(app: &mut App, folder: PathBuf) {
    std::fs::create_dir_all(&folder).expect("cannot create the capture folder");
    app.add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO))
        // Every frame lasts one tick, however slow the drawing is.
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / sylva_sim::TICKS_PER_SECOND)));
    let mut image = Image::new_target_texture(400, 400, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    app.insert_resource(Capture { folder, target, view: 0, frame: 0, started: 0.0 })
        .add_systems(PostStartup, aim_at_image)
        // After the keyboard, which would otherwise ask the hero to stand still.
        .add_systems(PostUpdate, act);
}

const ACTS: &[&str] = &["stand", "walk", "run", "roll", "jump"];

fn act(
    mut commands: Commands,
    mut capture: ResMut<Capture>,
    mut orbit: ResMut<Orbit>,
    mut hero: Single<(&mut Body, &mut Intent)>,
    place: Res<Place>,
    mut exit: MessageWriter<AppExit>,
) {
    let (angle, yaw) = [("side", 1.45), ("back", 0.35), ("front", 2.75)][capture.view % 3];
    let frame = capture.frame;
    capture.frame += 1;
    let Some(name) = ACTS.get(capture.view / 3) else {
        if frame == 20 {
            exit.write(AppExit::Success);
        }
        return;
    };
    let (body, intent) = &mut *hero;
    // The first one also waits for shaders to compile.
    let ready = if capture.view == 0 { 240 } else { 30 };
    if frame < ready {
        let start = place.0.spawn + Vec3::Z * 3.0;
        **body = Body::new(start.with_y(place.0.terrain.surface(start.x, start.z)));
        *orbit = Orbit { yaw, pitch: -0.12, distance: 3.6, untouched: 0.0 };
        return;
    }
    let since = frame - ready;
    intent.walk = if *name == "stand" { Vec2::ZERO } else { Vec2::NEG_Y };
    intent.run = matches!(*name, "run" | "jump");
    let warm = 24;
    intent.roll |= *name == "roll" && since == warm;
    intent.jump |= *name == "jump" && since == warm;
    intent.jump_held = *name == "jump";
    let every = if matches!(*name, "roll" | "jump") { 4 } else { 3 };
    if since >= warm && (since - warm) % every == 0 {
        let shot = (since - warm) / every;
        if shot == if *name == "roll" { 14 } else { 10 } {
            capture.view += 1;
            capture.frame = 0;
            return;
        }
        let path = capture.folder.join(format!("{name}-{angle}-{shot:02}.png"));
        commands.spawn(Screenshot::image(capture.target.clone())).observe(save_to_disk(path));
    }
}

fn aim_at_image(mut commands: Commands, capture: Res<Capture>, camera: Single<Entity, With<Camera3d>>) {
    commands.entity(*camera).insert(RenderTarget::Image(capture.target.clone().into()));
}

fn run(
    mut commands: Commands,
    mut capture: ResMut<Capture>,
    mut orbit: ResMut<Orbit>,
    mut hero: Single<(&mut Body, &mut Intent)>,
    place: Res<Place>,
    time: Res<Time<Real>>,
    seen: Single<&VisibleEntities>,
    meshes: Query<&Mesh3d>,
    shapes: Res<Assets<Mesh>>,
    mut exit: MessageWriter<AppExit>,
) {
    let frame = capture.frame;
    capture.frame += 1;
    let Some(view) = VIEWS.get(capture.view) else {
        // Last view stays up while we count frames.
        if frame == 20 {
            capture.started = time.elapsed_secs_f64();
        } else if frame == 20 + MEASURE {
            let each = (time.elapsed_secs_f64() - capture.started) / MEASURE as f64;
            println!("{:.1} ms per frame at {}x{}", each * 1000.0, SIZE.x, SIZE.y);
            exit.write(AppExit::Success);
        }
        return;
    };
    let (body, intent) = &mut *hero;
    if frame == 0 {
        let y = place.0.terrain.surface(view.at.x, view.at.y);
        **body = Body::new(Vec3::new(view.at.x, y, view.at.y));
        *orbit = Orbit { yaw: view.yaw, pitch: view.pitch, distance: view.distance, untouched: 0.0 };
    }
    intent.walk = view.walk;
    // The first view also waits for shaders to compile.
    let settle = if capture.view == 0 { SETTLE * 6 } else { SETTLE };
    if frame == settle {
        let triangles = |mesh: &Mesh3d| shapes.get(&mesh.0).and_then(Mesh::indices).map_or(0, |i| i.len() / 3);
        let drawn = seen.get(TypeId::of::<Mesh3d>());
        println!(
            "{}: {} of {} objects in view, {} of {} thousand triangles",
            view.name,
            drawn.len(),
            meshes.iter().len(),
            meshes.iter_many(drawn).flatten().map(triangles).sum::<usize>() / 1000,
            meshes.iter().map(triangles).sum::<usize>() / 1000,
        );
        let path = capture.folder.join(format!("{}.png", view.name));
        commands.spawn(Screenshot::image(capture.target.clone())).observe(save_to_disk(path));
    } else if frame == settle + 10 {
        capture.view += 1;
        capture.frame = 0;
    }
}
