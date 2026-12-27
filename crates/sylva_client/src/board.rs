//! Boards of pale wood that hang in front of the camera, with letters cut in them. Menus and
//! notices are both made of a `Sheet`: a list of things and where they are, in points. The view
//! is always 360 points high, and a board is only built again when its sheet changes.

use crate::{
    chart::{Sign, drawn},
    clothes,
    effects::Chips,
    grown::heart_seed,
    hud::view_size,
    letters,
    look::HudMaterial,
    meshing::mesh_of,
    seeds::seed_shape,
    wanderer::shown,
};
use bevy::{light::NotShadowCaster, platform::collections::HashMap, prelude::*};
use sylva_sim::{arms::{Gear, Seed}, wear::{Piece, Wear}};
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel, noise::hash};

pub struct BoardPlugin;

impl Plugin for BoardPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Carved>().add_systems(Update, (turn, pop));
    }
}

/// In front of the bars, which hang half a metre away.
const AWAY: f32 = 0.42;
pub const HIGH: f32 = 360.0;
/// Half of the view is this high, one metre away. See `camera.rs`.
fn point(view: Vec2) -> f32 {
    view.y * AWAY * 2.0 / HIGH
}

/// From the eye to the board, in points, with the 58 degrees of `camera.rs`.
const EYE: f32 = 324.7;

/// How much smaller and closer to the middle something at this height must be, to be seen where
/// the sheet says. Without it, what stands out of the wood leans towards the edges.
pub fn seen_at(z: f32) -> f32 {
    1.0 - z / EYE
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// Letters, how large, and their colour. It stands on its place, to the right of it.
    Text(String, f32, Mat),
    /// A flat piece, around its middle.
    Slab(Vec2, Mat),
    /// How many points it is high. It turns slowly.
    Seed(Seed, f32),
    /// The same, still, for a cell of the bag.
    Kept(Seed, f32),
    /// A seed nobody has found: only its outline.
    Shade(Seed, f32),
    Gear(Gear, f32),
    /// What a guardian leaves for the heart-tree.
    HeartSeed(f32),
    /// The same at a slant, and still: to fill a cell of the bag.
    Item(Gear, f32),
    /// Something to wear, that turns, still in its cell, or only its outline.
    Wear(Piece, f32),
    Folded(Piece, f32),
    Unworn(Wear, f32),
    /// The wood itself, around its middle.
    Wood(Vec2),
    /// One small board of finer wood, for the title screen.
    Plank(Vec2),
    /// The map, which was put among what is carved. The number says that it was drawn again.
    Map(u32),
    /// How many times larger than one point to a voxel.
    Sign(Sign, f32),
}

impl What {
    pub const MAP: &str = "map";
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
        let text = text.into();
        // Nothing to cut: an empty shape is one the renderer complains about.
        if !text.trim().is_empty() {
            self.add(x, y, 8.2, What::Text(text, size, mat));
        }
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

impl Carved {
    pub fn cut(&mut self, name: String, meshes: &mut Assets<Mesh>, shape: impl FnOnce() -> Assembly) -> Handle<Mesh> {
        self.0.entry(name).or_insert_with(|| meshes.add(mesh_of(&shape()))).clone()
    }

    /// Made elsewhere, to be hung by its name.
    pub fn put(&mut self, name: &str, mesh: Handle<Mesh>) {
        self.0.insert(name.into(), mesh);
    }
}

/// How much of a board is there. It fades in while it grows a little, quickly, because menus are
/// opened all the time. It can be called back at any moment.
#[derive(Clone, Copy, Default)]
pub struct Fade {
    pub shown: f32,
}

/// Seconds to come and to go.
const COMES: f32 = 0.16;
const GOES: f32 = 0.11;

impl Fade {
    pub fn go(&mut self, on: bool, lively: bool, dt: f32) {
        let step = if !lively { 1.0 } else if on { dt / COMES } else { dt / GOES };
        self.shown = (self.shown + if on { step } else { -step }).clamp(0.0, 1.0);
    }

    pub fn size(&self) -> f32 {
        0.965 + 0.035 * ease_out(self.shown)
    }

    pub fn paint(&self, ink: &Handle<HudMaterial>, huds: &mut Assets<HudMaterial>) {
        let gone = 1.0 - self.shown;
        if huds.get(ink).is_some_and(|ink| ink.gone.x != gone)
            && let Some(mut ink) = huds.get_mut(ink)
        {
            ink.gone.x = gone;
        }
    }
}

pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4)
}

/// Was not there a moment ago: grows to its size.
#[derive(Component)]
struct Pops {
    size: Vec3,
    age: f32,
}

fn pop(mut commands: Commands, time: Res<Time<Real>>, mut things: Query<(Entity, &mut Pops, &mut Transform)>) {
    for (entity, mut pops, mut drawn) in &mut things {
        pops.age += time.delta_secs().min(0.05) / 0.2;
        drawn.scale = pops.size * (0.8 + 0.2 * ease_out(pops.age));
        if pops.age >= 1.0 {
            commands.entity(entity).remove::<Pops>();
        }
    }
}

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

/// A single board, with a thin edge of bark, long streaks of grain and a peg at each end.
fn plank(size: Vec2) -> Assembly {
    const GRAIN: f32 = 1.5;
    let (wide, high) = ((size.x / GRAIN) as i32, (size.y / GRAIN) as i32);
    let model = VoxelModel::from_fn(IVec3::new(wide, high, 4), |p| {
        let (x, y) = (p.x.min(wide - 1 - p.x), p.y.min(high - 1 - p.y));
        if x + y < 3 {
            return None;
        }
        if x < 2 || y < 2 || x + y < 5 {
            return (p.z < 3).then_some(if p.y < 2 { Mat::Ink } else { Mat::BarkDark });
        }
        if (x - 4).abs() <= 1 && (p.y - high / 2).abs() <= 1 {
            return Some(Mat::BarkDark);
        }
        // The grain keeps to the edges: through the middle, it would strike the words out.
        let edge = y < (high / 5).max(4);
        (p.z < 3).then_some(if edge && hash(p.x / 9, p.y, 21) > 0.86 { Mat::Earth } else { Mat::Path })
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::new(wide as f32 / 2.0, high as f32 / 2.0, 0.0), Vec3::ZERO, Quat::IDENTITY, GRAIN));
    out
}

/// Only where something is, seen from the front.
fn outline(mut shape: Assembly) -> Assembly {
    for part in &mut shape.parts {
        let model = &part.model;
        part.model = VoxelModel::from_fn(model.size, |p| (p.z == model.size.z / 2 && (0..model.size.z).any(|z| model.get(p.with_z(z)) != 0)).then_some(Mat::Earth));
    }
    shape
}

/// Hangs the sheet under `root`, in place of what was there. Objects that are not in `old` pop in.
#[allow(clippy::too_many_arguments)]
pub fn hang<A>(commands: &mut Commands, root: Entity, sheet: &Sheet<A>, old: Option<&Sheet<A>>, carved: &mut Carved, meshes: &mut Assets<Mesh>, chips: &Chips, ink: &Handle<HudMaterial>) {
    commands.entity(root).despawn_related::<Children>();
    // Menus say few different things, but nobody knows which.
    if carved.0.len() > 400 {
        carved.0.retain(|name, _| name == What::MAP);
    }
    for (at, what) in &sheet.things {
        let mut cut = |name: String, shape: &dyn Fn() -> Assembly| Mesh3d(carved.0.entry(name).or_insert_with(|| meshes.add(mesh_of(&shape()))).clone());
        let mut place = Transform::from_translation(*at);
        let true_size = seen_at(at.z);
        place.translation *= Vec3::new(true_size, true_size, 1.0);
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
            What::Map(_) => {
                place.scale.z = 0.09;
                cut(What::MAP.into(), &Assembly::default)
            }
            What::Sign(sign, size) => {
                place.scale = Vec3::splat(*size);
                cut(format!("sign {sign:?}"), &|| drawn(*sign))
            }
            What::Wood(size) => cut(format!("wood {size}"), &|| wood(*size)),
            What::Plank(size) => cut(format!("plank {size}"), &|| plank(*size)),
            What::Seed(seed, high) => {
                place.scale = Vec3::splat(high / 21.0);
                turns = Some(Turns(Quat::IDENTITY));
                cut(format!("seed {seed:?}"), &|| seed_shape(*seed, 1.0))
            }
            What::HeartSeed(high) => {
                place.scale = Vec3::splat(high / 21.0);
                turns = Some(Turns(Quat::IDENTITY));
                cut("heart-seed".into(), &|| heart_seed(1.0))
            }
            What::Kept(seed, high) => {
                place.scale = Vec3::new(1.0, 1.0, 0.3) * (high / 21.0);
                cut(format!("seed {seed:?}"), &|| seed_shape(*seed, 1.0))
            }
            What::Shade(seed, high) => {
                place.scale = Vec3::splat(high / 21.0);
                cut(format!("shade {seed:?}"), &|| outline(seed_shape(*seed, 1.0)))
            }
            What::Wear(piece, high) => {
                place.scale = Vec3::splat(*high);
                turns = Some(Turns(Quat::from_rotation_x(0.2)));
                cut(format!("wear {:?} {:?}", piece.wear, piece.charm), &|| clothes::shown(*piece))
            }
            What::Folded(piece, high) => {
                place.scale = Vec3::new(1.0, 1.0, 0.2) * *high;
                cut(format!("wear {:?} {:?}", piece.wear, piece.charm), &|| clothes::shown(*piece))
            }
            What::Unworn(wear, high) => {
                place.scale = Vec3::new(1.0, 1.0, 0.05) * *high;
                cut(format!("unworn {wear:?}"), &|| outline(clothes::shown(Piece::plain(*wear))))
            }
            What::Item(gear, high) => {
                let staff = gear.kind == sylva_sim::arms::Weapon::Staff;
                // Nearly flat, or what is close to the eye would lean out of its cell.
                place.scale = Vec3::new(1.0, 1.0, 0.25) * (high / if staff { 1.9 } else { 1.0 });
                place.rotation = Quat::from_rotation_z(if staff { -0.72 } else { 0.0 });
                cut(format!("{:?} {:?} {:?}", gear.kind, gear.rank, gear.knack), &|| shown(gear))
            }
            What::Gear(gear, high) => {
                let long = if gear.kind == sylva_sim::arms::Weapon::Staff { 2.2 } else { 1.05 };
                place.scale = Vec3::splat(high / long);
                turns = Some(Turns(Quat::from_rotation_z(-0.12)));
                cut(format!("{:?} {:?} {:?}", gear.kind, gear.rank, gear.knack), &|| shown(gear))
            }
        };
        place.scale *= true_size;
        let mut thing = commands.spawn((mesh, MeshMaterial3d(ink.clone()), place, NotShadowCaster, ChildOf(root)));
        if let Some(turns) = turns {
            thing.insert(turns);
        }
        if matches!(what, What::Item(..) | What::Gear(..) | What::Seed(..) | What::Kept(..) | What::Wear(..)) {
            if old.is_some_and(|old| !old.things.iter().any(|(was, other)| was == at && other == what)) {
                thing.insert((Pops { size: place.scale, age: 0.0 }, place.with_scale(place.scale * 0.8)));
            }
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
