//! The bag, the pause and the settings. The game waits while one of them is open, and
//! lets one tick through whenever something was asked of it.

use crate::{
    chart::{Chart, Known, Sign, WINDOW, ZOOMS, facing, places, trees},
    board::{Carved, Fade, Sheet, What, hang, hung, pointed, seen_at, view_of},
    effects::Chips,
    letters,
    look::{BiomeFile, HudMaterial},
    settings::{Do, Labels, Settings},
    tips, title::Stays, words,
};
use bevy::{
    input::mouse::AccumulatedMouseScroll,
    light::NotShadowCaster,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use sylva_sim::{
    ending::progress,
    Body, Intent, Place, Player,
    arms::{Arms, Gear, Own, Rank, Seed, Weapon},
    fight::Vitals,
    finds::Lantern,
    loot::{Chest, Fallen, Near, REST_REACH, SETTLED, in_reach},
    region::Regions,
    wear::{Piece, Spot, Wear},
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
        self.row = 0;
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
    /// Only there to be looked at.
    Look,
}

/// Buttons of the bag, in their order: the way out, the weapon in hand, what is worn, the seeds,
/// then everything that is carried.
const HAND: usize = 1;
const WORN: usize = HAND + 1;
const SEEDS: usize = WORN + Spot::ALL.len();
const SHELF: usize = SEEDS + Seed::ALL.len();
const COLUMNS: usize = 6;
/// Rows of the bag that are seen at once.
const ROWS: usize = 4;
/// Buttons of the map before its heart-trees.
const TREES: usize = 3;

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

/// The bag holds more than any other page.
fn tall(page: Page) -> f32 {
    if matches!(page, Page::Bag | Page::Tree | Page::Map) { 320.0 } else { TALL }
}

fn spawn(
    mut commands: Commands,
    camera: Single<Entity, With<Camera3d>>,
    chips: Res<Chips>,
    mut huds: ResMut<Assets<HudMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut veils: ResMut<Assets<StandardMaterial>>,
) {
    let ink = huds.add(HudMaterial::default());
    commands.spawn((Stays, Hung { ink: ink.clone(), ..default() }, Transform::from_scale(Vec3::ZERO), Visibility::default(), ChildOf(*camera))).with_children(|board| {
        board.spawn((Leaf, Transform::default(), Visibility::default()));
        board.spawn((Mark, chips.of(Mat::Ochre), MeshMaterial3d(ink), Transform::from_scale(Vec3::ZERO), NotShadowCaster));
    });
    // Too small to be seen until it is needed, but drawn, so that its shader is ready.
    commands.spawn((
        Stays,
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

struct Seen<'a> {
    arms: &'a Arms,
    at_root: bool,
    may_take: bool,
    settings: &'a Settings,
    labels: &'a Labels,
    map: Option<&'a Map>,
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
    widest: bool,
    closest: bool,
}

/// Where the map is on its board, above two lines of text.
const MAP: Vec2 = Vec2::new(0.0, -1.0);

fn map(chart: &Chart, place: &World, regions: &Regions, hero: (&Body, &Vitals), friends: &[Vec3]) -> Map {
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
        names: known.iter().map(|(id, heart, _)| (if *id == first { "The First Tree" } else { words::biome(place.terrain.biome(*id)) }, heart.distance(at))).collect(),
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
    out.add(0.0, 0.0, 0.0, What::Wood(Vec2::new(WIDE, tall(page))));
    let top = tall(page) / 2.0 - 30.0;
    let left = -WIDE / 2.0 + 22.0;
    match page {
        Page::Bag | Page::Tree => {
            let tree = page == Page::Tree;
            out.text(left, top, 2.0, Mat::Ink, if tree { "Kept by the heart-tree" } else { "Bag" });
            if !tree && !(seen.arms.has_room(seen.arms.weapon()) && seen.arms.has_room_for_clothes()) {
                out.text(left + 48.0, top + 1.0, 1.0, Mat::CinnabarDark, "It is full.");
            }
            button(&mut out, Vec2::new(WIDE / 2.0 - 48.0, top + 5.0), Vec2::new(50.0, 17.0), "Close", Act::Close);
            out.add(0.0, top - 11.0, 6.5, What::Slab(Vec2::new(WIDE - 40.0, 1.0), Mat::Earth));
            inventory(&mut out, menu, seen, tree, left, top - 18.0);
            // The last button, so that the others keep their numbers.
            if seen.at_root {
                let (name, other) = if tree { ("Bag", Page::Bag) } else { ("Heart-tree", Page::Tree) };
                button(&mut out, Vec2::new(WIDE / 2.0 - 115.0, top + 5.0), Vec2::new(72.0, 17.0), name, Act::Go(other));
            }
        }
        Page::Grow => {
            out.text(left, top, 2.0, Mat::Ink, if menu.last { "What will the world become?" } else { "What will this forest become?" });
            button(&mut out, Vec2::new(WIDE / 2.0 - 48.0, top + 5.0), Vec2::new(50.0, 17.0), "Close", Act::Close);
            out.add(0.0, top - 11.0, 6.5, What::Slab(Vec2::new(WIDE - 40.0, 1.0), Mat::Earth));
            let found = |seed: Seed| seen.arms.found.has(seed);
            // The one that was chosen, or else the one that is pointed at. The first button closes.
            let shown = menu.sure.or(menu.focus.checked_sub(1).and_then(|i| Seed::ALL.get(i).copied())).unwrap_or(Seed::ALL.into_iter().find(|seed| found(*seed)).unwrap_or(Seed::Frost));
            for (i, seed) in Seed::ALL.into_iter().enumerate() {
                let (at, size) = (Vec2::new((i as f32 - 2.0) * 80.5, top - 47.0), Vec2::new(74.0, 60.0));
                let rim = if menu.sure == Some(seed) { Mat::Ochre } else { Mat::Earth };
                cell(&mut out, at, size, rim, if found(seed) { Act::Choose(seed) } else { Act::Look });
                out.add(at.x, at.y + 8.0, 14.0, if found(seed) { What::Kept(seed, 30.0) } else { What::Shade(seed, 30.0) });
                out.centred(at.x, at.y - 23.0, 1.0, Mat::Ink, if found(seed) { words::seed(seed) } else { "Unknown" });
            }
            let mut y = top - 98.0;
            if found(shown) && menu.last {
                // One law for the whole world, on top of what it does to this ground.
                out.text(left, y, 1.0, Mat::BarkDark, "Everywhere");
                out.wrapped(left + 100.0, y, WIDE - 150.0, Mat::Ink, words::law(shown));
            } else if found(shown) {
                for (name, says) in words::region(shown, seen.arms.seeds.trees(shown) + 1) {
                    out.text(left, y, 1.0, Mat::BarkDark, name);
                    y = out.wrapped(left + 100.0, y, WIDE - 150.0, Mat::Ink, &says) - 8.0;
                }
            } else {
                out.wrapped(left, y, WIDE - 50.0, Mat::BarkDark, words::clue(shown));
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
        Page::Map => {
            let Some(map) = seen.map else { return out };
            out.text(left, top, 2.0, Mat::Ink, "Map");
            button(&mut out, Vec2::new(WIDE / 2.0 - 48.0, top + 5.0), Vec2::new(50.0, 17.0), "Close", Act::Close);
            button(&mut out, Vec2::new(WIDE / 2.0 - 87.0, top + 5.0), Vec2::new(17.0, 17.0), "+", if map.closest { Act::Look } else { Act::Zoom(-1) });
            button(&mut out, Vec2::new(WIDE / 2.0 - 108.0, top + 5.0), Vec2::new(17.0, 17.0), "-", if map.widest { Act::Look } else { Act::Zoom(1) });
            out.add(MAP.x, MAP.y, 5.6, What::Slab(WINDOW + 2.0, Mat::Earth));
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
            let low = MAP.y - WINDOW.y / 2.0 - 14.0;
            let Some(((id, _, known), (name, far))) = menu.focus.checked_sub(TREES).and_then(|i| map.trees.get(i).zip(map.names.get(i))) else {
                out.text(left, low, 1.0, Mat::Ink, "Heart-trees you have reached lead to each other.");
                out.text(left, low - 12.0, 1.0, Mat::BarkDark, if map.may { "Choose where to go." } else { "Go back to one of them to travel." });
                return out;
            };
            let grows = match known {
                Known::Planted(seed) => format!(", where {} grows", words::seed(*seed)),
                _ => String::new(),
            };
            out.text(left, low, 1.0, Mat::Ink, format!("{name}{grows}, {:.0} m away", (far / 10.0).round() * 10.0));
            let (mat, help) = match known {
                _ if *id == map.here && map.may => (Mat::BarkDark, "You are here."),
                Known::Afar => (Mat::BarkDark, "You have not been to this heart-tree yet."),
                _ if map.may => (Mat::Ink, "Click to travel there."),
                _ => (Mat::BarkDark, "To travel there, stand at a heart-tree you know, out of a fight."),
            };
            out.text(left, low - 12.0, 1.0, mat, help);
        }
        Page::Pause => {
            out.centred(0.0, top - 14.0, 3.0, Mat::Ink, "Paused");
            for (i, (label, act)) in [("Continue", Act::Close), ("Bag", Act::Go(Page::Bag)), ("Map", Act::Go(Page::Map)), ("Settings", Act::Go(Page::Settings))].into_iter().enumerate() {
                button(&mut out, Vec2::new(0.0, top - 46.0 - i as f32 * 25.0), Vec2::new(150.0, 20.0), label, act);
            }
            for (x, label, act) in [(-56.0, "Leave to title", Act::Leave), (56.0, "Quit the game", Act::Quit)] {
                button(&mut out, Vec2::new(x, top - 150.0), Vec2::new(106.0, 20.0), label, act);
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
                ("Small round map in the corner", word(set.round), Act::Round),
                ("Teach the keys while playing", word(set.taught < tips::COUNT || set.moments != tips::ALL_MOMENTS), Act::Tips),
            ];
            for (i, (label, value, act)) in rows.into_iter().enumerate() {
                let y = top - 28.0 - i as f32 * 18.5;
                out.text(left, y, 1.0, Mat::Ink, label);
                button(&mut out, Vec2::new(WIDE / 2.0 - 63.0, y + 3.5), Vec2::new(80.0, 16.5), &value, act);
            }
            button(&mut out, Vec2::new(-80.0, -TALL / 2.0 + 23.0), Vec2::new(150.0, 18.0), "Sound", Act::Go(Page::Sound));
            // Right of it, where going down the values ends.
            button(&mut out, Vec2::new(80.0, -TALL / 2.0 + 23.0), Vec2::new(150.0, 18.0), "Change the keys", Act::Go(Page::Keys));
        }
        Page::Sound => {
            let set = seen.settings;
            out.text(left, top, 2.0, Mat::Ink, "Sound");
            button(&mut out, Vec2::new(WIDE / 2.0 - 48.0, top + 5.0), Vec2::new(50.0, 17.0), "Back", Act::Go(Page::Settings));
            out.add(0.0, top - 11.0, 6.5, What::Slab(Vec2::new(WIDE - 40.0, 1.0), Mat::Earth));
            let rows = [("Everything", set.volume_all), ("What happens", set.volume_effects), ("Music", set.volume_music)];
            for (i, (label, volume)) in rows.into_iter().enumerate() {
                let y = top - 34.0 - i as f32 * 26.0;
                out.text(left, y, 1.0, Mat::Ink, label);
                button(&mut out, Vec2::new(WIDE / 2.0 - 63.0, y + 3.5), Vec2::new(80.0, 18.0), &format!("< {:.0}% >", volume * 100.0), Act::Volume(i as u8));
            }
        }
        Page::Keys => {
            out.text(left, top, 2.0, Mat::Ink, "Keys");
            button(&mut out, Vec2::new(WIDE / 2.0 - 120.0, top + 5.0), Vec2::new(82.0, 17.0), "Start over", Act::ResetKeys);
            button(&mut out, Vec2::new(WIDE / 2.0 - 48.0, top + 5.0), Vec2::new(50.0, 17.0), "Back", Act::Go(Page::Settings));
            out.add(0.0, top - 11.0, 6.5, What::Slab(Vec2::new(WIDE - 40.0, 1.0), Mat::Earth));
            for (i, (what, label, _)) in Do::ALL.into_iter().enumerate() {
                let (x, y) = (left + (i / 9) as f32 * 204.0, top - 28.0 - (i % 9) as f32 * 19.5);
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

fn rank_rim(rank: Rank) -> Mat {
    match rank {
        Rank::Worn => Mat::Earth,
        Rank::Fine => Mat::ClothLight,
        Rank::Rare => Mat::Ochre,
    }
}

/// What the bag holds, or what the tree keeps, with its true place. Weapons come before clothes.
fn shelf(arms: &Arms, tree: bool) -> Vec<Own> {
    let gear = arms.bag.iter().enumerate().filter(|(_, gear)| (gear.kind == arms.weapon()) != tree).map(|(i, _)| Own::Gear(i));
    gear.chain((0..arms.folded.len()).filter(|_| !tree).map(Own::Folded)).collect()
}

/// A number in the low right corner of a cell of this size, and a word above it.
fn number(out: &mut Sheet<Act>, at: Vec2, size: Vec2, number: &str, new: bool) {
    let corner = at + (size / 2.0 - 3.0) * Vec2::new(1.0, -1.0);
    out.add(corner.x - letters::width(number) as f32, corner.y + 1.0, 15.0, What::Text(number.into(), 1.0, Mat::Ink));
    if new {
        out.add(at.x - size.x / 2.0 + 3.0, at.y + size.y / 2.0 - 10.0, 15.0, What::Text("New".into(), 1.0, Mat::Ink));
    }
}

/// On the left what the hero has: the weapon in hand and what is worn, the seeds, the bag. On the
/// right, what is known of the one that is chosen. At the heart-tree, what it keeps takes the place
/// of the bag.
fn inventory(out: &mut Sheet<Act>, menu: &Menu, seen: &Seen, tree: bool, left: f32, top: f32) {
    let arms = seen.arms;
    let shelf = shelf(arms, tree);
    let (at, size) = (Vec2::new(left + 29.0, top - 31.0), Vec2::new(58.0, 62.0));
    cell(out, at, size, rank_rim(arms.gear.rank), Act::Look);
    out.add(at.x, at.y + 2.0, 11.0, What::Item(arms.gear, if arms.weapon() == Weapon::Staff { 54.0 } else { 36.0 }));
    number(out, at, size, &arms.gear.power.to_string(), false);
    for (i, spot) in Spot::ALL.into_iter().enumerate() {
        let (at, size) = (Vec2::new(left + 87.0 + i as f32 * 52.0, top - 31.0), Vec2::new(48.0, 62.0));
        match arms.outfit.at(spot) {
            Some(piece) => {
                cell(out, at, size, rank_rim(words::piece_rank(&piece)), Act::Use(Own::Worn(spot)));
                out.add(at.x, at.y + 5.0, 11.0, What::Folded(piece, 38.0));
                number(out, at, size, &words::much(piece.wear, piece.gain), false);
            }
            None => {
                cell(out, at, size, Mat::Earth, Act::Look);
                let shape = [Wear::SilkHat, Wear::SilkCloak, Wear::LeatherBoots][i];
                out.add(at.x, at.y + 2.0, 11.0, What::Unworn(shape, 34.0));
            }
        }
    }

    for (i, seed) in Seed::ALL.into_iter().enumerate() {
        let at = Vec2::new(left + 17.0 + i as f32 * 36.4, top - 87.0);
        let found = arms.found.has(seed);
        cell(out, at, Vec2::splat(34.0), Mat::Earth, if found { Act::Plant(seed) } else { Act::Look });
        if arms.seeds.has(seed) {
            out.add(at.x, at.y, 8.2, What::Slab(Vec2::splat(28.0), Mat::Ink));
        }
        out.add(at.x, at.y, 11.0, if found { What::Kept(seed, 25.0) } else { What::Shade(seed, 25.0) });
        if let Some(slot) = arms.planted().position(|other| other == seed) {
            let key = seen.labels.short(seen.settings.key(Do::SPELLS[slot.min(2)]));
            let wide = (letters::width(&key) as f32 + 5.0).max(11.0);
            let tag = at + Vec2::new(-17.0 + wide / 2.0, 13.0);
            out.add(tag.x, tag.y, 14.0, What::Slab(Vec2::new(wide, 12.0), Mat::Flower));
            out.add((tag.x - letters::width(&key) as f32 / 2.0).round(), tag.y - 4.0, 15.5, What::Text(key, 1.0, Mat::Ink));
        }
    }
    out.text(left + 184.0, top - 85.0, 1.0, Mat::Ink, format!("{} of {}", arms.planted().count(), arms.gear.slots));
    out.text(left + 184.0, top - 97.0, 1.0, Mat::BarkDark, "planted");

    let room = arms.room().max(shelf.len());
    let rows = room.div_ceil(COLUMNS);
    if rows > ROWS {
        // How much of it is seen.
        let (x, high, low) = (left + 221.0, ROWS as f32 * 36.4 - 4.0, top - 112.0);
        let long = high * ROWS as f32 / rows as f32;
        let from = low - (high - long) * menu.row as f32 / (rows - ROWS) as f32;
        out.add(x, low - high / 2.0, 6.3, What::Slab(Vec2::new(3.0, high), Mat::Path));
        out.add(x, from - long / 2.0, 6.6, What::Slab(Vec2::new(3.0, long), Mat::Bark));
    }
    for i in 0..COLUMNS * ROWS {
        let (at, size) = (Vec2::new(left + 17.0 + (i % COLUMNS) as f32 * 36.4, top - 129.0 - (i / COLUMNS) as f32 * 36.4), Vec2::splat(34.0));
        let i = i + menu.row * COLUMNS;
        if i >= room {
            // The last row may be short. The buttons keep their numbers.
            out.buttons.push((at, size, Act::Look));
            continue;
        }
        let Some(&own) = shelf.get(i) else {
            cell(out, at, size, Mat::Earth, Act::Look);
            continue;
        };
        let new = menu.is_fresh(arms, own);
        match own {
            Own::Gear(which) => {
                let gear = arms.bag[which];
                cell(out, at, size, rank_rim(gear.rank), Act::Use(own));
                out.add(at.x, at.y + 3.0, 11.0, What::Item(gear, if gear.kind == Weapon::Staff { 31.0 } else { 20.0 }));
                number(out, at, size, &gear.power.to_string(), new);
            }
            Own::Folded(which) => {
                let piece = arms.folded[which];
                cell(out, at, size, rank_rim(words::piece_rank(&piece)), Act::Use(own));
                out.add(at.x, at.y + 3.0, 11.0, What::Folded(piece, 25.0));
                number(out, at, size, &words::much(piece.wear, piece.gain), new);
            }
            Own::Worn(_) => {}
        }
    }

    let (x, wide) = (left + 238.0, WIDE - 44.0 - 238.0);
    out.add(x - 11.0, top - 128.0, 6.5, What::Slab(Vec2::new(1.0, 252.0), Mat::Earth));
    let y = top - 13.0;
    match menu.focus {
        // The way out has nothing to say: the weapon in hand does.
        0 | HAND => weapon(out, seen, &arms.gear, None, x, y, wide),
        i if i < SEEDS => {
            let spot = Spot::ALL[i - WORN];
            match arms.outfit.at(spot) {
                Some(piece) => cloth(out, seen, &piece, Own::Worn(spot), x, y, wide),
                None => {
                    out.text(x, y, 1.0, Mat::Ink, ["No hat", "No cloak", "No boots"][i - WORN]);
                    let y = out.wrapped(x, y - 18.0, wide, Mat::Ink, "Enemies and chests leave clothes. Each piece gives you something, and costs you something.") - 6.0;
                    out.wrapped(x, y, wide, Mat::BarkDark, "Wear what you want with any weapon, and mix the pieces.");
                }
            }
        }
        i if i < SHELF => seed(out, seen, Seed::ALL[i - SEEDS], x, y, wide),
        _ => match menu.held().and_then(|i| shelf.get(i)) {
            Some(own @ Own::Gear(which)) => weapon(out, seen, &arms.bag[*which], Some(*own), x, y, wide),
            Some(own @ Own::Folded(which)) => cloth(out, seen, &arms.folded[*which], *own, x, y, wide),
            _ => drop(out.wrapped(x, y, wide, Mat::BarkDark, if tree { "Weapons of another kind than yours come here by themselves." } else { "Nothing here yet. Enemies and chests leave weapons and clothes." })),
        },
    }
}

/// How to put something down.
fn toss_help(out: &mut Sheet<Act>, x: f32, y: f32, wide: f32) {
    out.wrapped(x, y, wide, Mat::BarkDark, "Right click or press X to drop it, for you or a friend to pick up.");
}

/// What a piece gives and takes, and what it would replace.
fn cloth(out: &mut Sheet<Act>, seen: &Seen, piece: &Piece, own: Own, x: f32, y: f32, wide: f32) {
    let wear = piece.wear;
    out.add(x + wide - 24.0, y - 26.0, 20.0, What::Wear(*piece, 44.0));
    out.text(x, y, 1.0, Mat::Ink, words::wear(wear));
    let much = words::much(wear, piece.gain);
    out.text(x, y - 22.0, 2.0, Mat::Ink, much.as_str());
    let most = wear.range().1;
    out.text(x, y - 36.0, 1.0, Mat::BarkDark, if piece.gain == most { "The best there is".into() } else { format!("Best: {}", words::much(wear, most)) });
    let mut y = y - 60.0;
    let [gives, costs] = words::trade(piece);
    y = out.wrapped(x, y, wide, Mat::Ink, &gives) - 3.0;
    if let Some(charm) = piece.charm {
        y = out.wrapped(x, y, wide, Mat::Ink, &words::charm(charm)) - 3.0;
    }
    y = out.wrapped(x, y, wide, Mat::BarkDark, &format!("But {}", words::lower(&costs))) - 5.0;
    let worn = matches!(own, Own::Worn(_));
    if let Some(other) = seen.arms.outfit.at(wear.spot()).filter(|_| !worn) {
        let charm = other.charm.map_or(String::new(), |charm| format!(", {}", words::charm_name(charm)));
        let name = if other.wear == wear { "Yours".into() } else { format!("You wear: {}", words::wear(other.wear).to_lowercase()) };
        y = out.wrapped(x, y, wide, Mat::BarkDark, &format!("{name}, {}{charm}.", words::much(other.wear, other.gain))) - 3.0;
    }
    let does = format!("Click to {} {} {}.", if worn { "take" } else { "put" }, words::it(wear), if worn { "off" } else { "on" });
    y = out.wrapped(x, y, wide, Mat::BarkDark, if seen.may_take { &does } else { "Not in the middle of a fight." });
    toss_help(out, x, y, wide);
}

/// `place` is where it is in the bag, if it is not in hand.
fn weapon(out: &mut Sheet<Act>, seen: &Seen, gear: &Gear, place: Option<Own>, x: f32, y: f32, wide: f32) {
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
    let mut y = y - 84.0;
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
        toss_help(out, x, y, wide);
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
    let slot = arms.planted().position(|other| other == seed);
    let place = match slot {
        Some(slot) => format!("In your weapon, on {}", seen.labels.short(seen.settings.key(Do::SPELLS[slot.min(2)]))),
        None => "Not in your weapon".into(),
    };
    out.text(x, y - 13.0, 1.0, Mat::BarkDark, place);
    let mut y = y - 40.0;
    // Only what is true now: with another weapon in hand, the board says something else.
    out.text(x, y, 1.0, Mat::BarkDark, format!("Its spell, {}", words::costs(seed)));
    y = out.wrapped(x, y - 12.0, wide, Mat::Ink, words::spell(seed, arms.weapon())) - 5.0;
    out.text(x, y, 1.0, Mat::BarkDark, format!("While in your {}", words::kind(arms.weapon())));
    y = out.wrapped(x, y - 12.0, wide, Mat::Ink, words::effect(seed, arms.weapon())) - 5.0;
    if arms.seeds.trees(seed) > 0 {
        out.text(x, y, 1.0, Mat::BarkDark, format!("Grows in {}", words::trees(arms.seeds.trees(seed))));
        y = out.wrapped(x, y - 12.0, wide, Mat::Ink, &words::deeper(seed, arms.seeds.trees(seed))) - 5.0;
    }
    match (seen.may_take, slot) {
        (false, _) => out.wrapped(x, y, wide, Mat::CinnabarDark, "Not in the middle of a fight."),
        (true, Some(_)) => out.wrapped(x, y, wide, Mat::BarkDark, "Click to take it out."),
        (true, None) => out.wrapped(x, y, wide, Mat::BarkDark, "Click to put it in."),
    };
}

/// The closest button in a direction.
pub fn next<A>(buttons: &[(Vec2, Vec2, A)], focus: usize, way: Vec2) -> usize {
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
    (place, regions): (Res<Place>, Res<Regions>),
    heroes: Query<(&Player, &Body, &Vitals, &Arms)>,
    (chests, lanterns): (Query<(Entity, &Chest)>, Query<(Entity, &Lantern)>),
    fallen: Query<(Entity, &Fallen)>,
    mut menu: ResMut<Menu>,
) {
    let Some((_, body, vitals, arms)) = heroes.iter().find(|(player, ..)| **player == Player(0)) else { return };
    menu.at_root = body.at.distance(place.0.around(body.at).rest) < REST_REACH && !vitals.is_down();
    menu.settled = vitals.calm >= SETTLED;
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
    (mut chart, wheel): (ResMut<Chart>, Res<AccumulatedMouseScroll>),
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
            let teaching = settings.taught < tips::COUNT || settings.moments != tips::ALL_MOMENTS;
            (settings.taught, settings.moments) = if teaching { (tips::COUNT, tips::ALL_MOMENTS) } else { (0, 0) };
        }
        Some(Act::Bind(what)) => menu.listens = Some(what),
        Some(Act::ResetKeys) => settings.reset_keys(),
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
    heroes: Query<(&Player, &Arms, &Body, &Vitals)>,
    (mut chart, place, regions): (ResMut<Chart>, Res<Place>, Res<Regions>),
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
    let Some((_, arms, body, vitals)) = heroes.iter().find(|(player, ..)| **player == Player(0)) else { return };
    let map = (menu.page == Some(Page::Map)).then(|| {
        chart.draw(place.0.terrain, body.at.xz(), &mut carved, &mut meshes);
        let friends: Vec<Vec3> = heroes.iter().filter(|(player, ..)| **player != Player(0)).map(|(_, _, friend, _)| friend.at).collect();
        map(&chart, &place.0, &regions, (body, vitals), &friends)
    });
    menu.leads = map.as_ref().filter(|map| map.may).map_or(Vec::new(), |map| map.trees.iter().filter(|(id, _, known)| *known != Known::Afar && *id != map.here).map(|(id, ..)| *id).collect());
    let seen = Seen { arms, at_root: menu.at_root, may_take: menu.at_root || menu.settled, settings: &settings, labels: &labels, map: map.as_ref() };
    let (lively, dt) = (settings.lively, time.delta_secs().min(0.05));
    let mut jumps = !lively;

    if let Some(turn) = &mut board.turn {
        turn.age += dt / TURNS_IN;
    }
    if let Some(page @ (Page::Bag | Page::Tree)) = menu.page {
        let shelf = shelf(arms, page == Page::Tree);
        let rows = arms.room().max(shelf.len()).div_ceil(COLUMNS);
        if menu.rows != rows {
            menu.rows = rows;
            menu.scroll(0);
        }
        // Nothing is new that was dropped or taken.
        if menu.fresh.iter().any(|gear| !arms.bag.contains(gear)) || menu.fresh_clothes.iter().any(|piece| !arms.folded.contains(piece)) {
            menu.fresh.retain(|gear| arms.bag.contains(gear));
            menu.fresh_clothes.retain(|piece| arms.folded.contains(piece));
        }
        if std::mem::take(&mut menu.seeks)
            && let Some(newest) = shelf.iter().rposition(|own| menu.is_fresh(arms, *own))
        {
            menu.row = (newest / COLUMNS).saturating_sub(ROWS - 1);
            menu.focus = SHELF + newest - menu.row * COLUMNS;
        }
        if let Some(own) = menu.held().and_then(|i| shelf.get(i).copied()).filter(|own| menu.is_fresh(arms, *own)) {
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
    let asked = heroes.iter().any(|intent| intent.plant.is_some() || intent.hold.is_some() || intent.toss.is_some() || intent.grow.is_some() || intent.travel.is_some());
    let waits = menu.is_open() && !asked;
    if waits != time.is_paused() {
        if waits { time.pause() } else { time.unpause() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sylva_sim::arms::{BAG, BAGS};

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
            ..default()
        };
        for page in [Page::Bag, Page::Tree, Page::Grow, Page::Map, Page::Pause, Page::Settings, Page::Keys] {
            for (focus, arms) in (0..SHELF + COLUMNS * ROWS).flat_map(|focus| dressed.iter().map(move |arms| (focus, arms))) {
                let menu = Menu { page: Some(page), focus, row: focus % 5, rows: 8, sure: (focus > 9).then_some(Seed::Frost), ..default() };
                let sheet = sheet(&menu, page, &Seen { arms, at_root: true, may_take: false, settings: &Settings::default(), labels: &Labels::default(), map: Some(&map) });
                for (at, what) in &sheet.things {
                    let (from, to) = match what {
                        What::Text(text, size, _) => (at.x, at.x + letters::width(text) as f32 * size),
                        What::Slab(size, _) => (at.x - size.x / 2.0, at.x + size.x / 2.0),
                        _ => continue,
                    };
                    assert!(from >= -WIDE / 2.0 + 10.0 && to <= WIDE / 2.0 - 10.0 && at.y.abs() < tall(page) / 2.0 - 8.0, "{page:?}: {what:?} at {at}");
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
                let sheet = sheet(&menu, page, &Seen { arms: &arms, at_root: false, may_take: true, settings: &settings, labels: &labels, map: None });
                menu.buttons = sheet.buttons;
            }
            let menu = world.resource::<Menu>();
            let state = (menu.page, menu.focus, menu.is_open() || menu.just_closed);
            let wishes = world.get::<Intent>(hero).unwrap();
            (state.0, state.1, state.2, wishes.hold, wishes.toss, settings.key(Do::Reach))
        };
        assert_eq!((press(KeyCode::KeyI).0, press(KeyCode::ArrowDown).1), (Some(Page::Bag), SEEDS));
        // Under the seeds is the first of the bag.
        let first = SHELF;
        assert_eq!(press(KeyCode::ArrowDown).1, first);
        assert_eq!(press(KeyCode::ArrowRight).1, first + 1);
        press(KeyCode::ArrowLeft);
        assert_eq!(press(KeyCode::KeyX).4, Some(Own::Gear(0)));
        let taken = press(KeyCode::Enter);
        assert_eq!((taken.0, taken.3), (None, Some(Own::Gear(0))));
        assert!(taken.2, "the key that closes the board does nothing else");
        assert_eq!(press(KeyCode::Escape).0, Some(Page::Pause));
        for _ in 0..3 {
            press(KeyCode::ArrowDown);
        }
        assert_eq!(press(KeyCode::Enter).0, Some(Page::Settings));
        press(KeyCode::ArrowUp);
        for _ in 0..12 {
            press(KeyCode::ArrowDown);
        }
        assert_eq!(press(KeyCode::Enter).0, Some(Page::Keys));
        assert_eq!(press(KeyCode::Escape).0, Some(Page::Settings));
        assert_eq!(press(KeyCode::Escape).0, Some(Page::Pause));
        assert!(press(KeyCode::Escape).0.is_none());
        // Back to the settings, then to the volumes, which left and right change.
        press(KeyCode::Escape);
        for _ in 0..3 {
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
