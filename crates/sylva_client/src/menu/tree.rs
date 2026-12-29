//! The page of the skill tree: five branches of one tree, the most grown in the middle, each with
//! its knots from the free spell at its foot to the last ones at its top. The three keys stand under
//! the trunk, and a spell is dragged there. What is pointed at is told at the right.

use super::{UNSAID, Act, Board, Drawing, Hands, Menu, Page, Pointer, Seen, action, button};
use bevy::prelude::*;
use sylva_sim::{
    arms::{Arms, Seed},
    skills::{Lesson, Not, Row, Skill, Skills, Spell},
};
use sylva_worldgen::Mat;

use crate::{
    board::{BETWEEN, CAPS, GAP, GROUP, LINE, MARGIN, PLAIN, Shade, Sheet, What},
    icons, letters,
    settings::Do,
    titles::Face,
    words,
};

/// Wider and higher than the bag: five branches stand side by side.
pub const WIDE: f32 = 784.0;
pub const HIGH: f32 = 360.0;
/// The pane of the tree and the one that tells, then the line of keys under both.
const APART: f32 = 7.0;
const TOLD_WIDE: f32 = 204.0;
const TREE_WIDE: f32 = WIDE - TOLD_WIDE - APART;
const LINE_TALL: f32 = 21.0;
const TALL: f32 = HIGH - APART - LINE_TALL;
const HIGHEST: f32 = HIGH / 2.0;
const TOP: f32 = HIGHEST - MARGIN;
const FOOT: f32 = HIGHEST - TALL + MARGIN;
const PANE_Y: f32 = HIGHEST - TALL / 2.0;
const LINE_Y: f32 = LINE_TALL / 2.0 - HIGHEST;

/// Where the pane of the tree and the one that tells begin and end.
const TREE: (f32, f32) = (MARGIN - WIDE / 2.0, TREE_WIDE - MARGIN - WIDE / 2.0);
const TOLD: (f32, f32) = (WIDE / 2.0 - TOLD_WIDE + MARGIN, WIDE / 2.0 - MARGIN);
const COLUMN: f32 = (TREE.1 - TREE.0) / 5.0;

// The heights of a branch, from its name down to where it joins the trunk.
const NAME_Y: f32 = 141.0;
const COUNT_Y: f32 = 129.0;
const LAST_Y: f32 = 105.0;
const SPELL_Y: f32 = 66.0;
const CHANGE_Y: f32 = 32.0;
const BOOST_Y: f32 = 2.0;
const ROOT_Y: f32 = -36.0;
const KEYS_Y: f32 = FOOT + KEY.y / 2.0;

const SMALL: Vec2 = Vec2::new(22.0, 22.0);
const SPELL: Vec2 = Vec2::new(38.0, 26.0);
/// The last powers are the largest of all.
const LAST: Vec2 = Vec2::new(48.0, 36.0);
const ROOT: Vec2 = Vec2::new(36.0, 32.0);
const KEY: Vec2 = Vec2::new(58.0, 30.0);

/// How much higher or lower each branch stands, from left to right: the crown is round, and the
/// outer names keep clear of the title and of the way back.
const LIFT: [f32; 5] = [-10.0, 0.0, 8.0, 0.0, -10.0];

/// How much of a row is left free in its middle, where the stem is seen.
const STEM: f32 = 12.0;
/// The outer knots of a small row sit this much higher, out on their twigs.
const RISE: f32 = 3.0;

/// The blocks the tree is built of, in points, and the heights between which it grows.
const BLOCK: f32 = 3.0;
const EARTH: f32 = KEYS_Y + KEY.y / 2.0 + GAP;
const CROWN: f32 = LAST_Y + LAST.y / 2.0 + BLOCK;

pub(super) const BOARD: Board = Board {
    wide: WIDE,
    lay,
    ready,
    enter: |menu, was, _| {
        if was != Some(Page::Book) {
            menu.from = was.unwrap_or(Page::Pause);
        }
    },
    escape: |menu, _| menu.go(Some(menu.from)),
    mouse,
    act,
    ..UNSAID
};

/// The colour of a branch.
fn sap(seed: Seed) -> Mat {
    match seed {
        Seed::Frost => Mat::Ice,
        Seed::Thorn => Mat::Sprout,
        Seed::Bloom => Mat::Petal,
        Seed::Ember => Mat::Flame,
        Seed::Gale => Mat::Gale,
    }
}

/// The branches from left to right: the most grown in the middle, the others outwards.
fn order(seen: &Seen) -> [Seed; 5] {
    let mut by_growth = Seed::ALL;
    by_growth.sort_by_key(|seed| std::cmp::Reverse((seen.skills.spent(*seed), seen.points[*seed as usize], seen.arms.found.has(*seed))));
    let mut out = Seed::ALL;
    for (place, seed) in [2, 1, 3, 0, 4].into_iter().zip(by_growth) {
        out[place] = seed;
    }
    out
}

/// Where each knot of a branch stands, around its `column`: the middle of it, and its lift.
fn place(skill: Skill, column: Vec2) -> (Vec2, Vec2) {
    let row = skill.row();
    let nth = Skill::of(skill.branch()).filter(|other| other.row() == row).position(|other| other == skill).unwrap_or(0);
    let (size, y, count) = match row {
        Row::Boost => (SMALL, BOOST_Y, 4),
        Row::Change => (SMALL, CHANGE_Y, 4),
        Row::Spell => (SPELL, SPELL_Y, 2),
        Row::Last => (LAST, LAST_Y, 2),
    };
    // From the stem outwards, on either side.
    let (side, out) = if nth < count / 2 { (-1.0, count / 2 - 1 - nth) } else { (1.0, nth - count / 2) };
    let beside = STEM / 2.0 + size.x / 2.0 + out as f32 * (size.x + 2.0);
    (Vec2::new((column.x + side * beside).round(), column.y + y + out as f32 * RISE), size)
}

/// A drawing made larger than its voxels.
fn grain(out: &mut Sheet<Act>, at: Vec2, z: f32, art: &[&str], each: f32, mat: Option<Mat>, shade: Shade) {
    out.add(at.x, at.y, z, What::Grain(art.iter().map(|row| row.to_string()).collect(), each, mat, shade));
}

fn knot(out: &mut Sheet<Act>, menu: &super::Menu, seen: &Seen, skill: Skill, column: Vec2) {
    let (at, size) = place(skill, column);
    let seed = skill.branch();
    let taken = seen.skills.has(skill);
    let may = seen.skills.may_take(skill, seen.points[seed as usize]).is_ok();
    let spell = skill.teaches();
    let picked = spell.is_some() && menu.spell == spell;
    // What is taken is bright in the colour of its branch, what can be is raised, the rest lies flat.
    let (mat, shade): (Mat, Shade) = match () {
        _ if picked => (Mat::Gold, 0.5),
        // A spell keeps its own colours, on a darker ground of its branch.
        _ if taken && spell.is_some() => (sap(seed), 0.36),
        _ if taken => (sap(seed), 1.0),
        _ if may => (Mat::LacquerLit, 3.2),
        _ => (Mat::LacquerLit, 0.6),
    };
    out.add(at.x, at.y, 6.3, if taken || may { What::Cell(size, mat, shade) } else { What::Card(size, mat, shade) });
    let each = match skill.row() {
        Row::Boost | Row::Change => 1.5,
        Row::Spell => 1.5,
        Row::Last => 2.0,
    };
    let (colour, light) = match () {
        _ if spell.is_some() => (None, if taken || may { 1.0 } else { 0.4 }),
        _ if taken => (Some(Mat::Ink), 1.0),
        _ if may => (Some(sap(seed)), 1.0),
        _ => (Some(sap(seed)), 0.42),
    };
    grain(out, at + Vec2::Y, 9.0, icons::knot(skill), each, colour, light);
    out.buttons.push((at, size, Act::Knot(skill)));
}

/// The spell a seed has from the start, at the foot of its branch.
fn root(out: &mut Sheet<Act>, menu: &super::Menu, seen: &Seen, seed: Seed, column: Vec2) {
    let at = Vec2::new(column.x.round(), column.y + ROOT_Y);
    let found = seen.arms.found.has(seed);
    let picked = menu.spell == Some(Spell::of(seed));
    let (mat, shade) = match () {
        _ if picked => (Mat::Gold, 0.5),
        _ if found => (sap(seed), 0.36),
        _ => (Mat::LacquerLit, 0.45),
    };
    out.add(at.x, at.y, 6.3, if found { What::Cell(ROOT, mat, shade) } else { What::Card(ROOT, mat, shade) });
    out.add(at.x, at.y + 1.0, 13.0, if found { What::Kept(seed, 24.0) } else { What::Shade(seed, 24.0) });
    out.buttons.push((at, ROOT, Act::Root(seed)));
}

/// The wood that holds it all: a trunk, a limb to each branch and a stem up to its last knots,
/// thicker the more is spent in it.
fn wood(out: &mut Sheet<Act>, seen: &Seen, branches: [Seed; 5], column: impl Fn(usize) -> Vec2) {
    let mut wood = Canvas::new();
    let trunk = column(2).x.round();
    let fork = ROOT_Y - 42.0;
    let spent: u16 = Seed::ALL.iter().map(|seed| seen.skills.spent(*seed)).sum();
    let girth = |seed: Seed| 5.0 + seen.skills.spent(seed).min(23) as f32 * 0.85;
    let thick = 30.0 + spent.min(60) as f32 * 0.3;
    for (i, seed) in branches.into_iter().enumerate() {
        let Vec2 { x, y: lift } = column(i).round();
        let wide = girth(seed);
        if i != 2 {
            // The outer limbs leave the trunk lower, as limbs do.
            let joins = Vec2::new(trunk, fork - 14.0 * (i.abs_diff(2) - 1) as f32);
            wood.limb([joins, Vec2::new(x, joins.y), Vec2::new(x, lift + ROOT_Y)], (wide + 6.0, wide + 2.0));
        }
        if Skill::of(seed).next().is_none() {
            // A young shoot: nothing grows on it yet.
            let at = |right: f32, y: f32| Vec2::new(x + right, lift + y);
            wood.limb([at(0.0, ROOT_Y), at(-6.0, 2.0), at(4.0, CHANGE_Y)], (9.0, 4.0));
            wood.limb([at(-1.0, -2.0), at(-12.0, 2.0), at(-18.0, 18.0)], (5.0, 3.0));
            wood.limb([at(0.0, 10.0), at(10.0, 12.0), at(16.0, 28.0)], (4.0, 3.0));
            continue;
        }
        wood.limb([Vec2::new(x, lift + ROOT_Y), Vec2::new(x, lift + SPELL_Y), Vec2::new(x, lift + LAST_Y)], (wide + 2.0, (wide - 4.0).max(5.0)));
        // A twig from the stem to each side of every row.
        for skill in Skill::of(seed) {
            let (at, _) = place(skill, column(i));
            let drop = if skill.teaches().is_some() || skill.row() == Row::Last { 20.0 } else { 14.0 };
            let from = Vec2::new(x, at.y - drop);
            wood.limb([from, Vec2::new((x + at.x) / 2.0, from.y + 2.0), at - Vec2::Y * 6.0], (wide * 0.5, 3.0));
        }
    }
    wood.limb([Vec2::new(trunk, EARTH), Vec2::new(trunk, fork), Vec2::new(trunk, column(2).y + ROOT_Y)], (thick, girth(branches[2]) + 6.0));
    // Roots that hold the earth.
    for side in [-1.0, 1.0] {
        let low = EARTH + BLOCK;
        wood.limb([Vec2::new(trunk, EARTH + 20.0), Vec2::new(trunk + side * thick * 0.6, low + 2.0), Vec2::new(trunk + side * (thick + 14.0), low)], (12.0, 4.0));
        wood.limb([Vec2::new(trunk, EARTH + 12.0), Vec2::new(trunk + side * thick * 1.2, low), Vec2::new(trunk + side * (thick + 46.0), EARTH + 1.0)], (7.0, 3.0));
    }
    wood.hang(out, 5.0);
}

/// The foliage that has grown where knots are taken, in the colour of each seed: it shows from
/// behind them, with a few blossoms.
fn leaves(out: &mut Sheet<Act>, seen: &Seen, branches: [Seed; 5], column: impl Fn(usize) -> Vec2) {
    for (i, seed) in branches.into_iter().enumerate() {
        let mut crown = Canvas::new();
        for skill in Skill::of(seed).filter(|skill| seen.skills.has(*skill)) {
            let (at, size) = place(skill, column(i));
            let half = size / 2.0;
            // A puff at each corner and one on each long side, none quite like the next.
            let around = [(-1.0, -1.0), (1.0, -1.0), (0.0, -1.0), (-1.0, 0.1), (1.0, -0.1), (-1.0, 1.0), (1.0, 1.0), (0.2, 1.0)];
            for (n, (right, up)) in around.into_iter().enumerate() {
                let puff = 6.0 + ((skill as usize * 7 + n * 5) % 4) as f32 * 1.5;
                crown.puff(at + half * Vec2::new(right, up), puff);
            }
        }
        crown.tones(out, 5.5, [(b'b', Mat::Silk, 1.0), (b'h', sap(seed), 0.78), (b'l', sap(seed), 0.5), (b'd', sap(seed), 0.28)]);
    }
}

/// The blocks of the pane of the tree, each empty or with a letter for its tone.
struct Canvas {
    cells: Vec<u8>,
    wide: i32,
    high: i32,
}

impl Canvas {
    fn new() -> Self {
        let (wide, high) = (((TREE.1 - TREE.0) / BLOCK) as i32, ((CROWN - EARTH) / BLOCK) as i32);
        Self { cells: vec![b'.'; (wide * high) as usize], wide, high }
    }

    /// The block a point of the board falls in, from the left and from the foot.
    fn cell(at: Vec2) -> IVec2 {
        ((at - Vec2::new(TREE.0, EARTH)) / BLOCK).floor().as_ivec2()
    }

    fn get(&self, at: IVec2) -> u8 {
        let inside = (0..self.wide).contains(&at.x) && (0..self.high).contains(&at.y);
        if inside { self.cells[(at.y * self.wide + at.x) as usize] } else { b'.' }
    }

    fn set(&mut self, at: IVec2, tone: u8) {
        if (0..self.wide).contains(&at.x) && (0..self.high).contains(&at.y) {
            self.cells[(at.y * self.wide + at.x) as usize] = tone;
        }
    }

    /// A limb along a curve, as wide in points at its start and at its end.
    fn limb(&mut self, [from, bend, to]: [Vec2; 3], wide: (f32, f32)) {
        let steps = (from.distance(bend) + bend.distance(to)).ceil() as i32;
        for i in 0..=steps {
            let t = i as f32 / steps.max(1) as f32;
            let at = from.lerp(bend, t).lerp(bend.lerp(to, t), t);
            let half = (wide.0 + (wide.1 - wide.0) * t) / 2.0;
            let (low, high) = (Self::cell(at - Vec2::splat(half - BLOCK / 2.0)), Self::cell(at + Vec2::splat(half - BLOCK / 2.0)));
            for y in low.y..=high.y {
                for x in low.x..=high.x {
                    self.set(IVec2::new(x, y), b'w');
                }
            }
        }
    }

    /// A round tuft of leaves: light where it looks up, dark underneath, a blossom here and there.
    fn puff(&mut self, at: Vec2, half: f32) {
        let (low, high) = (Self::cell(at - Vec2::splat(half)), Self::cell(at + Vec2::splat(half)));
        for y in low.y..=high.y {
            for x in low.x..=high.x {
                let middle = Vec2::new(TREE.0, EARTH) + (Vec2::new(x as f32, y as f32) + 0.5) * BLOCK;
                let from = (middle - at) / half;
                let ragged = (x * 13 + y * 29 + x * y * 7).rem_euclid(11) as f32 / 11.0;
                if from.length_squared() > 0.7 + ragged * 0.6 {
                    continue;
                }
                let tone = match from.y - from.x * 0.6 {
                    _ if (x * 5 + y * 11 + x * y).rem_euclid(23) == 0 => b'b',
                    up if up > 0.45 => b'h',
                    up if up < -0.45 => b'd',
                    _ => b'l',
                };
                self.set(IVec2::new(x, y), tone);
            }
        }
    }

    /// One drawing for each tone that is used.
    fn tones<const N: usize>(&self, out: &mut Sheet<Act>, z: f32, tones: [(u8, Mat, Shade); N]) {
        let middle = Vec2::new(TREE.0, EARTH) + Vec2::new(self.wide as f32, self.high as f32) * BLOCK / 2.0;
        for (tone, mat, shade) in tones {
            if !self.cells.contains(&tone) {
                continue;
            }
            let rows = (0..self.high).rev().map(|y| (0..self.wide).map(|x| if self.get(IVec2::new(x, y)) == tone { '#' } else { '.' }).collect()).collect();
            out.add(middle.x, middle.y, z, What::Grain(rows, BLOCK, Some(mat), shade));
        }
    }

    /// The wood, lit from above and from the left, with the furrows of its bark.
    fn hang(&self, out: &mut Sheet<Act>, z: f32) {
        let mut lit = Self::new();
        for y in 0..self.high {
            for x in 0..self.wide {
                let at = IVec2::new(x, y);
                if self.get(at) == b'.' {
                    continue;
                }
                let bare = |x: i32, y: i32| self.get(at + IVec2::new(x, y)) == b'.';
                let furrow = (x * 7 + (y + x * 5) / 3 * 11).rem_euclid(9) == 0;
                let tone = match () {
                    _ if bare(1, 0) && (bare(0, -1) || bare(2, 0)) => b'3',
                    _ if bare(1, 0) => b'2',
                    _ if bare(-1, 0) || bare(0, 1) => b'0',
                    _ if bare(2, 0) || bare(0, -1) || furrow => b'2',
                    _ => b'1',
                };
                lit.set(at, tone);
            }
        }
        lit.tones(out, z, [(b'0', Mat::Bark, 1.15), (b'1', Mat::Bark, 0.82), (b'2', Mat::BarkDark, 1.0), (b'3', Mat::BarkDark, 0.6)]);
    }
}

/// The three keys, under the trunk.
fn keys(out: &mut Sheet<Act>, menu: &super::Menu, seen: &Seen, middle: f32) {
    let waits = menu.spell.is_some() || menu.carried().is_some();
    for i in 0..3 {
        let at = Vec2::new((middle + (i as f32 - 1.0) * (KEY.x + GAP)).round(), KEYS_Y);
        let held = seen.skills.keys[i];
        let (mat, shade) = if waits { (Mat::Gold, 0.24) } else { (Mat::LacquerLit, if held.is_some() { PLAIN } else { 0.6 }) };
        out.add(at.x, at.y, 6.3, What::Cell(KEY, mat, shade));
        out.buttons.push((at, KEY, Act::Key(i)));
        let label = seen.labels.short(seen.settings.key(Do::SPELLS[i]));
        out.text(at.x - KEY.x / 2.0 + 5.0, at.y + KEY.y / 2.0 - CAPS - 5.0, 1.0, if waits { Mat::Silk } else { Mat::Gold }, label);
        if let Some(spell) = held.filter(|spell| menu.carried() != Some(*spell)) {
            sign(out, at + Vec2::new(8.0, 0.0), 9.0, spell);
        }
    }
}

/// A spell as it is shown on a key or under the mouse.
fn sign(out: &mut Sheet<Act>, at: Vec2, z: f32, spell: Spell) {
    match icons::of(spell) {
        Some(art) => out.add(at.x, at.y, z, What::Art(art, None)),
        None => out.add(at.x, at.y, z + 4.0, What::Kept(spell.seed(), 20.0)),
    }
}

fn header(out: &mut Sheet<Act>, y: f32, name: &str, wide: f32) -> f32 {
    let mut y = y - Face::Title.caps();
    for line in Face::Title.wrap(name, wide as i32) {
        out.carve(TOLD.0, y, Face::Title, Mat::Silk, line);
        y -= 21.0;
    }
    y + 21.0 - GROUP - CAPS
}

/// What the pane at the right says of a knot.
fn tell(out: &mut Sheet<Act>, menu: &super::Menu, seen: &Seen, about: Act) {
    let (left, wide) = (TOLD.0, TOLD.1 - TOLD.0);
    let weapon = seen.arms.weapon();
    let taken = seen.skills.taken;
    let (name, seed, spell, status, says) = match about {
        Act::Root(seed) => {
            let found = seen.arms.found.has(seed);
            let spell = Spell::of(seed);
            let status = if found { "The free spell".to_string() } else { "Find the seed first".to_string() };
            let says = if found { words::spell(spell, weapon) } else { words::clue(seed) };
            (words::spell_name(spell), seed, found.then_some(spell), status, says)
        }
        Act::Knot(skill) => {
            let seed = skill.branch();
            let price = skill.row().price();
            let points = |count: u16| if count == 1 { "1 point".to_string() } else { format!("{count} points") };
            let status = match seen.skills.may_take(skill, seen.points[seed as usize]) {
                Ok(()) if seen.at_root => format!("Take it for {}", points(price)),
                Ok(()) => format!("{}, at a heart-tree", points(price)),
                Err(Not::Taken) => "Taken".to_string(),
                Err(Not::Other) => "You have the other one".to_string(),
                Err(Not::Closed) => format!("Opens after {} spent here", skill.row().opens()),
                Err(Not::Points) => format!("Costs {}", points(price)),
            };
            (words::skill(skill), seed, skill.teaches(), status, words::lesson(skill, weapon))
        }
        _ => return,
    };
    let mut y = header(out, TOP, name, wide);
    out.text(left, y, 1.0, Mat::Gold, status);
    y -= LINE + BETWEEN;
    y = out.wrapped(left, y, wide, Mat::Silk, says);
    if let Some(spell) = spell {
        out.text(left, y - BETWEEN, 1.0, Mat::SilkDim, words::costs(spell, taken));
    }
    if seen.skills.spent(seed) > 0 && seen.at_root && menu.spell.is_none() {
        let label = format!("Give back {}", words::seed(seed));
        button(out, Vec2::new((TOLD.0 + TOLD.1) / 2.0, FOOT + 8.0), Vec2::new(wide, 16.0), &label, Act::Forget(seed));
    }
}

/// What the mouse and the keys do about what is pointed at.
fn hints(out: &mut Sheet<Act>, menu: &super::Menu, seen: &Seen, about: Act) {
    let spells = || (0..3).map(|i| seen.labels.short(seen.settings.key(Do::SPELLS[i]))).collect::<Vec<_>>().join(" ");
    let mut says: Vec<(String, &str)> = Vec::new();
    let known = |spell: Spell| seen.skills.knows(spell, seen.arms);
    if !seen.at_root {
        says.push((String::new(), "The tree and the keys are only changed at a heart-tree."));
    } else if menu.carried().is_some() {
        says.push(("Let go".into(), "on a key"));
    } else if menu.spell.is_some() {
        says.push(("Click".into(), "a key for it"));
        says.push(("Escape".into(), "never mind"));
    } else {
        match about {
            Act::Root(seed) if known(Spell::of(seed)) => says.push((spells(), "put it on that key")),
            Act::Knot(skill) if skill.teaches().is_some_and(known) => says.push((spells(), "put it on that key")),
            Act::Knot(skill) if seen.skills.may_take(skill, seen.points[skill.branch() as usize]).is_ok() => says.push(("Click".into(), "take it")),
            Act::Key(i) if seen.skills.keys[i].is_some() => says.push(("Click".into(), "empty the key")),
            _ => {}
        }
        if says.is_empty() {
            says.push(("Drag".into(), "a spell onto a key"));
        }
    }
    let mut x = MARGIN - WIDE / 2.0;
    for (key, does) in says {
        let long = (letters::width(&key) + if key.is_empty() { 0 } else { 5 }) as f32;
        out.text(x, LINE_Y - 3.0, 1.0, Mat::Gold, key);
        out.text(x + long, LINE_Y - 3.0, 1.0, Mat::SilkDim, does);
        x += long + letters::width(does) as f32 + 18.0;
    }
}

/// Lays out the whole page. The first button is the way back.
fn lay(out: &mut Sheet<Act>, menu: &super::Menu, seen: &Seen) {
    for (x, wide) in [(-WIDE / 2.0, TREE_WIDE), (WIDE / 2.0 - TOLD_WIDE, TOLD_WIDE)] {
        out.add(x + wide / 2.0, PANE_Y, 0.0, What::Wood(Vec2::new(wide, TALL)));
    }
    out.add(0.0, LINE_Y, 0.0, What::Wood(Vec2::new(WIDE, LINE_TALL)));
    out.carve(TREE.0, TOP - Face::Title.caps(), Face::Title, Mat::Silk, "Skills");
    // The header of the board stands lower than its pane, so the way back is placed by hand.
    let end = action(out, TREE.1, HIGH, 50.0, "Back", Act::Go(menu.from));
    action(out, end, HIGH, 50.0, "Book", Act::Go(super::Page::Book));

    let branches = order(seen);
    let column = |i: usize| Vec2::new(TREE.0 + COLUMN * (i as f32 + 0.5), LIFT[i]);
    wood(out, seen, branches, column);
    for (i, seed) in branches.into_iter().enumerate() {
        let at = column(i);
        out.centred(at.x, at.y + NAME_Y, 1.0, sap(seed), words::seed(seed));
        if Skill::of(seed).next().is_some() {
            let free = seen.points[seed as usize].saturating_sub(seen.skills.spent(seed));
            let (mat, says) = match seen.skills.spent(seed) {
                _ if free > 0 => (Mat::Gold, format!("{free} to spend")),
                0 => (Mat::SilkDim, "no points".to_string()),
                spent => (Mat::SilkDim, format!("{spent} spent")),
            };
            out.centred(at.x, at.y + COUNT_Y, 1.0, mat, says);
        }
        root(out, menu, seen, seed, at);
        for skill in Skill::of(seed) {
            knot(out, menu, seen, skill, at);
        }
    }
    leaves(out, seen, branches, column);
    keys(out, menu, seen, column(2).x);

    let focused = out.buttons.get(menu.focus).map(|(.., act)| *act);
    let about = match focused {
        Some(act @ (Act::Knot(_) | Act::Root(_))) => act,
        Some(Act::Key(i)) => seen.skills.keys[i].map_or(Act::Root(branches[2]), |spell| spell.taught_by().map_or(Act::Root(spell.seed()), Act::Knot)),
        _ => menu.knot.unwrap_or(Act::Root(branches[2])),
    };
    tell(out, menu, seen, about);
    hints(out, menu, seen, focused.unwrap_or(about));
    if let Some((spell, at)) = menu.carried().zip(menu.at()) {
        sign(out, at.round(), 24.0, spell);
    }
}

/// A spell the mouse took from a knot or from a key, on its way.
#[derive(Clone, Copy)]
pub(super) struct Carry {
    pub spell: Spell,
    pub from: Vec2,
    pub at: Vec2,
    pub up: bool,
    /// The key it was taken from.
    pub key: Option<usize>,
}

/// The mouse on this page. A knot is chosen when the button is let go over it, because until then
/// its spell could be dragged. Says what was chosen, and what is asked of the keys by dragging.
pub(super) fn handle(menu: &mut super::Menu, skills: &Skills, arms: &Arms, left: (bool, bool, bool), (over, under): (Option<Vec2>, Option<usize>)) -> (Option<Act>, Option<Lesson>) {
    let act = |menu: &super::Menu, which: Option<usize>| menu.buttons.get(which?).map(|(.., act)| *act);
    let (mut chosen, mut asked) = (None, None);
    if left.0 {
        menu.pressing = under;
        menu.focus = under.unwrap_or(menu.focus);
        let (spell, key) = match act(menu, under) {
            Some(Act::Root(seed)) => (Some(Spell::of(seed)), None),
            Some(Act::Knot(skill)) => (skill.teaches(), None),
            Some(Act::Key(i)) => (skills.keys[i], Some(i)),
            _ => (None, None),
        };
        let spell = spell.filter(|spell| menu.at_root && menu.spell.is_none() && skills.knows(*spell, arms));
        menu.carry = spell.zip(over).map(|(spell, over)| Carry { spell, from: over, at: over, up: false, key });
    }
    if let (Some(carry), Some(over)) = (&mut menu.carry, over) {
        carry.at = over;
        carry.up |= over.distance(carry.from) > super::PULLS;
    }
    if left.2 {
        let pressing = menu.pressing.take();
        match menu.carry.take().filter(|carry| carry.up) {
            None if pressing.is_some() && pressing == under => chosen = act(menu, under),
            None => {}
            Some(carry) => match act(menu, under) {
                Some(Act::Key(i)) => asked = Some(Lesson::Bind(i as u8, Some(carry.spell))),
                _ => asked = carry.key.map(|key| Lesson::Bind(key as u8, None)),
            },
        }
    }
    if !left.1 {
        (menu.carry, menu.pressing) = (None, None);
    }
    (chosen, asked)
}

/// A spell key pressed over a spell of the tree: that is its key from now on.
fn bind_keys(menu: &mut Menu, hands: &mut Hands) {
    let spell = menu.spell.or(match menu.buttons.get(menu.focus).map(|(.., act)| *act) {
        Some(Act::Root(seed)) => Some(Spell::of(seed)),
        Some(Act::Knot(skill)) => skill.teaches(),
        _ => None,
    });
    let Some(spell) = spell.filter(|_| menu.at_root) else { return };
    for (place, key) in Do::SPELLS.into_iter().enumerate() {
        if hands.settings.just_pressed(&hands.keys, key) {
            menu.spell = None;
            hands.wish(|intent, _| intent.lesson = Some(Lesson::Bind(place as u8, Some(spell))));
        }
    }
}

/// What was last pointed at is still told when the mouse moves off it.
fn ready(menu: &mut Menu, _: &Seen, _: &mut Drawing) {
    if let Some(act @ (Act::Knot(_) | Act::Root(_))) = menu.buttons.get(menu.focus).map(|(.., act)| *act) {
        menu.knot = Some(act);
    }
}

/// Spells are carried to their keys, and a spell key pressed over one binds it.
fn mouse(menu: &mut Menu, hands: &mut Hands, pointer: &Pointer, chosen: &mut Option<Act>, _: &mut f32) {
    let me = hands.me.0;
    let Some((arms, skills)) = hands.heroes.iter().find(|(player, ..)| **player == me).map(|(_, _, arms, skills)| (arms.clone(), skills.copied().unwrap_or_default())) else { return };
    let (clicked, asked) = handle(menu, &skills, &arms, pointer.left, (pointer.over, pointer.under));
    *chosen = chosen.or(clicked);
    if asked.is_some() {
        hands.wish(|intent, _| intent.lesson = asked);
    }
    bind_keys(menu, hands);
}

fn act(act: Act, _: f32, menu: &mut Menu, hands: &mut Hands) {
    let me = hands.me.0;
    match act {
        // Taken if the rules agree: they alone know.
        Act::Knot(skill) => {
            let skills = hands.heroes.iter().find(|(player, ..)| **player == me).and_then(|(.., skills)| skills.copied()).unwrap_or_default();
            if !skills.has(skill) {
                hands.wish(|intent, _| intent.lesson = Some(Lesson::Take(skill)));
            } else if menu.at_root && let Some(spell) = skill.teaches() {
                menu.spell = (menu.spell != Some(spell)).then_some(spell);
            }
        }
        Act::Root(seed) => {
            let found = hands.heroes.iter().any(|(player, _, arms, _)| *player == me && arms.found.has(seed));
            if menu.at_root && found {
                let spell = Spell::of(seed);
                menu.spell = (menu.spell != Some(spell)).then_some(spell);
            }
        }
        Act::Key(key) => {
            let spell = menu.spell.take();
            hands.wish(|intent, _| intent.lesson = Some(Lesson::Bind(key as u8, spell)));
        }
        Act::Forget(seed) => hands.wish(|intent, _| intent.lesson = Some(Lesson::Forget(seed))),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Menu, Page, fixture::Fixture, sheet};
    use super::*;
    use crate::{
        board::assert_spaced,
    };

    #[test]
    fn every_knot_has_a_page_that_fits() {
        let mut arms = Arms::hero();
        Seed::ALL.into_iter().for_each(|seed| arms.found.toggle(seed));
        let fixture = Fixture::new();
        let mut skills = Skills { keys: [Some(Spell::Swarm), Some(Spell::Ember), Some(Spell::Meteor)], ..default() };
        for skill in Seed::ALL.into_iter().flat_map(Skill::of).filter(|skill| *skill != Skill::BloodLotus) {
            skills.taken |= skill.bit();
        }
        for weapon in sylva_sim::arms::Weapon::HELD {
            let mut arms = arms.clone();
            arms.gear = sylva_sim::arms::Gear::worn(weapon);
            for at_root in [false, true] {
                for points in [0, 23] {
                    let seen = Seen { skills, points: [points; 5], ..fixture.seen(&arms, at_root, at_root) };
                    let mut menu = Menu { page: Some(Page::Skills), at_root, ..default() };
                    let buttons = sheet(&menu, Page::Skills, &seen).buttons.len();
                    for focus in 0..buttons {
                        menu.focus = focus;
                        assert_spaced(&sheet(&menu, Page::Skills, &seen), &format!("{weapon:?} {focus}"));
                    }
                }
            }
        }
    }
}
