//! Boards of pale wood that hang in front of the camera, with letters cut in them. Menus and
//! notices are both made of a `Sheet`: a list of things and where they are, in points. The view
//! is always 360 points high, and a board is only built again when its sheet changes.

use crate::{
    effects::Chips,
    hud::view_size,
    letters,
    look::HudInk,
    meshing::mesh_of,
    seeds::seed_shape,
    wanderer::shown,
};
use bevy::{light::NotShadowCaster, platform::collections::HashMap, prelude::*};
use sylva_sim::arms::{Gear, Seed};
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel, noise::hash};

pub struct BoardPlugin;

impl Plugin for BoardPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Carved>().add_systems(Update, turn);
    }
}

/// In front of the bars, which hang half a metre away.
const AWAY: f32 = 0.42;
pub const HIGH: f32 = 360.0;
/// Half of the view is this high, one metre away. See `camera.rs`.
fn point(view: Vec2) -> f32 {
    view.y * AWAY * 2.0 / HIGH
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// Letters, how large, and their colour. It stands on its place, to the right of it.
    Text(String, f32, Mat),
    /// A flat piece, around its middle.
    Slab(Vec2, Mat),
    /// How many points it is high. It turns slowly.
    Seed(Seed, f32),
    /// A seed nobody has found: only its outline.
    Shade(Seed, f32),
    Gear(Gear, f32),
    /// The wood itself, around its middle.
    Wood(Vec2),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sheet<A> {
    pub things: Vec<(Vec3, What)>,
    /// Middle, size, and what happens.
    pub buttons: Vec<(Vec2, Vec2, A)>,
}

impl<A> Default for Sheet<A> {
    fn default() -> Self {
        Self { things: Vec::new(), buttons: Vec::new() }
    }
}

impl<A> Sheet<A> {
    pub fn add(&mut self, x: f32, y: f32, z: f32, what: What) {
        self.things.push((Vec3::new(x, y, z), what));
    }

    pub fn text(&mut self, x: f32, y: f32, size: f32, mat: Mat, text: impl Into<String>) {
        self.add(x, y, 7.0, What::Text(text.into(), size, mat));
    }

    pub fn centred(&mut self, x: f32, y: f32, size: f32, mat: Mat, text: impl Into<String>) {
        let text = text.into();
        self.text((x - letters::width(&text) as f32 * size / 2.0).round(), y, size, mat, text);
    }

    /// Lines under each other. Says where the next one would stand.
    pub fn wrapped(&mut self, x: f32, mut y: f32, wide: f32, mat: Mat, text: &str) -> f32 {
        for line in letters::wrap(text, wide as i32) {
            self.text(x, y, 1.0, mat, line);
            y -= 12.0;
        }
        y
    }
}

/// Everything that was cut once, to be hung again.
#[derive(Resource, Default)]
pub struct Carved(HashMap<String, Handle<Mesh>>);

/// Turns from side to side.
#[derive(Component)]
struct Turns(Quat);

fn wood(size: Vec2) -> Assembly {
    const GRAIN: f32 = 3.0;
    let (wide, high) = ((size.x / GRAIN) as i32, (size.y / GRAIN) as i32);
    let model = VoxelModel::from_fn(IVec3::new(wide, high, 3), |p| {
        let from_edge = p.x.min(wide - 1 - p.x).min(p.y).min(high - 1 - p.y);
        let side = p.x.min(wide - 1 - p.x) + p.y.min(high - 1 - p.y);
        // Whittled corners, and a rim of bark that is not quite even.
        if side < 3 {
            return None;
        }
        let rough = (hash(p.x / 5, p.y / 5, 3) > 0.7) as i32;
        if from_edge < 2 + rough {
            return Some(match hash(p.x / 4, p.y / 3, 6) {
                v if v > 0.86 => Mat::MossDark,
                v if v > 0.5 => Mat::Bark,
                _ => Mat::BarkDark,
            });
        }
        (p.z < 2).then_some(Mat::Path)
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::new(wide as f32 / 2.0, high as f32 / 2.0, 0.0), Vec3::ZERO, Quat::IDENTITY, GRAIN));
    out
}

/// Hangs the sheet under `root`, in place of what was there.
pub fn hang<A>(commands: &mut Commands, root: Entity, sheet: &Sheet<A>, carved: &mut Carved, meshes: &mut Assets<Mesh>, chips: &Chips, ink: &HudInk) {
    commands.entity(root).despawn_related::<Children>();
    // Menus say few different things, but nobody knows which.
    if carved.0.len() > 400 {
        carved.0.clear();
    }
    for (at, what) in &sheet.things {
        let mut cut = |name: String, shape: &dyn Fn() -> Assembly| Mesh3d(carved.0.entry(name).or_insert_with(|| meshes.add(mesh_of(&shape()))).clone());
        let mut place = Transform::from_translation(*at);
        let mut turns = None;
        let mesh = match what {
            What::Text(text, size, mat) => {
                place.scale = Vec3::splat(*size);
                cut(format!("{mat:?} {text}"), &|| letters::line(text, *mat))
            }
            What::Slab(size, mat) => {
                place.scale = size.extend(1.0);
                chips.of(*mat)
            }
            What::Wood(size) => cut(format!("wood {size}"), &|| wood(*size)),
            What::Seed(seed, high) => {
                place.scale = Vec3::splat(high / 21.0);
                turns = Some(Turns(Quat::IDENTITY));
                cut(format!("seed {seed:?}"), &|| seed_shape(*seed, 1.0))
            }
            What::Shade(seed, high) => {
                place.scale = Vec3::splat(high / 21.0);
                cut(format!("shade {seed:?}"), &|| {
                    let mut shape = seed_shape(*seed, 1.0);
                    for part in &mut shape.parts {
                        let model = &part.model;
                        part.model = VoxelModel::from_fn(model.size, |p| (p.z == model.size.z / 2 && (0..model.size.z).any(|z| model.get(p.with_z(z)) != 0)).then_some(Mat::Earth));
                    }
                    shape
                })
            }
            What::Gear(gear, high) => {
                let long = if gear.kind == sylva_sim::arms::Weapon::Staff { 2.2 } else { 1.05 };
                place.scale = Vec3::splat(high / long);
                turns = Some(Turns(Quat::from_rotation_z(-0.12)));
                cut(format!("{:?} {:?} {:?}", gear.kind, gear.rank, gear.knack), &|| shown(gear))
            }
        };
        let mut thing = commands.spawn((mesh, MeshMaterial3d(ink.0.clone()), place, NotShadowCaster, ChildOf(root)));
        if let Some(turns) = turns {
            thing.insert(turns);
        }
    }
}

/// Where a board hangs in the camera's space, `at` points from the middle of the view. In a narrow
/// window it shrinks, so that `wide` points always fit.
pub fn hung(view: Vec2, at: Vec2, wide: f32) -> Transform {
    let point = point(view);
    let fits = (view.x * AWAY * 2.0 / point / wide).min(1.0);
    Transform::from_translation((at * point * fits).extend(-AWAY)).with_scale(Vec3::splat(point * fits))
}

/// From a place in the window, 0 to 1 from its top left, to points from the middle of the board.
pub fn pointed(view: Vec2, wide: f32, at: Vec2) -> Vec2 {
    let point = point(view);
    let fits = (view.x * AWAY * 2.0 / point / wide).min(1.0);
    (at * 2.0 - 1.0) * Vec2::new(view.x, -view.y) * AWAY / (point * fits)
}

pub fn view_of(projection: &Projection) -> Vec2 {
    view_size(projection)
}

/// The game may be stopped, but boards are not part of it.
fn turn(time: Res<Time<Real>>, mut things: Query<(&Turns, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (turns, mut drawn) in &mut things {
        drawn.rotation = turns.0 * Quat::from_rotation_y((t * 1.1 + drawn.translation.x * 0.05).sin() * 0.5);
    }
}
