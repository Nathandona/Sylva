//! Boards of dark lacquer that hang in front of the camera, with pale letters on them. Menus and
//! notices are both made of a `Sheet`: a list of things and where they are, in points. The view
//! is always 360 points high, and a board is only built again when its sheet changes. What can be
//! chosen is a thick block (`What::Cell`): it lights up under the mouse and sinks when pressed.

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
    titles::Face,
    wanderer::shown,
};
use std::f32::consts::{PI, TAU};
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
        app.init_resource::<Carved>().add_systems(Update, (turn, pop, touch));
    }
}

/// In front of the bars, which hang half a metre away.
const AWAY: f32 = 0.42;
pub const HIGH: f32 = 360.0;
/// Half of the view is this high, one metre away. See `camera.rs`.
///
/// Menus are drawn finer: exactly two pixels to a point at 1080p. Letters are only sharp when a
/// point is a whole number of pixels, so other windows take the closest one. Says how large such
/// a point is beside one of the 360.
pub fn fine(pixels: Option<f32>) -> f32 {
    let pixels = pixels.filter(|high| *high >= 540.0).unwrap_or(1080.0);
    // Below 810 pixels a whole number would be too small to read, or too large to fit.
    let each = if pixels < 810.0 { pixels / 540.0 } else { (pixels / 540.0).round() };
    each * HIGH / pixels
}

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

/// How dark or light a colour of the biome is laid, as a share of it.
pub type Shade = f32;
/// A cell at rest, one that is empty, and one of a rare or a fine thing, whose colour is laid dark.
pub const PLAIN: Shade = 1.0;
pub const RARE: Shade = 0.13;
pub const FINE: Shade = 0.18;
/// How much lighter a cell gets under the mouse, and the lit edge and the underside of a block.
const LIT: f32 = 1.3;
const EDGE: f32 = 1.75;
const UNDER: f32 = 0.38;

// One spacing for every board, in points.
/// From the edge of a board to anything on it, the same on all four sides.
pub const MARGIN: f32 = 12.0;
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
    /// Large letters, from their left end.
    Carve(Face, String, Mat),
    /// The board itself, around its middle: a thick slab of lacquer with stepped corners.
    Wood(Vec2),
    /// A block on a board that is only there to be looked at.
    Card(Vec2, Mat, Shade),
    /// A block that can be chosen. It stands around the middle of its button, lights up when that
    /// one is pointed at, and what stands on it sinks with it when pressed.
    Cell(Vec2, Mat, Shade),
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
    /// How large its points are beside those of the view. See `fine`.
    pub unit: f32,
}

impl<A> Default for Sheet<A> {
    fn default() -> Self {
        Self { things: Vec::new(), buttons: Vec::new(), from_middle: Vec2::ZERO, unit: 1.0 }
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

    /// Large letters, which stand on `y`, to the right of `x`.
    pub fn carve(&mut self, x: f32, y: f32, face: Face, mat: Mat, text: impl Into<String>) {
        let text = text.into();
        if !text.trim().is_empty() {
            self.add(x, y, 8.2, What::Carve(face, text, mat));
        }
    }

    /// The top of a board of this size: its name at the left. What is chosen from there stands at
    /// the right, `TITLE` high, around `head`. Says where the rest begins.
    pub fn header(&mut self, wide: f32, high: f32, title: &str) -> f32 {
        self.carve(MARGIN - wide / 2.0, high / 2.0 - MARGIN - Face::Title.caps(), Face::Title, Mat::Silk, title);
        high / 2.0 - HEADER
    }

    /// A key drawn as a key, from its left edge, around the height `y`. Says how wide it is.
    pub fn keycap(&mut self, left: f32, y: f32, label: &str) -> f32 {
        let wide = key_wide(label);
        let middle = left + wide / 2.0;
        self.add(middle, y, 6.5, What::Card(Vec2::new(wide, KEY), Mat::Silk, 0.82));
        self.centred(middle, y - 2.0, 1.0, Mat::Ink, label);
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
    /// How far the hero on a board was turned by hand, in radians.
    pub spin: f32,
    /// The middle of the button that is pointed at, whether it is held down, and whether a key
    /// chose it: keys are answered at once, the mouse with a short light.
    pub pointed: Option<Vec2>,
    pub down: bool,
    pub at_once: bool,
    /// How far each cell is lit, 0 to 1.
    lit: HashMap<IVec2, f32>,
}

/// A cell by its middle, in halves of a point.
fn key(at: Vec2) -> IVec2 {
    (at * 2.0).round().as_ivec2()
}

impl Carved {
    pub fn cut(&mut self, name: String, meshes: &mut Assets<Mesh>, shape: impl FnOnce() -> Assembly) -> Handle<Mesh> {
        self.shapes.entry(name).or_insert_with(|| meshes.add(mesh_of(&shape()))).clone()
    }

    /// Made elsewhere, to be hung by its name.
    pub fn put(&mut self, name: &str, mesh: Handle<Mesh>) {
        self.shapes.insert(name.into(), mesh);
    }

    fn block(&mut self, block: Block, meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
        self.shapes.entry(format!("{block:?}")).or_insert_with(|| meshes.add(block.shape())).clone()
    }
}

/// Steps of light from a cell at rest to one that is pointed at. Each is a shape of its own, so
/// that no ink has to change.
const STEPS: u8 = 4;
/// How far a block is pressed into its board.
const SINKS: f32 = 2.0;

/// A thick slab seen from the front, a little from above: its face with stepped corners, the edge
/// at the top that takes the light, and its underside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Block {
    pub(crate) size: IVec2,
    pub(crate) mat: Mat,
    pub(crate) shade: Shade,
    /// How far it is lit, in `STEPS`.
    pub(crate) lit: u8,
    pub(crate) down: bool,
    /// How long and how many the steps of its corners are, and how thick it is.
    pub(crate) step: i32,
    pub(crate) steps: i32,
    pub(crate) thick: i32,
}

impl Block {
    fn cell(size: Vec2, mat: Mat, shade: Shade) -> Self {
        Self { size: size.round().as_ivec2(), mat, shade, lit: 0, down: false, step: 2, steps: 1, thick: 3 }
    }

    fn board(size: Vec2) -> Self {
        Self { size: size.round().as_ivec2(), mat: Mat::Lacquer, shade: PLAIN, lit: 0, down: false, step: 3, steps: 2, thick: 4 }
    }

    /// Rows of the face, from its foot to its top.
    fn face(&self) -> (i32, i32) {
        let sinks = if self.down { SINKS as i32 } else { 0 };
        (self.thick - sinks, self.size.y - sinks)
    }

    /// How much is cut from both ends of a row of the face.
    fn cut(&self, row: i32) -> Option<i32> {
        let (foot, top) = self.face();
        (foot..top).contains(&row).then(|| (self.steps - (row - foot).min(top - 1 - row) / self.step).max(0) * self.step)
    }

    pub(crate) fn shape(&self) -> Mesh {
        let wide = self.size.x;
        let shade = self.shade * (1.0 + LIT * self.lit as f32 / STEPS as f32);
        let (mut positions, mut surface, mut motion, mut indices) = (Vec::<[f32; 3]>::new(), Vec::<[f32; 2]>::new(), Vec::<[f32; 2]>::new(), Vec::<u32>::new());
        let middle = self.size.as_vec2() / 2.0;
        let mut quad = |x: (i32, i32), y: (i32, i32), z: f32, shade: f32| {
            if x.1 <= x.0 || y.1 <= y.0 {
                return;
            }
            let first = positions.len() as u32;
            for (x, y) in [(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)] {
                positions.push([x as f32 - middle.x, y as f32 - middle.y, z]);
                // What `hud.wesl` makes of it is this share of the colour.
                surface.push([self.mat as u8 as f32, (shade - 0.72) / 0.28]);
                motion.push([0.5, 0.0]);
            }
            indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
        };
        // Its underside is the same shape, further down.
        let under = |row: i32| (1..=self.thick).filter_map(|up| self.cut(row + up)).min();
        let of = |row: i32| (self.cut(row), under(row), self.cut(row + 1));
        let mut row = 0;
        while row < self.size.y {
            let like = of(row);
            let to = (row + 1..self.size.y).find(|next| of(*next) != like).unwrap_or(self.size.y);
            let (face, under, above) = like;
            if let Some(cut) = under.filter(|cut| face.is_none_or(|face| *cut < face)) {
                quad((cut, wide - cut), (row, to), 0.0, shade * UNDER);
            }
            if let Some(cut) = face {
                quad((cut, wide - cut), (row, to), 0.2, shade);
                match above {
                    // The top row, and the treads of the steps.
                    None => quad((cut, wide - cut), (to - 1, to), 0.4, shade * EDGE),
                    Some(above) => {
                        quad((cut, above), (to - 1, to), 0.4, shade * EDGE);
                        quad((wide - above, wide - cut), (to - 1, to), 0.4, shade * EDGE);
                    }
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
}

/// A block that can be chosen, by the middle of its button.
#[derive(Component)]
struct Lights(IVec2, Block);

/// Stands on a block: where, and how it is turned at rest.
#[derive(Component)]
struct On {
    cell: IVec2,
    at: Vec3,
    turned: Quat,
    /// Something to take, which turns around while it is pointed at: how far it has.
    spun: Option<f32>,
}

/// Seconds for a cell to light up and to go dark, and radians a second of what turns on it.
const LIGHTS: f32 = 0.09;
const DARKENS: f32 = 0.16;
const SPINS: f32 = 1.9;

/// Answers the mouse: light, a press, and the thing itself, seen from all around.
fn touch(time: Res<Time<Real>>, mut carved: ResMut<Carved>, mut meshes: ResMut<Assets<Mesh>>, mut cells: Query<(&mut Lights, &mut Mesh3d)>, mut things: Query<(&mut On, &mut Transform)>) {
    let dt = time.delta_secs().min(0.05);
    let carved = &mut *carved;
    let pointed = carved.pointed.map(key);
    if let Some(cell) = pointed {
        carved.lit.entry(cell).or_insert(0.0);
    }
    let at_once = carved.at_once;
    carved.lit.retain(|cell, lit| {
        let on = Some(*cell) == pointed;
        *lit = if at_once { on as u8 as f32 } else { (*lit + if on { dt / LIGHTS } else { -dt / DARKENS }).clamp(0.0, 1.0) };
        on || *lit > 0.0
    });
    for (mut lights, mut mesh) in &mut cells {
        let lit = (carved.lit.get(&lights.0).copied().unwrap_or(0.0) * STEPS as f32).round() as u8;
        let block = Block { lit, down: carved.down && Some(lights.0) == pointed, ..lights.1 };
        if block != lights.1 {
            lights.1 = block;
            mesh.0 = carved.block(block, &mut meshes);
        }
    }
    for (mut on, mut drawn) in &mut things {
        let here = Some(on.cell) == pointed;
        let y = on.at.y - if here && carved.down { SINKS } else { 0.0 };
        if drawn.translation.y != y {
            drawn.translation.y = y;
        }
        let Some(spun) = on.spun.filter(|spun| here || *spun != 0.0) else { continue };
        // Left alone, it goes back the shorter way.
        let next = if here {
            spun + dt * SPINS
        } else {
            let short = (spun + PI).rem_euclid(TAU) - PI;
            if short.abs() < 0.02 { 0.0 } else { short * (-14.0 * dt).exp() }
        };
        on.spun = Some(next);
        drawn.rotation = Quat::from_rotation_y(next) * on.turned;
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
    if carved.shapes.len() > 900 {
        carved.shapes.retain(|name, _| name == What::MAP);
    }
    // Blocks, by their middle: what stands on one moves with it.
    let blocks: Vec<(Vec2, Vec2)> = sheet.things.iter().filter_map(|(at, what)| if let What::Cell(size, ..) = what { Some((at.truncate(), *size)) } else { None }).collect();
    for (at, what) in &sheet.things {
        let block = match what {
            What::Wood(size) => Some(Block::board(*size)),
            What::Card(size, mat, shade) => Some(Block::cell(*size, *mat, *shade)),
            What::Cell(size, mat, shade) => {
                let lit = carved.lit.get(&key(at.truncate())).copied().unwrap_or(0.0);
                Some(Block { lit: (lit * STEPS as f32).round() as u8, ..Block::cell(*size, *mat, *shade) })
            }
            _ => None,
        };
        let block = block.map(|block| (block, carved.block(block, meshes)));
        let mut flat = |name: String, shape: &dyn Fn() -> Mesh| Mesh3d(carved.shapes.entry(name).or_insert_with(|| meshes.add(shape())).clone());
        let mut place = Transform::from_translation(*at);
        let true_size = seen_at(at.z * sheet.unit);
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
            What::Wood(_) | What::Card(..) | What::Cell(..) => Mesh3d(block.as_ref().expect("cut above").1.clone()),
            What::Carve(face, text, mat) => cut!(format!("{face:?} {mat:?} {text}"), || face.line(text, *mat)),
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
                place.scale = Vec3::splat(high / 21.0);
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
                place.scale = Vec3::splat(*high);
                cut!(format!("wear {:?} {:?}", piece.wear, piece.charm), || clothes::shown(*piece))
            }
            What::Unworn(wear, high) => {
                place.scale = Vec3::new(1.0, 1.0, 0.05) * *high;
                cut!(format!("unworn {wear:?}"), || outline(clothes::shown(Piece::plain(*wear))))
            }
            What::Item(gear, high) => {
                let staff = gear.kind == sylva_sim::arms::Weapon::Staff;
                place.scale = Vec3::splat(high / if staff { 1.9 } else { 1.0 });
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
        let mut thing = commands.spawn((mesh, MeshMaterial3d(ink.clone()), place, NotShadowCaster, ChildOf(root)));
        if sways {
            thing.insert(Sways);
        }
        if let (What::Cell(..), Some((block, _))) = (what, block) {
            thing.insert(Lights(key(at.truncate()), block));
        } else if let Some((cell, _)) = blocks.iter().find(|(middle, size)| at.z > 6.5 && ((at.truncate() - *middle).abs() * 2.0).cmple(*size).all()) {
            let spun = matches!(what, What::Item(..) | What::Folded(..) | What::Kept(..)).then_some(0.0);
            thing.insert(On { cell: key(*cell), at: place.translation, turned: place.rotation, spun });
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
    hung_by(view, at, wide, 1.0)
}

/// The same for a sheet with points of another size.
pub fn hung_by(view: Vec2, at: Vec2, wide: f32, unit: f32) -> Transform {
    let point = point(view) * unit;
    let fits = (view.x * AWAY * 2.0 / point / wide).min(1.0);
    Transform::from_translation((at * point * fits).extend(-AWAY)).with_scale(Vec3::splat(point * fits))
}

/// From a place in the window, 0 to 1 from its top left, to points from the middle of the board.
pub fn pointed(view: Vec2, wide: f32, unit: f32, at: Vec2) -> Vec2 {
    let point = point(view) * unit;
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
                // The board of a tip.
                high if high <= 40.0 => Vec2::new(MARGIN, 7.0),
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
            What::Carve(face, words, _) => {
                let part = Rect::new(at.x, at.y, at.x + face.width(words) as f32, at.y + face.caps());
                held(part, what);
                texts.push((part, words));
            }
            What::Slab(size, _) | What::Card(size, ..) | What::Cell(size, ..) => held(rect(*at, *size), what),
            _ => {}
        }
    }
    for (at, size, _) in &sheet.buttons {
        // What can be pressed around a word reaches further than the word, but stays on the board.
        let part = rect(at.extend(0.0), *size);
        assert!(boards.iter().any(|(board, _)| board.inflate(-2.0).contains(part.min) && board.inflate(-2.0).contains(part.max)), "{about}: a button at {part:?} is too close to an edge");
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
