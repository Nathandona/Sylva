//! The page of the skill tree: five branches of one tree, the most grown in the middle, each with
//! its knots from the free spell at its foot to the last ones at its top. The three keys stand under
//! the trunk, and a spell is dragged there. What is pointed at is told at the right.

use bevy::prelude::*;
use sylva_sim::{
    arms::{Arms, Seed},
    skills::{Lesson, Not, Row, Skill, Skills, Spell},
};
use sylva_worldgen::Mat;

use super::{Act, Seen, action, button};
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
const NAME_Y: f32 = 139.0;
const COUNT_Y: f32 = 127.0;
const LAST_Y: f32 = 101.0;
const SPELL_Y: f32 = 70.0;
const CHANGE_Y: f32 = 41.0;
const BOOST_Y: f32 = 16.0;
const ROOT_Y: f32 = -24.0;
const KEYS_Y: f32 = FOOT + KEY.y / 2.0;

const SMALL: Vec2 = Vec2::new(20.0, 20.0);
const LARGE: Vec2 = Vec2::new(44.0, 24.0);
const ROOT: Vec2 = Vec2::new(40.0, 30.0);
const KEY: Vec2 = Vec2::new(58.0, 30.0);

/// How far each half of a row stands from the stem.
const STEM: f32 = 2.0;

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

/// Where each knot of a branch stands, around the middle of its column.
fn place(skill: Skill, x: f32) -> (Vec2, Vec2) {
    let row = skill.row();
    let nth = Skill::of(skill.branch()).filter(|other| other.row() == row).position(|other| other == skill).unwrap_or(0) as f32;
    // The two halves of a row stand apart, so that the stem is seen between them.
    let beside = |size: Vec2, count: f32, y: f32| {
        let apart = if nth < count / 2.0 { -STEM } else { STEM };
        (Vec2::new((x + (nth - (count - 1.0) / 2.0) * (size.x + 3.0) + apart).round(), y), size)
    };
    match row {
        Row::Boost => beside(SMALL, 4.0, BOOST_Y),
        Row::Change => beside(SMALL, 4.0, CHANGE_Y),
        Row::Spell => beside(LARGE, 2.0, SPELL_Y),
        Row::Last => beside(LARGE, 2.0, LAST_Y),
    }
}

/// A drawing on a knot.
fn drawn(out: &mut Sheet<Act>, at: Vec2, skill: Skill, dim: bool) {
    let mat = match () {
        _ if dim => Some(Mat::SilkDim),
        // A spell keeps its colours once it is known.
        _ if skill.teaches().is_some() => None,
        _ => Some(Mat::Silk),
    };
    out.add(at.x, at.y, 9.0, What::Art(icons::knot(skill), mat));
}

fn knot(out: &mut Sheet<Act>, menu: &super::Menu, seen: &Seen, skill: Skill, x: f32) {
    let (at, size) = place(skill, x);
    let seed = skill.branch();
    let taken = seen.skills.has(skill);
    let may = seen.skills.may_take(skill, seen.points[seed as usize]).is_ok();
    let picked = skill.teaches().is_some() && menu.spell == skill.teaches();
    // What is taken is lit in the colour of its branch, what can be is raised, the rest lies flat.
    let (mat, shade): (Mat, Shade) = match () {
        _ if picked => (Mat::Gold, 0.5),
        _ if taken => (sap(seed), 0.42),
        _ if may => (Mat::LacquerLit, 1.5),
        _ => (Mat::LacquerLit, 0.7),
    };
    out.add(at.x, at.y, 6.3, if taken || may { What::Cell(size, mat, shade) } else { What::Card(size, mat, shade) });
    drawn(out, at, skill, !taken && !may);
    out.buttons.push((at, size, Act::Knot(skill)));
}

/// The spell a seed has from the start, at the foot of its branch.
fn root(out: &mut Sheet<Act>, menu: &super::Menu, seen: &Seen, seed: Seed, x: f32) {
    let at = Vec2::new(x.round(), ROOT_Y);
    let found = seen.arms.found.has(seed);
    let picked = menu.spell == Some(Spell::of(seed));
    let (mat, shade) = match () {
        _ if picked => (Mat::Gold, 0.5),
        _ if found => (Mat::LacquerLit, PLAIN),
        _ => (Mat::LacquerLit, 0.45),
    };
    out.add(at.x, at.y, 6.3, if found { What::Cell(ROOT, mat, shade) } else { What::Card(ROOT, mat, shade) });
    out.add(at.x, at.y + 1.0, 13.0, if found { What::Kept(seed, 22.0) } else { What::Shade(seed, 22.0) });
    out.buttons.push((at, ROOT, Act::Root(seed)));
}

/// The wood that holds it all: a trunk, a limb to each branch and a stem up to its last knots,
/// which takes the colour of the branch as far as it was climbed.
fn wood(out: &mut Sheet<Act>, seen: &Seen, branches: [Seed; 5], column: impl Fn(usize) -> f32) {
    let mut slab = |from: Vec2, to: Vec2, z: f32, mat: Mat| {
        let size = (to - from).abs();
        let middle = (from + to) / 2.0;
        out.add(middle.x, middle.y, z, What::Slab(size, mat));
    };
    let trunk = column(2);
    let low = ROOT_Y - ROOT.y / 2.0;
    let base = KEYS_Y + KEY.y / 2.0 + BETWEEN;
    for (i, seed) in branches.into_iter().enumerate() {
        let x = column(i).round();
        // The outer limbs leave the trunk lower, as limbs do.
        let joins = low - 6.0 - 6.0 * i.abs_diff(2) as f32;
        if i != 2 {
            slab(Vec2::new(x - 2.0, joins), Vec2::new(x + 2.0, low), 6.05, Mat::Bark);
            let inward = if i < 2 { -2.0 } else { 2.0 };
            slab(Vec2::new(x + inward, joins - 2.0), Vec2::new(trunk, joins + 2.0), 6.05, Mat::Bark);
        }
        if Skill::of(seed).next().is_none() {
            continue;
        }
        let top = ROOT_Y + ROOT.y / 2.0;
        slab(Vec2::new(x - 1.5, top), Vec2::new(x + 1.5, LAST_Y), 6.05, Mat::Bark);
        let climbed = Skill::of(seed).filter(|skill| seen.skills.has(*skill)).map(|skill| place(skill, x).0.y).fold(None, |most: Option<f32>, y| Some(most.map_or(y, |most| most.max(y))));
        if let Some(climbed) = climbed {
            slab(Vec2::new(x - 1.5, top), Vec2::new(x + 1.5, climbed), 6.1, sap(seed));
        }
    }
    slab(Vec2::new(trunk - 6.0, base + 4.0), Vec2::new(trunk + 6.0, low), 6.1, Mat::Bark);
    slab(Vec2::new(trunk - 15.0, base), Vec2::new(trunk + 15.0, base + 4.0), 6.15, Mat::BarkDark);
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
pub(super) fn lay(out: &mut Sheet<Act>, menu: &super::Menu, seen: &Seen) {
    for (x, wide) in [(-WIDE / 2.0, TREE_WIDE), (WIDE / 2.0 - TOLD_WIDE, TOLD_WIDE)] {
        out.add(x + wide / 2.0, PANE_Y, 0.0, What::Wood(Vec2::new(wide, TALL)));
    }
    out.add(0.0, LINE_Y, 0.0, What::Wood(Vec2::new(WIDE, LINE_TALL)));
    out.carve(TREE.0, TOP - Face::Title.caps(), Face::Title, Mat::Silk, "Skills");
    // The header of the board stands lower than its pane, so the way back is placed by hand.
    action(out, TREE.1, HIGH, 50.0, "Back", Act::Go(menu.from));

    let branches = order(seen);
    let column = |i: usize| TREE.0 + COLUMN * (i as f32 + 0.5);
    wood(out, seen, branches, column);
    for (i, seed) in branches.into_iter().enumerate() {
        let x = column(i);
        // The outer names keep clear of the title and of the way back.
        out.centred(x, NAME_Y, 1.0, Mat::Silk, words::seed(seed));
        if Skill::of(seed).next().is_some() {
            let free = seen.points[seed as usize].saturating_sub(seen.skills.spent(seed));
            let (mat, says) = match seen.skills.spent(seed) {
                _ if free > 0 => (Mat::Gold, format!("{free} to spend")),
                0 => (Mat::SilkDim, "no points".to_string()),
                spent => (Mat::SilkDim, format!("{spent} spent")),
            };
            out.centred(x, COUNT_Y, 1.0, mat, says);
        }
        root(out, menu, seen, seed, x);
        for skill in Skill::of(seed) {
            knot(out, menu, seen, skill, x);
        }
    }
    keys(out, menu, seen, column(2));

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

#[cfg(test)]
mod tests {
    use super::super::{Menu, Page, sheet};
    use super::*;
    use crate::{
        board::assert_spaced,
        settings::{Labels, Settings},
    };

    #[test]
    fn every_knot_has_a_page_that_fits() {
        let mut arms = Arms::hero();
        Seed::ALL.into_iter().for_each(|seed| arms.found.toggle(seed));
        let (settings, labels) = (Settings::default(), Labels::default());
        let mut skills = Skills { keys: [Some(Spell::Swarm), Some(Spell::Ember), Some(Spell::Meteor)], ..default() };
        for skill in Skill::of(Seed::Bloom).filter(|skill| *skill != Skill::BloodLotus) {
            skills.taken |= skill.bit();
        }
        for weapon in sylva_sim::arms::Weapon::HELD {
            let mut arms = arms.clone();
            arms.gear = sylva_sim::arms::Gear::worn(weapon);
            for at_root in [false, true] {
                for points in [0, 23] {
                    let seen = Seen { roots: Default::default(), trial: Default::default(), arms: &arms, at_root, may_take: at_root, settings: &settings, labels: &labels, map: None, hero: (100.0, 100.0), mastery: None, skills, points: [points; 5] };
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
