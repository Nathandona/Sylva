//! What the end of the game says and shows: each planting told as a root that breaks, and, once a
//! seed grows in the First Tree, the camera that rises from it over the world, a few lines, what
//! the journey took, and the name of the game. Any time after the first seconds, it can be skipped.

use crate::{
    board::{Carved, Sheet, hang, hung, view_of},
    camera::{command_hero, follow},
    effects::Chips,
    letters,
    look::{HudMaterial, Sky},
    menu::Menu,
    notice::{Notice, Notices},
    settings::{Do, Settings},
};
use bevy::prelude::*;
use std::f32::consts::TAU;
use sylva_sim::{
    Intent, Place, Player, SimSystems,
    ending::{Tally, progress},
    hours::Clock,
    region::{Planted, Regions},
};
use sylva_worldgen::{HOME, Mat, first_tree::bearing};

pub struct FinalePlugin;

impl Plugin for FinalePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pending>()
            .add_systems(Startup, board)
            .add_systems(Update, (tell, begin, still).chain().after(SimSystems).after(command_hero))
            .add_systems(PostUpdate, (rise, words).chain().after(follow).before(TransformSystems::Propagate));
    }
}

/// How long it lasts, how soon it may be skipped, and how long the new tree is looked at first.
pub const LASTS: f32 = 34.0;
const HELD: f32 = 2.0;
const AFTER: f32 = 4.0;
/// Seconds after a planting until its root is told of: after the words about the region.
const ROOT_AFTER: f32 = 9.0;
/// Each line: from when to when.
const LINES: [(f32, f32, &str); 3] = [
    (2.0, 9.5, "The First Tree grew every heart-tree there is."),
    (10.5, 18.0, "One who loved it would not let it change, and cut back all that tried."),
    (19.0, 26.5, "You carried seeds into the wild, and the garden became a world again."),
];
const TITLE: f32 = 27.5;

/// The end being shown: how long it has run.
#[derive(Resource)]
pub struct Finale(pub f32);

/// What is to come of a planting: the seconds since it, for the words about a root and for the end.
/// Nothing of it follows into another world.
#[derive(Resource, Default)]
pub struct Pending {
    told: Option<f32>,
    end: Option<f32>,
}

/// Hidden for the end, to be shown again.
#[derive(Component)]
struct Tucked(Visibility);

#[derive(Component, Default)]
struct Board {
    /// Which line is up, 3 for the title.
    shows: Option<usize>,
    ink: Handle<HudMaterial>,
}

fn board(mut commands: Commands, mut huds: ResMut<Assets<HudMaterial>>) {
    commands.spawn((Board { ink: huds.add(HudMaterial::default()), ..default() }, Transform::from_scale(Vec3::ZERO), Visibility::default()));
}

/// Every planting outside the First Tree is told as one of its roots giving way.
fn tell(
    time: Res<Time>,
    place: Res<Place>,
    regions: Res<Regions>,
    mut planted: MessageReader<Planted>,
    mut pending: ResMut<Pending>,
    mut notices: ResMut<Notices>,
) {
    let land = place.0.terrain;
    let first = land.first_tree();
    if planted.read().any(|planted| planted.region != first) {
        pending.told = Some(0.0);
    }
    let Some(age) = pending.told.as_mut() else { return };
    *age += time.delta_secs();
    if *age < ROOT_AFTER {
        return;
    }
    pending.told = None;
    let how = progress(&regions, first);
    // Once the roots are open, further seeds break nothing.
    if how.planted > sylva_sim::ending::TO_OPEN && how.open() {
        return;
    }
    let from = land.heart(HOME);
    notices.waiting.push_back(Notice::Root(how.broken() as u8, how.kinds as u8, bearing(from, land.last().tree)));
}

/// A seed in the First Tree begins the end.
fn begin(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    mut planted: MessageReader<Planted>,
    mut pending: ResMut<Pending>,
) {
    let first = place.0.terrain.first_tree();
    if planted.read().any(|planted| planted.region == first) {
        pending.end = Some(0.0);
    }
    let Some(age) = pending.end.as_mut() else { return };
    *age += time.delta_secs();
    if *age >= AFTER {
        pending.end = None;
        commands.insert_resource(Finale(0.0));
    }
}

/// While it is shown, nobody moves and no board opens.
fn still(
    mut commands: Commands,
    time: Res<Time>,
    finale: Option<ResMut<Finale>>,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<Settings>,
    mut menu: ResMut<Menu>,
    mut heroes: Query<&mut Intent, With<Player>>,
    mut notices: ResMut<Notices>,
) {
    let Some(mut finale) = finale else { return };
    finale.0 += time.delta_secs();
    for mut intent in &mut heroes {
        *intent = Intent::default();
    }
    let skips = keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::Enter) || settings.just_pressed(&keys, Do::Jump) || settings.just_pressed(&keys, Do::Reach);
    if menu.page.is_some() {
        menu.page = None;
    }
    notices.waiting.clear();
    if finale.0 > LASTS || skips && finale.0 > HELD {
        commands.remove_resource::<Finale>();
    }
}

fn ease(from: f32, to: f32, t: f32) -> f32 {
    let t = ((t - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where the camera stands and what it looks at, so long after the end began. It goes around the
/// tree as it rises, then leans towards the lands that were planted.
pub fn shot(t: f32, foot: Vec3, axis: Vec2, over: Vec2) -> Transform {
    let rises = ease(0.0, 15.0, t);
    let angle = axis.to_angle() + 0.5 - ease(0.0, LASTS, t) * TAU * 0.3;
    let away = 46.0 + rises * 66.0;
    let high = 7.0 + rises * 80.0;
    let around = Vec2::from_angle(angle) * away;
    let near = foot + Vec3::new(around.x, high, around.y);
    let look = foot + Vec3::Y * (38.0 + rises * 12.0);
    // Out over the planted lands, high above them, looking on.
    let out = ease(12.0, 24.0, t) * (1.0 - ease(26.0, 32.0, t));
    let towards = (over - foot.xz()).normalize_or(axis);
    let far = foot + Vec3::new(towards.x * 140.0, 150.0, towards.y * 140.0);
    let beyond = foot + Vec3::new(towards.x * 330.0, 0.0, towards.y * 330.0);
    let at = near.lerp(far, out);
    let target = look.lerp(beyond, out);
    Transform::from_translation(at).looking_at(target, Vec3::Y)
}

#[allow(clippy::type_complexity)]
fn rise(
    mut commands: Commands,
    finale: Option<Res<Finale>>,
    place: Res<Place>,
    regions: Res<Regions>,
    mut camera: Single<(Entity, &mut Transform), With<Camera3d>>,
    mut sky: Single<&mut Transform, (With<Sky>, Without<Camera3d>)>,
    mut huds: Query<(Entity, &ChildOf, &mut Visibility, Option<&Tucked>)>,
) {
    let (eye, drawn) = &mut *camera;
    // The bars, the small map and the boards step aside, and come back after.
    for (entity, child, mut shown, tucked) in &mut huds {
        if child.parent() != *eye {
            continue;
        }
        match (finale.is_some(), tucked) {
            (true, None) => {
                commands.entity(entity).insert(Tucked(*shown));
                *shown = Visibility::Hidden;
            }
            (true, Some(_)) => *shown = Visibility::Hidden,
            (false, Some(before)) => {
                *shown = before.0;
                commands.entity(entity).remove::<Tucked>();
            }
            (false, None) => {}
        }
    }
    let Some(finale) = finale else { return };
    let terrain = place.0.terrain;
    let last = terrain.last();
    let first = terrain.first_tree();
    let foot = Vec3::new(last.tree.x, terrain.surface(last.tree.x, last.tree.y), last.tree.y);
    let hearts: Vec<Vec2> = regions.all_planted().filter(|(id, _)| *id != first).map(|(id, _)| terrain.heart(id)).collect();
    let over = if hearts.is_empty() { terrain.heart(HOME) } else { hearts.iter().sum::<Vec2>() / hearts.len() as f32 };
    **drawn = shot(finale.0, foot, last.axis, over);
    sky.translation = drawn.translation;
}

/// What is said at this moment: a line, or the last card.
fn sheet(shows: usize, deaths: u32, planted: usize, played: f64) -> Sheet<()> {
    let mut out = Sheet::default();
    if let Some((.., line)) = LINES.get(shows) {
        let wide = letters::width(line) as f32 + 28.0;
        out.add(0.0, 0.0, 0.0, crate::board::What::Wood(Vec2::new(wide, 24.0)));
        out.centred(0.0, -3.0, 1.0, Mat::Silk, *line);
        return out;
    }
    let minutes = (played / 60.0) as u64;
    out.add(0.0, 0.0, 0.0, crate::board::What::Wood(Vec2::new(250.0, 104.0)));
    out.centred(0.0, 16.0, 4.0, Mat::Silk, "Sylva");
    out.centred(0.0, -8.0, 1.0, Mat::SilkDim, format!("{} h {:02} min played", minutes / 60, minutes % 60));
    out.centred(0.0, -22.0, 1.0, Mat::SilkDim, format!("{planted} regions planted, {deaths} deaths"));
    out
}

#[allow(clippy::too_many_arguments)]
fn words(
    mut commands: Commands,
    finale: Option<Res<Finale>>,
    place: Res<Place>,
    regions: Res<Regions>,
    tally: Res<Tally>,
    clock: Res<Clock>,
    camera: Single<(&Transform, &Projection), With<Camera3d>>,
    mut board: Single<(Entity, &mut Board, &mut Transform), Without<Camera3d>>,
    (mut carved, mut meshes, chips): (ResMut<Carved>, ResMut<Assets<Mesh>>, Res<Chips>),
) {
    let (root, board, drawn) = &mut *board;
    let shows = finale.as_ref().and_then(|finale| {
        let t = finale.0;
        LINES.iter().position(|(from, to, _)| (*from..*to).contains(&t)).or((t >= TITLE).then_some(LINES.len()))
    });
    if shows != board.shows {
        board.shows = shows;
        commands.entity(*root).despawn_related::<Children>();
        if let Some(shows) = shows {
            let planted = progress(&regions, place.0.terrain.first_tree()).planted;
            hang(&mut commands, *root, &sheet(shows, tally.deaths, planted, clock.played), None, &mut carved, &mut meshes, &chips, &board.ink);
        }
    }
    let Some(shows) = shows else {
        drawn.scale = Vec3::ZERO;
        return;
    };
    let (eye, projection) = *camera;
    // Lines low on the view, the last card in its middle.
    let y = if shows < LINES.len() { -126.0 } else { 0.0 };
    let wide = if shows < LINES.len() { 460.0 } else { 270.0 };
    let place = hung(view_of(projection), Vec2::new(0.0, y), wide);
    **drawn = *eye * place;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_lasts_as_long_as_promised_and_every_line_fits() {
        assert!((25.0..=40.0).contains(&LASTS));
        for (i, (from, to, line)) in LINES.iter().enumerate() {
            assert!(from < to && *to <= TITLE && letters::width(line) < 430, "{i}: {line}");
            assert!(i == 0 || LINES[i - 1].1 <= *from);
        }
    }

    /// The camera starts near the foot of the tree, and ends far above it.
    #[test]
    fn the_camera_rises() {
        let at = |t| shot(t, Vec3::ZERO, Vec2::X, Vec2::new(-1000.0, 0.0)).translation;
        assert!(at(0.0).y < 10.0 && at(10.0).y > 50.0 && at(LASTS).y > 80.0);
        assert!(at(22.0).x < -120.0, "out over the planted lands: {}", at(22.0));
    }
}
