//! The bag, the pause and the settings. The game waits while one of them is open, and
//! lets one tick through whenever something was asked of it.

mod bag;

pub use bag::{Filter, Sort};

use crate::{
    chart::{Chart, Known, Sign, WINDOW, ZOOMS, facing, places, trees},
    board::{BETWEEN, BUTTON, CAPS, Carved, Fade, GAP, GROUP, HEADER, HIGH, LINE, MARGIN, ROW, Sheet, TITLE, What, hang, head, hung, pointed, seen_at, view_of},
    effects::Chips,
    letters,
    look::{BiomeFile, HudMaterial, VEIL_AFTER},
    settings::{Do, Labels, Settings},
    tips, title::Stays, words,
};
use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    light::NotShadowCaster,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use sylva_sim::{
    arms::Weapon,
    mastery::{Feat, Mastery, Perk},
    ending::progress,
    Body, Intent, Place, Player,
    arms::{Arms, Gear, Own, Rank, Seed, Seeds},
    fight::Vitals,
    finds::Lantern,
    loot::{Chest, Fallen, Near, REST_REACH, SETTLED, in_reach},
    region::Regions,
    wear::{Piece, Spot},
    wild,
};
use sylva_worldgen::{Mat, RegionId, World};

pub struct MenuPlugin;

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MenuSystems;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Menu>()
            .add_systems(PostStartup, spawn)
            .add_systems(PreUpdate, (at_root, steer, draw, veil, wait).chain().in_set(MenuSystems).after(bevy::input::InputSystems));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// Everything the hero has: what is on, the seeds, and what is carried.
    Bag,
    /// What the heart-tree keeps: weapons of the other kinds.
    Tree,
    /// What the heart-seed becomes.
    Grow,
    /// What was seen of the world, and the way to other heart-trees.
    Map,
    Pause,
    Settings,
    Keys,
    Sound,
    /// Mastery: what was done with each weapon, and the changes to choose from.
    Feats,
}

#[derive(Resource, Default)]
pub struct Menu {
    pub page: Option<Page>,
    pub focus: usize,
    /// Whose feats are shown, by place in `Weapon::HELD`.
    pub tab: usize,
    /// Waits for the key that will do this.
    listens: Option<Do>,
    /// The mouse belonged to the game before the menu opened.
    had_mouse: bool,
    /// Closed this very frame: the click that did it must not also attack.
    just_closed: bool,
    /// The title screen has the keys, and only lends its settings page.
    pub title: bool,
    /// Asked to leave the journey for the title screen.
    pub leave: bool,
    /// Something was chosen this frame, and the highlight dips.
    pressed: bool,
    /// The hero stands at the root, where weapons of all kinds can be taken.
    at_root: bool,
    /// Out of a fight for long enough to look for another weapon in the bag.
    settled: bool,
    /// Found, and not looked at yet.
    pub fresh: Vec<Gear>,
    pub fresh_clothes: Vec<Piece>,
    /// The bag was just opened, and goes to what is new in it.
    seeks: bool,
    /// What is shown of the bag, and in what order.
    pub filter: Filter,
    pub sort: Sort,
    /// What was new when the bag was opened, which stays in front until then.
    came: (Vec<Gear>, Vec<Piece>),
    /// How far the hero of the bag was turned by hand.
    pub spin: f32,
    /// First row of the bag that is seen, and how many there are.
    pub row: usize,
    rows: usize,
    /// Reached for it.
    asked: bool,
    /// The same for the heart-tree, with a heart-seed to plant.
    plants: bool,
    /// The tree one plants in is the First Tree.
    pub last: bool,
    /// Chosen for the heart-seed, but not planted yet: that cannot be undone.
    pub sure: Option<Seed>,
    /// Heart-trees one can travel to from here.
    leads: Vec<RegionId>,
    buttons: Vec<(Vec2, Vec2, Act)>,
}

impl Menu {
    pub fn is_open(&self) -> bool {
        self.page.is_some()
    }

    /// Something was chosen this frame.
    pub fn pressed(&self) -> bool {
        self.pressed
    }

    /// Keeps nothing of the hero that was.
    pub fn forget(&mut self) {
        *self = Menu { title: self.title, ..default() };
    }

    /// The click or the key that did something else must not also attack.
    pub fn swallow(&mut self) {
        self.just_closed = true;
    }

    pub fn go(&mut self, page: Option<Page>) {
        (self.page, self.focus, self.listens, self.sure) = (page, 0, None, None);
        self.seeks = matches!(page, Some(Page::Bag | Page::Tree));
        (self.row, self.spin) = (0, 0.0);
        self.buttons.clear();
    }

    /// The place in the bag that is chosen, rows out of view included.
    fn held(&self) -> Option<usize> {
        self.focus.checked_sub(SHELF).filter(|i| *i < COLUMNS * ROWS).map(|i| i + self.row * COLUMNS)
    }

    /// Up or down the bag.
    fn scroll(&mut self, way: isize) {
        self.row = self.row.saturating_add_signed(way).min(self.rows.saturating_sub(ROWS));
    }

    fn came(&self, arms: &Arms, own: Own) -> bool {
        match own {
            Own::Gear(which) => arms.bag.get(which).is_some_and(|gear| self.came.0.contains(gear)),
            Own::Folded(which) => arms.folded.get(which).is_some_and(|piece| self.came.1.contains(piece)),
            Own::Worn(_) => false,
        }
    }

    fn is_fresh(&self, arms: &Arms, own: Own) -> bool {
        match own {
            Own::Gear(which) => arms.bag.get(which).is_some_and(|gear| self.fresh.contains(gear)),
            Own::Folded(which) => arms.folded.get(which).is_some_and(|piece| self.fresh_clothes.contains(piece)),
            Own::Worn(_) => false,
        }
    }
}

/// Closed, whoever else has the keys.
pub fn closed_but_title(menu: &Menu) -> bool {
    !menu.is_open() && !menu.just_closed
}

pub fn closed(menu: Res<Menu>) -> bool {
    !menu.is_open() && !menu.just_closed && !menu.title
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Go(Page),
    Close,
    Leave,
    Quit,
    /// Holds, puts on or takes off.
    Use(Own),
    Plant(Seed),
    Travel(RegionId),
    Zoom(i32),
    /// Picks what the heart-seed becomes, then plants it.
    Choose(Seed),
    Grow(Seed),
    Mouse,
    /// All, effects or music: 0, 1 or 2.
    Volume(u8),
    Flip,
    Shake,
    Shadows,
    Smooth,
    Fullscreen,
    Lively,
    Round,
    Tips,
    Bind(Do),
    ResetKeys,
    Filter(Filter),
    Sort(Sort),
    /// Shows the feats of one weapon.
    Tab(usize),
    /// Takes a change of mastery: the feat, and 0 for neither, 1 or 2.
    Pick(u8, u8),
    /// Only there to be looked at.
    Look,
}

/// Buttons of the bag, in their order: the way out, the weapon in hand, what is worn, the seeds,
/// then everything that is carried.
const HAND: usize = 1;
const WORN: usize = HAND + 1;
const SEEDS: usize = WORN + Spot::ALL.len();
const SHELF: usize = SEEDS + Seed::ALL.len();
const COLUMNS: usize = 4;
/// Rows of the bag that are seen at once.
const ROWS: usize = 5;
/// Buttons of the map before its heart-trees.
const TREES: usize = 3;

#[derive(Component, Default)]
struct Hung {
    sheet: Option<Sheet<Act>>,
    page: Option<Page>,
    fade: Fade,
    ink: Handle<HudMaterial>,
    pane: Handle<HudMaterial>,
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

/// The highlight, and the line of gold under it.
#[derive(Component)]
struct Mark(bool);

/// Darkens the world behind the board.
#[derive(Component)]
struct Veil;

/// Between the board and what is close to the camera.
const VEIL_AWAY: f32 = 0.45;

/// How wide and high each board is: as high as what it holds. The bag says its own.
fn size(page: Page) -> Vec2 {
    let (wide, high) = match page {
        Page::Bag | Page::Tree => (bag::WIDEST, HIGH),
        Page::Pause => (224.0, 180.0 + BUTTON + GAP),
        Page::Feats => (440.0, FEATS_HIGH),
        Page::Settings => (360.0, 247.0),
        Page::Sound => (360.0, 111.0),
        Page::Keys => (440.0, 238.0),
        Page::Map => (WINDOW.x + 2.0 + 2.0 * MARGIN, 352.0),
        // Five cards, the longest that a seed has to say, and the way to plant it.
        Page::Grow => (440.0, 212.0),
    };
    Vec2::new(wide, high)
}

/// The header, the three weapons, four feats of two lines each, and a line of help.
const FEATS_HIGH: f32 = HEADER + BUTTON + GROUP + 4.0 * (CAPS + BETWEEN + BUTTON) + 3.0 * GROUP + GROUP + CAPS + MARGIN;

/// The width that must always fit in the window.
fn wide(page: Option<Page>) -> f32 {
    match page {
        // The bag takes the whole view, and narrows with it.
        Some(Page::Bag | Page::Tree) => bag::NARROWEST + 2.0 * MARGIN,
        Some(page) => size(page).x + 20.0,
        None => 460.0,
    }
}

fn spawn(
    mut commands: Commands,
    camera: Single<Entity, With<Camera3d>>,
    chips: Res<Chips>,
    mut huds: ResMut<Assets<HudMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut veils: ResMut<Assets<StandardMaterial>>,
    mut carved: ResMut<Carved>,
) {
    let ink = huds.add(HudMaterial::default());
    let pane = carved.pane(&ink, &mut huds);
    commands.spawn((Stays, Hung { ink: ink.clone(), pane, ..default() }, Transform::from_scale(Vec3::ZERO), Visibility::default(), ChildOf(*camera))).with_children(|board| {
        board.spawn((Leaf, Transform::default(), Visibility::default()));
        for (under, mat) in [(false, Mat::LacquerMarked), (true, Mat::Gold)] {
            board.spawn((Mark(under), chips.of(mat), MeshMaterial3d(ink.clone()), Transform::from_scale(Vec3::ZERO), NotShadowCaster));
        }
    });
    // Too small to be seen until it is needed, but drawn, so that its shader is ready.
    commands.spawn((
        Stays,
        Veil,
        Mesh3d(meshes.add(Rectangle::new(2.0, 2.0))),
        MeshMaterial3d(veils.add(StandardMaterial { unlit: true, fog_enabled: false, alpha_mode: AlphaMode::Blend, base_color: Color::NONE, depth_bias: VEIL_AFTER, ..default() })),
        Transform::from_xyz(0.0, 0.0, -VEIL_AWAY).with_scale(Vec3::splat(0.0001)),
        NotShadowCaster,
        ChildOf(*camera),
    ));
}

/// A button, which the highlight covers when it is chosen.
fn button(sheet: &mut Sheet<Act>, at: Vec2, size: Vec2, label: &str, act: Act) {
    sheet.add(at.x, at.y, 6.5, What::Card(size, Mat::LacquerLit, Mat::Malachite));
    sheet.centred(at.x, at.y - CAPS / 2.0, 1.0, Mat::Silk, label);
    sheet.buttons.push((at, size, act));
}

/// A button that stays lit while it is the one that is chosen.
fn tab(sheet: &mut Sheet<Act>, at: Vec2, size: Vec2, label: &str, lit: bool, act: Act) {
    let (ground, edge) = if lit { (Mat::Malachite, Mat::Gold) } else { (Mat::LacquerLit, Mat::Malachite) };
    sheet.add(at.x, at.y, 6.5, What::Card(size, ground, edge));
    sheet.centred(at.x, at.y - CAPS / 2.0, 1.0, if matches!(act, Act::Look) { Mat::SilkDim } else { Mat::Silk }, label);
    sheet.buttons.push((at, size, act));
}

/// What is chosen from the header, from the right edge of the board leftwards. Says where the
/// next one ends.
fn action(sheet: &mut Sheet<Act>, right: f32, high: f32, wide: f32, label: &str, act: Act) -> f32 {
    button(sheet, Vec2::new(right - wide / 2.0, head(high)), Vec2::new(wide, TITLE), label, act);
    right - wide - BETWEEN
}

/// How wide the value of a setting and the name of a key are.
const VALUE: f32 = 80.0;

/// Something to set, to be read across: its name, what it is at, and a faint line under both.
/// The whole row is the button, and is lit from edge to edge.
fn row(sheet: &mut Sheet<Act>, left: f32, wide: f32, y: f32, label: &str, value: &str, act: Act) {
    let right = left + wide;
    sheet.add(left + wide / 2.0, y - ROW / 2.0 + 0.5, 6.3, What::Slab(Vec2::new(wide, 1.0), Mat::LacquerLit));
    sheet.text(left + GAP, y - CAPS / 2.0, 1.0, Mat::Silk, label);
    sheet.add(right - VALUE / 2.0, y, 6.5, What::Card(Vec2::new(VALUE, TITLE), Mat::LacquerLit, Mat::Malachite));
    sheet.centred(right - VALUE / 2.0, y - CAPS / 2.0, 1.0, Mat::Silk, value);
    sheet.buttons.push((Vec2::new(left + wide / 2.0, y), Vec2::new(wide, BUTTON), act));
}

struct Seen<'a> {
    arms: &'a Arms,
    at_root: bool,
    may_take: bool,
    settings: &'a Settings,
    labels: &'a Labels,
    map: Option<&'a Map>,
    /// The most health and stamina the hero has.
    hero: (f32, f32),
    mastery: Option<&'a Mastery>,
    /// How wide the view is, in points.
    wide: f32,
}

/// All that the map shows, in points from the middle of the board.
#[derive(Default)]
struct Map {
    picture: u32,
    trees: Vec<(RegionId, Vec2, Known)>,
    /// Friends, the hero, and where they were beaten.
    signs: Vec<(Sign, Vec2)>,
    /// The region the hero is in, and whether they can leave for another one.
    here: RegionId,
    may: bool,
    /// Names of the regions, and metres to their heart-tree, in the order of `trees`.
    names: Vec<(&'static str, f32)>,
    /// What is told of each, in the same order (`words::about`).
    about: Vec<Vec<(bool, String)>>,
    widest: bool,
    closest: bool,
}

/// Where the map is on its board, above the five lines about a region.
const MAP: Vec2 = Vec2::new(0.0, 17.0);

fn map(chart: &Chart, place: &World, regions: &Regions, hero: (&Body, &Vitals), found: Seeds, friends: &[Vec3]) -> Map {
    let (body, vitals) = hero;
    let (at, scale) = (body.at.xz(), ZOOMS[chart.zoom]);
    let to_board = |p: Vec2| MAP + (p - at) * Vec2::new(1.0, -1.0) / scale;
    let inside = |p: &Vec2| ((*p - MAP).abs() * 2.0 + 14.0).cmplt(WINDOW).all();
    let known: Vec<_> = trees(&place.terrain, regions, chart, at, WINDOW.length() / 2.0 * scale).into_iter().filter(|(_, heart, _)| inside(&to_board(*heart))).collect();
    let mut signs: Vec<(Sign, Vec2)> = friends.iter().map(|friend| (Sign::Friend, friend.xz())).collect();
    signs.extend(chart.fell.map(|fell| (Sign::Fell, fell.xz())));
    signs.extend(places(&place.terrain, regions, chart, at, WINDOW.length() / 2.0 * scale).into_iter().map(|spot| (spot.sign, spot.at.xz())));
    signs.push((facing(body.yaw), at));
    // Once the first planting has told where it lies, the First Tree is on the edge of any map.
    let first = place.terrain.first_tree();
    let tree = to_board(place.terrain.heart(first));
    if progress(regions, first).planted > 0 && !inside(&tree) {
        let way = tree - MAP;
        let share = ((WINDOW / 2.0 - 9.0) / way.abs().max(Vec2::splat(1.0))).min_element();
        signs.push((Sign::Tree, at + (way * share) * Vec2::new(1.0, -1.0) * scale));
    }
    Map {
        picture: chart.count,
        names: known.iter().map(|(id, heart, _)| (words::land(place.terrain.character(*id)), heart.distance(at))).collect(),
        about: known.iter().map(|(id, ..)| words::about(&place.terrain, regions, found, *id)).collect(),
        trees: known.into_iter().map(|(id, heart, known)| (id, to_board(heart), known)).collect(),
        signs: signs.into_iter().map(|(sign, p)| (sign, to_board(p))).filter(|(_, p)| inside(p)).collect(),
        here: place.around(body.at).id,
        may: wild::may_travel(place, regions, body, vitals),
        widest: chart.zoom + 1 == ZOOMS.len(),
        closest: chart.zoom == 0,
    }
}

fn sheet(menu: &Menu, page: Page, seen: &Seen) -> Sheet<Act> {
    let mut out = Sheet::default();
    if matches!(page, Page::Bag | Page::Tree) {
        bag::lay(&mut out, menu, seen, page == Page::Tree);
        return out;
    }
    let Vec2 { x: width, y: high } = size(page);
    out.add(0.0, 0.0, 0.0, What::Wood(Vec2::new(width, high)));
    // The edges of everything on the board.
    let (left, right, low) = (MARGIN - width / 2.0, width / 2.0 - MARGIN, MARGIN - high / 2.0);
    let inner = right - left;
    match page {
        Page::Bag | Page::Tree => {}
        Page::Grow => {
            let top = out.header(width, high, if menu.last { "What will the world become?" } else { "What will this forest become?" });
            action(&mut out, right, high, 50.0, "Close", Act::Close);
            let found = |seed: Seed| seen.arms.found.has(seed);
            // The one that was chosen, or else the one that is pointed at. The first button closes.
            let shown = menu.sure.or(menu.focus.checked_sub(1).and_then(|i| Seed::ALL.get(i).copied())).unwrap_or(Seed::ALL.into_iter().find(|seed| found(*seed)).unwrap_or(Seed::Frost));
            let card = Vec2::new((inner - 4.0 * GAP) / 5.0, 60.0);
            for (i, seed) in Seed::ALL.into_iter().enumerate() {
                let at = Vec2::new(left + card.x / 2.0 + i as f32 * (card.x + GAP), top - card.y / 2.0);
                let rank = if menu.sure == Some(seed) { Rank::Rare } else { Rank::Worn };
                bag::cell(&mut out, at, card, rank, if found(seed) { Act::Choose(seed) } else { Act::Look });
                out.add(at.x, at.y + 8.0, 14.0, if found(seed) { What::Kept(seed, 30.0) } else { What::Shade(seed, 30.0) });
                out.centred(at.x, at.y - 23.0, 1.0, Mat::Silk, if found(seed) { words::seed(seed) } else { "Unknown" });
            }
            let mut y = top - card.y - GROUP - CAPS;
            let (beside, room) = (left + 100.0, inner - 100.0);
            if found(shown) && menu.last {
                // One law for the whole world, on top of what it does to this ground.
                out.text(left, y, 1.0, Mat::SilkDim, "Everywhere");
                out.wrapped(beside, y, room, Mat::Silk, words::law(shown));
            } else if found(shown) {
                for (name, says) in words::region(shown, seen.arms.seeds.trees(shown) + 1) {
                    out.text(left, y, 1.0, Mat::SilkDim, name);
                    y = out.wrapped(beside, y, room, Mat::Silk, &says) - BETWEEN;
                }
            } else {
                out.wrapped(left, y, inner, Mat::SilkDim, words::clue(shown));
            }
            let row = low + BUTTON / 2.0;
            match menu.sure {
                Some(seed) => {
                    out.text(left, row - CAPS / 2.0, 1.0, Mat::SilkDim, "This cannot be undone. You keep your seed.");
                    button(&mut out, Vec2::new(right - 74.0, row), Vec2::new(148.0, BUTTON), &format!("Plant {} for good", words::seed(seed)), Act::Grow(seed));
                }
                None => out.centred(0.0, row - CAPS / 2.0, 1.0, Mat::SilkDim, "Choose one of the seeds you have found. You will keep it."),
            }
        }
        Page::Map => {
            let Some(map) = seen.map else { return out };
            out.header(width, high, "Map");
            let end = action(&mut out, right, high, 50.0, "Close", Act::Close);
            let end = action(&mut out, end, high, TITLE, "+", if map.closest { Act::Look } else { Act::Zoom(-1) });
            action(&mut out, end, high, TITLE, "-", if map.widest { Act::Look } else { Act::Zoom(1) });
            out.add(MAP.x, MAP.y, 5.6, What::Slab(WINDOW + 2.0, Mat::Malachite));
            out.add(MAP.x, MAP.y, 5.72, What::Slab(WINDOW, Mat::Path));
            out.add(MAP.x, MAP.y, 6.25, What::Map(map.picture));
            for (id, at, known) in &map.trees {
                out.add(at.x, at.y, 10.0, match known {
                    Known::Afar => What::Sign(Sign::Afar, 1.2),
                    Known::Reached => What::Sign(Sign::Tree, 1.2),
                    Known::Planted(seed) => What::Kept(*seed, 15.0),
                });
                out.buttons.push((*at, Vec2::splat(17.0), Act::Travel(*id)));
            }
            for (i, (sign, at)) in map.signs.iter().enumerate() {
                out.add(at.x, at.y, 13.0 + i as f32 * 0.1, What::Sign(*sign, 1.0));
            }
            let line = MAP.y - WINDOW.y / 2.0 - 1.0 - GROUP - CAPS;
            let chosen = menu.focus.checked_sub(TREES).filter(|i| *i < map.trees.len());
            let Some(((id, _, known), (name, far))) = chosen.and_then(|i| map.trees.get(i).zip(map.names.get(i))) else {
                out.text(left, line, 1.0, Mat::Silk, "Heart-trees you have reached lead to each other.");
                out.text(left, line - LINE, 1.0, Mat::SilkDim, if map.may { "Choose where to go." } else { "Go back to one of them to travel." });
                out.text(left, line - 2.0 * LINE, 1.0, Mat::SilkDim, "Point at a heart-tree to read what its region holds.");
                return out;
            };
            // A small sheet for the region: its land and how to get there, then what it holds.
            out.text(left, line, 1.0, Mat::Silk, format!("{name}, {:.0} m away", (far / 10.0).round() * 10.0));
            let (mat, help) = match known {
                _ if *id == map.here => (Mat::SilkDim, "You are here."),
                Known::Afar => (Mat::SilkDim, "You have not been there."),
                _ if map.may => (Mat::Silk, "Click to travel there."),
                _ => (Mat::SilkDim, "Travel from a heart-tree."),
            };
            out.text(right - letters::width(help) as f32, line, 1.0, mat, help);
            for (i, (dim, says)) in chosen.and_then(|i| map.about.get(i)).into_iter().flatten().enumerate() {
                out.text(left, line - (i + 1) as f32 * LINE, 1.0, if *dim { Mat::SilkDim } else { Mat::Silk }, says.as_str());
            }
        }
        Page::Pause => {
            let top = out.header(width, high, "Paused");
            let pitch = BUTTON + GAP;
            for (i, (label, act)) in [("Continue", Act::Close), ("Bag", Act::Go(Page::Bag)), ("Map", Act::Go(Page::Map)), ("Feats", Act::Go(Page::Feats)), ("Settings", Act::Go(Page::Settings))].into_iter().enumerate() {
                button(&mut out, Vec2::new(0.0, top - BUTTON / 2.0 - i as f32 * pitch), Vec2::new(inner, BUTTON), label, act);
            }
            // The two ways out, a group apart, as wide together as the others.
            let row = top - 5.0 * pitch + GAP - GROUP - BUTTON / 2.0;
            let half = (inner - BETWEEN) / 2.0;
            for (x, label, act) in [(left + half / 2.0, "Leave to title", Act::Leave), (right - half / 2.0, "Quit the game", Act::Quit)] {
                button(&mut out, Vec2::new(x, row), Vec2::new(half, BUTTON), label, act);
            }
            out.centred(0.0, low, 1.0, Mat::SilkDim, "Your progress is always saved.");
        }
        Page::Feats => {
            let top = out.header(width, high, "Feats");
            action(&mut out, right, high, 50.0, "Back", Act::Go(Page::Pause));
            let third = (inner - 2.0 * GAP) / 3.0;
            let shown = Weapon::HELD[menu.tab.min(2)];
            for (i, weapon) in Weapon::HELD.into_iter().enumerate() {
                let at = Vec2::new(left + third / 2.0 + i as f32 * (third + GAP), top - BUTTON / 2.0);
                let name = ["Staff", "Daggers", "Sword and shield"][i];
                tab(&mut out, at, Vec2::new(third, BUTTON), name, weapon == shown, Act::Tab(i));
            }
            let mut y = top - BUTTON - GROUP;
            let half = (inner - BETWEEN) / 2.0;
            let none = Mastery::default();
            let mastery = seen.mastery.unwrap_or(&none);
            for feat in Feat::of(shown) {
                out.text(left, y - CAPS, 1.0, Mat::Silk, words::feat(feat));
                let (far, asks) = mastery.progress(feat);
                let progress = if mastery.has_done(feat) {
                    "done".to_string()
                } else if asks == 1 {
                    "not yet".to_string()
                } else {
                    format!("{far} of {asks}")
                };
                out.text(right - letters::width(&progress) as f32, y - CAPS, 1.0, Mat::SilkDim, progress);
                for (i, perk) in Perk::of(feat).into_iter().enumerate() {
                    let at = Vec2::new(left + half / 2.0 + i as f32 * (half + BETWEEN), y - CAPS - BETWEEN - BUTTON / 2.0);
                    let pick = i as u8 + 1;
                    let taken = mastery.pick(feat) == pick;
                    let act = if mastery.has_done(feat) { Act::Pick(feat as u8, if taken { 0 } else { pick }) } else { Act::Look };
                    tab(&mut out, at, Vec2::new(half, BUTTON), words::perk(perk), taken, act);
                }
                y -= CAPS + BETWEEN + BUTTON + GROUP;
            }
            let help = if seen.at_root { "By a great tree, choose and change freely." } else { "A choice is changed by a great tree." };
            out.centred(0.0, low, 1.0, Mat::SilkDim, help);
        }
        Page::Settings => {
            let set = seen.settings;
            let top = out.header(width, high, "Settings");
            action(&mut out, right, high, 50.0, "Back", Act::Go(Page::Pause));
            let word = |on: bool| if on { "Yes" } else { "No" }.to_string();
            let rows = [
                ("Mouse speed", format!("< {:.0}% >", set.mouse * 100.0), Act::Mouse),
                ("Invert the camera, up and down", word(set.flip), Act::Flip),
                ("Shake the camera on hits", word(set.shake), Act::Shake),
                ("Shadows (the game runs faster without)", word(set.shadows), Act::Shadows),
                ("Smooth edges (the game runs faster without)", word(set.smooth), Act::Smooth),
                ("Full screen", word(set.fullscreen), Act::Fullscreen),
                ("Animate the menus", word(set.lively), Act::Lively),
                ("Small round map in the corner", word(set.round), Act::Round),
                ("Teach the keys while playing", word(set.taught < tips::COUNT || set.moments != tips::ALL_MOMENTS || set.goals), Act::Tips),
            ];
            for (i, (label, value, act)) in rows.into_iter().enumerate() {
                row(&mut out, left, inner, top - ROW / 2.0 - i as f32 * ROW, label, &value, act);
            }
            let half = (inner - BETWEEN) / 2.0;
            button(&mut out, Vec2::new(left + half / 2.0, low + BUTTON / 2.0), Vec2::new(half, BUTTON), "Sound", Act::Go(Page::Sound));
            button(&mut out, Vec2::new(right - half / 2.0, low + BUTTON / 2.0), Vec2::new(half, BUTTON), "Change the keys", Act::Go(Page::Keys));
        }
        Page::Sound => {
            let set = seen.settings;
            let top = out.header(width, high, "Sound");
            action(&mut out, right, high, 50.0, "Back", Act::Go(Page::Settings));
            let rows = [("Everything", set.volume_all), ("What happens", set.volume_effects), ("Music", set.volume_music)];
            for (i, (label, volume)) in rows.into_iter().enumerate() {
                row(&mut out, left, inner, top - ROW / 2.0 - i as f32 * ROW, label, &format!("< {:.0}% >", volume * 100.0), Act::Volume(i as u8));
            }
        }
        Page::Keys => {
            let top = out.header(width, high, "Keys");
            // The keys come first among the buttons, then the header from left to right.
            let column = (inner - BETWEEN) / 2.0;
            let back = right - 50.0 - BETWEEN;
            button(&mut out, Vec2::new(back - 41.0, head(high)), Vec2::new(82.0, TITLE), "Start over", Act::ResetKeys);
            action(&mut out, right, high, 50.0, "Back", Act::Go(Page::Settings));
            for (i, (what, label, _)) in Do::ALL.into_iter().enumerate() {
                let (x, y) = (left + (i / 9) as f32 * (column + BETWEEN), top - ROW / 2.0 - (i % 9) as f32 * ROW);
                let key = if menu.listens == Some(what) { "Press a key".into() } else { seen.labels.of(seen.settings.key(what)) };
                row(&mut out, x, column, y, label, &key, Act::Bind(what));
            }
            out.centred(0.0, low, 1.0, Mat::SilkDim, "The mouse buttons always attack, and the arrows turn the camera.");
        }
    }
    out
}

/// The closest button in a direction.
pub fn next<A>(buttons: &[(Vec2, Vec2, A)], focus: usize, way: Vec2) -> usize {
    let Some((from, ..)) = buttons.get(focus) else { return 0 };
    let cost = |at: Vec2| {
        let gap = at - *from;
        // Sideways, what stands on the same line matters more than what is near.
        let aside = if way.x == 0.0 { 2.0 } else { 4.0 };
        (gap.dot(way) > 1.0).then(|| gap.dot(way) + gap.perp_dot(way).abs() * aside)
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
    (place, regions): (Res<Place>, Res<Regions>),
    heroes: Query<(&Player, &Body, &Vitals, &Arms)>,
    (chests, lanterns): (Query<(Entity, &Chest)>, Query<(Entity, &Lantern)>),
    fallen: Query<(Entity, &Fallen)>,
    mut menu: ResMut<Menu>,
) {
    let Some((_, body, vitals, arms)) = heroes.iter().find(|(player, ..)| **player == Player(0)) else { return };
    menu.at_root = body.at.distance(place.0.around(body.at).rest) < REST_REACH && !vitals.is_down();
    menu.settled = vitals.calm >= SETTLED;
    // The feats open on what is in hand.
    if menu.page != Some(Page::Feats) {
        menu.tab = Weapon::HELD.iter().position(|kind| *kind == arms.weapon()).unwrap_or(0);
    }
    let near = in_reach(body.at, place.0.around(body.at).rest, Some(place.0.around(body.at).heart_tree), chests.iter(), fallen.iter(), lanterns.iter());
    let asked = !menu.is_open() && settings.just_pressed(&keys, Do::Reach);
    menu.asked = asked && menu.at_root && near == Some(Near::Root);
    menu.plants = asked && near == Some(Near::Tree) && !vitals.is_down() && regions.awaits(arms, place.0.around(body.at)).is_some();
    menu.last = place.0.around(body.at).id == place.0.terrain.first_tree();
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
    (mut chart, wheel, motion): (ResMut<Chart>, Res<AccumulatedMouseScroll>, Option<Res<AccumulatedMouseMotion>>),
    mut exit: MessageWriter<AppExit>,
) {
    let menu = &mut *menu;
    let was = menu.page;
    (menu.just_closed, menu.pressed) = (false, false);
    let bag = settings.just_pressed(&keys, Do::Bag);
    let maps = settings.just_pressed(&keys, Do::Map);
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
        None if menu.title => {}
        None if escape => menu.go(Some(Page::Pause)),
        None if menu.asked => {
            menu.go(Some(Page::Tree));
            menu.focus = SHELF;
        }
        None if menu.plants => {
            menu.go(Some(Page::Grow));
            menu.focus = 1;
        }
        None if bag => {
            menu.go(Some(Page::Bag));
            menu.focus = HAND;
        }
        None if maps => menu.go(Some(Page::Map)),
        None => {}
        Some(page) if escape => menu.go(match page {
            Page::Settings => Some(Page::Pause),
            Page::Keys | Page::Sound => Some(Page::Settings),
            _ => None,
        }),
        Some(Page::Bag | Page::Tree | Page::Grow) if bag || settings.just_pressed(&keys, Do::Reach) => menu.go(None),
        Some(Page::Map) if maps => menu.go(None),
        Some(page) => {
            if page == Page::Map && wheel.delta.y != 0.0 {
                chosen = Some(Act::Zoom(if wheel.delta.y > 0.0 { -1 } else { 1 }));
            }
            let ways = [(KeyCode::ArrowUp, Vec2::Y), (KeyCode::ArrowDown, Vec2::NEG_Y), (KeyCode::ArrowLeft, Vec2::NEG_X), (KeyCode::ArrowRight, Vec2::X)];
            if matches!(page, Page::Bag | Page::Tree) && wheel.delta.y != 0.0 {
                menu.scroll(if wheel.delta.y > 0.0 { -1 } else { 1 });
            }
            // Left and right change the value of these, instead of leaving them.
            let slider = menu.buttons.get(menu.focus).map(|(.., act)| *act).filter(|act| matches!(act, Act::Mouse | Act::Volume(_)));
            for (key, way) in ways {
                if keys.just_pressed(key) {
                    if slider.is_some() && way.x != 0.0 {
                        (chosen, step) = (slider, way.x);
                    } else {
                        // Over the edge of what is seen, the bag follows.
                        let row = menu.focus.checked_sub(SHELF).filter(|i| matches!(page, Page::Bag | Page::Tree) && *i < COLUMNS * ROWS).map(|i| i / COLUMNS);
                        let edge = way.y > 0.0 && row == Some(0) && menu.row > 0 || way.y < 0.0 && row == Some(ROWS - 1) && menu.row + ROWS < menu.rows;
                        if edge {
                            menu.scroll(-way.y as isize);
                            continue;
                        }
                        menu.focus = next(&menu.buttons, menu.focus, way);
                    }
                }
            }
            // The mouse only takes over when it moves.
            let over = windows.single().ok().and_then(|(window, _)| {
                let at = window.cursor_position()? / window.size();
                Some(pointed(view_of(&projection), wide(menu.page), at))
            });
            let under = over.and_then(|over| menu.buttons.iter().position(|(at, size, _)| ((over - *at).abs() * 2.0).cmplt(*size).all()));
            if moved.read().count() > 0
                && let Some(under) = under
            {
                menu.focus = under;
            }
            // Dragged around the hero of the bag, they turn.
            if matches!(page, Page::Bag | Page::Tree)
                && mouse.pressed(MouseButton::Left)
                && under.is_none()
                && over.is_some_and(|over| ((over - bag::DRAGS.0).abs() * 2.0).cmplt(bag::DRAGS.1).all())
                && let Some(motion) = &motion
            {
                menu.spin += motion.delta.x * 0.012;
            }
            let clicked = mouse.just_pressed(MouseButton::Left) && under.is_some();
            if clicked || keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space) {
                menu.focus = under.filter(|_| clicked).unwrap_or(menu.focus);
                chosen = menu.buttons.get(menu.focus).map(|(.., act)| *act);
                if let (true, Some(over), Some((at, ..))) = (clicked, over, menu.buttons.get(menu.focus)) {
                    // The left half of the value lowers it, anywhere else on the row raises it.
                    let value = at.x + size(page).x / 2.0 - MARGIN - VALUE / 2.0;
                    step = if (value - VALUE / 2.0..value).contains(&over.x) { -1.0 } else { 1.0 };
                }
            }
            let throws = mouse.just_pressed(MouseButton::Right) && under == Some(menu.focus) || keys.just_pressed(KeyCode::KeyX);
            if matches!(page, Page::Bag | Page::Tree)
                && throws
                && let Some((.., Act::Use(own))) = menu.buttons.get(menu.focus)
            {
                wish(&mut heroes, |intent| intent.toss = Some(*own));
            }
        }
    }
    moved.clear();
    menu.pressed = chosen.is_some_and(|act| act != Act::Look && (menu.at_root || menu.settled || !matches!(act, Act::Use(_) | Act::Plant(_))));

    match chosen {
        None | Some(Act::Look) => {}
        Some(Act::Go(page)) => {
            menu.go(Some(page));
            menu.focus = match page {
                Page::Bag => HAND,
                Page::Tree => SHELF,
                _ => 0,
            };
        }
        Some(Act::Close) => menu.go(None),
        Some(Act::Leave) => {
            menu.go(None);
            menu.leave = true;
        }
        Some(Act::Quit) => drop(exit.write(AppExit::Success)),
        Some(Act::Use(own)) if menu.at_root || menu.settled => {
            wish(&mut heroes, |intent| intent.hold = Some(own));
            // The board leaves, to see the hero take a weapon. Clothes have three places to fill.
            if matches!(own, Own::Gear(_)) {
                menu.go(None);
            }
        }
        Some(Act::Use(_)) => {}
        Some(Act::Plant(seed)) if menu.at_root || menu.settled => wish(&mut heroes, |intent| intent.plant = Some(seed)),
        Some(Act::Plant(_)) => {}
        Some(Act::Zoom(way)) => chart.zoom = chart.zoom.saturating_add_signed(way as isize).min(ZOOMS.len() - 1),
        Some(Act::Travel(to)) => {
            if menu.leads.contains(&to) {
                wish(&mut heroes, |intent| intent.travel = Some(to));
                menu.go(None);
            }
        }
        // On to the button that plants it.
        Some(Act::Choose(seed)) => (menu.sure, menu.focus) = (Some(seed), 1 + Seed::ALL.len()),
        Some(Act::Grow(seed)) => {
            wish(&mut heroes, |intent| intent.grow = Some(seed));
            menu.go(None);
        }
        Some(Act::Tab(tab)) => menu.tab = tab,
        Some(Act::Pick(feat, pick)) => wish(&mut heroes, |intent| intent.choose = Some((feat, pick))),
        Some(Act::Mouse) => settings.mouse = ((settings.mouse * 10.0 + step).round() / 10.0).clamp(0.2, 3.0),
        Some(Act::Volume(which)) => {
            let volume = match which {
                0 => &mut settings.volume_all,
                1 => &mut settings.volume_effects,
                _ => &mut settings.volume_music,
            };
            *volume = ((*volume * 10.0 + step).round() / 10.0).clamp(0.0, 1.0);
        }
        Some(Act::Flip) => settings.flip ^= true,
        Some(Act::Shake) => settings.shake ^= true,
        Some(Act::Shadows) => settings.shadows ^= true,
        Some(Act::Smooth) => settings.smooth ^= true,
        Some(Act::Fullscreen) => settings.fullscreen ^= true,
        Some(Act::Lively) => settings.lively ^= true,
        Some(Act::Round) => settings.round ^= true,
        Some(Act::Tips) => {
            let teaching = settings.taught < tips::COUNT || settings.moments != tips::ALL_MOMENTS || settings.goals;
            (settings.taught, settings.moments) = if teaching { (tips::COUNT, tips::ALL_MOMENTS) } else { (0, 0) };
            settings.goals = !teaching;
        }
        Some(Act::Bind(what)) => menu.listens = Some(what),
        Some(Act::ResetKeys) => settings.reset_keys(),
        Some(Act::Filter(filter)) => (menu.filter, menu.row) = (filter, 0),
        Some(Act::Sort(sort)) => (menu.sort, menu.row) = (sort, 0),
    }

    // There is no pause on the title screen: back from the settings is back to it.
    if menu.title && menu.page == Some(Page::Pause) {
        menu.go(None);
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
fn wish(heroes: &mut Query<(&Player, &mut Intent)>, wants: impl FnOnce(&mut Intent)) {
    if let Some((_, mut intent)) = heroes.iter_mut().find(|(player, _)| **player == Player(0)) {
        wants(&mut intent);
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn draw(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut menu: ResMut<Menu>,
    (settings, labels): (Res<Settings>, Res<Labels>),
    heroes: Query<(&Player, &Arms, &Body, &Vitals, Option<&Mastery>)>,
    (mut chart, place, regions): (ResMut<Chart>, Res<Place>, Res<Regions>),
    projection: Single<&Projection, With<Camera3d>>,
    mut board: Single<(&mut Hung, &mut Transform)>,
    leaf: Single<Entity, With<Leaf>>,
    mut marks: Query<(&Mark, &mut Transform), Without<Hung>>,
    mut carved: ResMut<Carved>,
    mut meshes: ResMut<Assets<Mesh>>,
    chips: Res<Chips>,
    mut huds: ResMut<Assets<HudMaterial>>,
) {
    let (board, drawn) = &mut *board;
    let Some((_, arms, body, vitals, mastery)) = heroes.iter().find(|(player, ..)| **player == Player(0)) else { return };
    let map = (menu.page == Some(Page::Map)).then(|| {
        chart.draw(place.0.terrain, body.at.xz(), &mut carved, &mut meshes);
        let friends: Vec<Vec3> = heroes.iter().filter(|(player, ..)| **player != Player(0)).map(|(_, _, friend, _, _)| friend.at).collect();
        map(&chart, &place.0, &regions, (body, vitals), arms.found, &friends)
    });
    menu.leads = map.as_ref().filter(|map| map.may).map_or(Vec::new(), |map| map.trees.iter().filter(|(id, _, known)| *known != Known::Afar && *id != map.here).map(|(id, ..)| *id).collect());
    let seen = Seen { arms, at_root: menu.at_root, may_take: menu.at_root || menu.settled, settings: &settings, labels: &labels, map: map.as_ref(), hero: (vitals.health_most, vitals.stamina_most), mastery, wide: { let view = view_of(&projection); view.x / view.y * HIGH } };
    carved.spin = menu.spin;
    let (lively, dt) = (settings.lively, time.delta_secs().min(0.05));
    let mut jumps = !lively;

    if let Some(turn) = &mut board.turn {
        turn.age += dt / TURNS_IN;
    }
    if let Some(page @ (Page::Bag | Page::Tree)) = menu.page {
        let tree = page == Page::Tree;
        // Nothing is new that was dropped or taken.
        if menu.fresh.iter().any(|gear| !arms.bag.contains(gear)) || menu.fresh_clothes.iter().any(|piece| !arms.folded.contains(piece)) {
            menu.fresh.retain(|gear| arms.bag.contains(gear));
            menu.fresh_clothes.retain(|piece| arms.folded.contains(piece));
        }
        let seeks = std::mem::take(&mut menu.seeks);
        if seeks {
            menu.came = (menu.fresh.clone(), menu.fresh_clothes.clone());
        }
        let shelf = bag::shelf(&menu, arms, tree);
        let rows = bag::places(&menu, arms, tree, shelf.len()).div_ceil(COLUMNS);
        if menu.rows != rows {
            menu.rows = rows;
            menu.scroll(0);
        }
        let fresh = |entry: &bag::Entry| matches!(entry, bag::Entry::Own(own) if menu.is_fresh(arms, *own));
        if seeks && let Some(first) = shelf.iter().position(fresh) {
            menu.row = (first / COLUMNS).saturating_sub(ROWS - 1);
            menu.focus = SHELF + first - menu.row * COLUMNS;
        }
        if let Some(bag::Entry::Own(own)) = menu.held().and_then(|i| shelf.get(i).copied())
            && menu.is_fresh(arms, own)
        {
            match own {
                Own::Gear(which) => menu.fresh.retain(|gear| *gear != arms.bag[which]),
                Own::Folded(which) => menu.fresh_clothes.retain(|piece| *piece != arms.folded[which]),
                Own::Worn(_) => {}
            }
        }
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
        marks.iter_mut().for_each(|(_, mut mark)| mark.scale = Vec3::ZERO);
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
        // Inside the line of what it covers.
        let size = *size - 2.0 - board.press * 4.0;
        for (mark, mut drawn) in &mut marks {
            let (at, size) = match mark.0 {
                false => (*at, size),
                // A tab is underlined already.
                true => (*at - Vec2::Y * (size.y / 2.0 - 1.0), Vec2::new((size.x - 8.0).max(0.0), 1.5)),
            };
            let z = if mark.0 { 7.7 } else { 7.4 };
            let (at, size) = ((at * shrink).extend(z), (size * shrink).extend(1.0));
            drawn.translation = drawn.translation.lerp(at, near);
            drawn.scale = drawn.scale.lerp(size, near.max(if menu.pressed { 1.0 } else { 0.0 }));
        }
    }

    board.fade.go(menu.is_open(), lively, dt);
    board.fade.paint(&board.ink, &mut huds);
    board.fade.paint(&board.pane, &mut huds);
    **drawn = hung(view_of(&projection), Vec2::ZERO, wide(board.page));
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
    // The bag takes the whole view, and the world steps further back.
    let shade = board.fade.shown * if matches!(board.page, Some(Page::Bag | Page::Tree)) { 0.72 } else { 0.55 };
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
        ink.base_color = biome.color(Mat::Lacquer).with_alpha(shade).into();
    }
}

/// Alone, the world can wait. It still moves for the tick that grants a wish.
fn wait(menu: Res<Menu>, heroes: Query<&Intent, With<Player>>, mut time: ResMut<Time<Virtual>>) {
    let asked = heroes.iter().any(|intent| intent.plant.is_some() || intent.hold.is_some() || intent.toss.is_some() || intent.grow.is_some() || intent.travel.is_some() || intent.choose.is_some());
    let waits = menu.is_open() && !asked;
    if waits != time.is_paused() {
        if waits { time.pause() } else { time.unpause() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::assert_spaced;
    use sylva_sim::{arms::{BAG, BAGS, Weapon}, wear::Wear};

    #[test]
    fn everything_fits_on_the_board() {
        let mut arms = Arms::hero();
        Seed::ALL.into_iter().for_each(|seed| arms.found.toggle(seed));
        Seed::ALL.into_iter().for_each(|seed| arms.seeds.deepen(seed, 2));
        let mut luck = sylva_sim::loot::Luck::new(5);
        arms.bag = (0..BAG).map(|_| luck.find(0.5, 9)).collect();
        arms.bags = BAGS;
        let bare = Arms::hero();
        let mut dressed = Vec::new();
        for i in 0..24 {
            let mut arms = arms.clone();
            arms.gear = luck.find(1.0, 9);
            arms.bag = (0..arms.room()).map(|_| luck.find(0.7, 9)).collect();
            // Every other one with a bag of clothes, and in bark.
            arms.bag.truncate(if i % 2 == 0 { 4 } else { usize::MAX });
            Wear::ALL.into_iter().rev().for_each(|wear| arms.receive(luck.sew(wear, 0.8)));
            if i % 4 == 0 {
                (0..3).for_each(|which| arms.put_on(which));
            }
            dressed.push(arms);
        }
        dressed.extend([arms, bare]);
        let known = [Known::Afar, Known::Reached, Known::Planted(Seed::Bloom)];
        let map = Map {
            trees: known.into_iter().enumerate().map(|(i, known)| (RegionId::new(i as i32, 0), Vec2::ZERO, known)).collect(),
            names: vec![("Sea of clouds", 3120.0); 3],
            about: vec![vec![(false, "Its guardian keeps Bloom, which you have.".into()); 4]; 3],
            ..default()
        };
        for page in [Page::Bag, Page::Tree, Page::Grow, Page::Map, Page::Pause, Page::Settings, Page::Keys, Page::Sound, Page::Feats] {
            for (focus, arms) in (0..SHELF + COLUMNS * ROWS).flat_map(|focus| dressed.iter().map(move |arms| (focus, arms))) {
                let filter = [Filter::All, Filter::Weapons, Filter::Clothes, Filter::Seeds][focus % 4];
                let menu = Menu { page: Some(page), focus, row: focus % 5, rows: 12, sure: (focus > 9).then_some(Seed::Frost), filter, ..default() };
                // A window of 16:9, and one of 16:10.
                let width = if focus % 2 == 0 { 640.0 } else { 576.0 };
                let sheet = sheet(&menu, page, &Seen { arms, at_root: true, may_take: focus % 3 == 0, settings: &Settings::default(), labels: &Labels::default(), map: Some(&map), hero: (240.0, 100.0), mastery: None, wide: width });
                assert_spaced(&sheet, &format!("{page:?}, focus {focus}, {filter:?}"));
                for (at, what) in &sheet.things {
                    // The words about a thing end above the numbers of the hero.
                    if let What::Text(text, ..) = what
                        && matches!(page, Page::Bag | Page::Tree)
                        && at.x > 96.0
                        && at.y > -150.0
                    {
                        let table = ["Now", "With it", "Light hit", "Heavy hit", "Health", "Stamina", "Stamina a second", "Roll cost", "Damage taken"];
                        assert!(at.y > bag::TABLE || table.contains(&text.as_str()) || text.chars().all(|c| !c.is_alphabetic()), "{focus}: {text} at {at}");
                    }
                }
            }
        }
    }

    #[test]
    fn every_weapon_has_a_page_of_feats_that_fits() {
        let arms = Arms::hero();
        let mut mastery = Mastery::default();
        mastery.done = 0b1010_1010_1010;
        mastery.picks = [1, 2, 1, 2, 1, 2, 1, 2, 1, 2, 1, 2];
        for tab in 0..Weapon::HELD.len() {
            for mastery in [None, Some(&mastery)] {
                let menu = Menu { page: Some(Page::Feats), tab, ..default() };
                let sheet = sheet(&menu, Page::Feats, &Seen { arms: &arms, at_root: true, may_take: false, settings: &Settings::default(), labels: &Labels::default(), map: None, hero: (100.0, 100.0), mastery, wide: 640.0 });
                assert_spaced(&sheet, &format!("feats of {tab}"));
                assert_eq!(sheet.buttons.len(), 1 + 3 + 8);
                // The words of a change stay on its button.
                for (i, perk) in Feat::of(Weapon::HELD[tab]).flat_map(Perk::of).enumerate() {
                    let wide = sheet.buttons[4 + i].1.x;
                    assert!(letters::width(words::perk(perk)) as f32 + 2.0 * GAP <= wide, "{} on {wide}", words::perk(perk));
                }
            }
        }
    }

    /// Every region of many worlds, known or not, has a sheet that fits under the map.
    #[test]
    fn what_is_told_of_every_region_fits() {
        let mut arms = Arms::hero();
        Seed::ALL.into_iter().for_each(|seed| arms.found.toggle(seed));
        let around = || (-3..=3).flat_map(|x| (-3..=3).map(move |y| RegionId::new(x, y)));
        for world in 0..30 {
            let terrain = sylva_worldgen::Terrain { seed: world };
            for told in [false, true] {
                let mut regions = Regions::default();
                if told {
                    around().for_each(|id| { regions.read.insert(id); });
                    around().filter(|id| id.x == 2).for_each(|id| { regions.hunted.insert(id); });
                    around().filter(|id| id.y == 2).for_each(|id| regions.plant(id, Seed::Gale));
                }
                for id in around().chain([terrain.first_tree()]) {
                    let name = (words::land(terrain.character(id)), 12340.0);
                    for (known, here, may) in [(Known::Afar, false, false), (Known::Planted(Seed::Bloom), true, true), (Known::Reached, false, true)] {
                        let map = Map { trees: vec![(id, Vec2::ZERO, known)], names: vec![name], about: vec![words::about(&terrain, &regions, arms.found, id)], here: if here { id } else { id + RegionId::X }, may, ..default() };
                        let menu = Menu { page: Some(Page::Map), focus: TREES, ..default() };
                        let sheet = sheet(&menu, Page::Map, &Seen { arms: &arms, at_root: false, may_take: false, settings: &Settings::default(), labels: &Labels::default(), map: Some(&map), hero: (100.0, 100.0), mastery: None, wide: 576.0 });
                        assert_spaced(&sheet, &format!("world {world}, {id}, {:?}", map.about));
                    }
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
            .init_resource::<Chart>()
            .init_resource::<AccumulatedMouseScroll>()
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
                let sheet = sheet(&menu, page, &Seen { arms: &arms, at_root: false, may_take: true, settings: &settings, labels: &labels, map: None, hero: (100.0, 100.0), mastery: None, wide: 640.0 });
                menu.buttons = sheet.buttons;
            }
            let menu = world.resource::<Menu>();
            let state = (menu.page, menu.focus, menu.is_open() || menu.just_closed);
            let wishes = world.get::<Intent>(hero).unwrap();
            (state.0, state.1, state.2, wishes.hold, wishes.toss, settings.key(Do::Reach))
        };
        // Under the weapon is the cloak, and left of it the bag.
        assert_eq!((press(KeyCode::KeyI).0, press(KeyCode::ArrowDown).1), (Some(Page::Bag), WORN + 1));
        let first = SHELF;
        let at = press(KeyCode::ArrowLeft).1;
        assert!((first..first + COLUMNS * ROWS).contains(&at), "{at}");
        // To its first place, column then row.
        let (column, row) = ((at - first) % COLUMNS, (at - first) / COLUMNS);
        for _ in 0..column {
            press(KeyCode::ArrowLeft);
        }
        for _ in 0..row {
            press(KeyCode::ArrowUp);
        }
        assert_eq!(press(KeyCode::Tab).1, first);
        assert_eq!(press(KeyCode::ArrowRight).1, first + 1);
        press(KeyCode::ArrowLeft);
        assert_eq!(press(KeyCode::KeyX).4, Some(Own::Gear(0)));
        let taken = press(KeyCode::Enter);
        assert_eq!((taken.0, taken.3), (None, Some(Own::Gear(0))));
        assert!(taken.2, "the key that closes the board does nothing else");
        assert_eq!(press(KeyCode::Escape).0, Some(Page::Pause));
        for _ in 0..4 {
            press(KeyCode::ArrowDown);
        }
        assert_eq!(press(KeyCode::Enter).0, Some(Page::Settings));
        press(KeyCode::ArrowUp);
        for _ in 0..12 {
            press(KeyCode::ArrowDown);
        }
        press(KeyCode::ArrowRight);
        assert_eq!(press(KeyCode::Enter).0, Some(Page::Keys));
        assert_eq!(press(KeyCode::Escape).0, Some(Page::Settings));
        assert_eq!(press(KeyCode::Escape).0, Some(Page::Pause));
        assert!(press(KeyCode::Escape).0.is_none());
        // Back to the settings, then to the volumes, which left and right change.
        press(KeyCode::Escape);
        for _ in 0..4 {
            press(KeyCode::ArrowDown);
        }
        press(KeyCode::Enter);
        for _ in 0..12 {
            press(KeyCode::ArrowDown);
        }
        press(KeyCode::ArrowLeft);
        assert_eq!(press(KeyCode::Enter).0, Some(Page::Sound));
        press(KeyCode::ArrowDown);
        press(KeyCode::ArrowLeft);
        press(KeyCode::ArrowLeft);
        assert_eq!(app.world().resource::<Settings>().volume_all, 0.6);
    }
}
