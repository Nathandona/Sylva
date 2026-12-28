//! The Roots to the eye: the room that is laid (`rooms.rs`), what it asks (`marks.rs`), the line
//! that tells how deep one is, and what was last told of a run that ended. Its boards are
//! `menu/roots.rs`, its rules are in the simulation.

mod marks;
mod rooms;
pub mod tries;
pub mod words;

use crate::{
    board::{BETWEEN, CAPS, Carved, HIGH, MARGIN, Sheet, What, fine, hang, hung_by, view_of},
    effects::Chips,
    letters,
    look::HudMaterial,
    menu::Menu,
};
use bevy::prelude::*;
use sylva_sim::{
    Player, SimSystems,
    fight::Vitals,
    roots::{Delve, Delver, Ended, Knot, Stage},
};
use sylva_worldgen::Mat;

pub struct RootsPlugin;

impl Plugin for RootsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Last>()
            .add_systems(PostStartup, spawn)
            .add_systems(
                Update,
                (
                    // A guest is only told of the run: the room is laid here.
                    sylva_sim::roots::lay.run_if(resource_exists::<sylva_net::Guest>),
                    (rooms::draw, rooms::mouth, marks::hang, marks::turn, hear, line).chain(),
                )
                    .chain()
                    .after(SimSystems),
            );
    }
}

/// Whether a place is down in the rooms, where the sky, the animals and the map have no say.
pub fn below(at: Vec3) -> bool {
    sylva_worldgen::roots::within(at.xz())
}

/// The end of the last run of the hero of this window, until it has been read.
#[derive(Resource, Default)]
pub struct Last(pub Option<Ended>);

fn hear(me: Res<crate::Me>, mut ended: MessageReader<Ended>, heroes: Query<(Entity, &Player)>, mut last: ResMut<Last>) {
    for told in ended.read() {
        if heroes.get(told.who).is_ok_and(|(_, player)| *player == me.0) {
            last.0 = Some(*told);
        }
    }
}

/// The line in the upper left corner.
#[derive(Component, Default)]
struct Line {
    says: (String, String),
    unit: f32,
    view: Vec2,
    ink: Handle<HudMaterial>,
}

fn spawn(mut commands: Commands, camera: Single<Entity, With<Camera3d>>, mut huds: ResMut<Assets<HudMaterial>>) {
    commands.spawn((Line { ink: huds.add(HudMaterial::default()), ..default() }, Transform::from_scale(Vec3::ZERO), Visibility::default(), ChildOf(*camera)));
}

/// How deep one is, and what there is to do.
#[allow(clippy::too_many_arguments)]
fn line(
    me: Res<crate::Me>,
    mut commands: Commands,
    delve: Res<Delve>,
    menu: Res<Menu>,
    heroes: Query<(&Player, Option<&Delver>)>,
    knots: Query<&Vitals, With<Knot>>,
    windows: Query<&Window>,
    projection: Single<&Projection, With<Camera3d>>,
    mut board: Single<(Entity, &mut Line, &mut Transform)>,
    mut carved: ResMut<Carved>,
    mut meshes: ResMut<Assets<Mesh>>,
    chips: Res<Chips>,
) {
    let (root, board, drawn) = &mut *board;
    let mine = heroes.iter().find(|(player, _)| **player == me.0).and_then(|(_, delver)| delver);
    let Some(run) = delve.run.as_ref().filter(|run| run.depth > 0 && mine.is_some() && !menu.is_open()) else {
        drawn.scale = Vec3::ZERO;
        return;
    };
    let says = match run.stage {
        Stage::Fight => words::task(run, knots.iter().filter(|vitals| !vitals.is_down()).count()),
        Stage::Choose(left) => format!("Waiting for the others, {:.0} s", left.ceil()),
        Stage::Descend(_) => "Further down".into(),
    };
    let says = (format!("Depth {}", run.depth), says);
    let view = view_of(&projection);
    let unit = fine(windows.single().ok().map(|window| window.physical_height() as f32));
    let size = Vec2::new(
        (letters::width(&says.0).max(letters::width(&says.1)) as f32 + 2.0 * MARGIN).max(120.0),
        2.0 * MARGIN + 2.0 * CAPS + BETWEEN,
    );
    let at = Vec2::new(-(HIGH * view.x / view.y / unit) / 2.0 + MARGIN + size.x / 2.0, (0.5 * HIGH / unit).floor() - MARGIN - size.y / 2.0).round();
    if board.says != says || board.unit != unit || board.view != view {
        let mut sheet = Sheet::<()> { unit, from_middle: at, ..default() };
        sheet.add(0.0, 0.0, 0.0, What::Wood(size));
        let left = MARGIN - size.x / 2.0;
        sheet.text(left, size.y / 2.0 - MARGIN - CAPS, 1.0, Mat::Gold, says.0.clone());
        sheet.text(left, MARGIN - size.y / 2.0, 1.0, Mat::Silk, says.1.clone());
        hang(&mut commands, *root, &sheet, None, &mut carved, &mut meshes, &chips, &board.ink);
        (board.says, board.unit, board.view) = (says, unit, view);
    }
    **drawn = hung_by(view, at, size.x + 2.0 * MARGIN, unit);
}
