//! `sylva --monkey swap`: how much of the picture changes when the land takes another level of detail.
//! The camera stands still while the land is built as if one had walked on a few steps, and every
//! picture is compared with the one before: whatever jumps is a change that an eye would catch.
//! Leaves in the wind and animals move as well, so what moved there before the land changed is taken
//! away.

use crate::{camera::Orbit, stream::{Stream, Watched}};
use bevy::{
    app::ScheduleRunnerPlugin,
    prelude::*,
    render::{render_resource::{TextureFormat, TextureUsages}, view::screenshot::{Screenshot, ScreenshotCaptured}},
    time::TimeUpdateStrategy,
};
use std::{path::PathBuf, time::Duration};
use sylva_sim::{Body, Place, Player, fight::Vitals, hours::Clock, wild};
use sylva_worldgen::RegionId;

const SIZE: UVec2 = UVec2::new(960, 540);
/// Metres between two pictures, and how many of them on each road.
const PACE: f32 = 5.0;
const PACES: usize = 14;
/// Where the roads lead, from the first heart-tree, and how far along them the walk begins.
const ROADS: [IVec2; 4] = [RegionId::new(1, 0), RegionId::new(0, -1), RegionId::new(-1, 0), RegionId::new(0, 1)];
const BEGINS: usize = 110;
/// A pixel has changed when one of its colours moves this much, of 255.
const CHANGED: u8 = 14;
/// Shaders are compiled first, then the camera settles at each place and what fades is whole.
const WAITS: usize = 200;
const SETTLES: usize = 40;
/// Pictures of each place before the land changes: what moves by itself.
const CALM: usize = 15;
/// Pictures taken after that: until all is built and has faded.
const LOOKS: usize = 50;
/// The most of a picture that may change at once, in percent, on average.
const MOST: f32 = 0.45;

#[derive(Resource)]
struct Swap {
    frame: usize,
    /// Which place, and since which frame.
    place: usize,
    since: usize,
    target: Handle<Image>,
    /// The last picture, and the place it was taken at.
    last: Option<(usize, Image)>,
    /// The largest jump at each place, before the land changes and after.
    calm: Vec<f32>,
    shares: Vec<f32>,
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
    app.insert_resource(Swap { frame: 0, place: 0, since: 0, target: target.clone(), last: None, calm: vec![0.0; ROADS.len() * PACES], shares: vec![0.0; ROADS.len() * PACES], folder })
        .insert_resource(Clock { held: Some(0.0), ..Clock::at(0.5) })
        .insert_resource(wild::Quiet)
        .add_systems(PostStartup, move |mut commands: Commands, camera: Single<Entity, With<Camera3d>>| {
            commands.entity(*camera).insert(bevy::camera::RenderTarget::Image(target.clone().into()));
        })
        .add_systems(Update, run.after(crate::camera::command_hero))
        .add_observer(compare);
}

#[allow(clippy::too_many_arguments)]
fn run(
    mut commands: Commands,
    mut swap: ResMut<Swap>,
    place: Res<Place>,
    stream: Res<Stream>,
    mut watched: ResMut<Watched>,
    mut orbit: ResMut<Orbit>,
    mut hero: Single<(&mut Body, &mut Vitals), With<Player>>,
    mut exit: MessageWriter<AppExit>,
) {
    swap.frame += 1;
    if swap.frame <= WAITS {
        swap.since = swap.frame;
        return;
    }
    if swap.place == ROADS.len() * PACES {
        // The last pictures are still on their way.
        if swap.frame < swap.since + SETTLES {
            return;
        }
        let jumps: Vec<f32> = swap.shares.iter().zip(&swap.calm).map(|(share, calm)| (share - calm).max(0.0)).collect();
        let mean = jumps.iter().sum::<f32>() / jumps.len().max(1) as f32;
        for (road, shares) in ROADS.iter().zip(jumps.chunks(PACES)) {
            println!("to {road}: {}", shares.iter().map(|share| format!("{share:.1}")).collect::<Vec<_>>().join(" "));
        }
        println!("{} walks of {PACE} m change {mean:.2}% of the picture at once, {}", swap.shares.len(), if mean < MOST { "land grows quietly" } else { "too much is seen" });
        exit.write(if mean < MOST { AppExit::Success } else { AppExit::error() });
        return;
    }
    let land = place.0.terrain;
    let way = land.way_to(ROADS[swap.place / PACES], 1.0);
    let on = |walked: usize| way[walked.min(way.len() - 1)];
    let walked = BEGINS + swap.place % PACES * PACE as usize;
    let here = on(walked);
    let ahead = on(walked + 25) - here;
    let (body, vitals) = &mut *hero;
    **body = Body::new(Vec3::new(here.x, land.height(here.x, here.y).max(0.0), here.y));
    body.yaw = (-ahead.x).atan2(-ahead.y);
    vitals.health = vitals.health_most;
    (orbit.yaw, orbit.pitch) = (body.yaw, -0.15);
    let step = swap.frame.saturating_sub(swap.since);
    if step < SETTLES {
        watched.0 = None;
        return;
    }
    // From here the land believes that one has walked on, where the camera would be then.
    if step == SETTLES + CALM {
        watched.0 = Some(on(walked + PACE as usize) - ahead.normalize_or_zero() * BEHIND);
    }
    commands.spawn((Screenshot::image(swap.target.clone()), Look(swap.place, step < SETTLES + CALM)));
    if step > SETTLES + CALM + LOOKS && stream.is_ready() {
        swap.place += 1;
        swap.since = swap.frame;
    }
}

/// How far the camera stays behind the hero, about.
const BEHIND: f32 = 5.0;

/// Taken at this place, and whether the land had not changed yet.
#[derive(Component)]
struct Look(usize, bool);

/// The share of the picture that changed, in percent.
fn changed(before: &[u8], after: &[u8]) -> f32 {
    let pixels = before.len() / 4;
    let other = before.chunks_exact(4).zip(after.chunks_exact(4)).filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > CHANGED)).count();
    100.0 * other as f32 / pixels.max(1) as f32
}

fn compare(shot: On<ScreenshotCaptured>, looks: Query<&Look>, mut swap: ResMut<Swap>) {
    let Ok(Look(place, calm)) = looks.get(shot.entity) else { return };
    let last = swap.last.replace((*place, shot.image.clone()));
    let Some((_, last)) = last.filter(|(at, _)| at == place) else { return };
    let share = changed(last.data.as_deref().unwrap_or_default(), shot.image.data.as_deref().unwrap_or_default());
    if *calm {
        swap.calm[*place] = swap.calm[*place].max(share);
        return;
    }
    if share <= swap.shares[*place] {
        return;
    }
    swap.shares[*place] = share;
    if let Some(folder) = &swap.folder {
        for (name, image) in [("a", &last), ("b", &shot.image)] {
            if let Ok(image) = image.clone().try_into_dynamic() {
                let _ = image.to_rgb8().save(folder.join(format!("{place:02}-{name}.png")));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_seen_to_change_counts() {
        let still = [100u8; 16];
        let mut other = still;
        other[0] += CHANGED;
        assert_eq!(changed(&still, &other), 0.0);
        other[5] += CHANGED + 1;
        assert_eq!(changed(&still, &other), 25.0);
    }
}
