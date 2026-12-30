//! The bag, in three panes in the middle of the view: what is carried, the hero who wears it, and
//! the thing pointed at beside what they have, with what would change. A line under them says what
//! the mouse and the keys do. The heart-tree shows what it keeps in the same way.

use super::{PULLS, UNSAID, Act, Board, Grip, Hands, Held, Heroes, Menu, Page, Pointer, Seen, button, wish};
use crate::{
    board::{BETWEEN, CAPS, FINE, GAP, LINE, MARGIN, PLAIN, RARE, Shade, Sheet, What},
    letters,
    settings::Do,
    titles::Face,
    words,
};
use sylva_sim::{
    Player,
    arms::{Arms, Gear, Own, Rank, SLOTS_LIMIT, Seed, Weapon},
    numbers::numbers,
    skills::Spell,
    wear::{Piece, Spot, Wear},
};
use sylva_worldgen::Mat;
use bevy::prelude::*;

/// The three panes side by side, the space between them, and how high they are.
const PANES: [f32; 3] = [268.0, 204.0, 200.0];
const APART: f32 = 7.0;
pub const WIDE: f32 = PANES[0] + PANES[1] + PANES[2] + 2.0 * APART;
const TALL: f32 = 290.0;
/// The line under them, and what the two take together, around the middle of the view.
const LINE_TALL: f32 = 21.0;
const HIGHEST: f32 = (TALL + APART + LINE_TALL) / 2.0;
const PANE_Y: f32 = HIGHEST - TALL / 2.0;
const LINE_Y: f32 = LINE_TALL / 2.0 - HIGHEST;
/// The first and last height of anything in a pane.
const TOP: f32 = HIGHEST - MARGIN;
const FOOT: f32 = HIGHEST - TALL + MARGIN;

/// Where what is in each pane begins and ends.
const CARRIED: (f32, f32) = (MARGIN - WIDE / 2.0, PANES[0] - MARGIN - WIDE / 2.0);
const WORN_BY: (f32, f32) = (PANES[0] + APART + MARGIN - WIDE / 2.0, PANES[0] + APART + PANES[1] - MARGIN - WIDE / 2.0);
const TOLD: (f32, f32) = (WIDE / 2.0 - PANES[2] + MARGIN, WIDE / 2.0 - MARGIN);
const HERO_X: f32 = (WORN_BY.0 + WORN_BY.1) / 2.0;

/// A cell of what is carried or worn. Its number stands under the picture, not over it.
const CELL: Vec2 = Vec2::new(37.0, 48.0);
const CELL_GAP: f32 = 3.0;
/// The words to filter by, the grid under them, then how much is carried and the order.
const FILTERS_Y: f32 = TOP - 16.0 - 8.0 - CAPS;
const GRID_TOP: f32 = FILTERS_Y - 8.0;
const FOOT_WORDS: f32 = FOOT;
/// Where the hero stands, how high they are, and the places for what they wear.
const HERO_ZONE: f32 = 140.0;
const HERO_TALL: f32 = 126.0;
const HERO_Y: f32 = TOP - HERO_ZONE / 2.0;
/// The sockets of the weapon under their heading, then the seeds found under theirs.
const SOCKET_TALL: f32 = 30.0;
const SEED_TALL: f32 = 36.0;
const SEEDS_Y: f32 = FOOT + SEED_TALL / 2.0;
const FOUND_Y: f32 = FOOT + SEED_TALL + BETWEEN;
const SOCKETS_Y: f32 = FOUND_Y + 12.0 + 11.0 + SOCKET_TALL / 2.0;
const PLANTED_Y: f32 = SOCKETS_Y + SOCKET_TALL / 2.0 + BETWEEN;
/// Over this much around the hero, dragging turns them.
pub const DRAGS: (Vec2, Vec2) = (Vec2::new(HERO_X, HERO_Y), Vec2::new(98.0, HERO_ZONE));

pub(super) const BAG: Board = Board {
    wide: WIDE,
    lay: |out, menu, seen| lay(out, menu, seen, false),
    ready: |menu, seen, _| ready(menu, seen.arms, false),
    focus: HAND,
    closes: &[Do::Bag, Do::Reach],
    keys: wheel,
    scrolls: true,
    mouse,
    act,
    ..UNSAID
};

pub(super) const TREE: Board = Board {
    wide: WIDE,
    lay: |out, menu, seen| lay(out, menu, seen, true),
    ready: |menu, seen, _| ready(menu, seen.arms, true),
    focus: SHELF,
    closes: &[Do::Bag, Do::Reach],
    keys: wheel,
    scrolls: true,
    mouse,
    act,
    ..UNSAID
};

/// Whether a place is outside of all three panes, where things are dropped.
pub fn outside(at: Vec2) -> bool {
    at.x.abs() > WIDE / 2.0 || at.y > HIGHEST || at.y < HIGHEST - TALL
}

/// Whether a place is over the hero or what they wear, where things are put on.
pub fn on_hero(at: Vec2) -> bool {
    (WORN_BY.0 - MARGIN..WORN_BY.1 + MARGIN).contains(&at.x) && (TOP - HERO_ZONE..HIGHEST).contains(&at.y)
}

/// A thing as the mouse carries it.
pub fn lifted(arms: &Arms, own: Own) -> Option<What> {
    match own {
        Own::Gear(which) => arms.bag.get(which).map(|gear| What::Item(*gear, tall(gear) * 1.1)),
        Own::Folded(which) => arms.folded.get(which).map(|piece| What::Folded(*piece, 29.0)),
        Own::Worn(spot) => arms.outfit.at(spot).map(|piece| What::Folded(piece, 29.0)),
    }
}

/// What is shown of what is carried.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Weapons,
    Clothes,
}

const FILTERS: [(Filter, &str); 3] = [(Filter::All, "All"), (Filter::Weapons, "Weapons"), (Filter::Clothes, "Clothes")];

/// In what order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    New,
    Power,
    Rarity,
}

impl Sort {
    fn name(self) -> &'static str {
        match self {
            Sort::New => "Newest first",
            Sort::Power => "By power",
            Sort::Rarity => "By rarity",
        }
    }

    /// One word is enough: each press goes on to the next order.
    fn next(self) -> Self {
        match self {
            Sort::New => Sort::Power,
            Sort::Power => Sort::Rarity,
            Sort::Rarity => Sort::New,
        }
    }
}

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
            (words::piece_rank(&piece), if most == least { 100 } else { 100 * piece.gain.saturating_sub(least) / (most - least) })
        }
        Own::Worn(_) => (Rank::Worn, 0),
    }
}

/// What the grid holds, in the order it is shown. The tree keeps weapons only.
pub fn shelf(menu: &Menu, arms: &Arms, tree: bool) -> Vec<Entry> {
    let filter = if tree { Filter::All } else { menu.filter };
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

/// What the board tells of: what is in the hand, or else what the chosen button is about.
fn pointed(menu: &Menu, arms: &Arms, shelf: &[Entry]) -> Option<Entry> {
    match menu.held_up().or(menu.picked.map(Held::Seed)) {
        Some(Held::Seed(seed)) => return Some(Entry::Seed(seed)),
        Some(Held::Own(own)) => return Some(Entry::Own(own)),
        None => {}
    }
    match menu.focus {
        i if (SEEDS..SOCKETS).contains(&i) => Some(Entry::Seed(Seed::ALL[i - SEEDS])),
        i if (SOCKETS..SHELF).contains(&i) => arms.in_socket(i - SOCKETS).map(Entry::Seed),
        _ => menu.held().and_then(|i| shelf.get(i).copied()),
    }
}

/// Rarity is the colour of the whole cell.
fn fill(rank: Rank) -> (Mat, Shade) {
    match rank {
        Rank::Worn => (Mat::LacquerLit, PLAIN),
        Rank::Fine => (Mat::Malachite, FINE),
        Rank::Rare => (Mat::Gold, RARE),
    }
}

/// A block of the bag.
pub fn cell(out: &mut Sheet<Act>, at: Vec2, size: Vec2, rank: Rank, act: Act) {
    let (mat, shade) = fill(rank);
    out.add(at.x, at.y, 6.3, if act == Act::Look { What::Card(size, mat, shade) } else { What::Cell(size, mat, shade) });
    out.buttons.push((at, size, act));
}

/// A place with nothing in it.
const HOLLOW: Shade = 0.52;

fn hollow(out: &mut Sheet<Act>, at: Vec2, size: Vec2) {
    out.add(at.x, at.y, 6.0, What::Card(size, Mat::LacquerLit, HOLLOW));
}

/// How far in front of its cell a thing stands: far enough to turn around.
const BEFORE: f32 = 26.0;
/// A picture stands above the middle of its cell, over its number.
const PICTURE: f32 = 6.0;

/// A number in the low right corner of a cell of this size.
fn number(out: &mut Sheet<Act>, at: Vec2, size: Vec2, number: &str) {
    let corner = at + Vec2::new(size.x / 2.0 - 4.0, 6.0 - size.y / 2.0);
    out.add((corner.x - letters::width(number) as f32).round(), corner.y, 8.2, What::Text(number.into(), 1.0, Mat::Silk));
}

fn right(out: &mut Sheet<Act>, x: f32, y: f32, mat: Mat, text: impl Into<String>) {
    let text = text.into();
    out.text(x - letters::width(&text) as f32, y, 1.0, mat, text);
}

/// A word to press: no block around it, only light on the word itself.
fn word(out: &mut Sheet<Act>, menu: &Menu, x: f32, y: f32, says: &str, lit: bool, rest: Mat, act: Act) -> f32 {
    let wide = letters::width(says) as f32;
    let here = menu.focus == out.buttons.len();
    out.text(x, y, 1.0, if lit || here { Mat::Silk } else { rest }, says);
    out.buttons.push((Vec2::new(x + wide / 2.0, y + 3.0), Vec2::new(wide + 11.0, 15.0), act));
    wide
}

/// Lays out the whole of it. The buttons are: the way out, the weapon in hand, what is worn, the
/// seeds, the sockets, the cells of the grid, then the words, and the way to the other page.
fn lay(out: &mut Sheet<Act>, menu: &Menu, seen: &Seen, tree: bool) {
    let mut x = -WIDE / 2.0;
    for wide in PANES {
        out.add(x + wide / 2.0, PANE_Y, 0.0, What::Wood(Vec2::new(wide, TALL)));
        x += wide + APART;
    }
    out.add(0.0, LINE_Y, 0.0, What::Wood(Vec2::new(WIDE, LINE_TALL)));

    let arms = seen.arms;
    let shelf = shelf(menu, arms, tree);
    let pointed = pointed(menu, arms, &shelf);
    let then = match pointed {
        Some(Entry::Own(own)) => tried(arms, own),
        _ => None,
    };

    // The way out, at the right end of the line.
    let close = if tree { Do::Reach } else { Do::Bag };
    let key = seen.labels.of(seen.settings.key(close));
    let end = WIDE / 2.0 - MARGIN;
    let begins = end - letters::width("close") as f32;
    let closes = begins - 5.0 - letters::width(&key) as f32;
    out.text(closes, LINE_Y - 3.0, 1.0, Mat::Gold, key.as_str());
    word(out, menu, begins, LINE_Y - 3.0, "close", false, Mat::SilkDim, Act::Close);

    worn(out, menu, seen, then.as_ref().unwrap_or(arms));
    seeds(out, menu, seen);
    grid(out, menu, seen, &shelf, tree);
    let mut x = CARRIED.0;
    if !tree {
        for (filter, label) in FILTERS {
            x += word(out, menu, x, FILTERS_Y, label, menu.filter == filter, Mat::SilkDim, Act::Filter(filter)) + 12.0;
        }
    }
    let sort = menu.sort.name();
    word(out, menu, CARRIED.1 - letters::width(sort) as f32, FOOT_WORDS, sort, false, Mat::Gold, Act::Sort(menu.sort.next()));
    // The way to the other page, beside the name of this one.
    if seen.at_root {
        let (name, other) = if tree { ("Your bag", Page::Bag) } else { ("Heart-tree", Page::Tree) };
        let wide = letters::width(name) as f32 + 16.0;
        button(out, Vec2::new(CARRIED.1 - wide / 2.0, TOP - 8.0), Vec2::new(wide, 17.0), name, Act::Go(other));
        let tree = letters::width("Skills") as f32 + 16.0;
        button(out, Vec2::new(CARRIED.1 - wide - GAP - tree / 2.0, TOP - 8.0), Vec2::new(tree, 17.0), "Skills", Act::Go(Page::Skills));
    }
    detail(out, menu, seen, pointed, then.as_ref());
    keys(out, menu, seen, pointed, closes);
}

/// The hero, and what they have on around them.
fn worn(out: &mut Sheet<Act>, menu: &Menu, seen: &Seen, shown: &Arms) {
    let arms = seen.arms;
    // A little to the right: the staff is raised on the left.
    out.add(HERO_X + 5.0, HERO_Y - 3.0, 45.0, What::Hero(shown.gear, shown.outfit, HERO_TALL));
    let (left, right) = (WORN_BY.0 + CELL.x / 2.0, WORN_BY.1 - CELL.x / 2.0);
    let (high, low) = (TOP - CELL.y / 2.0, TOP - HERO_ZONE + CELL.y / 2.0);
    let at = Vec2::new(left, high);
    cell(out, at, CELL, arms.gear.rank, Act::Look);
    picture(out, at, What::Item(arms.gear, tall(&arms.gear)));
    number(out, at, CELL, &arms.gear.power.to_string());
    for (i, spot) in Spot::ALL.into_iter().enumerate() {
        let at = [Vec2::new(right, high), Vec2::new(left, low), Vec2::new(right, low)][i];
        match arms.outfit.at(spot) {
            Some(piece) => {
                cell(out, at, CELL, words::piece_rank(&piece), Act::Use(Own::Worn(spot)));
                if menu.held_up() != Some(Held::Own(Own::Worn(spot))) {
                    picture(out, at, What::Folded(piece, 26.0));
                    number(out, at, CELL, &words::much(piece.wear, piece.gain));
                }
            }
            None => {
                hollow(out, at, CELL);
                out.buttons.push((at, CELL, Act::Look));
                let shape = [Wear::SilkHat, Wear::SilkCloak, Wear::LeatherBoots][i];
                picture(out, at, What::Unworn(shape, 22.0));
                out.centred(at.x, at.y + 6.0 - CELL.y / 2.0, 1.0, Mat::SilkDim, ["Hat", "Cloak", "Boots"][i]);
            }
        }
    }
}

fn picture(out: &mut Sheet<Act>, at: Vec2, what: What) {
    out.add(at.x, at.y + PICTURE, BEFORE, what);
}

/// How high a weapon is drawn in a cell.
fn tall(gear: &Gear) -> f32 {
    if gear.kind == Weapon::Staff { 38.0 } else { 26.0 }
}

/// The sockets of the weapon, each on its key, then the seeds that can go in them.
fn seeds(out: &mut Sheet<Act>, menu: &Menu, seen: &Seen) {
    let arms = seen.arms;
    let (from, to) = WORN_BY;
    out.carve(from, FOUND_Y, Face::Head, Mat::Silk, if Seed::ALL.into_iter().any(|seed| arms.found.has(seed)) { "Seeds found" } else { "No seed yet" });
    let pitch = (to - from - 33.0) / (Seed::ALL.len() - 1) as f32;
    let up = menu.held_up();
    for (i, seed) in Seed::ALL.into_iter().enumerate() {
        let at = Vec2::new((from + 16.5 + i as f32 * pitch).floor() + 0.5, SEEDS_Y);
        let size = Vec2::new(33.0, SEED_TALL);
        if !arms.found.has(seed) {
            hollow(out, at, size);
            out.buttons.push((at, size, Act::Look));
            out.add(at.x, at.y + 1.0, 12.0, What::Shade(seed, 22.0));
            continue;
        }
        cell(out, at, size, Rank::Worn, Act::Seed(seed));
        if up != Some(Held::Seed(seed)) {
            // One that is in the weapon is only a memory here.
            out.add(at.x, at.y + 1.0, BEFORE, What::Kept(seed, if arms.socket_of(seed).is_some() { 17.0 } else { 23.0 }));
        }
    }
    out.carve(from, PLANTED_Y, Face::Head, Mat::Silk, format!("In your {}", words::kind(arms.weapon())));
    let slots = arms.gear.slots.clamp(1, SLOTS_LIMIT);
    let wide = ((to - from - GAP * (slots - 1) as f32) / slots as f32).floor();
    // A seed is on its way: these are the places it can go to.
    let waits = matches!(up, Some(Held::Seed(_))) || menu.picked.is_some();
    for i in 0..SLOTS_LIMIT {
        let size = Vec2::new(wide, SOCKET_TALL);
        let at = Vec2::new(from + wide / 2.0 + i.min(slots - 1) as f32 * (wide + GAP), SOCKETS_Y);
        if i >= slots {
            // The buttons keep their numbers.
            out.buttons.push((at, size, Act::Look));
            continue;
        }
        let seed = arms.in_socket(i);
        let (mat, shade) = if waits { (Mat::Gold, 0.24) } else if seed.is_some() { (Mat::LacquerLit, PLAIN) } else { (Mat::LacquerLit, HOLLOW) };
        out.add(at.x, at.y, 6.3, if waits || seed.is_some() { What::Cell(size, mat, shade) } else { What::Card(size, mat, shade) });
        out.buttons.push((at, size, Act::Socket(i)));
        if let Some(seed) = seed.filter(|seed| up != Some(Held::Seed(*seed))) {
            out.add(at.x, at.y + 1.0, BEFORE, What::Kept(seed, 22.0));
        }
    }
}

fn grid(out: &mut Sheet<Act>, menu: &Menu, seen: &Seen, shelf: &[Entry], tree: bool) {
    let arms = seen.arms;
    let (left, last) = CARRIED;
    out.carve(left, TOP - Face::Title.caps(), Face::Title, Mat::Silk, if tree { "Heart-tree" } else { "Bag" });
    let count = if tree {
        String::new()
    } else {
        let weapons = arms.bag.iter().filter(|gear| gear.kind == arms.weapon()).count();
        let full = !(arms.has_room(arms.weapon()) && arms.has_room_for_clothes());
        format!("{}{} of {}", if full { "Full, " } else { "" }, weapons + arms.folded.len(), arms.room())
    };
    out.text(left, FOOT_WORDS, 1.0, if count.starts_with("Full") { Mat::Warn } else { Mat::SilkDim }, count);
    let places = places(menu, arms, tree, shelf.len());
    let rows = places.div_ceil(COLUMNS);
    let step = CELL + CELL_GAP;
    let first = Vec2::new(left, GRID_TOP) + Vec2::new(CELL.x, -CELL.y) / 2.0;
    if rows > ROWS && !shelf.is_empty() {
        // How much of it is seen.
        let (x, high) = (last - 1.5, ROWS as f32 * step.y - CELL_GAP);
        let long = high * ROWS as f32 / rows as f32;
        let from = GRID_TOP - (high - long) * menu.row.min(rows - ROWS) as f32 / (rows - ROWS) as f32;
        out.add(x, GRID_TOP - high / 2.0, 6.3, What::Slab(Vec2::new(3.0, high), Mat::LacquerLit));
        out.add(x, from - long / 2.0, 6.6, What::Slab(Vec2::new(3.0, long), Mat::SilkDim));
    }
    // Nothing carried: two rows say that there is room, and words say what would fill it.
    let bare = shelf.is_empty();
    for i in 0..COLUMNS * ROWS {
        let at = first + Vec2::new((i % COLUMNS) as f32, -((i / COLUMNS) as f32)) * step;
        let place = i + menu.row * COLUMNS;
        let Some(&entry) = shelf.get(place) else {
            // A few empty places beside a short list, so that it reads as a bag.
            if i < 2 * COLUMNS && (bare || tree || menu.filter != Filter::All) || !bare && place < places {
                hollow(out, at, CELL);
            }
            // The buttons keep their numbers, and nothing is chosen that is not drawn.
            out.buttons.push((if place < places && !bare { at } else { first }, CELL, Act::Look));
            continue;
        };
        let (rank, own, what, much) = match entry {
            Entry::Own(own @ Own::Gear(which)) => (arms.bag[which].rank, own, What::Item(arms.bag[which], tall(&arms.bag[which])), arms.bag[which].power.to_string()),
            Entry::Own(own @ Own::Folded(which)) => {
                let piece = arms.folded[which];
                (words::piece_rank(&piece), own, What::Folded(piece, 26.0), words::much(piece.wear, piece.gain))
            }
            Entry::Own(Own::Worn(_)) | Entry::Seed(_) => continue,
        };
        cell(out, at, CELL, rank, Act::Use(own));
        if menu.held_up() == Some(Held::Own(own)) {
            continue;
        }
        picture(out, at, what);
        number(out, at, CELL, &much);
        // Not looked at yet.
        if menu.is_fresh(arms, own) {
            out.add(at.x - CELL.x / 2.0 + 6.0, at.y + CELL.y / 2.0 - 6.0, 8.0, What::Slab(Vec2::splat(4.0), Mat::Gold));
        }
    }
    if bare {
        out.text(left, GRID_TOP - 2.0 * step.y - 12.0, 1.0, Mat::SilkDim, "Empty");
    }
}

fn rank_word(rank: Rank) -> Mat {
    match rank {
        Rank::Rare => Mat::Gold,
        _ => Mat::SilkDim,
    }
}

/// One line for each thing that changes, in the colour of what is won or of what is lost. Says
/// where the next line would stand.
fn changes(out: &mut Sheet<Act>, arms: &Arms, then: &Arms, mut y: f32) -> f32 {
    let (left, last) = TOLD;
    for (better, line) in words::differences(arms, then) {
        y = out.wrapped(left, y, last - left, if better { Mat::Silk } else { Mat::Warn }, &line);
    }
    y
}

fn detail(out: &mut Sheet<Act>, menu: &Menu, seen: &Seen, pointed: Option<Entry>, then: Option<&Arms>) {
    let arms = seen.arms;
    let (left, last) = TOLD;
    match (menu.focus, pointed) {
        // A seed says too much to leave room for the numbers.
        (_, Some(Entry::Seed(seed))) => return about_seed(out, seen, seed),
        (_, Some(Entry::Own(Own::Gear(which)))) if which < arms.bag.len() => weapon(out, seen, &arms.bag[which], then),
        (_, Some(Entry::Own(Own::Folded(which)))) if which < arms.folded.len() => clothes(out, seen, &arms.folded[which], then),
        (i, _) if (SOCKETS..SHELF).contains(&i) => {
            let y = title(out, "Empty socket") - GROUP;
            out.wrapped(left, y, last - left, Mat::Silk, "Drag a seed here.");
            return;
        }
        (i, _) if (WORN..SEEDS).contains(&i) => {
            let spot = Spot::ALL[i - WORN];
            match arms.outfit.at(spot) {
                Some(piece) => clothes(out, seen, &piece, None),
                None => {
                    title(out, ["No hat", "No cloak", "No boots"][i - WORN]);
                }
            }
        }
        // The way out and the words have nothing to say: the weapon in hand does.
        _ => weapon(out, seen, &arms.gear, None),
    }
    table(out, seen, then);
}

/// From the name of a thing to what follows.
const GROUP: f32 = 12.0;
/// The place of the picture of a thing, beside its one large number.
const PORTRAIT: Vec2 = Vec2::new(44.0, 46.0);

/// The name of a thing, on as many lines as it takes. Says where the line under it would stand.
fn title(out: &mut Sheet<Act>, name: &str) -> f32 {
    let mut y = TOP - Face::Title.caps();
    for line in Face::Title.wrap(name, (TOLD.1 - TOLD.0) as i32) {
        out.carve(TOLD.0, y, Face::Title, Mat::Silk, line);
        y -= 21.0;
    }
    y + 21.0 - BETWEEN - CAPS
}

/// The name, what it is, its one large number and its picture. Says where what follows begins.
fn heading(out: &mut Sheet<Act>, name: &str, kind: (Mat, String), much: &str, beside: String, what: What) -> f32 {
    let left = TOLD.0;
    let y = title(out, name);
    out.text(left, y, 1.0, kind.0, kind.1);
    let low = y - 9.0 - Face::Number.caps();
    out.carve(left, low, Face::Number, Mat::Silk, much);
    out.text(left + Face::Number.width(much) as f32 + 8.0, low, 1.0, Mat::SilkDim, beside);
    out.add(TOLD.1 - PORTRAIT.x / 2.0, low + 21.0, 30.0, what);
    low - GROUP - CAPS
}

fn weapon(out: &mut Sheet<Act>, seen: &Seen, gear: &Gear, then: Option<&Arms>) {
    let arms = seen.arms;
    let (left, wide) = (TOLD.0, TOLD.1 - TOLD.0);
    let slots = if gear.slots == 1 { "1 seed".into() } else { format!("{} seeds", gear.slots) };
    let kind = (rank_word(gear.rank), format!("{} {}, holds {slots}", words::rank(gear.rank), words::kind(gear.kind)));
    let what = What::Gear(*gear, if gear.kind == Weapon::Staff { 50.0 } else { 34.0 });
    let mut y = heading(out, &words::gear(gear), kind, &gear.power.to_string(), "power".into(), what);
    let Some(then) = then else {
        // What sets it apart. Against another, it is told among the changes.
        if let Some(knack) = gear.knack {
            y = out.wrapped(left, y, wide, Mat::Silk, words::knack(knack));
        }
        if let Some(temper) = gear.temper {
            out.wrapped(left, y, wide, Mat::Silk, &words::temper(temper));
        }
        return;
    };
    changes(out, arms, then, y);
}

fn clothes(out: &mut Sheet<Act>, seen: &Seen, piece: &Piece, then: Option<&Arms>) {
    let arms = seen.arms;
    let (left, wide) = (TOLD.0, TOLD.1 - TOLD.0);
    let wear = piece.wear;
    let rank = words::piece_rank(piece);
    let most = wear.range().1;
    let beside = if Wear::NAMED.contains(&wear) { "one of its own".into() } else if piece.gain == most { "the best".into() } else { format!("of {}", words::much(wear, most)) };
    let mut y = heading(out, words::wear(wear), (rank_word(rank), words::rank(rank).into()), &words::much(wear, piece.gain), beside, What::Wear(*piece, 34.0));
    let [gives, costs] = words::trade(piece);
    // In place of another kind of piece, the changes below already say what it gives.
    let other = then.is_some() && arms.outfit.at(wear.spot()).is_none_or(|worn| worn.wear != wear);
    if !other {
        y = out.wrapped(left, y, wide, Mat::Silk, &gives);
    }
    if let Some(charm) = piece.charm {
        y = out.wrapped(left, y, wide, Mat::Gold, &words::charm(charm));
    }
    let Some(then) = then else {
        out.wrapped(left, y, wide, Mat::SilkDim, &format!("But {}", words::lower(&costs)));
        return;
    };
    changes(out, arms, then, y);
}

fn about_seed(out: &mut Sheet<Act>, seen: &Seen, seed: Seed) {
    let arms = seen.arms;
    let (left, wide) = (TOLD.0, TOLD.1 - TOLD.0);
    let picture = Vec2::new(TOLD.1 - 19.0, TOP - 19.0);
    if !arms.found.has(seed) {
        let y = title(out, "Unknown seed") - GROUP;
        out.wrapped(left, y, wide, Mat::SilkDim, words::clue(seed));
        return;
    }
    out.add(picture.x, picture.y, 30.0, What::Seed(seed, 36.0));
    let y = title(out, words::seed(seed));
    // Only what is true now: with another weapon in hand, the board says something else.
    let mut part = |y: f32, head: String, says: &str| {
        out.text(left, y, 1.0, Mat::SilkDim, head);
        out.wrapped(left, y - LINE, wide, Mat::Silk, says) - BETWEEN
    };
    let mut y = part(y - LINE - GROUP, format!("Its spell, {}", words::costs(Spell::of(seed), 0)), words::spell(Spell::of(seed), arms.weapon()));
    y = part(y, format!("While in your {}", words::kind(arms.weapon())), words::effect(seed, arms.weapon()));
    if arms.seeds.trees(seed) > 0 {
        part(y, format!("Grows in {}", words::trees(arms.seeds.trees(seed))), &words::deeper(seed, arms.seeds.trees(seed)));
    }
}

/// A number of the hero as it is written, with a tenth only when there is one.
fn written(value: f32) -> String {
    if (value - value.round()).abs() < 0.05 { format!("{value:.0}") } else { format!("{value:.1}") }
}

/// The hero's numbers now, and as they would be with what is pointed at, at the foot of the pane.
/// Against another thing, those that stay the same are left out.
fn table(out: &mut Sheet<Act>, seen: &Seen, then: Option<&Arms>) {
    let (health, stamina) = (seen.vitals.health_most, seen.vitals.stamina_most);
    let now = numbers(seen.arms, health, stamina);
    let new = then.map(|then| numbers(then, health, stamina));
    let (left, new_x) = TOLD;
    let old_x = new_x - 48.0;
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
    let say = |value: f32, share: bool| if share { format!("{value:.0}%") } else { written(value) };
    let mut y = FOOT;
    for (i, (name, old, new, less, share)) in rows.into_iter().enumerate().rev() {
        let old_says = say(old, share);
        let Some(new) = new else {
            out.text(left, y, 1.0, Mat::SilkDim, name);
            right(out, new_x, y, Mat::Silk, old_says);
            y += LINE;
            continue;
        };
        let new_says = say(new, share);
        let changed = new_says != old_says;
        if !changed && i > 1 {
            continue;
        }
        let better = (new > old) != less;
        out.text(left, y, 1.0, if changed { Mat::Silk } else { Mat::SilkDim }, name);
        right(out, old_x, y, Mat::SilkDim, old_says);
        right(out, new_x, y, if !changed { Mat::SilkDim } else if better { Mat::Sprout } else { Mat::Warn }, new_says);
        y += LINE;
    }
    if new.is_some() {
        right(out, old_x, y, Mat::SilkDim, "Now");
        right(out, new_x, y, Mat::SilkDim, "With it");
    } else {
        out.text(left, y, 1.0, Mat::SilkDim, "You");
    }
}

/// What the mouse and the keys do about what is pointed at, from the left end of the line.
fn keys(out: &mut Sheet<Act>, menu: &Menu, seen: &Seen, pointed: Option<Entry>, end: f32) {
    let arms = seen.arms;
    let act = out.buttons.get(menu.focus).map(|(.., act)| *act);
    let mut says: Vec<(String, String)> = Vec::new();
    let mut say = |key: &str, does: &str| says.push((key.into(), does.into()));
    match (menu.held_up(), act) {
        (Some(held), act) => {
            let does = match (held, act) {
                (Held::Seed(_), Some(Act::Socket(_))) => "put it in".to_string(),
                (Held::Seed(seed), _) if menu.outside && arms.seeds.has(seed) => "take it out".into(),
                (Held::Own(own), _) if menu.outside && arms.may_toss(own) => "drop it here".into(),
                (Held::Own(Own::Gear(_)), _) if menu.on_hero => "take it".into(),
                (Held::Own(Own::Folded(_)), _) if menu.on_hero => "put it on".into(),
                _ => "put it back".into(),
            };
            say("Let go", &does);
        }
        _ if menu.picked.is_some() => {
            say("Click", "choose its place");
            say("Escape", "never mind");
        }
        (None, Some(Act::Use(_) | Act::Seed(_) | Act::Socket(_))) if !seen.may_take => says.push((String::new(), "Not in the middle of a fight.".into())),
        (None, Some(Act::Use(own))) => {
            say("Click", match own {
                Own::Gear(_) => "take it",
                Own::Folded(which) if arms.folded.get(which).is_some_and(|piece| words::it(piece.wear) != "it") => "put them on",
                Own::Folded(_) => "put it on",
                Own::Worn(_) => "take it off",
            });
            if arms.may_toss(own) {
                say("X", "drop it");
            }
        }
        (None, Some(Act::Socket(_))) if matches!(pointed, Some(Entry::Seed(_))) => {
            say("Click", "take it out");
        }
        (None, Some(Act::Seed(_))) => {
            say("Click", "put it in your weapon");
        }
        _ => {}
    }
    let mut x = MARGIN - WIDE / 2.0;
    for (key, does) in &says {
        let long = (letters::width(key) + if key.is_empty() { 0 } else { 5 }) as f32;
        if x + long + letters::width(does) as f32 > end - GROUP {
            break;
        }
        out.text(x, LINE_Y - 3.0, 1.0, Mat::Gold, key.as_str());
        out.text(x + long, LINE_Y - 3.0, 1.0, if key.is_empty() { Mat::Warn } else { Mat::SilkDim }, does.as_str());
        x += long + letters::width(does) as f32 + 18.0;
    }
}

/// Buttons of the bag, in their order: the way out, the weapon in hand, what is worn, the seeds,
/// the places for them, then everything that is carried.
pub(super) const HAND: usize = 1;
pub(super) const WORN: usize = HAND + 1;
pub(super) const SEEDS: usize = WORN + Spot::ALL.len();
pub(super) const SOCKETS: usize = SEEDS + Seed::ALL.len();
pub(super) const SHELF: usize = SOCKETS + SLOTS_LIMIT;
pub(super) const COLUMNS: usize = 6;
/// Rows of the bag that are seen at once.
pub(super) const ROWS: usize = 4;


/// The mouse in the bag, and the keys that act on what is pointed at. A thing is chosen when the
/// button is let go over it, because until then it could be dragged: onto a key, onto the hero, or
/// out of the bag. `left` says whether the button went down, is down, or came up.
pub(super) fn handle(me: Player, menu: &mut Menu, heroes: &mut Heroes, keys: &ButtonInput<KeyCode>, left: (bool, bool, bool), (over, under): (Option<Vec2>, Option<usize>)) -> Option<Act> {
    let Some(arms) = heroes.iter().find(|(player, ..)| **player == me).map(|(_, _, arms, _)| arms.clone()) else { return None };
    let of = |act: Option<Act>, arms: &Arms| match act? {
        Act::Use(own) => Some(Held::Own(own)),
        Act::Seed(seed) => Some(Held::Seed(seed)),
        Act::Socket(socket) => arms.in_socket(socket).map(Held::Seed),
        _ => None,
    };
    let act = |menu: &Menu, which: Option<usize>| menu.buttons.get(which?).map(|(.., act)| *act);
    let mut chosen = None;
    if left.0 {
        menu.pressing = under;
        menu.focus = under.unwrap_or(menu.focus);
        // A click beside what a seed could go to forgets it.
        if !matches!(act(menu, under), Some(Act::Socket(_) | Act::Seed(_))) {
            menu.picked = None;
        }
        let what = of(act(menu, under), &arms).filter(|_| menu.may_change() && menu.picked.is_none());
        menu.grip = what.zip(over).map(|(what, over)| Grip { what, from: over, at: over, up: false, posed: false });
    }
    if let (Some(grip), Some(over)) = (&mut menu.grip, over) {
        grip.at = over;
        grip.up |= over.distance(grip.from) > PULLS;
        (menu.outside, menu.on_hero) = (outside(over), on_hero(over));
    }
    if left.2 {
        let pressing = menu.pressing.take();
        match menu.grip.take().filter(|grip| grip.up) {
            None if pressing.is_some() && pressing == under => chosen = act(menu, under),
            None => {}
            Some(grip) => {
                let mut asked = (None, None, None, None);
                match (grip.what, act(menu, under)) {
                    (Held::Seed(seed), Some(Act::Socket(socket))) if arms.in_socket(socket) != Some(seed) => (asked.0, asked.1) = (Some(seed), Some(socket as u8)),
                    (Held::Seed(seed), _) if menu.outside && arms.seeds.has(seed) => asked.0 = Some(seed),
                    (Held::Own(own), _) if menu.outside && arms.may_toss(own) => asked.2 = Some(own),
                    (Held::Own(own @ (Own::Gear(_) | Own::Folded(_))), _) if menu.on_hero => asked.3 = Some(own),
                    // A piece the hero wears comes off over what is carried.
                    (Held::Own(own @ Own::Worn(_)), Some(Act::Use(Own::Gear(_) | Own::Folded(_)))) => asked.3 = Some(own),
                    _ => {}
                }
                if asked != (None, None, None, None) {
                    wish(me, heroes, |intent, _| (intent.plant, intent.socket, intent.toss, intent.hold) = asked);
                }
            }
        }
    }
    if !left.1 && !menu.grip.is_some_and(|grip| grip.posed) {
        (menu.grip, menu.pressing) = (None, None);
    }
    let focused = act(menu, Some(menu.focus));
    if keys.just_pressed(KeyCode::KeyX)
        && let Some(Act::Use(own)) = focused
    {
        wish(me, heroes, |intent, _| intent.toss = Some(own));
    }
    chosen
}

/// Keeps what is known of the things in the bag up to date: how many rows they make, and which
/// of them are new.
fn ready(menu: &mut Menu, arms: &Arms, tree: bool) {
    // Nothing is new that was dropped or taken.
    if menu.fresh.iter().any(|gear| !arms.bag.contains(gear)) || menu.fresh_clothes.iter().any(|piece| !arms.folded.contains(piece)) {
        menu.fresh.retain(|gear| arms.bag.contains(gear));
        menu.fresh_clothes.retain(|piece| arms.folded.contains(piece));
    }
    let seeks = std::mem::take(&mut menu.seeks);
    if seeks {
        menu.came = (menu.fresh.clone(), menu.fresh_clothes.clone());
    }
    let shelf = shelf(menu, arms, tree);
    let rows = places(menu, arms, tree, shelf.len()).div_ceil(COLUMNS);
    if menu.rows != rows {
        menu.rows = rows;
        menu.scroll(0);
    }
    let fresh = |entry: &Entry| matches!(entry, Entry::Own(own) if menu.is_fresh(arms, *own));
    if seeks && let Some(first) = shelf.iter().position(fresh) {
        menu.row = (first / COLUMNS).saturating_sub(ROWS - 1);
        menu.focus = SHELF + first - menu.row * COLUMNS;
    }
    if let Some(Entry::Own(own)) = menu.held().and_then(|i| shelf.get(i).copied())
        && menu.is_fresh(arms, own)
    {
        match own {
            Own::Gear(which) => menu.fresh.retain(|gear| *gear != arms.bag[which]),
            Own::Folded(which) => menu.fresh_clothes.retain(|piece| *piece != arms.folded[which]),
            Own::Worn(_) => {}
        }
    }
}

/// What only the bag asks of the menu.
impl Menu {
    /// Takes hold of something, as if it was dragged there. For `--capture`.
    pub fn drag(&mut self, what: Held, at: Vec2) {
        self.grip = Some(Grip { what, from: at, at, up: true, posed: true });
        (self.outside, self.on_hero) = (outside(at), on_hero(at));
    }

    /// The place in the bag that is chosen, rows out of view included.
    pub(super) fn held(&self) -> Option<usize> {
        self.focus.checked_sub(SHELF).filter(|i| *i < COLUMNS * ROWS).map(|i| i + self.row * COLUMNS)
    }

    /// Up or down the bag.
    pub(super) fn scroll(&mut self, way: isize) {
        self.row = self.row.saturating_add_signed(way).min(self.rows.saturating_sub(ROWS));
    }

    pub(super) fn came(&self, arms: &Arms, own: Own) -> bool {
        match own {
            Own::Gear(which) => arms.bag.get(which).is_some_and(|gear| self.came.0.contains(gear)),
            Own::Folded(which) => arms.folded.get(which).is_some_and(|piece| self.came.1.contains(piece)),
            Own::Worn(_) => false,
        }
    }

    pub(super) fn is_fresh(&self, arms: &Arms, own: Own) -> bool {
        match own {
            Own::Gear(which) => arms.bag.get(which).is_some_and(|gear| self.fresh.contains(gear)),
            Own::Folded(which) => arms.folded.get(which).is_some_and(|piece| self.fresh_clothes.contains(piece)),
            Own::Worn(_) => false,
        }
    }
}

/// The wheel goes up and down what is carried.
fn wheel(menu: &mut Menu, hands: &Hands, _: &mut Option<Act>) {
    if hands.wheel.delta.y != 0.0 {
        menu.scroll(if hands.wheel.delta.y > 0.0 { -1 } else { 1 });
    }
}

fn mouse(menu: &mut Menu, hands: &mut Hands, pointer: &Pointer, chosen: &mut Option<Act>, _: &mut f32) {
    let (left, over, under) = (pointer.left, pointer.over, pointer.under);
    *chosen = chosen.or(handle(hands.me.0, menu, &mut hands.heroes, &hands.keys, left, (over, under)));
    // Dragged around the hero of the bag, they turn.
    if left.1
        && menu.pressing.is_none()
        && under.is_none()
        && over.is_some_and(|over| ((over - DRAGS.0).abs() * 2.0).cmplt(DRAGS.1).all())
        && let Some(motion) = &hands.motion
    {
        menu.spin += motion.delta.x * 0.012;
    }
}

fn act(act: Act, _: f32, menu: &mut Menu, hands: &mut Hands) {
    match act {
        // Clicked again, a thing goes back: the bag stays open to try them on.
        Act::Use(own) if menu.may_change() => hands.wish(|intent, _| intent.hold = Some(own)),
        Act::Seed(seed) if menu.may_change() => {
            let mut waits = false;
            let was = menu.picked;
            hands.wish(|intent, arms| {
                let free = arms.socket_of(seed).is_none() && arms.planted().count() < arms.gear.slots as usize;
                // With a free place, or a single one, there is nothing to ask.
                if free || arms.gear.slots <= 1 {
                    (intent.plant, intent.socket) = (Some(seed), arms.socket_of(seed).is_none().then_some(0).filter(|_| !free));
                } else {
                    waits = was != Some(seed);
                }
            });
            menu.picked = waits.then_some(seed);
        }
        Act::Socket(socket) if menu.may_change() => {
            let picked = menu.picked.take();
            hands.wish(|intent, arms| match picked {
                Some(seed) => (intent.plant, intent.socket) = (Some(seed), Some(socket as u8)),
                // What is in it comes out.
                None => intent.plant = arms.in_socket(socket),
            });
        }
        Act::Filter(filter) => (menu.filter, menu.row) = (filter, 0),
        Act::Sort(sort) => (menu.sort, menu.row) = (sort, 0),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;
    use super::super::fixture::Fixture;
    use bevy::ecs::system::RunSystemOnce;

    /// Presses, pulls and lets go, as a hand would.
    #[test]
    fn the_mouse_drags_and_clicks() {
        let fixture = Fixture::new();
        let mut app = App::new();
        app.insert_resource(crate::Me(Player(0)));
        app.init_resource::<Settings>().init_resource::<ButtonInput<KeyCode>>();
        let mut arms = Arms::hero();
        for seed in [Seed::Frost, Seed::Ember] {
            if !arms.found.has(seed) {
                arms.found.toggle(seed);
            }
        }
        arms.gear.slots = 2;
        arms.place(Seed::Frost, 0);
        arms.bag.insert(0, Gear { power: 15, ..Gear::worn(Weapon::Staff) });
        let sheet = sheet(&Menu { page: Some(Page::Bag), ..default() }, Page::Bag, &fixture.seen(&arms, false, true));
        app.world_mut().spawn((Player(0), Intent::default(), arms));
        app.insert_resource(Menu { page: Some(Page::Bag), settled: true, buttons: sheet.buttons.clone(), ..default() });
        // Goes down at one place, up at another. Says what was chosen and what was wished for.
        let mut pull = |from: Vec2, to: Vec2, key: Option<KeyCode>| {
            let chosen = std::sync::Arc::new(std::sync::Mutex::new(None));
            let says = chosen.clone();
            app.world_mut().run_system_once(move |mut menu: ResMut<Menu>, mut heroes: Heroes| {
                heroes.iter_mut().for_each(|(_, mut intent, ..)| *intent = Intent::default());
                let none = ButtonInput::default();
                let mut keys = ButtonInput::default();
                key.into_iter().for_each(|key| keys.press(key));
                let under = |menu: &Menu, over: Vec2| menu.buttons.iter().position(|(at, size, _)| ((over - *at).abs() * 2.0).cmplt(*size).all());
                let mut act = None;
                for (at, left, keys) in [(from, (true, true, false), &none), (to, (false, true, false), &none), (to, (false, false, true), &keys)] {
                    let under = under(&menu, at);
                    menu.focus = under.unwrap_or(menu.focus);
                    act = act.or(handle(Player(0), &mut menu, &mut heroes, keys, left, (Some(at), under)));
                }
                *says.lock().unwrap() = act;
            }).unwrap();
            let intent = app.world_mut().query::<&Intent>().single(app.world()).unwrap().clone();
            let act = *chosen.lock().unwrap();
            (act, intent.plant, intent.socket, intent.toss, intent.hold)
        };
        let at = |button: usize| sheet.buttons[button].0;
        let ember = SEEDS + Seed::Ember as usize;
        let hero = bag::DRAGS.0;
        let nothing = (None, None, None, None, None);
        assert_eq!(pull(at(SHELF), at(SHELF), None), (Some(Act::Use(Own::Gear(0))), None, None, None, None), "a click");
        assert_eq!(pull(at(SHELF), at(SHELF + 1), None), nothing, "let go over another cell");
        assert_eq!(pull(at(SHELF), hero, None).4, Some(Own::Gear(0)), "onto the hero");
        assert_eq!(pull(at(SHELF), Vec2::new(-400.0, 0.0), None).3, Some(Own::Gear(0)), "out of the bag");
        assert_eq!(pull(at(ember), at(SOCKETS + 1), None), (None, Some(Seed::Ember), Some(1), None, None), "onto a key");
        assert_eq!(pull(at(SOCKETS), at(SOCKETS + 1), None), (None, Some(Seed::Frost), Some(1), None, None), "from key to key");
        assert_eq!(pull(at(SOCKETS), Vec2::new(400.0, 0.0), None), (None, Some(Seed::Frost), None, None, None), "out of the weapon");
        assert_eq!(pull(at(ember), Vec2::new(400.0, 0.0), None), nothing, "one that is not in it");
        assert_eq!(pull(at(HAND), Vec2::new(400.0, 0.0), None).3, None, "never without a weapon");
    }
}
