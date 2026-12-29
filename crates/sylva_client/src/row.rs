//! The hero's own part of the playing screen: one row of blocks at the foot of the view. The two
//! attacks of the weapon in hand, the spells on their keys and the gourds, with stamina and sap over
//! what they pay for, and health over all of it, which is what the eye meets first.
//!
//! Everything is laid out in fine points (two pixels at 1080p, see `board::fine`) from the middle of
//! the foot of the view. Shapes are cut once and hung again, never made every frame.

use crate::{
    icons,
    board::{Block, GAP, fine, seen_at},
    bossbar, camera::Lock,
    flask, letters,
    look::HudInk,
    menu::Menu,
    meshing::mesh_of,
    seeds::seed_shape,
    settings::{Do, Labels, Settings},
    hud::view_size,
};
use bevy::{light::NotShadowCaster, mesh::VertexAttributeValues, platform::collections::HashMap, prelude::*};
use std::f32::consts::PI;
use sylva_sim::{
    skills::Spell,
    Player, SimSystems,
    arms::{Arms, Gear, Rank, SLOTS_LIMIT, Seed, Weapon},
    fight::{Fighter, TIRED, Vitals},
    gardener::Gardener,
    risk::Flasks,
    spell::{Refused, SAP_MOST},
};
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel, noise::hash};

pub struct RowPlugin;

impl Plugin for RowPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Told>().add_systems(PostStartup, spawn).add_systems(Update, (tell, draw, fall).chain().after(SimSystems));
    }
}

/// What one block of the health bar holds.
const BERRY: f32 = 10.0;
/// From the eye to the row, in metres.
const AWAY: f32 = 0.5;
/// A square block, the gap between two of a kind and between kinds, and from the foot of the view.
const BLOCK: i32 = 28;
const INNER: i32 = 3;
const BETWEEN: i32 = 8;
const FOOT: i32 = 10;
/// Where the two thin bars stand, how high they are, and the same for health.
const THIN_AT: i32 = FOOT + BLOCK + 3;
const THIN: i32 = 7;
const HEALTH_AT: i32 = THIN_AT + THIN + 2;
const HEALTH: i32 = 12;
/// The top of it all.
const TOP: i32 = HEALTH_AT + HEALTH;
/// The health bar at a hundred health is at least this wide, grows by this much for every ten more,
/// and never past the widest row there is.
const SHORTEST: i32 = 130;
const LONGER: i32 = 5;
const WIDEST: i32 = wide(SLOTS_LIMIT as i32);
/// How long a spell shakes when it is refused, how far in points, and how long a pop takes.
const SHAKES: f32 = 0.35;
const SHAKE: f32 = 2.0;
const POPS: f32 = 0.24;
const POP: f32 = 0.2;
/// Below this share of health the bar beats like a heart.
const LOW: f32 = 0.3;

/// How wide the two attack blocks are, and `slots` spell blocks.
const fn run(slots: i32) -> i32 {
    slots * BLOCK + (slots - 1) * INNER
}

/// The whole row: attacks, spells and the gourd.
const fn wide(slots: i32) -> i32 {
    run(2) + BETWEEN + run(slots) + BETWEEN + BLOCK
}

/// Where everything begins, in points from the middle of the view, and how wide the bars are.
#[derive(Clone, Copy, Debug)]
struct Plan {
    attacks: [i32; 2],
    spells: [i32; SLOTS_LIMIT],
    slots: usize,
    flask: i32,
    /// Where the row begins and how wide it is.
    left: i32,
    wide: i32,
    health: i32,
}

fn plan(slots: usize, health_most: f32) -> Plan {
    let slots = slots.clamp(1, SLOTS_LIMIT);
    let total = wide(slots as i32);
    let left = -(total / 2);
    let spells_at = left + run(2) + BETWEEN;
    let base = (run(2) + BETWEEN + run(slots as i32)).max(SHORTEST);
    let more = ((health_most / BERRY).ceil() as i32 - 10).max(0) * LONGER;
    Plan {
        attacks: [left, left + BLOCK + INNER],
        spells: std::array::from_fn(|i| spells_at + i as i32 * (BLOCK + INNER)),
        slots,
        flask: left + total - BLOCK,
        left,
        wide: total,
        health: (base + more).min(WIDEST.max(base)),
    }
}

/// How high above the foot of the view something in its middle has to start to clear the row, in the
/// points of a board that is 360 high.
pub fn clear_of(pixels: Option<f32>) -> f32 {
    TOP as f32 * fine(pixels) + 2.0 * GAP
}

/// What the row knows, which follows the simulation.
#[derive(Resource, Default)]
struct Told {
    /// 0 out of the view, 1 in place.
    shown: f32,
    needed: bool,
    /// What the bars show, in blocks of health and as shares.
    health: f32,
    stamina: f32,
    sap: f32,
    jolt: f32,
    /// Seconds left to show that something changed.
    changed: f32,
    seeds: Option<([Option<Spell>; 3], Weapon)>,
    /// Seconds left of shaking, and which spell it is that shakes.
    refused: f32,
    asked: Option<usize>,
    shook: [bool; SLOTS_LIMIT],
    rattle: f32,
    /// Seconds since each spell became ready, and since a gourd was filled.
    popped: [f32; SLOTS_LIMIT + 1],
    ready: Option<[bool; SLOTS_LIMIT]>,
    left: u8,
    /// Where the heart is in its beat, 0 to 1.
    beat: f32,
}

#[derive(Component)]
struct Row;

/// One piece of the row, by its number.
#[derive(Component)]
struct Item;

/// A block of health on its way out of the view.
#[derive(Component)]
struct Lost {
    at: Vec3,
    speed: Vec2,
    spin: f32,
    turned: f32,
}

/// Everything that is cut once. Where a shape stands: its lower left corner for blocks, flats,
/// letters and drawings, its middle for seeds, its foot for gourds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Block(Block),
    /// Width, height, colour and how light it is, in hundredths.
    Flat(IVec2, Mat, u16),
    /// A small drawing, one voxel a point, which mouse button it lights, and whether it is dim.
    Art(&'static [&'static str], Option<bool>, bool),
    Seed(Seed, bool),
    Text([u8; 4], Mat),
    Gourd(bool),
}

/// The text of a label, at most four bytes of it.
fn text(label: &str, mat: Mat) -> Shape {
    let mut out = [0; 4];
    let mut end = 0;
    for c in label.chars() {
        if end + c.len_utf8() > out.len() {
            break;
        }
        end += c.encode_utf8(&mut out[end..]).len();
    }
    Shape::Text(out, mat)
}

fn label(bytes: &[u8; 4]) -> &str {
    std::str::from_utf8(bytes).unwrap_or("").trim_end_matches('\0')
}

/// A slab of the row: its corners step once, and it is `thick` high at its foot.
fn block(size: IVec2, mat: Mat, shade: f32, thick: i32, step: i32) -> Block {
    Block { size, mat, shade, lit: 0, down: false, step: step.max(1), steps: (step > 0) as i32, thick }
}

fn flat(size: IVec2, mat: Mat, shade: f32) -> Shape {
    Shape::Flat(size, mat, (shade * 100.0).round() as u16)
}

/// Seen from the front, row by row from the top.
const BOLT: &[&str] = &[
    ".........aaaa...",
    "........affffa..",
    ".......affffffa.",
    ".......affffffa.",
    ".......affffaaa.",
    "......oafffaaa..",
    ".....oo.aaaaa...",
    "....oo.ooaaa....",
    "...oo.oo.o......",
    "..oo.oo.........",
    ".oo.oo..o.......",
    ".o.oo..oo.......",
    "...o..oo........",
    "......o.........",
];
const ROOTS: &[&str] = &[
    ".......s........",
    "......sb........",
    "......bp....s...",
    "...s..pp...sb...",
    "...bs.ppp..bp...",
    "...pb..pp..pp...",
    "...pp..ppp.pp...",
    ".s..pp.ppppp....",
    ".bs.pp..ppp..s..",
    ".pb.ppp.pp..sb..",
    ".ppp.ppppp.ppp..",
    "..pppppppppppp..",
    "dkkpppppppppkkd.",
    "kdkkdkkdkkdkkdkk",
];
const SLASH: &[&str] = &[
    ".......ww.......",
    "......wwr.......",
    ".....wwr........",
    "....wwr.........",
    ".g.wwr.......ww.",
    "..gwr.......wwr.",
    "..dg.......wwr..",
    ".d..g.....wwr...",
    "g......g.wwr....",
    "........gwr.....",
    "........dg......",
    ".......d..g.....",
    "......g.........",
];
const LUNGE: &[&str] = &[
    "......gg........",
    "......gg........",
    "WWWW..gg........",
    "......ggwwwwww..",
    "..ddddggwwwwwwww",
    "......ggrrrrrr..",
    "WWWW..gg........",
    "......gg........",
    "......gg........",
    "................",
    "..WWWWWW........",
];
const CUT: &[&str] = &[
    ".............www",
    "............wwwr",
    "...........wwwr.",
    "..........wwwr..",
    ".........wwwr...",
    "........wwwr....",
    ".......wwwr...W.",
    "..g...wwwr....W.",
    "..gg.wwwr.....W.",
    "...ggwwr.....W..",
    "....ggg.....WW..",
    "...dd.gg..WW....",
    "..dd...gWW......",
    "gdd.............",
    "gg..............",
];
const SHIELD: &[&str] = &[
    "rrrrrrrrrrrrrrr",
    "rkkkkkkgkkkkkkr",
    "rppppppgppppppr",
    "rppppppgppppppr",
    "rpppppgggpppppr",
    "rggggggfggggggr",
    "rpppppgggpppppr",
    "rppppppgppppppr",
    ".rpppppgpppppr.",
    ".rpppppgpppppr.",
    "..rppppgppppr..",
    "...rpppgpppr...",
    "....rppgppr....",
    ".....rpgpr.....",
    "......rrr......",
];
/// A tiny mouse, whose left (`L`) or right (`R`) button is lit.
const MOUSE: &[&str] = &[
    ".LLdRR.",
    "LLLdRRR",
    "LLLdRRR",
    "LLLdRRR",
    "ddddddd",
    "WWWWWWW",
    "WWWWWWW",
    "WWWWWWW",
    ".WWWWW.",
];

pub fn paint(c: u8, right: Option<bool>) -> Option<Mat> {
    Some(match c {
        b'w' => Mat::Silk,
        b'W' => Mat::SilkDim,
        b'g' => Mat::Gold,
        b'a' => Mat::Glow,
        b'f' => Mat::Flower,
        b'o' => Mat::Ochre,
        b'p' => Mat::Path,
        b'k' => Mat::Bark,
        b'd' => Mat::BarkDark,
        b'i' => Mat::Ink,
        b'b' => Mat::Bamboo,
        b's' => Mat::Sprout,
        b'r' => Mat::Rock,
        b'm' => Mat::Petal,
        b'n' => Mat::Flame,
        b'c' => Mat::Ice,
        b'y' => Mat::Gale,
        b'L' => if right == Some(false) { Mat::Glow } else { Mat::SilkDim },
        b'R' => if right == Some(true) { Mat::Glow } else { Mat::SilkDim },
        _ => return None,
    })
}

/// How large a drawing is, in points.
fn size_of(art: &[&str]) -> IVec2 {
    IVec2::new(art.iter().map(|row| row.len()).max().unwrap_or(0) as i32, art.len() as i32)
}

fn drawing(art: &[&str], right: Option<bool>) -> Assembly {
    let size = size_of(art);
    let model = VoxelModel::from_fn(IVec3::new(size.x, size.y, 1), |p| art[(size.y - 1 - p.y) as usize].as_bytes().get(p.x as usize).and_then(|c| paint(*c, right)));
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::ZERO, Vec3::ZERO, Quat::IDENTITY, 1.0));
    out
}

/// A drawing of the boards, centred: in the colour given, or in its own.
pub fn sketch(art: &[&str], mat: Option<Mat>) -> Assembly {
    let size = size_of(art);
    let model = VoxelModel::from_fn(IVec3::new(size.x, size.y, 1), |p| {
        let c = art[(size.y - 1 - p.y) as usize].as_bytes().get(p.x as usize).copied().filter(|c| *c != b'.')?;
        mat.or_else(|| paint(c, None))
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::new(size.x as f32 / 2.0, size.y as f32 / 2.0, 0.0), Vec3::ZERO, Quat::IDENTITY, 1.0));
    out
}

/// The same shape, its colours this much darker.
pub(crate) fn darkened(mut mesh: Mesh, share: f32) -> Mesh {
    if let Some(VertexAttributeValues::Float32x2(surface)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
        for [_, open] in surface {
            *open = ((0.72 + 0.28 * *open) * share - 0.72) / 0.28;
        }
    }
    mesh
}

fn cut(shape: Shape) -> Mesh {
    /// How dark what cannot be paid is.
    const DIM: f32 = 0.42;
    let dim = |mesh, dim: bool| if dim { darkened(mesh, DIM) } else { mesh };
    match shape {
        Shape::Block(block) => block.shape(),
        Shape::Flat(size, mat, shade) => {
            // A block with neither edge nor underside, lower left corner at the origin.
            let shade = shade as f32 / 100.0;
            let positions: Vec<[f32; 3]> = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(x, y)| [(x * size.x) as f32, (y * size.y) as f32, 0.0]).into();
            let surface = vec![[mat as u8 as f32, (shade - 0.72) / 0.28]; 4];
            Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4])
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, surface)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0.5, 0.0]; 4])
                .with_inserted_indices(bevy::mesh::Indices::U32(vec![0, 1, 2, 0, 2, 3]))
        }
        Shape::Art(art, right, faded) => dim(mesh_of(&drawing(art, right)), faded),
        Shape::Seed(seed, faded) => dim(mesh_of(&seed_shape(seed, 1.0)), faded),
        Shape::Text(bytes, mat) => mesh_of(&letters::line(label(&bytes), mat)),
        Shape::Gourd(full) => mesh_of(&flask::gourd(full, 1.5)),
    }
}

/// One thing to show: its number, shape and place in points from the middle of the foot of the view.
#[derive(Clone, Copy)]
struct Thing {
    id: u16,
    shape: Shape,
    at: Vec3,
    scale: f32,
    turn: f32,
}

#[derive(Default)]
struct Things(Vec<Thing>);

impl Things {
    fn put(&mut self, id: u16, shape: Shape, x: f32, y: f32, z: f32) {
        self.0.push(Thing { id, shape, at: Vec3::new(x, y, z), scale: 1.0, turn: 0.0 });
    }

    fn flat(&mut self, id: u16, x: i32, y: i32, size: IVec2, mat: Mat, shade: f32, z: f32) {
        if size.x > 0 && size.y > 0 {
            self.put(id, flat(size, mat, shade), x as f32, y as f32, z);
        }
    }

    /// A block by its lower left corner.
    fn block(&mut self, id: u16, block: Block, x: i32, y: i32, z: f32) {
        self.put(id, Shape::Block(block), x as f32 + block.size.x as f32 / 2.0, y as f32 + block.size.y as f32 / 2.0, z);
    }

    fn letters(&mut self, id: u16, label: &str, mat: Mat, x: i32, baseline: i32) {
        if !label.is_empty() {
            self.put(id, text(label, mat), x as f32, baseline as f32, 9.0);
            // A shadow under them: the fill of sap rises behind the keys.
            self.put(id + 5, text(label, Mat::Ink), (x + 1) as f32, (baseline - 1) as f32, 8.0);
        }
    }

    /// Moves and grows all that was added from `from` on, about a point: a slot shaking or popping.
    fn move_from(&mut self, from: usize, about: Vec2, scale: f32, aside: f32) {
        for thing in &mut self.0[from..] {
            thing.at.x = about.x + (thing.at.x - about.x) * scale + aside;
            thing.at.y = about.y + (thing.at.y - about.y) * scale;
            thing.scale *= scale;
        }
    }
}

/// The face of a slot: the rows of its foot and top, and how far down it sits.
fn face(down: bool) -> (i32, i32) {
    let sink = if down { 2 } else { 0 };
    (FOOT + 3 - sink, FOOT + BLOCK - sink)
}

/// What a slot shows while it is looked at.
struct Held {
    keys: [bool; SLOTS_LIMIT],
    light: bool,
    heavy: bool,
    drink: bool,
}

fn tell(
    me: Res<crate::Me>,
    time: Res<Time>,
    lock: Res<Lock>,
    heroes: Query<(Entity, &Player, &Vitals, &Arms, &Flasks, &Fighter)>,
    mut refused: MessageReader<Refused>,
    keepers: Query<(&Gardener, &Vitals), Without<Player>>,
    (keys, settings): (Res<ButtonInput<KeyCode>>, Res<Settings>),
    mut told: ResMut<Told>,
) {
    let Some((hero, _, vitals, arms, flasks, fighter)) = heroes.iter().find(|(_, player, ..)| **player == me.0) else { return };
    let dt = time.delta_secs();
    let ease = |rate: f32| 1.0 - (-rate * dt).exp();
    let told = &mut *told;
    told.changed -= dt;
    told.refused = (told.refused - dt).max(0.0);
    told.rattle = (told.rattle - dt).max(0.0);
    told.popped.iter_mut().for_each(|age| *age += dt);
    for (slot, spell) in Do::SPELLS.into_iter().enumerate() {
        if settings.just_pressed(&keys, spell) {
            told.asked = Some(slot);
            told.changed = told.changed.max(1.5);
        }
    }
    if refused.read().filter(|no| no.by == hero).count() > 0 {
        told.refused = SHAKES;
        told.shook = std::array::from_fn(|slot| told.asked.is_none_or(|asked| asked == slot));
        told.changed = told.changed.max(2.5);
    }
    // Nothing left: the gourd rattles.
    if flasks.left() == 0 && settings.just_pressed(&keys, Do::Drink) {
        told.rattle = SHAKES;
        told.changed = told.changed.max(2.0);
    }
    if flasks.left() > told.left {
        told.popped[SLOTS_LIMIT] = 0.0;
        told.changed = told.changed.max(2.0);
    }
    told.left = flasks.left();
    let ready: [bool; SLOTS_LIMIT] = std::array::from_fn(|slot| fighter.spells[slot].is_some_and(|spell| vitals.sap >= spell.cost(fighter.skills)));
    for slot in 0..SLOTS_LIMIT {
        if ready[slot] && told.ready.is_some_and(|was| !was[slot]) {
            told.popped[slot] = 0.0;
            told.changed = told.changed.max(1.5);
        }
    }
    told.ready = Some(ready);
    let sap = vitals.sap / SAP_MOST;
    if (sap - told.sap).abs() > 0.005 {
        told.changed = told.changed.max(2.0);
    }
    let seeds = (fighter.spells, arms.weapon());
    if told.seeds != Some(seeds) {
        told.seeds = Some(seeds);
        told.changed = 2.5;
    }
    told.sap += (sap - told.sap) * ease(14.0);

    let full = vitals.health >= vitals.health_most && vitals.stamina >= vitals.stamina_most && flasks.used == 0;
    let fought = keepers.iter().any(|(keeper, vitals)| bossbar::shown(keeper, vitals));
    told.needed = fought || lock.0.is_some() || vitals.calm < 4.0 || !full || vitals.arriving > 0.0 || fighter.charge > 0.0 || told.changed > 0.0;
    told.shown += (told.needed as i32 as f32 - told.shown) * ease(if told.needed { 9.0 } else { 3.0 });

    let health = vitals.health / BERRY;
    let before = told.health;
    // Losses show at once, gains flow in.
    told.health = if health < before { health } else { before + (health - before) * ease(5.0) };
    told.stamina += (vitals.stamina / vitals.stamina_most - told.stamina) * ease(16.0);
    if health < before - 0.2 {
        told.jolt = 1.0;
    }
    told.jolt *= 1.0 - ease(6.0);
    let weak = 1.0 - (vitals.health / vitals.health_most).clamp(0.0, 1.0);
    told.beat = (told.beat + dt * (0.7 + weak * 1.6)).fract();
}

/// The two blocks of the plain and the heavy attack.
fn attacks(things: &mut Things, plan: &Plan, arms: &Arms, vitals: &Vitals, fighter: &Fighter, held: &Held) {
    let knight = arms.weapon() == Weapon::Sword;
    let art: [&'static [&'static str]; 2] = match arms.weapon() {
        Weapon::Sword => [CUT, SHIELD],
        Weapon::Daggers => [SLASH, LUNGE],
        _ => [BOLT, ROOTS],
    };
    for (i, x) in plan.attacks.into_iter().enumerate() {
        let id = 10 + i as u16 * 10;
        let down = if i == 0 { held.light } else { held.heavy };
        // The shield is raised with whatever breath is left.
        let tired = vitals.stamina <= if knight && i == 1 { 0.0 } else { TIRED };
        let (foot, top) = face(down);
        let slab = Block { down, ..block(IVec2::splat(BLOCK), Mat::Lacquer, if tired { 0.7 } else { 1.0 }, 3, 2) };
        things.block(id, slab, x, FOOT, 0.0);
        if i == 1 && fighter.charge > 0.0 {
            let high = (fighter.charge.min(1.0) * (top - foot - 2) as f32).round() as i32;
            let whole = fighter.charge >= 1.0;
            things.flat(id + 1, x + 2, foot, IVec2::new(BLOCK - 4, high), Mat::Gold, if whole { 1.0 } else { 0.7 }, 1.0);
            things.flat(id + 2, x + 2, foot + high - 1, IVec2::new(BLOCK - 4, 1.min(high)), Mat::Gold, 1.0, 1.2);
        }
        let size = size_of(art[i]);
        let at = IVec2::new(x + (BLOCK - size.x) / 2 + 1, foot + (top - foot - size.y) / 2 - 1);
        things.put(id + 3, Shape::Art(art[i], None, tired), at.x as f32, at.y as f32, 3.0);
        things.put(id + 4, Shape::Art(MOUSE, Some(i == 1), false), (x + 2) as f32, (top - 1 - MOUSE.len() as i32) as f32, 6.0);
    }
}

/// A block for each spell key.
#[allow(clippy::too_many_arguments)]
fn spells(things: &mut Things, plan: &Plan, vitals: &Vitals, fighter: &Fighter, held: &Held, told: &Told, settings: &Settings, labels: &Labels, shake: &impl Fn(f32) -> f32, pop: &impl Fn(f32) -> f32) {
    for slot in 0..plan.slots {
        let (from, id) = (things.0.len(), 40 + slot as u16 * 10);
        let x = plan.spells[slot];
        let seed = fighter.spells[slot];
        let down = held.keys[slot];
        let (foot, top) = face(down);
        let cost = seed.map(|spell| spell.cost(fighter.skills));
        let ready = cost.is_some_and(|cost| vitals.sap >= cost);
        let age = told.popped[slot];
        let mut slab = block(IVec2::splat(BLOCK), if ready { Mat::LacquerLit } else { Mat::Lacquer }, if seed.is_some() { 1.0 } else { 0.75 }, 3, 2);
        slab.down = down;
        slab.lit = if ready && age < POPS { (2.0 * (1.0 - age / POPS)).round() as u8 } else { 0 };
        things.block(id, slab, x, FOOT, 0.0);
        match seed {
            Some(seed) => {
                if !ready {
                    // It fills from its foot as sap comes.
                    let part = (told.sap * SAP_MOST / cost.unwrap_or(SAP_MOST)).clamp(0.0, 1.0);
                    let high = (part * (top - foot - 2) as f32).floor() as i32;
                    things.flat(id + 1, x + 2, foot, IVec2::new(BLOCK - 4, high), Mat::Ochre, 0.36, 1.0);
                    things.flat(id + 2, x + 2, foot + high - 1, IVec2::new(BLOCK - 4, 1.min(high)), Mat::Glow, 0.8, 1.2);
                } else {
                    things.flat(id + 2, x + 2, foot, IVec2::new(BLOCK - 4, 2), Mat::Glow, 0.85, 1.2);
                }
                match icons::of(seed) {
                    Some(art) => {
                        let size = size_of(art);
                        things.put(id + 3, Shape::Art(art, None, !ready), (x + (BLOCK - size.x) / 2 + 2) as f32, (foot + (top - foot - size.y) / 2 - 2) as f32, 4.0);
                    }
                    None => things.put(id + 3, Shape::Seed(seed.seed(), !ready), (x + 15) as f32, ((foot + top) / 2 - 1) as f32, 4.0),
                }
            }
            None => {
                things.flat(id + 1, x + 5, foot + 4, IVec2::new(BLOCK - 10, top - foot - 9), Mat::Lacquer, 0.5, 1.0);
                things.flat(id + 2, x + 5, foot + 3, IVec2::new(BLOCK - 10, 1), Mat::LacquerLit, 1.3, 1.0);
            }
        }
        things.letters(id + 4, &labels.short(settings.key(Do::SPELLS[slot])), if seed.is_some() { Mat::Gold } else { Mat::SilkDim }, x + 3, top - 9);
        let shaken = if told.shook[slot] && seed.is_some() { shake(told.refused) } else { 0.0 };
        things.move_from(from, Vec2::new((x + BLOCK / 2) as f32, (FOOT + BLOCK / 2) as f32), if ready { pop(age) } else { 1.0 }, shaken);
    }
}

/// The gourds that are left.
#[allow(clippy::too_many_arguments)]
fn gourds(things: &mut Things, plan: &Plan, flasks: &Flasks, held: &Held, told: &Told, settings: &Settings, labels: &Labels, shake: &impl Fn(f32) -> f32, pop: &impl Fn(f32) -> f32) {
    {
        let (from, x) = (things.0.len(), plan.flask);
        let drinking = flasks.drinking.map(|since| (since * 6.0).min(1.0));
        let down = held.drink && flasks.left() > 0 || drinking.is_some();
        let (foot, top) = face(down);
        let left = flasks.left();
        things.block(80, Block { down, ..block(IVec2::splat(BLOCK), Mat::Lacquer, 1.0, 3, 2) }, x, FOOT, 0.0);
        let lift = drinking.unwrap_or(0.0);
        things.put(81, Shape::Gourd(left > 0), (x + 13) as f32, (foot + 2) as f32 + lift * 3.0, 4.0);
        if let Some(gourd) = things.0.last_mut() {
            gourd.turn = lift * 0.5;
        }
        let count = left.to_string();
        things.letters(82, &count, if left > 0 { Mat::Silk } else { Mat::Warn }, x + BLOCK - 2 - letters::width(&count), foot + 3);
        things.letters(90, &labels.short(settings.key(Do::Drink)), Mat::Gold, x + 3, top - 9);
        things.move_from(from, Vec2::new((x + BLOCK / 2) as f32, (FOOT + BLOCK / 2) as f32), pop(told.popped[SLOTS_LIMIT]), shake(told.rattle));
    }
}

/// Stamina over the attacks, sap over the spells.
fn bars(things: &mut Things, plan: &Plan, told: &Told, shake: &impl Fn(f32) -> f32) {
    let spells = run(plan.slots as i32);
    let refused = shake(told.refused);
    for (id, x, long, share, mat, low, aside) in [
        (100, plan.left, run(2), told.stamina, Mat::Bamboo, Mat::LeafMid, 0.0),
        (110, plan.spells[0], spells, told.sap, Mat::Glow, Mat::Ochre, refused),
    ] {
        let from = things.0.len();
        things.block(id, block(IVec2::new(long, THIN), Mat::Lacquer, 1.0, 2, 1), x, THIN_AT, 0.0);
        let full = ((long - 2) as f32 * share.clamp(0.0, 1.0)).round() as i32;
        things.flat(id + 1, x + 1, THIN_AT + 3, IVec2::new(full, 2), low, 1.0, 1.0);
        things.flat(id + 2, x + 1, THIN_AT + 5, IVec2::new(full, 1), mat, 1.3, 1.0);
        things.move_from(from, Vec2::ZERO, 1.0, aside);
    }
}

/// What it takes to let a lost block of health fall.
struct Falling<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    shapes: &'a mut HashMap<String, Handle<Mesh>>,
    meshes: &'a mut Assets<Mesh>,
    ink: &'a HudInk,
    root: Entity,
}

/// Health, cut into blocks of ten. `health_was` is what was told the frame before.
fn health(things: &mut Things, plan: &Plan, vitals: &Vitals, told: &Told, t: f32, health_was: f32, lost: Falling) {
    let count = (vitals.health_most / BERRY).ceil().max(1.0) as i32;
    let inner = plan.health - 2;
    let edge = |i: i32| plan.left + 1 + (i * (inner + 1) + count / 2) / count;
    things.block(120, block(IVec2::new(plan.health, HEALTH), Mat::Lacquer, 1.0, 2, 2), plan.left, HEALTH_AT, 0.0);
    let held_back = vitals.winnable() / BERRY;
    let weak = vitals.health < vitals.health_most * LOW && !vitals.is_down();
    // Two beats, as of a heart, in steps so that few shapes are cut.
    let thump = (-told.beat * 7.0).exp() + (-(told.beat - 0.22).rem_euclid(1.0) * 9.0).exp() * 0.6;
    let beat = if weak { (thump.min(1.0) * 4.0).round() / 4.0 } else { 0.0 };
    for i in 0..count {
        let (x, end) = (edge(i), edge(i + 1) - 1);
        let width = end - x;
        let part = |health: f32| (health - i as f32).clamp(0.0, 1.0);
        let id = 130 + i as u16 * 3;
        things.flat(id, x, HEALTH_AT + 3, IVec2::new(width, 8), Mat::LacquerLit, 0.8, 1.0);
        let red = part(told.health);
        if held_back > 0.01 && part(told.health + held_back) > red {
            let pale = (part(told.health + held_back) * width as f32).round() as i32;
            things.flat(id + 1, x, HEALTH_AT + 5, IVec2::new(pale, 4), Mat::CinnabarDark, 0.62, 2.0);
        }
        let full = (red * width as f32).round() as i32;
        if full > 0 {
            let slab = block(IVec2::new(full, 8), Mat::Cinnabar, 1.0 + beat * 0.45, 2, (full > 4) as i32);
            things.block(id + 2, slab, x, HEALTH_AT + 3, 3.0);
        }
        // A whole block falls off when it is lost.
        if part(health_was) > 0.3 && red < 0.05 && told.health < health_was - 0.2 && width > 0 {
            let dice = |salt: i32| hash(i, (t * 60.0) as i32, salt) - 0.5;
            let slab = Shape::Block(block(IVec2::new(width, 8), Mat::Cinnabar, 1.0, 2, (width > 4) as i32));
            let at = Vec3::new(x as f32 + width as f32 / 2.0, (HEALTH_AT + 7) as f32, 8.0);
            let mesh = lost.shapes.entry(format!("{slab:?}")).or_insert_with(|| lost.meshes.add(cut(slab))).clone();
            lost.commands.spawn((
                Lost { at, speed: Vec2::new(dice(1) * 70.0, 85.0 + dice(2) * 30.0), spin: dice(3) * 20.0, turned: 0.0 },
                Mesh3d(mesh),
                MeshMaterial3d(lost.ink.0.clone()),
                Transform::from_translation(at),
                NotShadowCaster,
                ChildOf(lost.root),
            ));
        }
    }
}

/// Lays everything out, and hangs what changed.
#[allow(clippy::too_many_arguments)]
fn draw(
    me: Res<crate::Me>,
    mut commands: Commands,
    time: Res<Time>,
    heroes: Query<(&Player, &Vitals, &Arms, &Flasks, &Fighter)>,
    (keys, mouse, settings, labels): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>, Res<Settings>, Res<Labels>),
    (menu, told, ink, title): (Res<Menu>, Res<Told>, Res<HudInk>, Option<Res<crate::journey::AtTitle>>),
    projection: Single<&Projection, With<Camera3d>>,
    windows: Query<&Window>,
    mut row: Single<(Entity, &mut Transform, &mut Visibility), With<Row>>,
    mut items: Query<(&mut Mesh3d, &mut Transform), (With<Item>, Without<Row>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut hung: Local<HashMap<u16, (Entity, Shape, bool)>>,
    mut shapes: Local<HashMap<String, Handle<Mesh>>>,
    mut health_was: Local<f32>,
) {
    let Some((_, vitals, arms, flasks, fighter)) = heroes.iter().find(|(player, ..)| **player == me.0) else { return };
    let (root, place, seen) = &mut *row;
    // Three keys from the start, however many places the weapon has.
    let plan = plan(SLOTS_LIMIT, vitals.health_most);
    let held = Held {
        keys: std::array::from_fn(|i| settings.pressed(&keys, Do::SPELLS[i])),
        light: mouse.pressed(MouseButton::Left) || settings.pressed(&keys, Do::Light),
        heavy: mouse.pressed(MouseButton::Right) || settings.pressed(&keys, Do::Heavy),
        drink: settings.pressed(&keys, Do::Drink),
    };
    let t = time.elapsed_secs();
    let mut things = Things::default();
    let shake = |left: f32| (t * 70.0).sin() * SHAKE * left / SHAKES;
    let pop = |age: f32| 1.0 + (age / POPS).min(1.0).mul_add(PI, 0.0).sin() * POP;

    attacks(&mut things, &plan, arms, vitals, fighter, &held);
    spells(&mut things, &plan, vitals, fighter, &held, &told, &settings, &labels, &shake, &pop);
    gourds(&mut things, &plan, flasks, &held, &told, &settings, &labels, &shake, &pop);
    bars(&mut things, &plan, &told, &shake);
    let lost = Falling { commands: &mut commands, shapes: &mut shapes, meshes: &mut meshes, ink: &ink, root: *root };
    health(&mut things, &plan, vitals, &told, t, *health_was, lost);
    *health_was = told.health;

    // Where the whole row stands.
    let unit = fine(windows.single().ok().map(|window| window.physical_height() as f32));
    let view = view_size(*projection) * AWAY;
    // Half the view is 180 points of a board, so this many of these.
    let half = 180.0 / unit;
    let point = view.y / half;
    let fits = (view.x / point / (plan.wide as f32 / 2.0 + 8.0)).min(1.0);
    let jolt = Vec2::new((t * 61.0).sin(), (t * 53.0).cos()) * told.jolt * 2.5;
    let sunk = (1.0 - told.shown) * (TOP as f32 + 16.0);
    **place = Transform::from_translation(((jolt - Vec2::Y * sunk) * point * fits + Vec2::Y * -view.y).extend(-AWAY)).with_scale(Vec3::splat(point * fits));
    // Out of the way when there is nothing to tell, and never a sliver at the edge.
    **seen = if menu.is_open() || title.is_some() || !told.needed && told.shown < 0.04 { Visibility::Hidden } else { Visibility::Inherited };

    for (_, _, kept) in hung.values_mut() {
        *kept = false;
    }
    for thing in things.0 {
        // Seen from the eye, what stands out of the row would lean towards the edges.
        let near = seen_at(thing.at.z * unit);
        let centre = Vec2::new(0.0, half);
        let at = ((thing.at.xy() - centre) * near + centre).extend(thing.at.z);
        let drawn = Transform::from_translation(at).with_rotation(Quat::from_rotation_z(thing.turn)).with_scale(Vec3::splat(thing.scale * near));
        let mut mesh_for = |shape: Shape| shapes.entry(format!("{shape:?}")).or_insert_with(|| meshes.add(cut(shape))).clone();
        match hung.get_mut(&thing.id) {
            Some((entity, shape, kept)) => {
                *kept = true;
                if let Ok((mut mesh, mut transform)) = items.get_mut(*entity) {
                    if *shape != thing.shape {
                        mesh.0 = mesh_for(thing.shape);
                        *shape = thing.shape;
                    }
                    transform.set_if_neq(drawn);
                }
            }
            None => {
                let entity = commands.spawn((Item, Mesh3d(mesh_for(thing.shape)), MeshMaterial3d(ink.0.clone()), drawn, NotShadowCaster, ChildOf(*root))).id();
                hung.insert(thing.id, (entity, thing.shape, true));
            }
        }
    }
    hung.retain(|_, (entity, _, kept)| {
        if !*kept {
            commands.entity(*entity).despawn();
        }
        *kept
    });
}

/// What the views `r-*` of `--capture` need of the hero, set again every frame.
pub(crate) fn stage(view: &str, vitals: &mut Vitals, arms: &mut Arms) {
    // So that the row is up.
    vitals.calm = 0.0;
    let seeded = |arms: &mut Arms, kind: Weapon, slots: usize, rank: Rank, seeds: &[Seed]| {
        *arms = Arms::hero();
        arms.gear = Gear { slots, rank, ..Gear::worn(kind) };
        for seed in seeds {
            arms.found.toggle(*seed);
            arms.plant(*seed);
        }
    };
    match view {
        "r-fight" => {
            seeded(arms, Weapon::Staff, 2, Rank::Fine, &[Seed::Ember, Seed::Frost]);
            (vitals.health_most, vitals.health, vitals.stamina, vitals.sap) = (140.0, 34.0, 4.0, 22.0);
        }
        "r-seeds" => {
            seeded(arms, Weapon::Staff, 2, Rank::Fine, &[Seed::Bloom, Seed::Frost]);
            (vitals.health, vitals.stamina, vitals.sap) = (80.0, 70.0, 44.0);
        }
        "r-rare" => {
            seeded(arms, Weapon::Staff, 3, Rank::Rare, &[Seed::Thorn, Seed::Gale]);
            (vitals.health_most, vitals.health, vitals.sap) = (240.0, 176.0, 62.0);
        }
        "r-daggers" => {
            seeded(arms, Weapon::Daggers, 3, Rank::Rare, &[Seed::Ember, Seed::Bloom, Seed::Thorn]);
            (vitals.health, vitals.stamina, vitals.sap) = (60.0, 55.0, SAP_MOST);
        }
        "r-sword" => {
            seeded(arms, Weapon::Sword, 1, Rank::Worn, &[]);
            (vitals.health, vitals.sap) = (90.0, 30.0);
        }
        _ => seeded(arms, Weapon::Staff, 1, Rank::Worn, &[Seed::Ember]),
    }
}

pub(crate) fn stake(view: &str, flasks: &mut Flasks, fighter: &mut Fighter) {
    (flasks.used, fighter.charge) = match view {
        "r-fight" => (flasks.most, 0.0),
        "r-seeds" => (1, 0.0),
        "r-rare" => (1, 0.6),
        _ => (0, 0.0),
    };
}

fn spawn(mut commands: Commands, camera: Single<Entity, With<Camera3d>>) {
    commands.spawn((Row, Transform::default(), Visibility::Hidden, ChildOf(*camera)));
}

fn fall(mut commands: Commands, time: Res<Time>, mut lost: Query<(Entity, &mut Lost, &mut Transform)>) {
    let dt = time.delta_secs();
    for (entity, mut piece, mut drawn) in &mut lost {
        piece.speed.y -= 320.0 * dt;
        let step = piece.speed * dt;
        piece.at += step.extend(0.0);
        piece.turned += piece.spin * dt;
        drawn.translation = piece.at;
        drawn.rotation = Quat::from_rotation_z(piece.turned);
        if piece.at.y < THIN_AT as f32 {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_stand_side_by_side_in_the_middle() {
        for slots in 1..=SLOTS_LIMIT {
            let plan = plan(slots, 100.0);
            let mut xs = plan.attacks.to_vec();
            xs.extend(&plan.spells[..slots]);
            xs.push(plan.flask);
            assert!(xs.windows(2).all(|pair| pair[1] - pair[0] >= BLOCK + INNER), "{slots}: {xs:?}");
            assert_eq!((xs[0], plan.flask + BLOCK), (plan.left, plan.left + plan.wide));
            assert!((2 * plan.left + plan.wide).abs() <= 1, "off the middle: {plan:?}");
        }
    }

    #[test]
    fn health_grows_longer_but_never_past_the_widest_row() {
        for slots in 1..=SLOTS_LIMIT {
            let widths: Vec<i32> = [100.0, 140.0, 240.0].map(|most| plan(slots, most).health).into();
            assert!(widths.windows(2).all(|pair| pair[0] <= pair[1]), "{slots}: {widths:?}");
            assert!(widths.iter().all(|wide| *wide <= 200), "{slots}: {widths:?}");
        }
        assert!(plan(1, 140.0).health > plan(1, 100.0).health);
    }

    #[test]
    fn drawings_are_straight_and_fit_their_block() {
        for art in [BOLT, ROOTS, SLASH, LUNGE, CUT, SHIELD, MOUSE] {
            assert!(art.iter().all(|row| row.len() == art[0].len()), "{art:?}");
            assert!(size_of(art).max_element() < BLOCK - 4, "{art:?}");
            assert!(art.iter().flat_map(|row| row.bytes()).all(|c| c == b'.' || paint(c, Some(true)).is_some()), "{art:?}");
        }
    }
}
