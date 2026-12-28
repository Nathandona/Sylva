//! `sylva --monkey flash`: runs across the land without a window and compares every picture with the
//! one before and the one after. Whatever is there for a single frame, or missing for one, is a
//! flash that an eye would catch. It must end with "nothing flashes".

use crate::camera::Orbit;
use bevy::{
    app::ScheduleRunnerPlugin,
    prelude::*,
    render::{render_resource::{TextureFormat, TextureUsages}, view::screenshot::{Screenshot, ScreenshotCaptured}},
    time::TimeUpdateStrategy,
};
use std::{collections::VecDeque, path::PathBuf, time::Duration};
use sylva_sim::{Body, Place, Player, fight::Vitals, hours::Clock, wild};
use sylva_worldgen::RegionId;

const SIZE: UVec2 = UVec2::new(640, 360);
/// Side of the squares that are compared, in pixels, and how much their mean has to jump, of 255.
const BLOCK: usize = 20;
const JUMPS: f32 = 26.0;
/// Fewer squares than this, of 576, are a branch that goes past.
const LEAST: usize = 16;
/// Shaders are compiled first.
const WAITS: usize = 260;
const FRAMES: usize = 1500;
/// Ten seconds.
const FILMED: usize = 601;
/// Metres a second: as fast as anyone ever goes.
const SPEED: f32 = 12.0;

#[derive(Resource)]
struct Flash {
    frame: usize,
    target: Handle<Image>,
    way: Vec<Vec2>,
    /// The last pictures, as means of their squares, then whole, to look at.
    seen: VecDeque<(usize, Vec<Vec3>, Image)>,
    /// How many squares jumped in each picture.
    counts: Vec<(usize, usize)>,
    kept: usize,
    folder: Option<PathBuf>,
}

pub fn install(app: &mut App) {
    app.add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO)).insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / sylva_sim::TICKS_PER_SECOND)));
    let mut image = Image::new_target_texture(SIZE.x, SIZE.y, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    let folder = std::env::var_os("SYLVA_FLASH").map(PathBuf::from);
    if let Some(folder) = &folder {
        std::fs::create_dir_all(folder).expect("cannot create the folder");
    }
    app.insert_resource(Flash { frame: 0, target: target.clone(), way: Vec::new(), seen: VecDeque::new(), counts: Vec::new(), kept: 0, folder })
        .insert_resource(Clock { held: Some(0.0), ..Clock::at(0.5) })
        .insert_resource(wild::Quiet)
        .add_systems(PostStartup, move |mut commands: Commands, camera: Single<Entity, With<Camera3d>>| {
            commands.entity(*camera).insert(bevy::camera::RenderTarget::Image(target.clone().into()));
        })
        .add_systems(Update, run.after(crate::camera::command_hero))
        .add_observer(compare);
}

/// Along the road to the clouds, looking slowly from side to side.
fn run(mut commands: Commands, mut flash: ResMut<Flash>, place: Res<Place>, mut orbit: ResMut<Orbit>, mut hero: Single<(&mut Body, &mut Vitals), With<Player>>, mut exit: MessageWriter<AppExit>) {
    let land = place.0.terrain;
    if flash.way.is_empty() {
        flash.way = land.way_to(RegionId::new(1, 0), 1.0);
    }
    flash.frame += 1;
    let frame = flash.frame;
    let walked = frame.saturating_sub(WAITS) as f32 * SPEED / sylva_sim::TICKS_PER_SECOND as f32;
    let i = (walked as usize).min(flash.way.len() - 2);
    let at = flash.way[i].lerp(flash.way[i + 1], walked.fract());
    let (body, vitals) = &mut *hero;
    let yaw = orbit.yaw;
    // The same height as the land, smoothly.
    let level = land.height(at.x, at.y).max(0.0) + 0.6;
    let y = if frame <= WAITS { level } else { body.at.y + (level - body.at.y) * 0.1 };
    **body = Body::new(Vec3::new(at.x, y, at.y));
    body.yaw = yaw;
    vitals.health = vitals.health_most;
    let ahead = flash.way[(i + 25).min(flash.way.len() - 1)] - at;
    let wanted = (-ahead.x).atan2(-ahead.y) + (frame as f32 * 0.008).sin() * 0.9;
    let gap = (wanted - yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    orbit.yaw += gap * 0.03;
    orbit.pitch = -0.1;
    if frame > WAITS && frame <= WAITS + FRAMES {
        commands.spawn((Screenshot::image(flash.target.clone()), Taken(frame)));
    } else if frame == WAITS + FRAMES + 30 {
        let found = sudden(&flash.counts);
        match found.len() {
            0 => println!("{} pictures compared, nothing flashes", flash.counts.len()),
            n => println!("{n} of {} pictures flash (picture, squares of {}): {found:?}", flash.counts.len(), SIZE.x as usize / BLOCK * (SIZE.y as usize / BLOCK)),
        }
        exit.write(if found.is_empty() && flash.counts.len() > FRAMES - 10 { AppExit::Success } else { AppExit::error() });
    }
}

#[derive(Component)]
struct Taken(usize);

fn means(image: &Image) -> Vec<Vec3> {
    let data = image.data.as_deref().unwrap_or_default();
    let (wide, high) = (SIZE.x as usize, SIZE.y as usize);
    let mut sums = vec![Vec3::ZERO; wide / BLOCK * (high / BLOCK)];
    for (i, pixel) in data.chunks_exact(4).enumerate() {
        let (x, y) = (i % wide / BLOCK, i / wide / BLOCK);
        sums[y * (wide / BLOCK) + x] += Vec3::new(pixel[0] as f32, pixel[1] as f32, pixel[2] as f32);
    }
    sums.iter().map(|sum| *sum / (BLOCK * BLOCK) as f32).collect()
}

/// How many squares of the middle picture agree with neither neighbour, while these agree.
fn flashes(before: &[Vec3], now: &[Vec3], after: &[Vec3]) -> usize {
    let jump = |a: Vec3, b: Vec3| (a - b).abs().max_element();
    (0..now.len()).filter(|i| jump(now[*i], before[*i]).min(jump(now[*i], after[*i])) > JUMPS + jump(before[*i], after[*i])).count()
}

/// Grass and trunks that go past jump a little in many pictures in a row. A flash stands alone.
fn sudden(counts: &[(usize, usize)]) -> Vec<(usize, usize)> {
    counts.windows(3).filter(|near| near[1].1 >= LEAST && near[1].1 > near[0].1.max(near[2].1) * 2).map(|near| near[1]).collect()
}

fn compare(shot: On<ScreenshotCaptured>, taken: Query<&Taken>, mut flash: ResMut<Flash>) {
    let Ok(Taken(frame)) = taken.get(shot.entity) else { return };
    // `SYLVA_FILM=<folder>` keeps the first pictures, to be made into a film.
    if let Some(folder) = std::env::var_os("SYLVA_FILM").filter(|_| *frame < WAITS + FILMED) && let Ok(image) = shot.image.clone().try_into_dynamic() {
        let _ = image.to_rgb8().save(PathBuf::from(folder).join(format!("{:04}.png", frame - WAITS)));
    }
    let mean = means(&shot.image);
    flash.seen.push_back((*frame, mean, shot.image.clone()));
    if flash.seen.len() < 3 {
        return;
    }
    let [a, b, c] = [0, 1, 2].map(|i| &flash.seen[i]);
    let count = if b.0 == a.0 + 1 && c.0 == b.0 + 1 { flashes(&a.1, &b.1, &c.1) } else { 0 };
    let (at, calm) = (b.0, flash.counts.last().is_none_or(|last| last.1 * 2 < count));
    if count >= LEAST && calm && flash.kept < 16 && let Some(folder) = &flash.folder {
        for (frame, _, image) in &flash.seen {
            if let Ok(image) = image.clone().try_into_dynamic() {
                let _ = image.to_rgb8().save(folder.join(format!("{at}-{frame}.png")));
            }
        }
        flash.kept += 1;
    }
    flash.counts.push((at, count));
    flash.seen.pop_front();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_comes_and_goes_flashes() {
        let (dark, light) = (vec![Vec3::ZERO; 4], vec![Vec3::splat(90.0); 4]);
        assert_eq!(flashes(&dark, &light, &dark), 4);
        assert_eq!(flashes(&dark, &light, &light), 0);
        assert_eq!(flashes(&dark, &dark, &light), 0);
        assert_eq!(sudden(&[(1, 5), (2, 90), (3, 4), (4, 30), (5, 28), (6, 0)]), [(2, 90)]);
        assert_eq!(flashes(&dark, &vec![Vec3::splat(45.0); 4], &light), 0);
    }
}
