//! The bag, the pause and the settings. The game waits while one of them is open, and
//! lets one tick through whenever something was asked of it.

use crate::{
    board::{Carved, Fade, Sheet, What, hang, hung, pointed, seen_at, view_of},
    effects::Chips,
    letters,
    look::{BiomeFile, HudMaterial},
    settings::{Do, Labels, Settings},
    tips, words,
};
use bevy::{
    light::NotShadowCaster,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use sylva_sim::{
    Body, Intent, Place, Player,
    arms::{Arms, BAG, Gear, Rank, SLOTS_LIMIT, Seed, Weapon},
    fight::Vitals,
    loot::{Chest, Fallen, Near, REST_REACH, SETTLED, in_reach},
    region::{GROWS, Region},
    wear::Wear,
};
use sylva_worldgen::Mat;

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Menu>()
            .add_systems(PostStartup, spawn)
            .add_systems(PreUpdate, (at_root, steer, draw, veil, wait).chain().after(bevy::input::InputSystems));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Bag,
    /// Hats, cloaks and boots.
    Clothes,
    /// What the heart-tree keeps: weapons of the other kinds.
    Tree,
    /// What the heart-seed becomes.
    Grow,
    Pause,
    Settings,
    Keys,
}

#[derive(Resource, Default)]
pub struct Menu {
    pub page: Option<Page>,
    pub focus: usize,
    /// Waits for the key that will do this.
    listens: Option<Do>,
    /// The mouse belonged to the game before the menu opened.
    had_mouse: bool,
    /// Closed this very frame: the click that did it must not also attack.
    just_closed: bool,
    /// Something was chosen this frame, and the highlight dips.
    pressed: bool,
    /// The hero stands at the root, where weapons of all kinds can be taken.
    at_root: bool,
    /// Out of a fight for long enough to look for another weapon in the bag.
    settled: bool,
    /// Found, and not looked at yet.
    pub fresh: Vec<Gear>,
    pub fresh_clothes: Vec<Wear>,
    /// The bag was just opened, and goes to what is new in it.
    seeks: bool,
    /// Reached for it.
    asked: bool,
    /// The same for the heart-tree, with a heart-seed to plant.
    plants: bool,
    /// Chosen for the heart-seed, but not planted yet: that cannot be undone.
    pub sure: Option<Seed>,
    buttons: Vec<(Vec2, Vec2, Act)>,
}

impl Menu {
    pub fn is_open(&self) -> bool {
        self.page.is_some()
    }

    fn go(&mut self, page: Option<Page>) {
        (self.page, self.focus, self.listens, self.sure) = (page, 0, None, None);
        self.seeks = matches!(page, Some(Page::Bag | Page::Tree));
        self.buttons.clear();
    }
}

pub fn closed(menu: Res<Menu>) -> bool {
    !menu.is_open() && !menu.just_closed
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Go(Page),
    Close,
    Quit,
    Hold(usize),
    Plant(Seed),
    Wear(Wear),
    /// Picks what the heart-seed becomes, then plants it.
    Choose(Seed),
    Grow(Seed),
    Mouse,
    Flip,
    Shake,
    Shadows,
    Smooth,
    Fullscreen,
    Lively,
    Tips,
    Bind(Do),
    ResetKeys,
    /// Only there to be looked at.
    Look,
}

/// The weapon in hand, in the bag. Before it there is only the way out.
const HAND: usize = 1;
const COLUMNS: usize = 5;

#[derive(Component, Default)]
struct Hung {
    sheet: Option<Sheet<Act>>,
    page: Option<Page>,
    fade: Fade,
    ink: Handle<HudMaterial>,
    turn: Option<Turn>,
    /// 1 when a button has just been pressed.
    press: f32,
}

/// The board turns over, and the next page is on its back.
struct Turn {
    /// 0 to 1. The page changes halfway, when only the edge is seen.
    age: f32,
    way: f32,
}

const TURNS_IN: f32 = 0.28;

/// What is on the board. The highlight is not part of it, so that it can slide.
#[derive(Component)]
struct Leaf;

#[derive(Component)]
struct Mark;

/// Darkens the world behind the board.
#[derive(Component)]
struct Veil;

/// Between the board and what is close to the camera.
const VEIL_AWAY: f32 = 0.45;

const WIDE: f32 = 440.0;
const TALL: f32 = 264.0;

fn spawn(
    mut commands: Commands,
    camera: Single<Entity, With<Camera3d>>,
    chips: Res<Chips>,
    mut huds: ResMut<Assets<HudMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut veils: ResMut<Assets<StandardMaterial>>,
) {
    let ink = huds.add(HudMaterial::default());
    commands.spawn((Hung { ink: ink.clone(), ..default() }, Transform::from_scale(Vec3::ZERO), Visibility::default(), ChildOf(*camera))).with_children(|board| {
        board.spawn((Leaf, Transform::default(), Visibility::default()));
        board.spawn((Mark, chips.of(Mat::Ochre), MeshMaterial3d(ink), Transform::from_scale(Vec3::ZERO), NotShadowCaster));
    });
    // Too small to be seen until it is needed, but drawn, so that its shader is ready.
    commands.spawn((
        Veil,
        Mesh3d(meshes.add(Rectangle::new(2.0, 2.0))),
        MeshMaterial3d(veils.add(StandardMaterial { unlit: true, fog_enabled: false, alpha_mode: AlphaMode::Blend, base_color: Color::NONE, ..default() })),
        Transform::from_xyz(0.0, 0.0, -VEIL_AWAY).with_scale(Vec3::splat(0.0001)),
        NotShadowCaster,
        ChildOf(*camera),
    ));
}

/// A button, which the highlight covers when it is chosen.
fn button(sheet: &mut Sheet<Act>, at: Vec2, size: Vec2, label: &str, act: Act) {
    sheet.add(at.x, at.y, 6.5, What::Slab(size, Mat::Earth));
    sheet.add(at.x, at.y, 7.0, What::Slab(size - 2.0, Mat::Path));
    let z = 8.2;
    let wide = letters::width(label) as f32;
    sheet.add((at.x - wide / 2.0).round(), at.y - 3.5, z, What::Text(label.into(), 1.0, Mat::Ink));
    sheet.buttons.push((at, size, act));
}

/// Knots in the wood, as many as seeds fit in, with those that are planted.
fn knots(sheet: &mut Sheet<Act>, x: f32, y: f32, gear: &Gear, planted: &[Seed]) {
    for i in 0..SLOTS_LIMIT {
        let x = x + i as f32 * 19.0;
        let open = i < gear.slots;
        sheet.add(x, y, 6.8, What::Slab(Vec2::splat(if open { 16.0 } else { 6.0 }), if open { Mat::Ink } else { Mat::Earth }));
        if let Some(seed) = planted.get(i).filter(|_| open) {
            sheet.add(x, y, 9.0, What::Kept(*seed, 14.0));
        }
    }
}

struct Seen<'a> {
    arms: &'a Arms,
    at_root: bool,
    may_take: bool,
    settings: &'a Settings,
    labels: &'a Labels,
}

fn sheet(menu: &Menu, page: Page, seen: &Seen) -> Sheet<Act> {
    let mut out = Sheet::default();
    out.add(0.0, 0.0, 0.0, What::Wood(Vec2::new(WIDE, TALL)));
    let top = TALL / 2.0 - 30.0;
    let left = -WIDE / 2.0 + 22.0;
    match page {
        Page::Bag | Page::Tree => {
            let tree = page == Page::Tree;
            out.text(left, top, 2.0, Mat::Ink, if tree { "Kept by the heart-tree" } else { "Bag" });
            if !tree && !seen.arms.has_room(seen.arms.weapon()) {
                out.text(left + 48.0, top + 1.0, 1.0, Mat::CinnabarDark, "It is full.");
            }
            button(&mut out, Vec2::new(WIDE / 2.0 - 48.0, top + 5.0), Vec2::new(50.0, 17.0), "Close", Act::Close);
            out.add(0.0, top - 11.0, 6.5, What::Slab(Vec2::new(WIDE - 40.0, 1.0), Mat::Earth));
            inventory(&mut out, menu, seen, tree, left, top - 18.0);
            // The last buttons, so that the others keep their numbers.
            if !tree {
                button(&mut out, Vec2::new(WIDE / 2.0 - if seen.at_root { 185.0 } else { 108.0 }, top + 5.0), Vec2::new(60.0, 17.0), "Clothes", Act::Go(Page::Clothes));
            }
            if seen.at_root {
                let (name, other) = if tree { ("Bag", Page::Bag) } else { ("Heart-tree", Page::Tree) };
                button(&mut out, Vec2::new(WIDE / 2.0 - 115.0, top + 5.0), Vec2::new(72.0, 17.0), name, Act::Go(other));
            }
        }
        Page::Clothes => {
            out.text(left, top, 2.0, Mat::Ink, "Clothes");
            button(&mut out, Vec2::new(WIDE / 2.0 - 48.0, top + 5.0), Vec2::new(50.0, 17.0), "Close", Act::Close);
            out.add(0.0, top - 11.0, 6.5, What::Slab(Vec2::new(WIDE - 40.0, 1.0), Mat::Earth));
            wardrobe(&mut out, menu, seen, left, top - 18.0);
            button(&mut out, Vec2::new(WIDE / 2.0 - 108.0, top + 5.0), Vec2::new(60.0, 17.0), "Bag", Act::Go(Page::Bag));
        }
        Page::Grow => {
            out.text(left, top, 2.0, Mat::Ink, "What will this forest become?");
            button(&mut out, Vec2::new(WIDE / 2.0 - 48.0, top + 5.0), Vec2::new(50.0, 17.0), "Close", Act::Close);
            out.add(0.0, top - 11.0, 6.5, What::Slab(Vec2::new(WIDE - 40.0, 1.0), Mat::Earth));
            for (i, seed) in GROWS.into_iter().enumerate() {
                let (size, wide) = (Vec2::new(192.0, 156.0), 172.0);
                let at = Vec2::new((i as f32 - 0.5) * 202.0, top - 98.0);
                let found = seen.arms.found.has(seed);
                let rim = if menu.sure == Some(seed) { Mat::Ochre } else { Mat::Earth };
                cell(&mut out, at, size, rim, if found { Act::Choose(seed) } else { Act::Look });
                let (x, y) = (at.x - wide / 2.0, at.y + size.y / 2.0);
                out.add(x + 13.0, y - 22.0, 14.0, if found { What::Kept(seed, 28.0) } else { What::Shade(seed, 28.0) });
                if !found {
                    out.text(x + 36.0, y - 26.0, 1.0, Mat::Ink, "Unknown seed");
                    out.wrapped(x, y - 54.0, wide, Mat::BarkDark, words::clue(seed));
                    continue;
                }
                out.text(x + 36.0, y - 29.0, 2.0, Mat::Ink, words::seed(seed));
                let mut y = y - 52.0;
                for (name, says) in words::region(seed) {
                    out.text(x, y, 1.0, Mat::BarkDark, name);
                    y = out.wrapped(x, y - 11.0, wide, Mat::Ink, &says) - 3.0;
                }
            }
            let low = -TALL / 2.0 + 27.0;
            match menu.sure {
                Some(seed) => {
                    out.text(left, low - 3.5, 1.0, Mat::BarkDark, "This cannot be undone. You keep your seed.");
                    button(&mut out, Vec2::new(WIDE / 2.0 - 97.0, low), Vec2::new(148.0, 20.0), &format!("Plant {} for good", words::seed(seed)), Act::Grow(seed));
                }
                None => out.centred(0.0, low - 3.5, 1.0, Mat::BarkDark, "Choose one of the seeds you have found. You will keep it."),
            }
        }
        Page::Pause => {
            out.centred(0.0, top - 14.0, 3.0, Mat::Ink, "Paused");
            for (i, (label, act)) in [("Continue", Act::Close), ("Bag", Act::Go(Page::Bag)), ("Settings", Act::Go(Page::Settings)), ("Quit the game", Act::Quit)].into_iter().enumerate() {
                button(&mut out, Vec2::new(0.0, top - 52.0 - i as f32 * 28.0), Vec2::new(150.0, 21.0), label, act);
            }
            out.centred(0.0, -TALL / 2.0 + 18.0, 1.0, Mat::BarkDark, "Your progress is always saved.");
        }
        Page::Settings => {
            let set = seen.settings;
            out.text(left, top, 2.0, Mat::Ink, "Settings");
            button(&mut out, Vec2::new(WIDE / 2.0 - 48.0, top + 5.0), Vec2::new(50.0, 17.0), "Back", Act::Go(Page::Pause));
            out.add(0.0, top - 11.0, 6.5, What::Slab(Vec2::new(WIDE - 40.0, 1.0), Mat::Earth));
            let word = |on: bool| if on { "Yes" } else { "No" }.to_string();
            let rows = [
                ("Mouse speed", format!("< {:.0}% >", set.mouse * 100.0), Act::Mouse),
                ("Invert the camera, up and down", word(set.flip), Act::Flip),
                ("Shake the camera on hits", word(set.shake), Act::Shake),
                ("Shadows (the game runs faster without)", word(set.shadows), Act::Shadows),
                ("Smooth edges (the game runs faster without)", word(set.smooth), Act::Smooth),
                ("Full screen", word(set.fullscreen), Act::Fullscreen),
                ("Animate the menus", word(set.lively), Act::Lively),
                ("Teach the keys while playing", word(set.taught < tips::COUNT), Act::Tips),
            ];
            for (i, (label, value, act)) in rows.into_iter().enumerate() {
                let y = top - 29.0 - i as f32 * 20.5;
                out.text(left, y, 1.0, Mat::Ink, label);
                button(&mut out, Vec2::new(WIDE / 2.0 - 63.0, y + 3.5), Vec2::new(80.0, 18.0), &value, act);
            }
            button(&mut out, Vec2::new(0.0, -TALL / 2.0 + 26.0), Vec2::new(150.0, 20.0), "Change the keys", Act::Go(Page::Keys));
        }
        Page::Keys => {
            out.text(left, top, 2.0, Mat::Ink, "Keys");
            button(&mut out, Vec2::new(WIDE / 2.0 - 120.0, top + 5.0), Vec2::new(82.0, 17.0), "Start over", Act::ResetKeys);
            button(&mut out, Vec2::new(WIDE / 2.0 - 48.0, top + 5.0), Vec2::new(50.0, 17.0), "Back", Act::Go(Page::Settings));
            out.add(0.0, top - 11.0, 6.5, What::Slab(Vec2::new(WIDE - 40.0, 1.0), Mat::Earth));
            for (i, (what, label, _)) in Do::ALL.into_iter().enumerate() {
                let (x, y) = (left + (i / 8) as f32 * 204.0, top - 30.0 - (i % 8) as f32 * 21.0);
                out.text(x, y, 1.0, Mat::Ink, label);
                let key = if menu.listens == Some(what) { "Press a key".into() } else { seen.labels.of(seen.settings.key(what)) };
                button(&mut out, Vec2::new(x + 146.0, y + 3.5), Vec2::new(82.0, 17.0), &key, Act::Bind(what));
            }
            out.centred(0.0, -TALL / 2.0 + 15.0, 1.0, Mat::BarkDark, "The mouse buttons always attack, and the arrows turn the camera.");
        }
    }
    out
}

/// A hollow of the bag. What it holds is told apart by its rim: blue around fine things, ochre around rare ones.
fn cell(out: &mut Sheet<Act>, at: Vec2, size: Vec2, rim: Mat, act: Act) {
    out.add(at.x, at.y, 6.3, What::Slab(size, rim));
    out.add(at.x, at.y, 6.6, What::Slab(size - if rim == Mat::Earth { 2.0 } else { 4.0 }, Mat::Path));
    out.buttons.push((at, size, act));
}

fn rim(gear: &Gear) -> Mat {
    rank_rim(gear.rank)
}

fn rank_rim(rank: Rank) -> Mat {
    match rank {
        Rank::Worn => Mat::Earth,
        Rank::Fine => Mat::ClothLight,
        Rank::Rare => Mat::Ochre,
    }
}

/// What is in the bag, or kept by the tree, with its true place.
fn shelf(arms: &Arms, tree: bool) -> impl Iterator<Item = (usize, &Gear)> {
    arms.bag.iter().enumerate().filter(move |(_, gear)| (gear.kind == arms.weapon()) != tree)
}

/// On the left what the hero has: the weapon in hand, the seeds, the bag. On the right, what is
/// known of the one that is chosen. At the heart-tree, what it keeps takes the place of the bag.
fn inventory(out: &mut Sheet<Act>, menu: &Menu, seen: &Seen, tree: bool, left: f32, top: f32) {
    let arms = seen.arms;
    let shelf: Vec<(usize, &Gear)> = shelf(arms, tree).collect();
    // In hand, with its seeds beside it.
    let at = Vec2::new(left + 29.0, top - 31.0);
    cell(out, at, Vec2::new(58.0, 62.0), rim(&arms.gear), Act::Look);
    out.add(at.x, at.y, 11.0, What::Item(arms.gear, if arms.weapon() == Weapon::Staff { 58.0 } else { 36.0 }));
    let x = left + 70.0;
    out.text(x, top - 8.0, 1.0, Mat::BarkDark, "In your hands");
    out.text(x, top - 21.0, 1.0, Mat::Ink, words::gear(&arms.gear));
    let temper = arms.gear.temper.map_or(String::new(), |temper| format!(", {}", words::temper_short(temper)));
    out.text(x, top - 34.0, 1.0, Mat::BarkDark, format!("Power {}{temper}", arms.gear.power));
    knots(out, x + 8.0, top - 54.0, &arms.gear, &arms.planted().collect::<Vec<_>>());
    out.text(x + 62.0, top - 57.0, 1.0, Mat::BarkDark, "seeds");

    for (i, seed) in Seed::ALL.into_iter().enumerate() {
        let at = Vec2::new(left + 17.0 + i as f32 * 42.0, top - 87.0);
        let found = arms.found.has(seed);
        cell(out, at, Vec2::splat(34.0), Mat::Earth, if found { Act::Plant(seed) } else { Act::Look });
        if arms.seeds.has(seed) {
            out.add(at.x, at.y, 8.2, What::Slab(Vec2::splat(28.0), Mat::Ink));
        }
        out.add(at.x, at.y, 11.0, if found { What::Kept(seed, 25.0) } else { What::Shade(seed, 25.0) });
    }

    for i in 0..BAG {
        let at = Vec2::new(left + 19.0 + (i % COLUMNS) as f32 * 42.0, top - 131.0 - (i / COLUMNS) as f32 * 42.0);
        let Some(&(place, gear)) = shelf.get(i) else {
            cell(out, at, Vec2::splat(38.0), Mat::Earth, Act::Look);
            continue;
        };
        cell(out, at, Vec2::splat(38.0), rim(gear), Act::Hold(place));
        out.add(at.x, at.y + 3.0, 11.0, What::Item(*gear, if gear.kind == Weapon::Staff { 34.0 } else { 21.0 }));
        if menu.fresh.contains(gear) {
            out.add(at.x - 16.0, at.y + 9.0, 15.0, What::Text("New".into(), 1.0, Mat::Ink));
        }
        let power = gear.power.to_string();
        out.add(at.x + 16.0 - letters::width(&power) as f32, at.y - 15.0, 15.0, What::Text(power, 1.0, Mat::Ink));
    }

    let (x, wide) = (left + 236.0, WIDE - 44.0 - 236.0);
    out.add(x - 12.0, top - 97.0, 6.5, What::Slab(Vec2::new(1.0, 190.0), Mat::Earth));
    let y = top - 13.0;
    let first = HAND + 1;
    // The way out has nothing to say: the weapon in hand does.
    match menu.focus.checked_sub(first) {
        None => weapon(out, seen, &arms.gear, None, x, y, wide),
        Some(i) if i < Seed::ALL.len() => seed(out, seen, Seed::ALL[i], x, y, wide),
        Some(i) => match shelf.get(i - Seed::ALL.len()) {
            Some((place, gear)) => weapon(out, seen, gear, Some(*place), x, y, wide),
            None => drop(out.wrapped(x, y, wide, Mat::BarkDark, if tree { "Weapons of another kind than yours come here by themselves." } else { "Nothing here yet. Enemies and chests leave weapons." })),
        },
    }
}

/// `place` is where it is in the bag, if it is not in hand.
fn weapon(out: &mut Sheet<Act>, seen: &Seen, gear: &Gear, place: Option<usize>, x: f32, y: f32, wide: f32) {
    let arms = seen.arms;
    out.add(x + wide - 24.0, y - 30.0, 20.0, What::Gear(*gear, if gear.kind == Weapon::Staff { 84.0 } else { 56.0 }));
    out.text(x, y, 1.0, Mat::Ink, words::gear(gear));
    let power = gear.power.to_string();
    out.text(x, y - 22.0, 2.0, Mat::Ink, power.as_str());
    out.text(x + letters::width(&power) as f32 * 2.0 + 6.0, y - 20.0, 1.0, Mat::BarkDark, "power");
    let gap = gear.power as i32 - arms.gear.power as i32;
    let than = match gap {
        _ if place.is_none() => "In your hands".to_string(),
        0 => "As strong as yours".into(),
        1.. => format!("{gap} more than yours"),
        _ => format!("{} less than yours", -gap),
    };
    out.text(x, y - 36.0, 1.0, if gap > 0 { Mat::Ink } else { Mat::BarkDark }, than);
    out.text(x, y - 50.0, 1.0, Mat::BarkDark, format!("{}, holds {}", words::rank(gear.rank), if gear.slots == 1 { "one seed".into() } else { format!("{} seeds", gear.slots) }));
    let mut y = y - 78.0;
    if let Some(temper) = gear.temper {
        y = out.wrapped(x, y, wide, Mat::Ink, &words::temper(temper)) - 3.0;
    }
    if let Some(knack) = gear.knack {
        y = out.wrapped(x, y, wide, Mat::Ink, words::knack(knack)) - 3.0;
    }
    let Some(place) = place else { return };
    // The other side of the choice.
    if let Some(temper) = arms.gear.temper {
        y = out.wrapped(x, y, wide, Mat::BarkDark, &format!("Yours: {}.", words::temper_short(temper)));
    }
    y -= 6.0;
    let help = if seen.may_take { "Click or press Enter to take it." } else { "Not in the middle of a fight." };
    y = out.wrapped(x, y, wide, Mat::BarkDark, help);
    if arms.may_toss(place) {
        out.wrapped(x, y, wide, Mat::BarkDark, "Right click or press X to drop it.");
    }
}

fn seed(out: &mut Sheet<Act>, seen: &Seen, seed: Seed, x: f32, y: f32, wide: f32) {
    let arms = seen.arms;
    if !arms.found.has(seed) {
        out.add(x + wide - 24.0, y - 14.0, 18.0, What::Shade(seed, 40.0));
        out.text(x, y, 1.0, Mat::Ink, "Unknown seed");
        out.wrapped(x, y - 48.0, wide, Mat::BarkDark, words::clue(seed));
        return;
    }
    out.add(x + wide - 24.0, y - 14.0, 18.0, What::Seed(seed, 40.0));
    out.text(x, y, 1.0, Mat::Ink, format!("{} seed", words::seed(seed)));
    out.text(x, y - 13.0, 1.0, Mat::BarkDark, if arms.seeds.has(seed) { "In your weapon" } else { "Not planted" });
    let mut y = y - 48.0;
    for (name, kind) in [("With a staff", Weapon::Staff), ("With daggers", Weapon::Daggers)] {
        out.text(x, y, 1.0, Mat::BarkDark, name);
        y = out.wrapped(x, y - 12.0, wide, Mat::Ink, words::effect(seed, kind)) - 6.0;
    }
    if arms.seeds.is_deep(seed) {
        out.text(x, y, 1.0, Mat::BarkDark, "Grows in a heart-tree");
        y = out.wrapped(x, y - 12.0, wide, Mat::Ink, &words::deeper(seed)) - 6.0;
    }
    let key = seen.labels.of(seen.settings.key(Do::plant(seed)));
    let does = if arms.seeds.has(seed) { "take it out" } else { "plant it" };
    out.wrapped(x, y, wide, Mat::BarkDark, &format!("Click to {does}, or press {key} at any time."));
}

/// A row for hats, one for cloaks, one for boots, each with the best one found and its number. On
/// the right, what the chosen one gives and takes, and how good it could be.
fn wardrobe(out: &mut Sheet<Act>, menu: &Menu, seen: &Seen, left: f32, top: f32) {
    let outfit = &seen.arms.outfit;
    let mut column = [0; 3];
    for wear in Wear::ALL {
        let row = wear.spot() as usize;
        let at = Vec2::new(left + 26.0 + column[row] as f32 * 56.0, top - 28.0 - row as f32 * 62.0);
        column[row] += 1;
        let size = Vec2::new(52.0, 56.0);
        let Some(piece) = outfit.piece(wear) else {
            cell(out, at, size, Mat::Earth, Act::Look);
            out.add(at.x, at.y, 11.0, What::Unworn(wear, 38.0));
            continue;
        };
        cell(out, at, size, rank_rim(words::piece_rank(&piece)), Act::Wear(wear));
        out.add(at.x, at.y + 4.0, 11.0, What::Folded(piece, 38.0));
        let much = words::much(wear, piece.gain);
        out.add(at.x + 22.0 - letters::width(&much) as f32, at.y - 23.0, 15.0, What::Text(much, 1.0, Mat::Ink));
        if outfit.wears(wear) {
            out.add(at.x - 22.0, at.y - 23.0, 15.0, What::Text("On".into(), 1.0, Mat::Ink));
        }
        if menu.fresh_clothes.contains(&wear) {
            out.add(at.x - 22.0, at.y + 17.0, 15.0, What::Text("New".into(), 1.0, Mat::Ink));
        }
    }
    let (x, wide) = (left + 244.0, WIDE - 44.0 - 244.0);
    out.add(x - 12.0, top - 94.0, 6.5, What::Slab(Vec2::new(1.0, 184.0), Mat::Earth));
    let y = top - 13.0;
    let Some(wear) = menu.focus.checked_sub(1).and_then(|i| Wear::ALL.get(i).copied()) else {
        let y = out.wrapped(x, y, wide, Mat::Ink, "Every piece gives you something, and costs you something.") - 6.0;
        let y = out.wrapped(x, y, wide, Mat::Ink, "No two are the same. The best you find of each kind stays here.") - 6.0;
        out.wrapped(x, y, wide, Mat::BarkDark, "Wear what you want with any weapon, and mix the pieces.");
        return;
    };
    out.text(x, y, 1.0, Mat::Ink, words::wear(wear));
    let Some(piece) = outfit.piece(wear) else {
        out.add(x + wide - 24.0, y - 18.0, 18.0, What::Unworn(wear, 44.0));
        out.wrapped(x, y - 56.0, wide, Mat::BarkDark, words::where_worn(wear));
        return;
    };
    out.add(x + wide - 24.0, y - 18.0, 20.0, What::Wear(piece, 44.0));
    let much = words::much(wear, piece.gain);
    out.text(x, y - 21.0, 2.0, Mat::Ink, much.as_str());
    let most = wear.range().1;
    out.text(x, y - 34.0, 1.0, Mat::BarkDark, if piece.gain == most { "The best there is".into() } else { format!("Best: {}", words::much(wear, most)) });
    let mut y = y - 50.0;
    let [gives, costs] = words::trade(&piece);
    y = out.wrapped(x, y, wide, Mat::Ink, &gives) - 3.0;
    if let Some(charm) = piece.charm {
        y = out.wrapped(x, y, wide, Mat::Ink, &words::charm(charm)) - 3.0;
    }
    out.text(x, y, 1.0, Mat::BarkDark, "The cost");
    y = out.wrapped(x, y - 11.0, wide, Mat::Ink, &costs) - 5.0;
    if let Some(other) = outfit.at(wear.spot()).filter(|other| other.wear != wear) {
        y = out.wrapped(x, y, wide, Mat::BarkDark, &format!("Replaces your {}.", words::wear(other.wear).to_lowercase()));
    }
    let does = format!("Click to {} {} {}.", if outfit.wears(wear) { "take" } else { "put" }, words::it(wear), if outfit.wears(wear) { "off" } else { "on" });
    out.wrapped(x, y, wide, Mat::BarkDark, if seen.may_take { &does } else { "Not in the middle of a fight." });
}

/// The closest button in a direction.
fn next(buttons: &[(Vec2, Vec2, Act)], focus: usize, way: Vec2) -> usize {
    let Some((from, ..)) = buttons.get(focus) else { return 0 };
    let cost = |at: Vec2| {
        let gap = at - *from;
        (gap.dot(way) > 1.0).then(|| gap.dot(way) + gap.perp_dot(way).abs() * 2.0)
    };
    buttons
        .iter()
        .enumerate()
        .filter_map(|(i, (at, ..))| Some((i, cost(*at)?)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(focus, |(i, _)| i)
}

/// Reaching for the root shows what the tree keeps, unless something else is closer at hand.
fn at_root(
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<Settings>,
    (place, region): (Res<Place>, Res<Region>),
    heroes: Query<(&Player, &Body, &Vitals, &Arms)>,
    chests: Query<(Entity, &Chest)>,
    fallen: Query<(Entity, &Fallen)>,
    mut menu: ResMut<Menu>,
) {
    let Some((_, body, vitals, arms)) = heroes.iter().find(|(player, ..)| **player == Player(0)) else { return };
    menu.at_root = body.at.distance(place.0.rest) < REST_REACH && !vitals.is_down();
    menu.settled = vitals.calm >= SETTLED;
    let near = in_reach(body.at, place.0.rest, region.awaits(arms, &place), chests.iter(), fallen.iter());
    let asked = !menu.is_open() && settings.just_pressed(&keys, Do::Reach);
    menu.asked = asked && menu.at_root && near == Some(Near::Root);
    menu.plants = asked && near == Some(Near::Tree) && !vitals.is_down();
}

#[allow(clippy::too_many_arguments)]
fn steer(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut menu: ResMut<Menu>,
    mut settings: ResMut<Settings>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut moved: MessageReader<CursorMoved>,
    projection: Single<&Projection, With<Camera3d>>,
    mut heroes: Query<(&Player, &mut Intent)>,
    mut exit: MessageWriter<AppExit>,
) {
    let menu = &mut *menu;
    let was = menu.page;
    (menu.just_closed, menu.pressed) = (false, false);
    let bag = settings.just_pressed(&keys, Do::Bag);
    let escape = keys.just_pressed(KeyCode::Escape);

    // A key is being chosen: nothing else listens.
    if let Some(what) = menu.listens {
        if let Some(key) = keys.get_just_pressed().next() {
            if *key == KeyCode::Escape || settings.bind(what, *key) {
                menu.listens = None;
            }
        }
        moved.clear();
        if mouse.just_pressed(MouseButton::Left) {
            menu.listens = None;
        }
        return;
    }

    let mut chosen: Option<Act> = None;
    let mut step = 1.0;
    match menu.page {
        None if escape => menu.go(Some(Page::Pause)),
        None if menu.asked => {
            menu.go(Some(Page::Tree));
            menu.focus = HAND + 1 + Seed::ALL.len();
        }
        None if menu.plants => {
            menu.go(Some(Page::Grow));
            menu.focus = 1;
        }
        None if bag => {
            menu.go(Some(Page::Bag));
            menu.focus = HAND;
        }
        None => {}
        Some(page) if escape => menu.go(match page {
            Page::Settings => Some(Page::Pause),
            Page::Keys => Some(Page::Settings),
            Page::Clothes => Some(Page::Bag),
            _ => None,
        }),
        Some(Page::Bag | Page::Clothes | Page::Tree | Page::Grow) if bag || settings.just_pressed(&keys, Do::Reach) => menu.go(None),
        Some(page) => {
            let ways = [(KeyCode::ArrowUp, Vec2::Y), (KeyCode::ArrowDown, Vec2::NEG_Y), (KeyCode::ArrowLeft, Vec2::NEG_X), (KeyCode::ArrowRight, Vec2::X)];
            let on_mouse_speed = menu.buttons.get(menu.focus).is_some_and(|(.., act)| *act == Act::Mouse);
            for (key, way) in ways {
                if keys.just_pressed(key) {
                    if on_mouse_speed && way.x != 0.0 {
                        (chosen, step) = (Some(Act::Mouse), way.x);
                    } else {
                        menu.focus = next(&menu.buttons, menu.focus, way);
                    }
                }
            }
            // The mouse only takes over when it moves.
            let over = windows.single().ok().and_then(|(window, _)| {
                let at = window.cursor_position()? / window.size();
                Some(pointed(view_of(&projection), WIDE + 20.0, at))
            });
            let under = over.and_then(|over| menu.buttons.iter().position(|(at, size, _)| ((over - *at).abs() * 2.0).cmplt(*size).all()));
            if moved.read().count() > 0
                && let Some(under) = under
            {
                menu.focus = under;
            }
            let clicked = mouse.just_pressed(MouseButton::Left) && under.is_some();
            if clicked || keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space) {
                menu.focus = under.filter(|_| clicked).unwrap_or(menu.focus);
                chosen = menu.buttons.get(menu.focus).map(|(.., act)| *act);
                if let (true, Some(over), Some((at, ..))) = (clicked, over, menu.buttons.get(menu.focus)) {
                    step = if over.x < at.x { -1.0 } else { 1.0 };
                }
            }
            let throws = mouse.just_pressed(MouseButton::Right) && under == Some(menu.focus) || keys.just_pressed(KeyCode::KeyX);
            if matches!(page, Page::Bag | Page::Tree)
                && throws
                && let Some((.., Act::Hold(which))) = menu.buttons.get(menu.focus)
            {
                own(&mut heroes, |intent| intent.toss = Some(*which));
            }
        }
    }
    moved.clear();
    menu.pressed = chosen.is_some_and(|act| act != Act::Look && (menu.at_root || menu.settled || !matches!(act, Act::Hold(_) | Act::Wear(_))));

    match chosen {
        None | Some(Act::Look) => {}
        Some(Act::Go(page)) => {
            menu.go(Some(page));
            menu.focus = match page {
                Page::Bag => HAND,
                Page::Clothes => 1,
                Page::Tree => HAND + 1 + Seed::ALL.len(),
                _ => 0,
            };
        }
        Some(Act::Close) => menu.go(None),
        Some(Act::Quit) => drop(exit.write(AppExit::Success)),
        // The board leaves, to see the hero take it.
        Some(Act::Hold(which)) if menu.at_root || menu.settled => {
            own(&mut heroes, |intent| intent.hold = Some(which));
            menu.go(None);
        }
        Some(Act::Hold(_)) => {}
        Some(Act::Plant(seed)) => own(&mut heroes, |intent| intent.plant = Some(seed)),
        // The board stays: there are three places to fill.
        Some(Act::Wear(wear)) => own(&mut heroes, |intent| intent.wear = Some(wear)),
        // On to the button that plants it.
        Some(Act::Choose(seed)) => (menu.sure, menu.focus) = (Some(seed), 1 + GROWS.len()),
        Some(Act::Grow(seed)) => {
            own(&mut heroes, |intent| intent.grow = Some(seed));
            menu.go(None);
        }
        Some(Act::Mouse) => settings.mouse = ((settings.mouse * 10.0 + step).round() / 10.0).clamp(0.2, 3.0),
        Some(Act::Flip) => settings.flip ^= true,
        Some(Act::Shake) => settings.shake ^= true,
        Some(Act::Shadows) => settings.shadows ^= true,
        Some(Act::Smooth) => settings.smooth ^= true,
        Some(Act::Fullscreen) => settings.fullscreen ^= true,
        Some(Act::Lively) => settings.lively ^= true,
        Some(Act::Tips) => settings.taught = if settings.taught < tips::COUNT { tips::COUNT } else { 0 },
        Some(Act::Bind(what)) => menu.listens = Some(what),
        Some(Act::ResetKeys) => settings.reset_keys(),
    }

    menu.just_closed = was.is_some() && !menu.is_open();
    if was.is_some() == menu.is_open() {
        return;
    }
    // The mouse goes to the menu, then back to the game if it had it.
    let Ok((_, mut cursor)) = windows.single_mut() else { return };
    if menu.is_open() {
        menu.had_mouse = cursor.grab_mode != CursorGrabMode::None;
        (cursor.grab_mode, cursor.visible) = (CursorGrabMode::None, true);
    } else if menu.had_mouse {
        (cursor.grab_mode, cursor.visible) = (CursorGrabMode::Locked, false);
    }
}

/// Like everything else, the menu only writes wishes.
fn own(heroes: &mut Query<(&Player, &mut Intent)>, wish: impl FnOnce(&mut Intent)) {
    if let Some((_, mut intent)) = heroes.iter_mut().find(|(player, _)| **player == Player(0)) {
        wish(&mut intent);
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn draw(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut menu: ResMut<Menu>,
    (settings, labels): (Res<Settings>, Res<Labels>),
    heroes: Query<(&Player, &Arms)>,
    projection: Single<&Projection, With<Camera3d>>,
    mut board: Single<(&mut Hung, &mut Transform)>,
    leaf: Single<Entity, With<Leaf>>,
    mut mark: Single<&mut Transform, (With<Mark>, Without<Hung>)>,
    mut carved: ResMut<Carved>,
    mut meshes: ResMut<Assets<Mesh>>,
    chips: Res<Chips>,
    mut huds: ResMut<Assets<HudMaterial>>,
) {
    let (board, drawn) = &mut *board;
    let Some((_, arms)) = heroes.iter().find(|(player, _)| **player == Player(0)) else { return };
    let seen = Seen { arms, at_root: menu.at_root, may_take: menu.at_root || menu.settled, settings: &settings, labels: &labels };
    let (lively, dt) = (settings.lively, time.delta_secs().min(0.05));
    let mut jumps = !lively;

    if let Some(turn) = &mut board.turn {
        turn.age += dt / TURNS_IN;
    }
    if let Some(page @ (Page::Bag | Page::Tree)) = menu.page {
        let first = HAND + 1 + Seed::ALL.len();
        let tree = page == Page::Tree;
        // Nothing is new that was dropped or taken.
        if menu.fresh.iter().any(|gear| !arms.bag.contains(gear)) {
            menu.fresh.retain(|gear| arms.bag.contains(gear));
        }
        if std::mem::take(&mut menu.seeks)
            && let Some(newest) = shelf(arms, tree).collect::<Vec<_>>().iter().rposition(|(_, gear)| menu.fresh.contains(gear))
        {
            menu.focus = first + newest;
        }
        let seen = menu.focus.checked_sub(first).and_then(|i| shelf(arms, tree).nth(i)).map(|(_, gear)| *gear);
        if let Some(gear) = seen.filter(|gear| menu.fresh.contains(gear)) {
            menu.fresh.retain(|other| *other != gear);
        }
    }
    if menu.page == Some(Page::Clothes)
        && let Some(wear) = menu.focus.checked_sub(1).and_then(|i| Wear::ALL.get(i))
        && menu.fresh_clothes.contains(wear)
    {
        menu.fresh_clothes.retain(|other| other != wear);
    }
    if let Some(page) = menu.page {
        let mut new = sheet(&menu, page, &seen);
        // A weapon may have left the bag.
        if menu.focus >= new.buttons.len() {
            menu.focus = new.buttons.len() - 1;
            new = sheet(&menu, page, &seen);
        }
        // The new page listens at once, even if it is still being turned.
        if menu.buttons != new.buttons {
            menu.buttons.clone_from(&new.buttons);
        }
        if let Some(old) = board.page.replace(page).filter(|old| *old != page) {
            let way = if page as i32 > old as i32 { 1.0 } else { -1.0 };
            board.turn = match board.turn.take() {
                _ if !lively || board.fade.shown < 0.3 => None,
                // Changed again: back over the edge, from where it is.
                Some(turn) if turn.age > 0.5 => Some(Turn { age: 1.0 - turn.age, way: -turn.way }),
                Some(turn) => Some(turn),
                None => Some(Turn { age: 0.0, way }),
            };
            if board.turn.is_none() {
                board.sheet = None;
            }
        }
        let on_edge = board.turn.as_ref().is_some_and(|turn| turn.age < 0.5);
        if !on_edge && board.sheet.as_ref() != Some(&new) {
            let same = board.sheet.as_ref().filter(|_| lively && board.turn.is_none());
            jumps |= same.is_none();
            hang(&mut commands, *leaf, &new, same, &mut carved, &mut meshes, &chips, &board.ink);
            board.sheet = Some(new);
        }
    } else if board.sheet.is_some() && board.fade.shown == 0.0 {
        commands.entity(*leaf).despawn_related::<Children>();
        (board.sheet, board.page, board.turn) = (None, None, None);
        mark.scale = Vec3::ZERO;
    }
    if board.turn.as_ref().is_some_and(|turn| turn.age >= 1.0) {
        board.turn = None;
    }

    // The highlight belongs to the page that is seen.
    board.press = if menu.pressed && lively { 1.0 } else { board.press * (-16.0 * dt).exp() };
    let on_edge = board.turn.as_ref().is_some_and(|turn| turn.age < 0.5);
    if let Some((at, size, _)) = menu.buttons.get(menu.focus).filter(|_| menu.is_open() && !on_edge) {
        let near = if jumps { 1.0 } else { 1.0 - (-34.0 * dt).exp() };
        let shrink = seen_at(7.4);
        let (at, size) = ((*at * shrink).extend(7.4), ((*size - board.press * 4.0) * shrink).extend(1.0));
        mark.translation = mark.translation.lerp(at, near);
        mark.scale = mark.scale.lerp(size, near.max(if menu.pressed { 1.0 } else { 0.0 }));
    }

    board.fade.go(menu.is_open(), lively, dt);
    board.fade.paint(&board.ink, &mut huds);
    **drawn = hung(view_of(&projection), Vec2::ZERO, WIDE + 20.0);
    drawn.scale *= if board.sheet.is_some() { board.fade.size() } else { 0.0 };
    if let Some(turn) = &board.turn {
        // Mostly drawn narrower: a real turn this close to the eye would leave the screen.
        let t = turn.age;
        let t = if t < 0.5 { 8.0 * t.powi(4) } else { 1.0 - 8.0 * (1.0 - t).powi(4) };
        let (sin, cos) = (t * std::f32::consts::PI).sin_cos();
        drawn.scale.x *= cos.abs().max(0.02);
        drawn.scale *= 1.0 - 0.06 * sin;
        drawn.rotation *= Quat::from_rotation_y(turn.way * sin * 0.3 * if t < 0.5 { 1.0 } else { -1.0 });
    }
}

/// The world steps back while something is read.
fn veil(
    board: Single<&Hung>,
    projection: Single<&Projection, With<Camera3d>>,
    biome: Res<BiomeFile>,
    veil: Single<(&mut Transform, &MeshMaterial3d<StandardMaterial>), With<Veil>>,
    mut inks: ResMut<Assets<StandardMaterial>>,
    mut last: Local<f32>,
) {
    let shade = board.fade.shown * 0.5;
    let shade = if shade < 0.004 { 0.0 } else { shade };
    if shade == *last {
        return;
    }
    *last = shade;
    let (mut drawn, ink) = veil.into_inner();
    let view = view_of(&projection) * VEIL_AWAY * 1.02;
    // As wide as any window, which may change while the menu is open.
    drawn.scale = if shade > 0.0 { Vec3::new(view.x.max(view.y * 4.0), view.y, 1.0) } else { Vec3::splat(0.0001) };
    if let Some(mut ink) = inks.get_mut(&ink.0) {
        ink.base_color = biome.color(Mat::Ink).with_alpha(shade).into();
    }
}

/// Alone, the world can wait. It still moves for the tick that grants a wish.
fn wait(menu: Res<Menu>, heroes: Query<&Intent, With<Player>>, mut time: ResMut<Time<Virtual>>) {
    let asked = heroes.iter().any(|intent| intent.plant.is_some() || intent.hold.is_some() || intent.toss.is_some() || intent.wear.is_some() || intent.grow.is_some());
    let waits = menu.is_open() && !asked;
    if waits != time.is_paused() {
        if waits { time.pause() } else { time.unpause() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_fits_on_the_board() {
        let mut arms = Arms::hero();
        Seed::ALL.into_iter().for_each(|seed| arms.found.toggle(seed));
        GROWS.into_iter().for_each(|seed| arms.seeds.deepen(seed));
        let mut luck = sylva_sim::loot::Luck::new(5);
        arms.bag = (0..BAG).map(|_| luck.find(0.5)).collect();
        let bare = Arms::hero();
        let mut dressed = Vec::new();
        for i in 0..24 {
            let mut arms = arms.clone();
            arms.gear = luck.find(1.0);
            arms.bag = (0..BAG).map(|_| luck.find(0.7)).collect();
            Wear::ALL.into_iter().for_each(|wear| { arms.outfit.find(luck.sew(wear, 0.8)); });
            if i % 2 == 0 {
                [Wear::BarkHat, Wear::BarkCloak, Wear::BarkBoots].into_iter().for_each(|wear| arms.outfit.change(wear));
            }
            dressed.push(arms);
        }
        dressed.extend([arms, bare]);
        for page in [Page::Bag, Page::Clothes, Page::Tree, Page::Grow, Page::Pause, Page::Settings, Page::Keys] {
            for (focus, arms) in (0..18).flat_map(|focus| dressed.iter().map(move |arms| (focus, arms))) {
                let menu = Menu { page: Some(page), focus, sure: (focus > 9).then_some(Seed::Frost), ..default() };
                let sheet = sheet(&menu, page, &Seen { arms, at_root: true, may_take: false, settings: &Settings::default(), labels: &Labels::default() });
                for (at, what) in &sheet.things {
                    let (from, to) = match what {
                        What::Text(text, size, _) => (at.x, at.x + letters::width(text) as f32 * size),
                        What::Slab(size, _) => (at.x - size.x / 2.0, at.x + size.x / 2.0),
                        _ => continue,
                    };
                    assert!(from >= -WIDE / 2.0 + 10.0 && to <= WIDE / 2.0 - 10.0 && at.y.abs() < TALL / 2.0 - 8.0, "{page:?}: {what:?} at {at}");
                }
            }
        }
    }

    /// Opens the bag, takes the better staff, changes a key, and leaves without attacking.
    #[test]
    fn the_keyboard_is_enough() {
        let mut app = App::new();
        app.add_message::<CursorMoved>()
            .add_message::<AppExit>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Menu>()
            .init_resource::<Settings>()
            .add_systems(Update, steer);
        app.world_mut().spawn((Camera3d::default(), Projection::default()));
        let hero = app.world_mut().spawn((Player(0), Intent::default())).id();
        let mut arms = Arms::hero();
        arms.bag.insert(0, Gear { power: 15, ..Gear::worn(Weapon::Staff) });
        app.world_mut().resource_mut::<Menu>().settled = true;
        let mut press = |key: KeyCode| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(key);
            app.update();
            let world = app.world_mut();
            // What `draw` does with a camera and meshes.
            let (settings, labels) = (world.resource::<Settings>().clone(), Labels::default());
            let mut menu = world.resource_mut::<Menu>();
            if let Some(page) = menu.page {
                let sheet = sheet(&menu, page, &Seen { arms: &arms, at_root: false, may_take: true, settings: &settings, labels: &labels });
                menu.buttons = sheet.buttons;
            }
            let menu = world.resource::<Menu>();
            let state = (menu.page, menu.focus, menu.is_open() || menu.just_closed);
            let wishes = world.get::<Intent>(hero).unwrap();
            (state.0, state.1, state.2, wishes.hold, wishes.toss, settings.key(Do::Reach))
        };
        assert_eq!((press(KeyCode::KeyI).0, press(KeyCode::ArrowDown).1), (Some(Page::Bag), HAND + 1));
        // Under the seeds is the first of the bag.
        let first = HAND + 1 + Seed::ALL.len();
        assert_eq!(press(KeyCode::ArrowDown).1, first);
        assert_eq!(press(KeyCode::ArrowRight).1, first + 1);
        press(KeyCode::ArrowLeft);
        assert_eq!(press(KeyCode::KeyX).4, Some(0));
        let taken = press(KeyCode::Enter);
        assert_eq!((taken.0, taken.3), (None, Some(0)));
        assert!(taken.2, "the key that closes the board does nothing else");
        assert_eq!(press(KeyCode::Escape).0, Some(Page::Pause));
        press(KeyCode::ArrowDown);
        press(KeyCode::ArrowDown);
        assert_eq!(press(KeyCode::Enter).0, Some(Page::Settings));
        press(KeyCode::ArrowUp);
        for _ in 0..12 {
            press(KeyCode::ArrowDown);
        }
        assert_eq!(press(KeyCode::Enter).0, Some(Page::Keys));
        assert_eq!(press(KeyCode::Escape).0, Some(Page::Settings));
        assert_eq!(press(KeyCode::Escape).0, Some(Page::Pause));
        assert!(press(KeyCode::Escape).0.is_none());
    }
}
