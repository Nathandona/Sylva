//! The bag, over the whole view, in three panes: what is carried, the hero who wears it, and the
//! thing pointed at beside what they have, with what would change. A line of keys runs under them.
//! The heart-tree shows what it keeps in the same way.

use super::{Act, COLUMNS, Menu, Page, ROWS, SEEDS, SHELF, Seen, WORN, button};
use crate::{
    board::{BETWEEN, CAPS, GAP, HIGH, INSIDE, LINE, MARGIN, Sheet, TITLE, What},
    letters,
    settings::Do,
    words,
};
use sylva_sim::{
    arms::{Arms, Gear, Own, Rank, Seed, Weapon},
    numbers::numbers,
    wear::{Piece, Spot, Wear},
};
use sylva_worldgen::Mat;
use bevy::prelude::*;

/// The three panes side by side, in a wide window and in a narrow one.
pub const WIDEST: f32 = 2.0 * 188.0 + 184.0 + 2.0 * BETWEEN;
pub const NARROWEST: f32 = 2.0 * 180.0 + 180.0 + 2.0 * BETWEEN;
/// From 12 points under the top of the view: the panes, then the line of keys, 12 from the foot.
const PANE_TALL: f32 = 310.0;
const PANE_Y: f32 = HIGH / 2.0 - MARGIN - PANE_TALL / 2.0;
const LINE_TALL: f32 = 20.0;
const LINE_Y: f32 = MARGIN + LINE_TALL / 2.0 - HIGH / 2.0;
/// The first and last height of anything in a pane.
const TOP: f32 = PANE_Y + PANE_TALL / 2.0 - INSIDE;
const FOOT: f32 = PANE_Y - PANE_TALL / 2.0 + INSIDE;

/// A cell of what is carried or worn, and how high they and the line of filters stand.
const CELL_TALL: f32 = 43.0;
const GRID_TOP: f32 = FOOT + ROWS as f32 * CELL_TALL + (ROWS - 1) as f32 * GAP;
const FILTERS_Y: f32 = TOP - TITLE - GAP - 1.0 - TITLE / 2.0;
const SORTS_Y: f32 = FILTERS_Y - TITLE - GAP;
/// Where the hero stands, how high they are, and how high the places for what they wear.
const HERO_Y: f32 = 76.0;
const HERO_TALL: f32 = 132.0;
const WORN_Y: [f32; 2] = [TOP - CELL_TALL / 2.0, 30.0];
/// The sockets of the weapon under their heading, then the seeds found under theirs.
const SOCKETS: f32 = -21.0;
const SOCKET: f32 = 16.0;
const SEED_TALL: f32 = 34.0;
const SEEDS_Y: f32 = FOOT + SEED_TALL / 2.0;
/// Over this much around the hero, dragging turns them.
pub const DRAGS: (Vec2, Vec2) = (Vec2::new(0.0, HERO_Y), Vec2::new(88.0, HERO_TALL + 12.0));
/// The line above the numbers of the hero, which end at the foot of the pane.
const ROWS_OF_NUMBERS: f32 = 7.0;
pub const TABLE: f32 = FOOT + (ROWS_OF_NUMBERS - 1.0) * LINE + 13.0 + 14.0;

/// How the panes share the width of the view.
#[derive(Clone, Copy)]
pub struct Frame {
    /// A side pane and the middle one.
    side: f32,
    middle: f32,
}

impl Frame {
    pub fn of(view: f32) -> Self {
        if view >= WIDEST + 2.0 * MARGIN { Self { side: 188.0, middle: 184.0 } } else { Self { side: 180.0, middle: 180.0 } }
    }

    fn wide(self) -> f32 {
        2.0 * self.side + self.middle + 2.0 * BETWEEN
    }

    /// Where the left pane's things begin, and the right one's.
    fn left(self) -> f32 {
        INSIDE - self.wide() / 2.0
    }

    fn right(self) -> f32 {
        self.wide() / 2.0 - self.side + INSIDE
    }

    /// How wide what is in a side pane can be.
    fn text(self) -> f32 {
        self.side - 2.0 * INSIDE
    }

    /// Half of what is in the middle pane.
    fn half(self) -> f32 {
        self.middle / 2.0 - INSIDE
    }

    /// Four cells and their gaps, leaving room for the bar that says how far one has scrolled.
    fn cell(self) -> Vec2 {
        Vec2::new(((self.text() - 4.0 - 3.0 * GAP) / COLUMNS as f32).floor(), CELL_TALL)
    }
}

/// What is shown of what is carried.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Weapons,
    Clothes,
    Seeds,
}

/// The fourth filter that is kept room for would be for crafting.
const FILTERS: [(Filter, &str); 4] = [(Filter::All, "All"), (Filter::Weapons, "Weapons"), (Filter::Clothes, "Clothes"), (Filter::Seeds, "Seeds")];

/// In what order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    New,
    Power,
    Rarity,
}

const SORTS: [(Sort, &str); 3] = [(Sort::New, "New"), (Sort::Power, "Power"), (Sort::Rarity, "Rarity")];

/// What a cell of the grid holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Own(Own),
    Seed(Seed),
}

/// How good a thing is among its own kind, to sort by power. A piece counts by how close to the
/// best of its kind it is.
fn power(arms: &Arms, own: Own) -> (Rank, u32) {
    match own {
        Own::Gear(which) => (arms.bag[which].rank, arms.bag[which].power),
        Own::Folded(which) => {
            let piece = arms.folded[which];
            let (least, most) = piece.wear.range();
            (words::piece_rank(&piece), 100 * piece.gain.saturating_sub(least) / (most - least).max(1))
        }
        Own::Worn(_) => (Rank::Worn, 0),
    }
}

/// What the grid holds, in the order it is shown. The tree keeps weapons only.
pub fn shelf(menu: &Menu, arms: &Arms, tree: bool) -> Vec<Entry> {
    let filter = if tree { Filter::All } else { menu.filter };
    if filter == Filter::Seeds {
        return Seed::ALL.into_iter().map(Entry::Seed).collect();
    }
    let mut out: Vec<Own> = Vec::new();
    if filter != Filter::Clothes {
        out.extend(arms.bag.iter().enumerate().filter(|(_, gear)| (gear.kind == arms.weapon()) != tree).map(|(i, _)| Own::Gear(i)));
    }
    if filter != Filter::Weapons && !tree {
        out.extend((0..arms.folded.len()).map(Own::Folded));
    }
    // Weapons before clothes, and the latest first.
    let place = |own: &Own| match *own {
        Own::Gear(i) => (false, usize::MAX - i),
        Own::Folded(i) => (true, usize::MAX - i),
        Own::Worn(_) => (true, usize::MAX),
    };
    match menu.sort {
        // What was new when the bag was opened stays in front until it is closed.
        Sort::New => out.sort_by_key(|own| (!menu.came(arms, *own), place(own))),
        Sort::Power => out.sort_by_key(|own| (place(own).0, u32::MAX - power(arms, *own).1, place(own).1)),
        Sort::Rarity => out.sort_by_key(|own| (2 - power(arms, *own).0 as u8, place(own).0, u32::MAX - power(arms, *own).1, place(own).1)),
    }
    out.into_iter().map(Entry::Own).collect()
}

/// The places the grid has, filled or not: all of the bag when all of it is shown.
pub fn places(menu: &Menu, arms: &Arms, tree: bool, held: usize) -> usize {
    if !tree && menu.filter == Filter::All { arms.room().max(held) } else { held }
}

/// The hero as they would be with the thing that is pointed at.
fn tried(arms: &Arms, own: Own) -> Option<Arms> {
    let mut then = arms.clone();
    match own {
        Own::Gear(which) if which < arms.bag.len() => then.hold(which),
        Own::Folded(which) if which < arms.folded.len() => then.put_on(which),
        _ => return None,
    }
    Some(then)
}

/// What the chosen button is about.
fn pointed(menu: &Menu, shelf: &[Entry]) -> Option<Entry> {
    match menu.focus {
        i if (SEEDS..SHELF).contains(&i) => Some(Entry::Seed(Seed::ALL[i - SEEDS])),
        _ => menu.held().and_then(|i| shelf.get(i).copied()),
    }
}

fn rim(rank: Rank) -> Mat {
    match rank {
        Rank::Worn => Mat::LacquerMarked,
        Rank::Fine => Mat::Azure,
        Rank::Rare => Mat::Gold,
    }
}

/// A hollow of the bag. What it holds is told apart by the line around it, and a light at its foot.
pub fn cell(out: &mut Sheet<Act>, at: Vec2, size: Vec2, rank: Rank, act: Act) {
    out.add(at.x, at.y, 6.3, What::Card(size, Mat::LacquerLit, rim(rank)));
    if rank != Rank::Worn {
        // Above the highlight, which would hide it.
        out.add(at.x, at.y - size.y / 2.0 + 2.5, 8.0, What::Slab(Vec2::new(size.x - 8.0, 1.5), rim(rank)));
    }
    out.buttons.push((at, size, act));
}

/// A place with nothing in it.
fn hollow(out: &mut Sheet<Act>, at: Vec2, size: Vec2) {
    out.add(at.x, at.y, 6.0, What::Card(size, Mat::Lacquer, Mat::LacquerLit));
}

/// A number in the low right corner of a cell of this size.
fn number(out: &mut Sheet<Act>, at: Vec2, size: Vec2, number: &str) {
    let corner = at + Vec2::new(size.x / 2.0 - 3.0, -size.y / 2.0 + 5.0);
    out.add(corner.x - letters::width(number) as f32, corner.y, 15.0, What::Text(number.into(), 1.0, Mat::Silk));
}

fn right(out: &mut Sheet<Act>, x: f32, y: f32, mat: Mat, text: impl Into<String>) {
    let text = text.into();
    out.text(x - letters::width(&text) as f32, y, 1.0, mat, text);
}

/// A seed in a cell, with its outline if it was never found, and the key that casts it if it is
/// in the weapon.
fn seed_cell(out: &mut Sheet<Act>, seen: &Seen, seed: Seed, at: Vec2, size: Vec2, high: f32) {
    let arms = seen.arms;
    let found = arms.found.has(seed);
    cell(out, at, size, Rank::Worn, if found { Act::Plant(seed) } else { Act::Look });
    let slot = arms.planted().position(|other| other == seed);
    if slot.is_some() {
        out.add(at.x, at.y, 6.8, What::Card(size - 2.0, Mat::LacquerMarked, Mat::Gold));
    }
    out.add(at.x, at.y - 2.0, 11.0, if found { What::Kept(seed, high) } else { What::Shade(seed, high) });
    if let Some(slot) = slot {
        let key = seen.labels.short(seen.settings.key(Do::SPELLS[slot.min(2)]));
        let wide = (letters::width(&key) as f32 + 5.0).max(11.0);
        let tag = at + Vec2::new(-size.x / 2.0 + wide / 2.0, size.y / 2.0 - 5.0);
        out.add(tag.x, tag.y, 14.0, What::Slab(Vec2::new(wide, 11.0), Mat::Silk));
        out.add((tag.x - letters::width(&key) as f32 / 2.0).round(), tag.y - 4.0, 15.5, What::Text(key, 1.0, Mat::Ink));
    }
}

/// Lays out the whole of it. The buttons are: Close, the weapon in hand, what is worn, the seeds,
/// the cells of the grid, then the filters, the orders, and the way to the other page.
pub fn lay(out: &mut Sheet<Act>, menu: &Menu, seen: &Seen, tree: bool) {
    let frame = Frame::of(seen.wide);
    let beside = (frame.middle + frame.side) / 2.0 + BETWEEN;
    for (x, wide) in [(-beside, frame.side), (0.0, frame.middle), (beside, frame.side)] {
        out.add(x, PANE_Y, 0.0, What::Wood(Vec2::new(wide, PANE_TALL)));
    }
    out.add(0.0, LINE_Y, 0.0, What::Wood(Vec2::new(frame.wide(), LINE_TALL)));

    let arms = seen.arms;
    let shelf = shelf(menu, arms, tree);
    let pointed = pointed(menu, &shelf);
    let then = match pointed {
        Some(Entry::Own(own)) => tried(arms, own),
        _ => None,
    };

    // The way out is at the right end of the line, named by its keys.
    let close = if tree { Do::Reach } else { Do::Bag };
    let keys_of = format!("{} or Escape", seen.labels.of(seen.settings.key(close)));
    let closes = (letters::width(&keys_of) + letters::width("close") + 15) as f32;
    let end = frame.wide() / 2.0 - INSIDE;
    let at = Vec2::new(end - closes / 2.0, LINE_Y);
    out.add(at.x, at.y, 6.5, What::Card(Vec2::new(closes, TITLE), Mat::LacquerLit, Mat::Malachite));
    out.text(end - closes + 5.0, LINE_Y - CAPS / 2.0, 1.0, Mat::Gold, keys_of.as_str());
    out.text(end - 5.0 - letters::width("close") as f32, LINE_Y - CAPS / 2.0, 1.0, Mat::Silk, "close");
    out.buttons.push((at, Vec2::new(closes, TITLE), Act::Close));

    worn(out, frame, seen, then.as_ref().unwrap_or(arms));
    seeds(out, frame, seen);
    grid(out, frame, menu, seen, &shelf, tree);
    let (left, last) = (frame.left(), frame.left() + frame.text());
    if !tree {
        chips(out, left, last, FILTERS_Y, &FILTERS.map(|(filter, label)| (label, menu.filter == filter, Act::Filter(filter))));
    }
    // The tree has nothing to filter, and the order moves up.
    let sorts = if tree { FILTERS_Y } else { SORTS_Y };
    out.text(left, sorts - CAPS / 2.0, 1.0, Mat::SilkDim, "Sort");
    let after = left + letters::width("Sort") as f32 + BETWEEN;
    chips(out, after, last, sorts, &SORTS.map(|(sort, label)| (label, menu.sort == sort, Act::Sort(sort))));
    // The way to the other page, at the left end of the line.
    let mut other_ends = -frame.wide() / 2.0 + INSIDE;
    if seen.at_root {
        let (name, other) = if tree { ("Bag", Page::Bag) } else { ("Heart-tree", Page::Tree) };
        let wide = letters::width(name) as f32 + 14.0;
        button(out, Vec2::new(other_ends + wide / 2.0, LINE_Y), Vec2::new(wide, TITLE), name, Act::Go(other));
        other_ends += wide;
    }
    detail(out, frame, menu, seen, pointed, then.as_ref());
    keys(out, menu, seen, pointed, (other_ends, end - closes));
}

/// Words to choose among, side by side from one edge to the other. The one that is on is
/// underlined.
fn chips(out: &mut Sheet<Act>, from: f32, to: f32, y: f32, all: &[(&str, bool, Act)]) {
    let words: f32 = all.iter().map(|(label, ..)| letters::width(label) as f32).sum();
    let around = (to - from - words - GAP * (all.len() - 1) as f32) / all.len() as f32;
    let mut x = from;
    for (label, on, act) in all {
        let wide = letters::width(label) as f32 + around;
        let at = Vec2::new(x + wide / 2.0, y);
        out.add(at.x, at.y, 6.3, What::Card(Vec2::new(wide, TITLE), Mat::LacquerLit, Mat::LacquerMarked));
        out.centred(at.x, y - CAPS / 2.0, 1.0, if *on { Mat::Silk } else { Mat::SilkDim }, *label);
        if *on {
            out.add(at.x, y - 6.0, 7.8, What::Slab(Vec2::new(wide - 8.0, 1.0), Mat::Gold));
        }
        out.buttons.push((at, Vec2::new(wide, TITLE), *act));
        x += wide + GAP;
    }
}

/// The hero, and what they have on around them.
fn worn(out: &mut Sheet<Act>, frame: Frame, seen: &Seen, shown: &Arms) {
    let arms = seen.arms;
    // A little to the right: the staff is raised on the left.
    out.add(8.0, HERO_Y, 45.0, What::Hero(shown.gear, shown.outfit, HERO_TALL));
    out.add(0.0, HERO_Y - HERO_TALL / 2.0 - 4.0, 7.0, What::Slab(Vec2::new(64.0, 1.0), Mat::Malachite));
    if shown.gear != arms.gear || shown.outfit != arms.outfit {
        out.centred(0.0, TOP - CAPS, 1.0, Mat::Gold, "Tried on");
    }

    let size = frame.cell();
    let aside = frame.half() - size.x / 2.0;
    let at = Vec2::new(-aside, WORN_Y[0]);
    cell(out, at, size, arms.gear.rank, Act::Look);
    out.add(at.x, at.y + 3.0, 11.0, What::Item(arms.gear, if arms.weapon() == Weapon::Staff { 40.0 } else { 27.0 }));
    number(out, at, size, &arms.gear.power.to_string());
    for (i, spot) in Spot::ALL.into_iter().enumerate() {
        let at = [Vec2::new(aside, WORN_Y[0]), Vec2::new(-aside, WORN_Y[1]), Vec2::new(aside, WORN_Y[1])][i];
        match arms.outfit.at(spot) {
            Some(piece) => {
                cell(out, at, size, words::piece_rank(&piece), Act::Use(Own::Worn(spot)));
                out.add(at.x, at.y + 5.0, 11.0, What::Folded(piece, 27.0));
                number(out, at, size, &words::much(piece.wear, piece.gain));
            }
            None => {
                cell(out, at, size, Rank::Worn, Act::Look);
                let shape = [Wear::SilkHat, Wear::SilkCloak, Wear::LeatherBoots][i];
                out.add(at.x, at.y + 5.0, 11.0, What::Unworn(shape, 24.0));
                out.centred(at.x, at.y - 17.0, 1.0, Mat::SilkDim, ["Hat", "Cloak", "Boots"][i]);
            }
        }
    }
}

/// The sockets of the weapon with the spell each gives, then the seeds that can go in them.
fn seeds(out: &mut Sheet<Act>, frame: Frame, seen: &Seen) {
    let arms = seen.arms;
    let planted: Vec<Seed> = arms.planted().collect();
    let half = frame.half();
    out.text(-half, SOCKETS, 1.0, Mat::Silk, format!("Seeds in your {}", words::kind(arms.weapon())));
    right(out, half, SOCKETS, Mat::SilkDim, format!("{} of {}", planted.len(), arms.gear.slots));
    for i in 0..arms.gear.slots {
        let y = SOCKETS - 13.0 - i as f32 * SOCKET;
        let seed = planted.get(i).copied();
        out.add(7.0 - half, y, 6.3, What::Card(Vec2::splat(14.0), Mat::LacquerLit, if seed.is_some() { Mat::Gold } else { Mat::LacquerMarked }));
        let line = y - CAPS / 2.0;
        let Some(seed) = seed else {
            out.text(20.0 - half, line, 1.0, Mat::SilkDim, "Empty socket");
            continue;
        };
        out.add(7.0 - half, y, 11.0, What::Kept(seed, 11.0));
        out.text(20.0 - half, line, 1.0, Mat::Gold, seen.labels.short(seen.settings.key(Do::SPELLS[i.min(2)])));
        out.text(36.0 - half, line, 1.0, Mat::Silk, words::spell_short(seed, arms.weapon()));
        right(out, half, line, Mat::SilkDim, words::costs(seed));
    }
    let size = Vec2::new(30.0, SEED_TALL);
    let pitch = (2.0 * half - size.x) / (Seed::ALL.len() - 1) as f32;
    for (i, seed) in Seed::ALL.into_iter().enumerate() {
        seed_cell(out, seen, seed, Vec2::new(size.x / 2.0 - half + i as f32 * pitch, SEEDS_Y), size, 22.0);
    }
    let found = Seed::ALL.into_iter().any(|seed| arms.found.has(seed));
    out.text(-half, SEEDS_Y + SEED_TALL / 2.0 + BETWEEN, 1.0, Mat::Silk, if found { "Seeds you have found" } else { "No seed found yet" });
}

fn grid(out: &mut Sheet<Act>, frame: Frame, menu: &Menu, seen: &Seen, shelf: &[Entry], tree: bool) {
    let arms = seen.arms;
    let (left, size) = (frame.left(), frame.cell());
    out.text(left, TOP - TITLE, 2.0, Mat::Silk, if tree { "Heart-tree" } else { "Bag" });
    let count = if tree {
        "Kept for you".into()
    } else {
        let weapons = arms.bag.iter().filter(|gear| gear.kind == arms.weapon()).count();
        let full = !(arms.has_room(arms.weapon()) && arms.has_room_for_clothes());
        format!("{}{} of {}", if full { "Full, " } else { "" }, weapons + arms.folded.len(), arms.room())
    };
    let mat = if count.starts_with("Full") { Mat::Warn } else { Mat::SilkDim };
    right(out, left + frame.text(), TOP - TITLE / 2.0 - CAPS / 2.0, mat, count);
    let places = places(menu, arms, tree, shelf.len());
    let rows = places.div_ceil(COLUMNS);
    let step = size + Vec2::splat(GAP);
    let first = Vec2::new(left, GRID_TOP) + Vec2::new(size.x, -size.y) / 2.0;
    if rows > ROWS && !shelf.is_empty() {
        // How much of it is seen.
        let (x, high) = (left + frame.text() - 1.0, GRID_TOP - FOOT);
        let long = high * ROWS as f32 / rows as f32;
        let from = GRID_TOP - (high - long) * menu.row.min(rows - ROWS) as f32 / (rows - ROWS) as f32;
        out.add(x, FOOT + high / 2.0, 6.3, What::Slab(Vec2::new(2.0, high), Mat::LacquerLit));
        out.add(x, from - long / 2.0, 6.6, What::Slab(Vec2::new(2.0, long), Mat::Malachite));
    }
    // Nothing carried: two rows say that there is room, and words say what would fill it.
    let bare = shelf.is_empty();
    for i in 0..COLUMNS * ROWS {
        let at = first + Vec2::new((i % COLUMNS) as f32, -((i / COLUMNS) as f32)) * step;
        let place = i + menu.row * COLUMNS;
        let Some(&entry) = shelf.get(place) else {
            // A few empty places beside a short list, so that it reads as a bag.
            if i < 2 * COLUMNS && (bare || tree || menu.filter != Filter::All) || !bare && place < places {
                hollow(out, at, size);
            }
            // The buttons keep their numbers, and nothing is chosen that is not drawn.
            out.buttons.push((if place < places && !bare { at } else { first }, size, Act::Look));
            continue;
        };
        match entry {
            Entry::Seed(seed) => seed_cell(out, seen, seed, at, size, 28.0),
            Entry::Own(own @ Own::Gear(which)) => {
                let gear = arms.bag[which];
                cell(out, at, size, gear.rank, Act::Use(own));
                out.add(at.x, at.y + 3.0, 11.0, What::Item(gear, if gear.kind == Weapon::Staff { 43.0 } else { 28.0 }));
                number(out, at, size, &gear.power.to_string());
                new(out, menu, arms, own, at, size);
            }
            Entry::Own(own @ Own::Folded(which)) => {
                let piece = arms.folded[which];
                cell(out, at, size, words::piece_rank(&piece), Act::Use(own));
                out.add(at.x, at.y + 4.0, 11.0, What::Folded(piece, 28.0));
                number(out, at, size, &words::much(piece.wear, piece.gain));
                new(out, menu, arms, own, at, size);
            }
            Entry::Own(Own::Worn(_)) => {}
        }
    }
    if bare {
        let says = if tree {
            "Weapons of another kind than yours come here by themselves."
        } else if menu.filter == Filter::Clothes {
            "No clothes are folded in your bag."
        } else {
            "Nothing carried yet. Enemies and chests leave weapons and clothes."
        };
        out.wrapped(left, GRID_TOP - 2.0 * step.y - GROUP_AFTER, frame.text(), Mat::SilkDim, says);
    }
}

/// From two rows of hollows to the words that say why they are empty.
const GROUP_AFTER: f32 = 12.0;

/// A small mark of gold in the corner of what was not looked at yet.
fn new(out: &mut Sheet<Act>, menu: &Menu, arms: &Arms, own: Own, at: Vec2, size: Vec2) {
    if menu.is_fresh(arms, own) {
        out.add(at.x - size.x / 2.0 + 4.5, at.y + size.y / 2.0 - 4.5, 15.0, What::Slab(Vec2::splat(5.0), Mat::Gold));
    }
}

fn rank_word(rank: Rank) -> Mat {
    match rank {
        Rank::Worn => Mat::SilkDim,
        Rank::Fine => Mat::Azure,
        Rank::Rare => Mat::Gold,
    }
}

/// One line for each thing that changes, after a plus or a minus that says whether it is for the
/// better. Says where the next line would stand.
fn changes(out: &mut Sheet<Act>, frame: Frame, arms: &Arms, then: &Arms, mut y: f32) -> f32 {
    let (left, wide) = (frame.right(), frame.text());
    let lines = words::differences(arms, then);
    if lines.is_empty() {
        return out.wrapped(left, y, wide, Mat::SilkDim, "Nothing would change.");
    }
    for (better, line) in lines {
        out.text(left, y, 1.0, if better { Mat::Sprout } else { Mat::Flame }, if better { "+" } else { "-" });
        y = out.wrapped(left + 9.0, y, wide - 9.0, Mat::Silk, &line);
    }
    y
}

fn detail(out: &mut Sheet<Act>, frame: Frame, menu: &Menu, seen: &Seen, pointed: Option<Entry>, then: Option<&Arms>) {
    let arms = seen.arms;
    match (menu.focus, pointed) {
        // A seed that was found says too much to leave room for the numbers.
        (_, Some(Entry::Seed(seed))) if seen.arms.found.has(seed) => return about_seed(out, frame, seen, seed),
        (_, Some(Entry::Seed(seed))) => about_seed(out, frame, seen, seed),
        (_, Some(Entry::Own(Own::Gear(which)))) if which < arms.bag.len() => weapon(out, frame, seen, &arms.bag[which], then),
        (_, Some(Entry::Own(Own::Folded(which)))) if which < arms.folded.len() => clothes(out, frame, seen, &arms.folded[which], then),
        (i, _) if (WORN..SEEDS).contains(&i) => {
            let spot = Spot::ALL[i - WORN];
            match arms.outfit.at(spot) {
                Some(piece) => clothes(out, frame, seen, &piece, None),
                None => {
                    let (left, wide) = (frame.right(), frame.text());
                    let y = title(out, frame, ["No hat", "No cloak", "No boots"][i - WORN], wide) - BETWEEN;
                    let y = out.wrapped(left, y, wide, Mat::Silk, "Enemies and chests leave clothes. Each piece gives you something, and costs you something.") - BETWEEN;
                    out.wrapped(left, y, wide, Mat::SilkDim, "Wear what you want with any weapon, and mix the pieces.");
                }
            }
        }
        // The way out and the filters have nothing to say: the weapon in hand does.
        _ => weapon(out, frame, seen, &arms.gear, None),
    }
    table(out, frame, seen, then);
}

/// The place of the picture of a thing, at the top right of its pane.
const PORTRAIT: Vec2 = Vec2::new(40.0, 46.0);

fn portrait(out: &mut Sheet<Act>, frame: Frame, z: f32, what: What) {
    let right = frame.right() + frame.text();
    out.add(right - PORTRAIT.x / 2.0, TOP - PORTRAIT.y / 2.0, z, what);
}

/// The name of a thing, on as many lines as it takes. Says where the next thing would stand.
fn title(out: &mut Sheet<Act>, frame: Frame, name: &str, wide: f32) -> f32 {
    const SIZE: f32 = 1.5;
    let mut y = TOP - CAPS * SIZE;
    for line in letters::wrap(name, (wide / SIZE) as i32) {
        out.text(frame.right(), y, SIZE, Mat::Silk, line);
        y -= 14.0;
    }
    y + 14.0 - LINE
}

/// The name, what it is, and its one large number. Says where what follows begins.
fn heading(out: &mut Sheet<Act>, frame: Frame, name: &str, kind: (Mat, String), much: &str, beside: String) -> f32 {
    let left = frame.right();
    let wide = frame.text() - PORTRAIT.x - GAP;
    let y = title(out, frame, name, wide);
    out.text(left, y, 1.0, kind.0, kind.1);
    let y = y - BETWEEN - TITLE;
    out.text(left, y, 2.0, Mat::Silk, much);
    let after = left + letters::width(much) as f32 * 2.0 + BETWEEN;
    out.text(after, y, 1.0, Mat::SilkDim, beside);
    // Clear of the picture.
    (y - LINE - 2.0).min(TOP - PORTRAIT.y - BETWEEN - CAPS)
}

/// A faint line between what a thing is and what it would change.
fn divider(out: &mut Sheet<Act>, frame: Frame, y: f32) -> f32 {
    out.add(frame.right() + frame.text() / 2.0, y + CAPS, 7.0, What::Slab(Vec2::new(frame.text(), 1.0), Mat::LacquerMarked));
    y - BETWEEN
}

fn weapon(out: &mut Sheet<Act>, frame: Frame, seen: &Seen, gear: &Gear, then: Option<&Arms>) {
    let arms = seen.arms;
    let (left, wide) = (frame.right(), frame.text());
    portrait(out, frame, 18.0, What::Gear(*gear, if gear.kind == Weapon::Staff { 42.0 } else { 30.0 }));
    let kind = (rank_word(gear.rank), format!("{} {}", words::rank(gear.rank), words::kind(gear.kind)));
    let slots = if gear.slots == 1 { "1 seed".into() } else { format!("{} seeds", gear.slots) };
    let mut y = heading(out, frame, &words::gear(gear), kind, &gear.power.to_string(), format!("power, {slots}"));
    let Some(then) = then else {
        // What sets it apart. Against another, it is told among the changes.
        if let Some(knack) = gear.knack {
            y = out.wrapped(left, y, wide, Mat::Silk, words::knack(knack)) - GAP;
        }
        if let Some(temper) = gear.temper {
            y = out.wrapped(left, y, wide, Mat::Silk, &words::temper(temper)) - GAP;
        }
        if *gear == arms.gear {
            out.text(left, y - GAP, 1.0, Mat::SilkDim, "In your hands");
        }
        return;
    };
    let y = divider(out, frame, y);
    let y = changes(out, frame, arms, then, y) - GAP;
    let planted: Vec<String> = then.planted().enumerate().map(|(i, seed)| format!("{} {}", seen.labels.short(seen.settings.key(Do::SPELLS[i.min(2)])), words::spell_short(seed, then.weapon()).to_lowercase())).collect();
    if !planted.is_empty() {
        out.wrapped(left, y, wide, Mat::SilkDim, &format!("Your seeds in it: {}.", planted.join(", ")));
    }
}

fn clothes(out: &mut Sheet<Act>, frame: Frame, seen: &Seen, piece: &Piece, then: Option<&Arms>) {
    let arms = seen.arms;
    let (left, wide) = (frame.right(), frame.text());
    let wear = piece.wear;
    let rank = words::piece_rank(piece);
    portrait(out, frame, 20.0, What::Wear(*piece, 32.0));
    let most = wear.range().1;
    let beside = if piece.gain == most { "the best".into() } else { format!("of {}", words::much(wear, most)) };
    let mut y = heading(out, frame, words::wear(wear), (rank_word(rank), words::rank(rank).into()), &words::much(wear, piece.gain), beside);
    let [gives, costs] = words::trade(piece);
    // In place of another kind of piece, the changes below already say what it gives.
    let other = then.is_some() && arms.outfit.at(wear.spot()).is_none_or(|worn| worn.wear != wear);
    if !other {
        y = out.wrapped(left, y, wide, Mat::Silk, &gives) - GAP;
    }
    if let Some(charm) = piece.charm {
        y = out.wrapped(left, y, wide, Mat::Gold, &words::charm(charm)) - GAP;
    }
    let Some(then) = then else {
        out.wrapped(left, y, wide, Mat::SilkDim, &format!("But {}", words::lower(&costs)));
        return;
    };
    let y = divider(out, frame, y - 2.0);
    let y = changes(out, frame, arms, then, y) - GAP;
    if let Some(other) = arms.outfit.at(wear.spot()) {
        let name = if other.wear == wear { "Yours".into() } else { words::wear(other.wear).to_string() };
        if y > TABLE + GAP {
            out.text(left, y, 1.0, Mat::SilkDim, format!("You wear: {name}, {}", words::much(other.wear, other.gain)));
        }
    }
}

fn about_seed(out: &mut Sheet<Act>, frame: Frame, seen: &Seen, seed: Seed) {
    let arms = seen.arms;
    let (left, wide) = (frame.right(), frame.text());
    let beside = wide - PORTRAIT.x - GAP;
    // Clear of the picture.
    let under = TOP - PORTRAIT.y - BETWEEN - CAPS;
    if !arms.found.has(seed) {
        portrait(out, frame, 18.0, What::Shade(seed, 36.0));
        title(out, frame, "Unknown seed", beside);
        out.wrapped(left, under, wide, Mat::SilkDim, words::clue(seed));
        return;
    }
    portrait(out, frame, 18.0, What::Seed(seed, 36.0));
    let y = title(out, frame, &format!("{} seed", words::seed(seed)), beside);
    let slot = arms.planted().position(|other| other == seed);
    let place = match slot {
        Some(slot) => format!("In your weapon, on {}", seen.labels.short(seen.settings.key(Do::SPELLS[slot.min(2)]))),
        None => "Not in your weapon".into(),
    };
    for (i, line) in letters::wrap(&place, beside as i32).into_iter().enumerate() {
        out.text(left, y - i as f32 * LINE, 1.0, if slot.is_some() { Mat::Gold } else { Mat::SilkDim }, line);
    }
    // Only what is true now: with another weapon in hand, the board says something else.
    let mut part = |y: f32, head: String, says: &str| {
        out.text(left, y, 1.0, Mat::SilkDim, head);
        out.wrapped(left, y - LINE, wide, Mat::Silk, says) - BETWEEN
    };
    let mut y = part(under - BETWEEN, format!("Its spell, {}", words::costs(seed)), words::spell(seed, arms.weapon()));
    y = part(y, format!("While in your {}", words::kind(arms.weapon())), words::effect(seed, arms.weapon()));
    if arms.seeds.trees(seed) > 0 {
        part(y, format!("Grows in {}", words::trees(arms.seeds.trees(seed))), &words::deeper(seed, arms.seeds.trees(seed)));
    }
}

/// A number of the hero as it is written, with a tenth only when there is one.
fn written(value: f32) -> String {
    if (value - value.round()).abs() < 0.05 { format!("{value:.0}") } else { format!("{value:.1}") }
}

/// The hero's numbers now, and as they would be with what is pointed at.
fn table(out: &mut Sheet<Act>, frame: Frame, seen: &Seen, then: Option<&Arms>) {
    let (health, stamina) = seen.hero;
    let now = numbers(seen.arms, health, stamina);
    let new = then.map(|then| numbers(then, health, stamina));
    let (left, wide) = (frame.right(), frame.text());
    out.add(left + wide / 2.0, TABLE, 7.0, What::Slab(Vec2::new(wide, 1.0), Mat::Malachite));
    let (old_x, new_x, top) = (left + wide - 46.0, left + wide, TABLE - 14.0);
    right(out, old_x, top, Mat::SilkDim, "Now");
    if new.is_some() {
        right(out, new_x, top, Mat::SilkDim, "With it");
    }
    // Name, value now, value then, whether less is better, and whether it is a share.
    let rows = [
        ("Light hit", now.light, new.map(|new| new.light), false, false),
        ("Heavy hit", now.heavy, new.map(|new| new.heavy), false, false),
        ("Health", now.health, new.map(|new| new.health), false, false),
        ("Stamina", now.stamina, new.map(|new| new.stamina), false, false),
        ("Stamina a second", now.breath, new.map(|new| new.breath), false, false),
        ("Roll cost", now.roll, new.map(|new| new.roll), true, false),
        ("Damage taken", now.taken * 100.0, new.map(|new| new.taken * 100.0), true, true),
    ];
    for (i, (name, old, new, less, share)) in rows.into_iter().enumerate() {
        let y = top - 13.0 - i as f32 * LINE;
        let say = |value: f32| if share { format!("{value:.0}%") } else { written(value) };
        out.text(left, y, 1.0, Mat::SilkDim, name);
        right(out, old_x, y, Mat::Silk, say(old));
        let Some(new) = new else { continue };
        let changed = say(new) != say(old);
        let better = (new > old) != less;
        right(out, new_x, y, if !changed { Mat::SilkDim } else if better { Mat::Sprout } else { Mat::Flame }, say(new));
        if changed {
            right(out, new_x - letters::width(&say(new)) as f32 - 3.0, y, if better { Mat::Sprout } else { Mat::Flame }, if new > old { "↑" } else { "↓" });
        }
    }
}

/// What the keys do about what is pointed at, in the middle of the line, between the two buttons
/// at its ends.
fn keys(out: &mut Sheet<Act>, menu: &Menu, seen: &Seen, pointed: Option<Entry>, between: (f32, f32)) {
    let arms = seen.arms;
    let button = out.buttons.get(menu.focus).map(|(.., act)| *act);
    let mut says: Vec<(String, &str, Mat)> = Vec::new();
    let what = match button {
        Some(Act::Use(Own::Gear(_))) => Some("take it"),
        Some(Act::Use(Own::Folded(which))) => arms.folded.get(which).map(|piece| if words::it(piece.wear) == "it" { "put it on" } else { "put them on" }),
        Some(Act::Use(Own::Worn(_))) => Some("take it off"),
        Some(Act::Plant(seed)) => Some(if arms.seeds.has(seed) { "take it out" } else { "put it in your weapon" }),
        _ => None,
    };
    if let Some(what) = what {
        if seen.may_take {
            says.push(("Enter or click".into(), what, Mat::SilkDim));
        } else {
            says.push((String::new(), "Not in the middle of a fight.", Mat::Warn));
        }
    }
    let tosses = match pointed {
        Some(Entry::Own(own)) => arms.may_toss(own),
        _ => matches!(button, Some(Act::Use(own)) if arms.may_toss(own)),
    };
    if tosses {
        says.push(("X or right click".into(), "drop it", Mat::SilkDim));
    }
    says.push(("Arrows".into(), "move", Mat::SilkDim));
    let long = |(key, does, _): &(String, &str, Mat)| (letters::width(key) + letters::width(does) + if key.is_empty() { 0 } else { 5 }) as f32;
    let total = says.iter().map(long).sum::<f32>() + 18.0 * (says.len() - 1) as f32;
    let mut x = ((between.0 + between.1 - total) / 2.0).round();
    for said in &says {
        let (key, does, mat) = said;
        out.text(x, LINE_Y - CAPS / 2.0, 1.0, Mat::Gold, key.as_str());
        let after = if key.is_empty() { 0.0 } else { letters::width(key) as f32 + 5.0 };
        out.text(x + after, LINE_Y - CAPS / 2.0, 1.0, *mat, *does);
        x += long(said) + 18.0;
    }
}
