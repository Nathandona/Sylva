//! Boards of dark lacquer that hang in front of the camera, with pale letters on them. Menus and
//! notices are both made of a `Sheet`: a list of things and where they are, in points. The view
//! is always 360 points high, and a board is only built again when its sheet changes.

use crate::{
    chart::{Sign, drawn},
    clothes,
    effects::Chips,
    grown::heart_seed,
    hero,
    hud::view_size,
    letters,
    look::HudMaterial,
    meshing::mesh_of,
    seeds::seed_shape,
    wanderer::shown,
};
use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    platform::collections::HashMap,
    prelude::*,
};
use sylva_sim::{arms::{Gear, Seed}, wear::{Outfit, Piece, Wear}};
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

// One spacing for every board, in points.
/// From the edge of a board to anything on it, the same on all four sides.
pub const MARGIN: f32 = 12.0;
/// The same inside the panes of the bag, which stand close to each other.
pub const INSIDE: f32 = 10.0;
/// Between cells, between panes and buttons side by side, and between groups.
pub const GAP: f32 = 4.0;
pub const BETWEEN: f32 = 6.0;
pub const GROUP: f32 = 12.0;
/// From one line of text to the next, and from one row of controls to the next.
pub const LINE: f32 = 12.0;
pub const ROW: f32 = 18.0;
/// A capital letter, and a title at twice that size. What is chosen in a header is as high.
pub const CAPS: f32 = 7.0;
pub const TITLE: f32 = 14.0;
/// A button, and a key drawn as a key.
pub const BUTTON: f32 = 16.0;
pub const KEY: f32 = 15.0;
/// From the top of a board to what stands under its header.
pub const HEADER: f32 = MARGIN + TITLE + BETWEEN + 1.0 + GROUP;

/// How wide a key with this name is drawn.
pub fn key_wide(label: &str) -> f32 {
    (letters::width(label) as f32 + 10.0).max(17.0)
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
    /// The board itself, around its middle: lacquer with a thin line and cut corners. Menus let
    /// the world show through it a little.
    Wood(Vec2),
    /// A smaller piece on a board: its size, what fills it, and the line around it.
    Card(Vec2, Mat, Mat),
    /// The hero, so many points high, who turns a little. See `Carved::spin`.
    Hero(Gear, Outfit, f32),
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
    /// Where it hangs, in points from the middle of the view, for one that hangs away from it.
    pub from_middle: Vec2,
}

impl<A> Default for Sheet<A> {
    fn default() -> Self {
        Self { things: Vec::new(), buttons: Vec::new(), from_middle: Vec2::ZERO }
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

    /// The top of a board of this size: its name at the left and a line under it. What is chosen
    /// from there stands at the right, `TITLE` high, around `head`. Says where the rest begins.
    pub fn header(&mut self, wide: f32, high: f32, title: &str) -> f32 {
        let top = high / 2.0 - MARGIN;
        self.text(MARGIN - wide / 2.0, top - TITLE, 2.0, Mat::Silk, title);
        self.add(0.0, top - TITLE - BETWEEN - 0.5, 6.5, What::Slab(Vec2::new(wide - 2.0 * MARGIN, 1.0), Mat::Malachite));
        high / 2.0 - HEADER
    }

    /// A key drawn as a key, from its left edge, around the height `y`. Says how wide it is.
    pub fn keycap(&mut self, left: f32, y: f32, label: &str) -> f32 {
        let wide = key_wide(label);
        let middle = left + wide / 2.0;
        self.add(middle, y, 6.5, What::Slab(Vec2::new(wide, KEY), Mat::Malachite));
        self.add(middle, y + 0.5, 7.0, What::Slab(Vec2::new(wide - 2.0, KEY - 3.0), Mat::Silk));
        self.centred(middle, y - 3.0, 1.0, Mat::Ink, label);
        wide
    }

    /// Lines under each other. Says where the next one would stand.
    pub fn wrapped(&mut self, x: f32, mut y: f32, wide: f32, mat: Mat, text: &str) -> f32 {
        for line in letters::wrap(text, wide as i32) {
            self.text(x, y, 1.0, mat, line);
            y -= LINE;
        }
        y
    }
}

/// Everything that was cut once, to be hung again.
#[derive(Resource, Default)]
pub struct Carved {
    shapes: HashMap<String, Handle<Mesh>>,
    /// For the boards that let the world show through: the ink of their panes, by that of the rest.
    panes: HashMap<AssetId<HudMaterial>, Handle<HudMaterial>>,
    /// How far the hero on a board was turned by hand, in radians.
    pub spin: f32,
}

impl Carved {
    pub fn cut(&mut self, name: String, meshes: &mut Assets<Mesh>, shape: impl FnOnce() -> Assembly) -> Handle<Mesh> {
        self.shapes.entry(name).or_insert_with(|| meshes.add(mesh_of(&shape()))).clone()
    }

    /// Made elsewhere, to be hung by its name.
    pub fn put(&mut self, name: &str, mesh: Handle<Mesh>) {
        self.shapes.insert(name.into(), mesh);
    }

    /// Lets the world show through the boards hung with this ink. Says what their panes are drawn
    /// with, which has to fade with them.
    pub fn pane(&mut self, ink: &Handle<HudMaterial>, huds: &mut Assets<HudMaterial>) -> Handle<HudMaterial> {
        let mut glass = HudMaterial::default();
        (glass.gone.y, glass.blend) = (1.0, true);
        let pane = huds.add(glass);
        self.panes.insert(ink.id(), pane.clone());
        pane
    }
}

/// Points of the board that are cut from its corners, and from those of what lies on it.
const CUT: i32 = 6;
const SMALL_CUT: i32 = 3;
/// How much shows through the band around a pane, and how wide it is. The middle is solid: seeing
/// through all of a pane cost 2 ms a frame.
const THROUGH_RIM: f32 = 0.2;
const RIM: i32 = 3;
/// Points of gold along each edge from a corner of a board.
const GILT: i32 = 10;

/// A flat piece with stepped corners and a line of one point around it, made of one strip for each
/// row that differs. Each corner of a strip says in `uv_b.y` how much shows through.
/// A pane comes in two shapes, the see-through band (`glass`) and all the rest.
fn plate(size: Vec2, fill: Mat, line: Mat, pane: bool, glass: bool) -> Mesh {
    let (wide, high) = (size.x.round() as i32, size.y.round() as i32);
    let cut = if pane { CUT } else { SMALL_CUT };
    let inset = |row: i32| (cut - row.min(high - 1 - row)).max(0);
    let (mut positions, mut surface, mut motion, mut indices) = (Vec::<[f32; 3]>::new(), Vec::<[f32; 2]>::new(), Vec::<[f32; 2]>::new(), Vec::<u32>::new());
    let mut quad = |x: (i32, i32), y: (i32, i32), z: f32, mat: Mat, through: f32| {
        if x.1 <= x.0 || y.1 <= y.0 || pane && (through > 0.0) != glass {
            return;
        }
        let first = positions.len() as u32;
        for (x, y) in [(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)] {
            positions.push([x as f32 - wide as f32 / 2.0, y as f32 - high as f32 / 2.0, z]);
            surface.push([mat as u8 as f32, 1.0]);
            motion.push([0.5, through]);
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    };
    // Rows that are alike are drawn at once.
    let shape = |row: i32| {
        let rim = pane && (row < RIM || row >= high - RIM);
        let near = inset((row - 1).max(0)).max(inset((row + 1).min(high - 1)));
        let end = row == 0 || row == high - 1;
        let gilt = pane && row.min(high - 1 - row) < cut + GILT;
        (inset(row), rim, near, end, gilt, if gilt || end { row } else { -1 })
    };
    let mut row = 0;
    while row < high {
        let like = shape(row);
        let mut to = row + 1;
        while to < high && shape(to) == like {
            to += 1;
        }
        let (in_by, rim, near, end, ..) = like;
        let (from, until) = (in_by, wide - in_by);
        if !pane {
            quad((from, until), (row, to), 0.0, fill, 0.0);
        } else if rim {
            quad((from, until), (row, to), 0.0, fill, THROUGH_RIM);
        } else {
            quad((from, RIM), (row, to), 0.0, fill, THROUGH_RIM);
            quad((RIM, wide - RIM), (row, to), 0.0, fill, 0.0);
            quad((wide - RIM, until), (row, to), 0.0, fill, THROUGH_RIM);
        }
        // The line: a point at each side, as wide as the step it has to join, the whole row at the ends.
        let step = (near - in_by).max(1);
        let spans = if end { vec![(from, until)] } else { vec![(from, from + step), (until - step, until)] };
        let gilt = |x: i32| pane && x.min(wide - 1 - x) + row.min(high - 1 - row) < cut + GILT;
        for (a, b) in spans {
            let mut x = a;
            while x < b {
                let gold = gilt(x);
                let mut next = x + 1;
                while next < b && gilt(next) == gold {
                    next += 1;
                }
                quad((x, next), (row, to), 0.4, if gold { Mat::Gold } else { line }, 0.0);
                x = next;
            }
        }
        row = to;
    }
    let normals = vec![[0.0, 0.0, 1.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, surface)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, motion)
        .with_inserted_indices(Indices::U32(indices))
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

/// The hero on a board: turns slowly from one side to the other, and as far as dragged.
#[derive(Component)]
struct Sways;

/// Radians to each side, and how fast.
const SWAY: f32 = 0.7;
const SWAY_PACE: f32 = 0.45;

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
    if carved.shapes.len() > 400 {
        carved.shapes.retain(|name, _| name == What::MAP);
    }
    let pane = carved.panes.get(&ink.id()).cloned();
    for (at, what) in &sheet.things {
        let mut flat = |name: String, shape: &dyn Fn() -> Mesh| Mesh3d(carved.shapes.entry(name).or_insert_with(|| meshes.add(shape())).clone());
        let mut place = Transform::from_translation(*at);
        let true_size = seen_at(at.z);
        // Seen from the eye, which is before the middle of the view and not of this board.
        let in_view = (at.truncate() + sheet.from_middle) * true_size - sheet.from_middle;
        place.translation = in_view.extend(at.z);
        // A shape of voxels, cut once.
        macro_rules! cut {
            ($name:expr, $shape:expr) => {
                flat($name, &|| mesh_of(&($shape)()))
            };
        }
        let mut turns = None;
        let mut sways = false;
        let mesh = match what {
            What::Text(text, size, mat) => {
                place.scale = Vec3::splat(*size);
                cut!(format!("{mat:?} {text}"), || letters::line(text, *mat))
            }
            What::Slab(size, mat) => {
                place.scale = size.extend(1.0);
                chips.of(*mat)
            }
            What::Map(_) => {
                place.scale.z = 0.09;
                cut!(What::MAP.into(), Assembly::default)
            }
            What::Sign(sign, size) => {
                place.scale = Vec3::splat(*size);
                cut!(format!("sign {sign:?}"), || drawn(*sign))
            }
            What::Wood(size) => flat(format!("pane {size}"), &|| plate(*size, Mat::Lacquer, Mat::Malachite, true, false)),
            What::Card(size, fill, line) => flat(format!("card {size} {fill:?} {line:?}"), &|| plate(*size, *fill, *line, false, false)),
            What::Hero(gear, outfit, high) => {
                place.scale = Vec3::splat(*high);
                sways = true;
                cut!(format!("hero {gear:?} {outfit:?}"), || hero::figure(gear, outfit))
            }
            What::Plank(size) => cut!(format!("plank {size}"), || plank(*size)),
            What::Seed(seed, high) => {
                place.scale = Vec3::splat(high / 21.0);
                turns = Some(Turns(Quat::IDENTITY));
                cut!(format!("seed {seed:?}"), || seed_shape(*seed, 1.0))
            }
            What::HeartSeed(high) => {
                place.scale = Vec3::splat(high / 21.0);
                turns = Some(Turns(Quat::IDENTITY));
                cut!("heart-seed".into(), || heart_seed(1.0))
            }
            What::Kept(seed, high) => {
                place.scale = Vec3::new(1.0, 1.0, 0.3) * (high / 21.0);
                cut!(format!("seed {seed:?}"), || seed_shape(*seed, 1.0))
            }
            What::Shade(seed, high) => {
                place.scale = Vec3::splat(high / 21.0);
                cut!(format!("shade {seed:?}"), || outline(seed_shape(*seed, 1.0)))
            }
            What::Wear(piece, high) => {
                place.scale = Vec3::splat(*high);
                turns = Some(Turns(Quat::from_rotation_x(0.2)));
                cut!(format!("wear {:?} {:?}", piece.wear, piece.charm), || clothes::shown(*piece))
            }
            What::Folded(piece, high) => {
                place.scale = Vec3::new(1.0, 1.0, 0.2) * *high;
                cut!(format!("wear {:?} {:?}", piece.wear, piece.charm), || clothes::shown(*piece))
            }
            What::Unworn(wear, high) => {
                place.scale = Vec3::new(1.0, 1.0, 0.05) * *high;
                cut!(format!("unworn {wear:?}"), || outline(clothes::shown(Piece::plain(*wear))))
            }
            What::Item(gear, high) => {
                let staff = gear.kind == sylva_sim::arms::Weapon::Staff;
                // Nearly flat, or what is close to the eye would lean out of its cell.
                place.scale = Vec3::new(1.0, 1.0, 0.25) * (high / if staff { 1.9 } else { 1.0 });
                place.rotation = Quat::from_rotation_z(if staff { -0.72 } else { 0.0 });
                cut!(format!("{:?} {:?} {:?}", gear.kind, gear.rank, gear.knack), || shown(gear))
            }
            What::Gear(gear, high) => {
                let long = if gear.kind == sylva_sim::arms::Weapon::Staff { 2.2 } else { 1.05 };
                place.scale = Vec3::splat(high / long);
                turns = Some(Turns(Quat::from_rotation_z(-0.12)));
                cut!(format!("{:?} {:?} {:?}", gear.kind, gear.rank, gear.knack), || shown(gear))
            }
        };
        place.scale *= true_size;
        if let What::Wood(size) = what {
            let band = flat(format!("glass {size}"), &|| plate(*size, Mat::Lacquer, Mat::Malachite, true, true));
            commands.spawn((band, MeshMaterial3d(pane.as_ref().unwrap_or(ink).clone()), place, NotShadowCaster, ChildOf(root)));
        }
        let mut thing = commands.spawn((mesh, MeshMaterial3d(ink.clone()), place, NotShadowCaster, ChildOf(root)));
        if sways {
            thing.insert(Sways);
        }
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
fn turn(time: Res<Time<Real>>, carved: Res<Carved>, mut things: Query<(&Turns, &mut Transform), Without<Sways>>, mut heroes: Query<&mut Transform, With<Sways>>) {
    let t = time.elapsed_secs();
    for mut drawn in &mut heroes {
        // The hero looks ahead, away from the eye: half a turn shows the face.
        drawn.rotation = Quat::from_rotation_y(std::f32::consts::PI + (t * SWAY_PACE).sin() * SWAY + carved.spin);
    }
    for (turns, mut drawn) in &mut things {
        drawn.rotation = turns.0 * Quat::from_rotation_y((t * 1.1 + drawn.translation.x * 0.05).sin() * 0.5);
    }
}

/// Where the header's actions stand on a board this high.
pub fn head(high: f32) -> f32 {
    high / 2.0 - MARGIN - TITLE / 2.0
}

/// Checks a sheet against the spacing: nothing closer than the margin to the edge of its board,
/// no text over another, or over a picture that is not in a cell.
#[cfg(test)]
pub fn assert_spaced<A>(sheet: &Sheet<A>, about: &str) {
    let rect = |at: Vec3, size: Vec2| Rect::from_center_size(at.truncate(), size);
    let boards: Vec<(Rect, Vec2)> = sheet
        .things
        .iter()
        .filter_map(|(at, what)| match what {
            What::Wood(size) => Some((rect(*at, *size), match size.y {
                // The line under the panes of the bag, and the board of a tip.
                high if high <= 20.0 => Vec2::new(INSIDE, 3.0),
                high if high <= 40.0 => Vec2::new(MARGIN, 7.0),
                // Panes of the bag.
                high if high == 310.0 => Vec2::splat(INSIDE),
                _ => Vec2::splat(MARGIN),
            })),
            _ => None,
        })
        .collect();
    let held = |part: Rect, what: &dyn std::fmt::Debug| {
        let fits = boards.iter().any(|(board, margin)| {
            let inner = Rect { min: board.min + *margin - 0.6, max: board.max - *margin + 0.6 };
            inner.contains(part.min) && inner.contains(part.max)
        });
        assert!(fits, "{about}: {what:?} at {part:?} is too close to an edge");
    };
    let text = |at: &Vec3, text: &str, size: f32| Rect::new(at.x, at.y, at.x + letters::width(text) as f32 * size, at.y + CAPS * size);
    let mut texts: Vec<(Rect, &str)> = Vec::new();
    for (at, what) in &sheet.things {
        match what {
            What::Text(words, size, _) => {
                let part = text(at, words, *size);
                held(part, what);
                texts.push((part, words));
            }
            What::Slab(size, _) | What::Card(size, ..) => held(rect(*at, *size), what),
            _ => {}
        }
    }
    for (at, size, _) in &sheet.buttons {
        held(rect(at.extend(0.0), *size), &"a button");
    }
    for (i, (one, words)) in texts.iter().enumerate() {
        for (other, more) in &texts[i + 1..] {
            let over = one.intersect(*other);
            assert!(over.width() <= 0.0 || over.height() <= 0.0, "{about}: {words:?} over {more:?}");
        }
    }
    for (at, what) in &sheet.things {
        // The portrait of the thing that is read about, and the hero.
        let picture = match what {
            What::Gear(_, high) | What::HeartSeed(high) | What::Seed(_, high) => rect(*at, Vec2::new(high * 0.6, *high)),
            What::Wear(_, high) => rect(*at, Vec2::splat(*high)),
            What::Shade(_, high) if *high >= 34.0 => rect(*at, Vec2::splat(*high)),
            What::Hero(_, _, high) => rect(*at, Vec2::new(high * 0.55, *high)),
            _ => continue,
        };
        for (part, words) in &texts {
            let over = picture.intersect(*part);
            assert!(over.width() <= 0.0 || over.height() <= 0.0, "{about}: {words:?} over {what:?}");
        }
    }
}
