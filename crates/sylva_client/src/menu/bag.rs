//! The bag, over the whole view, in three panes: what is carried, the hero who wears it, and the
//! thing pointed at beside what they have, with what would change. A line of keys runs under them.
//! The heart-tree shows what it keeps in the same way.

use super::{Act, COLUMNS, Menu, Page, ROWS, SEEDS, SHELF, Seen, WORN, button};
use crate::{
    board::{Sheet, What},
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

/// How wide and high the three panes and the line under them are, in points.
pub const WIDE: f32 = 568.0;
pub const TALL: f32 = 348.0;
/// Middle and size of the panes, and of the line.
const PANES: [(f32, f32); 3] = [(-190.0, 188.0), (0.0, 184.0), (190.0, 188.0)];
const PANE_Y: f32 = 12.0;
const PANE_TALL: f32 = 324.0;
const LINE_Y: f32 = -163.0;

/// The grid of what is carried: its first cell, a cell, and from one to the next.
const GRID: Vec2 = Vec2::new(-256.0, 84.0);
const CELL: Vec2 = Vec2::new(42.0, 48.0);
const STEP: Vec2 = Vec2::new(44.0, 50.0);
/// Where the hero stands, how high they are, and the places around for what they wear.
const HERO: Vec2 = Vec2::new(0.0, 68.0);
const HERO_TALL: f32 = 144.0;
const SLOT: Vec2 = Vec2::new(40.0, 48.0);
const SLOTS: [Vec2; 4] = [Vec2::new(-71.0, 140.0), Vec2::new(71.0, 140.0), Vec2::new(-71.0, 14.0), Vec2::new(71.0, 14.0)];
/// Over this much around the hero, dragging turns them.
pub const DRAGS: (Vec2, Vec2) = (Vec2::new(0.0, 74.0), Vec2::new(96.0, 164.0));
/// Left edge of the right pane's text, how wide it is, and where the numbers of the hero start.
const RIGHT: f32 = 104.0;
const TEXT: f32 = 172.0;
pub const TABLE: f32 = -45.0;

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
    for (x, wide) in PANES {
        out.add(x, PANE_Y, 0.0, What::Wood(Vec2::new(wide, PANE_TALL)));
    }
    out.add(0.0, LINE_Y, 0.0, What::Wood(Vec2::new(WIDE, 18.0)));

    let arms = seen.arms;
    let shelf = shelf(menu, arms, tree);
    let pointed = pointed(menu, &shelf);
    let then = match pointed {
        Some(Entry::Own(own)) => tried(arms, own),
        _ => None,
    };

    button(out, Vec2::new(262.0, 160.0), Vec2::new(36.0, 14.0), "Close", Act::Close);
    worn(out, seen, then.as_ref().unwrap_or(arms));
    seeds(out, seen);
    grid(out, menu, seen, &shelf, tree);
    if !tree {
        let mut x = -276.0;
        for (filter, label) in FILTERS {
            x = tab(out, x, 137.0, label, menu.filter == filter, Act::Filter(filter));
        }
    }
    out.text(-276.0, 118.0, 1.0, Mat::SilkDim, "Sort");
    let mut x = -250.0;
    for (sort, label) in SORTS {
        x = tab(out, x, 122.0, label, menu.sort == sort, Act::Sort(sort));
    }
    if seen.at_root {
        let (name, other) = if tree { ("Bag", Page::Bag) } else { ("Heart-tree", Page::Tree) };
        button(out, Vec2::new(206.0, 160.0), Vec2::new(68.0, 14.0), name, Act::Go(other));
    }
    detail(out, menu, seen, pointed, then.as_ref());
    keys(out, menu, seen, pointed, tree);
}

/// A word that is chosen among others, underlined when it is. Says where the next one starts.
fn tab(out: &mut Sheet<Act>, x: f32, y: f32, label: &str, on: bool, act: Act) -> f32 {
    let wide = letters::width(label) as f32 + 8.0;
    let middle = x + wide / 2.0;
    out.text(x + 4.0, y - 3.5, 1.0, if on { Mat::Silk } else { Mat::SilkDim }, label);
    if on {
        out.add(middle, y - 7.0, 7.8, What::Slab(Vec2::new(wide - 8.0, 1.0), Mat::Gold));
    }
    out.buttons.push((Vec2::new(middle, y), Vec2::new(wide, 15.0), act));
    x + wide + 2.0
}

/// The hero, and what they have on around them.
fn worn(out: &mut Sheet<Act>, seen: &Seen, shown: &Arms) {
    let arms = seen.arms;
    // A little to the right: the staff is raised on the left.
    out.add(HERO.x + 9.0, HERO.y, 45.0, What::Hero(shown.gear, shown.outfit, HERO_TALL));
    out.add(HERO.x, -11.0, 7.0, What::Slab(Vec2::new(64.0, 1.0), Mat::Malachite));
    if shown.gear != arms.gear || shown.outfit != arms.outfit {
        out.centred(0.0, 160.0, 1.0, Mat::Gold, "Tried on");
    }

    let at = SLOTS[0];
    cell(out, at, SLOT, arms.gear.rank, Act::Look);
    out.add(at.x, at.y + 3.0, 11.0, What::Item(arms.gear, if arms.weapon() == Weapon::Staff { 46.0 } else { 30.0 }));
    number(out, at, SLOT, &arms.gear.power.to_string());
    for (i, spot) in Spot::ALL.into_iter().enumerate() {
        let at = SLOTS[i + 1];
        match arms.outfit.at(spot) {
            Some(piece) => {
                cell(out, at, SLOT, words::piece_rank(&piece), Act::Use(Own::Worn(spot)));
                out.add(at.x, at.y + 5.0, 11.0, What::Folded(piece, 30.0));
                number(out, at, SLOT, &words::much(piece.wear, piece.gain));
            }
            None => {
                cell(out, at, SLOT, Rank::Worn, Act::Look);
                let shape = [Wear::SilkHat, Wear::SilkCloak, Wear::LeatherBoots][i];
                out.add(at.x, at.y + 5.0, 11.0, What::Unworn(shape, 28.0));
                out.centred(at.x, at.y - 19.0, 1.0, Mat::SilkDim, ["Hat", "Cloak", "Boots"][i]);
            }
        }
    }
}

/// The sockets of the weapon with the spell each gives, then the seeds that can go in them.
fn seeds(out: &mut Sheet<Act>, seen: &Seen) {
    let arms = seen.arms;
    let planted: Vec<Seed> = arms.planted().collect();
    out.text(-83.0, -25.0, 1.0, Mat::Silk, format!("Seeds in your {}", words::kind(arms.weapon())));
    right(out, 84.0, -25.0, Mat::SilkDim, format!("{} of {}", planted.len(), arms.gear.slots));
    for i in 0..arms.gear.slots {
        let y = -41.0 - i as f32 * 17.0;
        let seed = planted.get(i).copied();
        out.add(-77.0, y, 6.3, What::Card(Vec2::splat(14.0), Mat::LacquerLit, if seed.is_some() { Mat::Gold } else { Mat::LacquerMarked }));
        let Some(seed) = seed else {
            out.text(-64.0, y - 3.5, 1.0, Mat::SilkDim, "Empty socket");
            continue;
        };
        out.add(-77.0, y, 11.0, What::Kept(seed, 11.0));
        out.text(-64.0, y - 3.5, 1.0, Mat::Gold, seen.labels.short(seen.settings.key(Do::SPELLS[i.min(2)])));
        out.text(-48.0, y - 3.5, 1.0, Mat::Silk, words::spell_short(seed, arms.weapon()));
        right(out, 84.0, y - 3.5, Mat::SilkDim, words::costs(seed));
    }
    for (i, seed) in Seed::ALL.into_iter().enumerate() {
        seed_cell(out, seen, seed, Vec2::new((i as f32 - 2.0) * 35.0, -108.0), Vec2::new(32.0, 34.0), 22.0);
    }
    let found = Seed::ALL.into_iter().any(|seed| arms.found.has(seed));
    out.centred(0.0, -140.0, 1.0, Mat::SilkDim, if found { "Seeds you have found" } else { "No seed found yet" });
}

fn grid(out: &mut Sheet<Act>, menu: &Menu, seen: &Seen, shelf: &[Entry], tree: bool) {
    let arms = seen.arms;
    if tree {
        out.text(-276.0, 153.0, 1.0, Mat::Silk, "Kept by the heart-tree");
    } else {
        out.text(-276.0, 151.0, 2.0, Mat::Silk, "Bag");
        let weapons = arms.bag.iter().filter(|gear| gear.kind == arms.weapon()).count();
        let full = !(arms.has_room(arms.weapon()) && arms.has_room_for_clothes());
        let count = format!("{}{} of {}", if full { "Full, " } else { "" }, weapons + arms.folded.len(), arms.room());
        right(out, -102.0, 154.0, if full { Mat::Warn } else { Mat::SilkDim }, count);
    }
    let places = places(menu, arms, tree, shelf.len());
    let rows = places.div_ceil(COLUMNS);
    if rows > ROWS && !shelf.is_empty() {
        // How much of it is seen.
        let (x, high, top) = (-99.0, STEP.y * ROWS as f32 - 2.0, GRID.y + CELL.y / 2.0);
        let long = high * ROWS as f32 / rows as f32;
        let from = top - (high - long) * menu.row.min(rows - ROWS) as f32 / (rows - ROWS) as f32;
        out.add(x, top - high / 2.0, 6.3, What::Slab(Vec2::new(2.0, high), Mat::LacquerLit));
        out.add(x, from - long / 2.0, 6.6, What::Slab(Vec2::new(2.0, long), Mat::Malachite));
    }
    // Nothing carried: two rows say that there is room, and words say what would fill it.
    let bare = shelf.is_empty();
    for i in 0..COLUMNS * ROWS {
        let at = GRID + Vec2::new((i % COLUMNS) as f32, -((i / COLUMNS) as f32)) * STEP;
        let place = i + menu.row * COLUMNS;
        let Some(&entry) = shelf.get(place) else {
            // A few empty places beside a short list, so that it reads as a bag.
            if i < 2 * COLUMNS && (bare || tree || menu.filter != Filter::All) || !bare && place < places {
                hollow(out, at, CELL);
            }
            // The buttons keep their numbers, and nothing is chosen that is not drawn.
            out.buttons.push((if place < places && !bare { at } else { GRID }, CELL, Act::Look));
            continue;
        };
        match entry {
            Entry::Seed(seed) => seed_cell(out, seen, seed, at, CELL, 30.0),
            Entry::Own(own @ Own::Gear(which)) => {
                let gear = arms.bag[which];
                cell(out, at, CELL, gear.rank, Act::Use(own));
                out.add(at.x, at.y + 4.0, 11.0, What::Item(gear, if gear.kind == Weapon::Staff { 50.0 } else { 32.0 }));
                number(out, at, CELL, &gear.power.to_string());
                new(out, menu, arms, own, at);
            }
            Entry::Own(own @ Own::Folded(which)) => {
                let piece = arms.folded[which];
                cell(out, at, CELL, words::piece_rank(&piece), Act::Use(own));
                out.add(at.x, at.y + 4.0, 11.0, What::Folded(piece, 32.0));
                number(out, at, CELL, &words::much(piece.wear, piece.gain));
                new(out, menu, arms, own, at);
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
        out.wrapped(-276.0, -36.0, 170.0, Mat::SilkDim, says);
    }
}

fn new(out: &mut Sheet<Act>, menu: &Menu, arms: &Arms, own: Own, at: Vec2) {
    if menu.is_fresh(arms, own) {
        out.add(at.x - CELL.x / 2.0 + 3.0, at.y + CELL.y / 2.0 - 10.0, 15.0, What::Text("New".into(), 1.0, Mat::Gold));
    }
}

fn rank_word(rank: Rank) -> Mat {
    match rank {
        Rank::Worn => Mat::SilkDim,
        Rank::Fine => Mat::Azure,
        Rank::Rare => Mat::Gold,
    }
}

/// One line for each thing that changes, with an arrow that says whether it is for the better.
/// Says where the next line would stand.
fn changes(out: &mut Sheet<Act>, arms: &Arms, then: &Arms, mut y: f32) -> f32 {
    let lines = words::differences(arms, then);
    if lines.is_empty() {
        return out.wrapped(RIGHT, y, TEXT, Mat::SilkDim, "Nothing would change.");
    }
    for (better, line) in lines {
        out.text(RIGHT, y, 1.0, if better { Mat::Sprout } else { Mat::Flame }, if better { "↑" } else { "↓" });
        y = out.wrapped(RIGHT + 10.0, y, TEXT - 10.0, Mat::Silk, &line);
    }
    y
}

fn detail(out: &mut Sheet<Act>, menu: &Menu, seen: &Seen, pointed: Option<Entry>, then: Option<&Arms>) {
    let arms = seen.arms;
    match (menu.focus, pointed) {
        // A seed that was found says too much to leave room for the numbers.
        (_, Some(Entry::Seed(seed))) if seen.arms.found.has(seed) => return about_seed(out, seen, seed),
        (_, Some(Entry::Seed(seed))) => about_seed(out, seen, seed),
        (_, Some(Entry::Own(Own::Gear(which)))) if which < arms.bag.len() => weapon(out, seen, &arms.bag[which], then),
        (_, Some(Entry::Own(Own::Folded(which)))) if which < arms.folded.len() => clothes(out, seen, &arms.folded[which], then),
        (i, _) if (WORN..SEEDS).contains(&i) => {
            let spot = Spot::ALL[i - WORN];
            match arms.outfit.at(spot) {
                Some(piece) => clothes(out, seen, &piece, None),
                None => {
                    out.text(RIGHT, 138.0, 1.5, Mat::Silk, ["No hat", "No cloak", "No boots"][i - WORN]);
                    let y = out.wrapped(RIGHT, 116.0, TEXT, Mat::Silk, "Enemies and chests leave clothes. Each piece gives you something, and costs you something.") - 6.0;
                    out.wrapped(RIGHT, y, TEXT, Mat::SilkDim, "Wear what you want with any weapon, and mix the pieces.");
                }
            }
        }
        // The way out and the tabs have nothing to say: the weapon in hand does.
        _ => weapon(out, seen, &arms.gear, None),
    }
    table(out, seen, then);
}

fn weapon(out: &mut Sheet<Act>, seen: &Seen, gear: &Gear, then: Option<&Arms>) {
    let arms = seen.arms;
    out.add(254.0, 116.0, 18.0, What::Gear(*gear, if gear.kind == Weapon::Staff { 56.0 } else { 36.0 }));
    out.text(RIGHT, 138.0, 1.5, Mat::Silk, words::gear(gear));
    out.text(RIGHT, 124.0, 1.0, rank_word(gear.rank), format!("{} {}", words::rank(gear.rank), words::kind(gear.kind)));
    let power = gear.power.to_string();
    out.text(RIGHT, 102.0, 2.0, Mat::Silk, power.as_str());
    let beside = RIGHT + letters::width(&power) as f32 * 2.0 + 6.0;
    out.text(beside, 104.0, 1.0, Mat::SilkDim, format!("power, {}", if gear.slots == 1 { "1 seed".into() } else { format!("{} seeds", gear.slots) }));
    let mut y = 86.0;
    let Some(then) = then else {
        // What sets it apart. Against another, it is told among the changes.
        if let Some(knack) = gear.knack {
            y = out.wrapped(RIGHT, y, TEXT, Mat::Silk, words::knack(knack)) - 3.0;
        }
        if let Some(temper) = gear.temper {
            y = out.wrapped(RIGHT, y, TEXT, Mat::Silk, &words::temper(temper)) - 3.0;
        }
        if *gear == arms.gear {
            out.text(RIGHT, y - 3.0, 1.0, Mat::SilkDim, "In your hands");
        }
        return;
    };
    out.add(RIGHT + TEXT / 2.0, y + 7.0, 7.0, What::Slab(Vec2::new(TEXT, 1.0), Mat::LacquerMarked));
    y = changes(out, arms, then, y - 6.0) - 3.0;
    let planted: Vec<String> = then.planted().enumerate().map(|(i, seed)| format!("{} {}", seen.labels.short(seen.settings.key(Do::SPELLS[i.min(2)])), words::spell_short(seed, then.weapon()).to_lowercase())).collect();
    if !planted.is_empty() {
        out.wrapped(RIGHT, y, TEXT, Mat::SilkDim, &format!("Your seeds in it: {}.", planted.join(", ")));
    }
}

fn clothes(out: &mut Sheet<Act>, seen: &Seen, piece: &Piece, then: Option<&Arms>) {
    let arms = seen.arms;
    let wear = piece.wear;
    let rank = words::piece_rank(piece);
    out.add(254.0, 112.0, 20.0, What::Wear(*piece, 40.0));
    out.text(RIGHT, 138.0, 1.5, Mat::Silk, words::wear(wear));
    out.text(RIGHT, 124.0, 1.0, rank_word(rank), words::rank(rank));
    let much = words::much(wear, piece.gain);
    out.text(RIGHT, 102.0, 2.0, Mat::Silk, much.as_str());
    let beside = RIGHT + letters::width(&much) as f32 * 2.0 + 6.0;
    let most = wear.range().1;
    out.text(beside, 104.0, 1.0, Mat::SilkDim, if piece.gain == most { "the best".into() } else { format!("of {}", words::much(wear, most)) });
    let [gives, costs] = words::trade(piece);
    // In place of another kind of piece, the changes below already say what it gives.
    let other = then.is_some() && arms.outfit.at(wear.spot()).is_none_or(|worn| worn.wear != wear);
    let mut y = if other { 86.0 } else { out.wrapped(RIGHT, 86.0, TEXT, Mat::Silk, &gives) - 2.0 };
    if let Some(charm) = piece.charm {
        y = out.wrapped(RIGHT, y, TEXT, Mat::Gold, &words::charm(charm)) - 2.0;
    }
    let Some(then) = then else {
        out.wrapped(RIGHT, y, TEXT, Mat::SilkDim, &format!("But {}", words::lower(&costs)));
        return;
    };
    y -= 2.0;
    out.add(RIGHT + TEXT / 2.0, y + 7.0, 7.0, What::Slab(Vec2::new(TEXT, 1.0), Mat::LacquerMarked));
    y = changes(out, arms, then, y - 6.0) - 3.0;
    if let Some(other) = arms.outfit.at(wear.spot()) {
        let name = if other.wear == wear { "Yours".into() } else { words::wear(other.wear).to_string() };
        if y > TABLE + 4.0 {
            out.text(RIGHT, y, 1.0, Mat::SilkDim, format!("You wear: {name}, {}", words::much(other.wear, other.gain)));
        }
    }
}

fn about_seed(out: &mut Sheet<Act>, seen: &Seen, seed: Seed) {
    let arms = seen.arms;
    if !arms.found.has(seed) {
        out.add(254.0, 124.0, 18.0, What::Shade(seed, 40.0));
        out.text(RIGHT, 138.0, 1.5, Mat::Silk, "Unknown seed");
        out.wrapped(RIGHT, 92.0, TEXT, Mat::SilkDim, words::clue(seed));
        return;
    }
    out.add(254.0, 124.0, 18.0, What::Seed(seed, 40.0));
    out.text(RIGHT, 138.0, 1.5, Mat::Silk, format!("{} seed", words::seed(seed)));
    let slot = arms.planted().position(|other| other == seed);
    let place = match slot {
        Some(slot) => format!("In your weapon, on {}", seen.labels.short(seen.settings.key(Do::SPELLS[slot.min(2)]))),
        None => "Not in your weapon".into(),
    };
    out.text(RIGHT, 124.0, 1.0, if slot.is_some() { Mat::Gold } else { Mat::SilkDim }, place);
    // Only what is true now: with another weapon in hand, the board says something else.
    let mut part = |y: f32, head: String, says: &str| {
        out.text(RIGHT, y, 1.0, Mat::SilkDim, head);
        out.wrapped(RIGHT, y - 12.0, TEXT, Mat::Silk, says) - 6.0
    };
    let mut y = part(94.0, format!("Its spell, {}", words::costs(seed)), words::spell(seed, arms.weapon()));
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
fn table(out: &mut Sheet<Act>, seen: &Seen, then: Option<&Arms>) {
    let (health, stamina) = seen.hero;
    let now = numbers(seen.arms, health, stamina);
    let new = then.map(|then| numbers(then, health, stamina));
    out.add(RIGHT + TEXT / 2.0, TABLE, 7.0, What::Slab(Vec2::new(TEXT, 1.0), Mat::Malachite));
    let (old_x, new_x, top) = (RIGHT + 126.0, RIGHT + TEXT, TABLE - 14.0);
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
        let y = top - 13.0 - i as f32 * 12.0;
        let say = |value: f32| if share { format!("{value:.0}%") } else { written(value) };
        out.text(RIGHT, y, 1.0, Mat::SilkDim, name);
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

/// The line under the panes: what the keys do about what is pointed at.
fn keys(out: &mut Sheet<Act>, menu: &Menu, seen: &Seen, pointed: Option<Entry>, tree: bool) {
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
        says.push(("X or right click".into(), "drop it, for you or a friend", Mat::SilkDim));
    }
    says.push(("Arrows".into(), "move", Mat::SilkDim));
    let close = if tree { Do::Reach } else { Do::Bag };
    says.push((format!("{} or Escape", seen.labels.of(seen.settings.key(close))), "close", Mat::SilkDim));
    let long = |(key, does, _): &(String, &str, Mat)| (letters::width(key) + letters::width(does) + if key.is_empty() { 0 } else { 5 }) as f32;
    let total = says.iter().map(long).sum::<f32>() + 18.0 * (says.len() - 1) as f32;
    let mut x = (-total / 2.0).round();
    for said in &says {
        let (key, does, mat) = said;
        out.text(x, LINE_Y - 3.5, 1.0, Mat::Gold, key.as_str());
        let after = if key.is_empty() { 0.0 } else { letters::width(key) as f32 + 5.0 };
        out.text(x + after, LINE_Y - 3.5, 1.0, *mat, *does);
        x += long(said) + 18.0;
    }
}
