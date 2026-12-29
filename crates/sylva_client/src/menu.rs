//! The bag, the pause and the settings. The game waits while one of them is open, and
//! lets one tick through whenever something was asked of it.

mod bag;
pub mod roots;
mod book;
mod trial;
mod tree;

pub use bag::{Filter, Sort};

use crate::{
    clipboard,
    coop::{Ask, Session},
    chart::{self, Chart, Known, Sign, WINDOW, ZOOMS, facing, places, trees},
    board::{BETWEEN, BUTTON, CAPS, Carved, FINE, Fade, GAP, GROUP, HEADER, LINE, MARGIN, PLAIN, ROW, Sheet, TITLE, What, fine, hang, head, hung_by, pointed, seen_at, view_of},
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
use crate::roots::Last;
use sylva_sim::{
    roots::{Ask as Below, Deepest, Delve, Delver},
    skills::{Lesson, Skill, Skills, Spell},
    arms::Weapon,
    mastery::{Feat, Mastery, Perk},
    ending::progress,
    Body, Intent, Place, Player,
    arms::{Arms, Gear, Own, Rank, SLOTS_LIMIT, Seed, Seeds},
    fight::Vitals,
    finds::Lantern,
    loot::{Chest, Fallen, Near, REST_REACH, SETTLED, in_reach},
    region::Regions,
    wear::{Piece, Spot},
    wild,
};
use sylva_net::Identity;
use sylva_sim::{
    book::{Book, Combo},
    group::NEAR,
    trials::{Hardship, Trials, at_peace, chosen as chosen_hardships, may_be_tried},
};
use sylva_worldgen::{Mat, RegionId, World};

pub struct MenuPlugin;

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MenuSystems;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Menu>()
            .add_systems(PostStartup, spawn)
            .add_systems(PreUpdate, (at_root, roots::call, steer, draw, veil, wait).chain().in_set(MenuSystems).after(bevy::input::InputSystems));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Page {
    /// Everything the hero has: what is on, the seeds, and what is carried.
    Bag,
    /// What the heart-tree keeps: weapons of the other kinds.
    Tree,
    /// What the heart-seed becomes.
    Grow,
    /// The hardships of a trial, at a freed heart-tree.
    Trial,
    /// What was seen of the world, and the way to other heart-trees.
    Map,
    #[default]
    Pause,
    Settings,
    Keys,
    Sound,
    /// Mastery: what was done with each weapon, and the changes to choose from.
    Feats,
    /// The skill tree, and the three spell keys.
    Skills,
    /// The book of combinations, opened from the page of the tree.
    Book,
    /// The world is open to friends: how to reach it, and who is there.
    Invite,
    /// The line to a friend's world was lost, and is being tried again.
    Lost,
    /// The way down into the Roots, at the First Tree.
    Roots,
    /// One gift out of three, after a room of the Roots.
    Gifts,
    /// What a run of the Roots was.
    Depths,
}

/// What `coop.rs` says of the line, for the boards that show it.
#[derive(Clone, Default, PartialEq)]
pub struct Door {
    /// In a friend's world, or on the way there.
    pub guest: bool,
    /// Names of the others who are here.
    pub friends: Vec<String>,
    pub open: bool,
    pub code: Option<String>,
    /// Where friends of the same home network find this world.
    pub address: Option<String>,
    pub failed: bool,
}

/// What the mouse has taken hold of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Held {
    Own(Own),
    Seed(Seed),
}

/// A thing under the pressed mouse. It leaves its cell once it was pulled a little.
#[derive(Clone, Copy)]
struct Grip {
    what: Held,
    from: Vec2,
    at: Vec2,
    up: bool,
    /// Held there for a picture, by no mouse.
    posed: bool,
}

/// Points the mouse moves before a press becomes a drag.
const PULLS: f32 = 4.0;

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
    /// The mouse was handed to the menu. A board may be opened from outside `steer`.
    freed: bool,
    pub door: Door,
    /// Closed this very frame: the click that did it must not also attack.
    just_closed: bool,
    /// The title screen has the keys, and only lends its settings page.
    pub title: bool,
    /// Asked to leave the journey for the title screen.
    pub leave: bool,
    /// Something was chosen this frame.
    pressed: bool,
    /// The button the mouse went down on, in the bag: it is chosen when the mouse lets go there.
    pressing: Option<usize>,
    /// Whether what is chosen is held down, whether the mouse is over it, and whether a key chose it.
    down: bool,
    over: bool,
    by_keys: bool,
    grip: Option<Grip>,
    /// A seed that was clicked, and waits for its key.
    pub picked: Option<Seed>,
    /// Where the mouse is while it carries something: out of the bag, or over the hero.
    outside: bool,
    on_hero: bool,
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
    /// Asked for the board of a trial, whether this tree can be tried, and the hardships chosen.
    tries: bool,
    triable: bool,
    pub trial: u8,
    /// The number of the run that would be started.
    pub number: u32,
    /// The tree one plants in is the First Tree.
    pub last: bool,
    pub giving: bool,
    /// Chosen for the heart-seed, but not planted yet: that cannot be undone.
    pub sure: Option<Seed>,
    /// Heart-trees one can travel to from here.
    leads: Vec<RegionId>,
    buttons: Vec<(Vec2, Vec2, Act)>,
    /// The page the skill tree was opened from, the knot that was last pointed at, a spell that
    /// waits for its key, and one that the mouse carries.
    from: Page,
    knot: Option<Act>,
    spell: Option<Spell>,
    carry: Option<tree::Carry>,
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
        let door = std::mem::take(&mut self.door);
        *self = Menu { title: self.title, freed: self.freed, had_mouse: self.had_mouse, door, ..default() };
    }

    /// The click or the key that did something else must not also attack.
    pub fn swallow(&mut self) {
        self.just_closed = true;
    }

    pub fn go(&mut self, page: Option<Page>) {
        (self.page, self.focus, self.listens, self.sure) = (page, 0, None, None);
        self.seeks = matches!(page, Some(Page::Bag | Page::Tree));
        (self.row, self.spin) = (0, 0.0);
        (self.knot, self.spell, self.carry) = (None, None, None);
        (self.grip, self.picked, self.pressing, self.over, self.down) = (None, None, None, false, false);
        self.buttons.clear();
    }

    /// The spell on its way to a key, and where the mouse has it.
    fn carried(&self) -> Option<Spell> {
        self.carry.filter(|carry| carry.up).map(|carry| carry.spell)
    }

    fn at(&self) -> Option<Vec2> {
        self.carry.filter(|carry| carry.up).map(|carry| carry.at)
    }

    /// For a capture: the knot that is told, and a spell on its way.
    pub fn tell(&mut self, skill: Skill) {
        self.knot = Some(Act::Knot(skill));
    }

    pub fn choose(&mut self, spell: Spell) {
        self.spell = Some(spell);
    }

    /// What is being dragged.
    fn held_up(&self) -> Option<Held> {
        self.grip.filter(|grip| grip.up).map(|grip| grip.what)
    }

    /// As if the mouse was over this button. For `--capture`.
    pub fn point(&mut self, focus: usize) {
        (self.focus, self.over) = (focus, true);
    }

    /// Takes hold of something, as if it was dragged there. For `--capture`.
    pub fn drag(&mut self, what: Held, at: Vec2) {
        self.grip = Some(Grip { what, from: at, at, up: true, posed: true });
        (self.outside, self.on_hero) = (bag::outside(at), bag::on_hero(at));
    }

    /// Something can be changed: by a heart-tree, or out of a fight.
    fn may_change(&self) -> bool {
        self.at_root || self.settled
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
    /// A seed that was found, and a place for one in the weapon.
    Seed(Seed),
    Socket(usize),
    Travel(RegionId),
    /// Takes a hardship or gives it up, and calls the guardian.
    Harden(Hardship),
    Call,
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
    /// A knot of the skill tree, the free spell of a branch, a spell key, and giving a branch back.
    Knot(Skill),
    Root(Seed),
    Key(usize),
    Forget(Seed),
    /// Takes a change of mastery: the feat, and 0 for neither, 1 or 2.
    Pick(u8, u8),
    /// The code of this world, or its address, for a friend.
    Copy,
    CloseWorld,
    /// Gives up on a friend's world.
    GoHome,
    /// Draws another number for a run, goes down, follows those who did, takes a gift, or goes
    /// home from the Roots.
    Draw,
    Down,
    Follow,
    Gift(u8),
    Surface,
    /// Only there to be looked at.
    Look,
}

/// Buttons of the bag, in their order: the way out, the weapon in hand, what is worn, the seeds,
/// the places for them, then everything that is carried.
const HAND: usize = 1;
const WORN: usize = HAND + 1;
const SEEDS: usize = WORN + Spot::ALL.len();
const SOCKETS: usize = SEEDS + Seed::ALL.len();
const SHELF: usize = SOCKETS + SLOTS_LIMIT;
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
    /// What the mouse carries.
    carries: Option<Held>,
}

/// The board turns over, and the next page is on its back.
struct Turn {
    /// 0 to 1. The page changes halfway, when only the edge is seen.
    age: f32,
    way: f32,
}

const TURNS_IN: f32 = 0.28;

/// What is on the board. What the mouse carries is not part of it, so that it can move.
#[derive(Component)]
struct Leaf;

/// Hangs under the mouse while something is dragged.
#[derive(Component)]
struct Hand;

/// How far in front of the board that is, in points.
const HAND_AT: f32 = 60.0;

/// Darkens the world behind the board.
#[derive(Component)]
struct Veil;

/// Between the board and what is close to the camera.
const VEIL_AWAY: f32 = 0.45;
/// How much of the world it covers.
const VEILED: f32 = 0.34;

/// How wide and high each board is: as high as what it holds. The bag says its own.
fn size(page: Page) -> Vec2 {
    let (wide, high) = match page {
        Page::Bag | Page::Tree => (bag::WIDE, bag::HIGH),
        Page::Pause => (224.0, 180.0 + 2.0 * (BUTTON + GAP) - GROUP - CAPS),
        Page::Feats => (440.0, FEATS_HIGH),
        Page::Skills => (tree::WIDE, tree::HIGH),
        Page::Book => (book::WIDE, book::HIGH),
        Page::Settings => (360.0, 247.0),
        Page::Sound => (360.0, 111.0),
        Page::Keys => (440.0, 238.0 - GROUP - CAPS),
        Page::Map => (WINDOW.x + 2.0 + 2.0 * MARGIN, HEADER + WINDOW.y + 2.0 + MARGIN),
        // Five cards, the longest that a seed has to say, and the way to plant it.
        Page::Grow => (440.0, 212.0),
        Page::Trial => (trial::WIDE, trial::HIGH),
        Page::Roots => (roots::ENTER.x, roots::ENTER.y),
        // As high as what there is to say: `sheet` works it out.
        Page::Gifts => (roots::GIFTS_WIDE, 160.0),
        Page::Depths => (roots::END_WIDE, 120.0),
        // As high as what there is to say: `sheet` works it out.
        Page::Invite => (300.0, 200.0),
        Page::Lost => (240.0, HEADER + CAPS + GROUP + BUTTON + MARGIN),
    };
    Vec2::new(wide, high)
}

/// The header, the three weapons, four feats of two lines each, and a line of help.
const FEATS_HIGH: f32 = HEADER + BUTTON + GROUP + 4.0 * (CAPS + BETWEEN + BUTTON) + 3.0 * GROUP + GROUP + CAPS + MARGIN;

/// The width that must always fit in the window.
fn wide(page: Option<Page>) -> f32 {
    match page {
        Some(page) => size(page).x + 20.0,
        None => 460.0,
    }
}

fn spawn(
    mut commands: Commands,
    camera: Single<Entity, With<Camera3d>>,
    mut huds: ResMut<Assets<HudMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut veils: ResMut<Assets<StandardMaterial>>,
) {
    let ink = huds.add(HudMaterial::default());
    commands.spawn((Stays, Hung { ink, ..default() }, Transform::from_scale(Vec3::ZERO), Visibility::default(), ChildOf(*camera))).with_children(|board| {
        board.spawn((Leaf, Transform::default(), Visibility::default()));
        board.spawn((Hand, Transform::from_scale(Vec3::ZERO), Visibility::default()));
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

/// From the middle of a block to the foot of the letters on its face, which is a little higher.
const ON_BLOCK: f32 = -2.0;

/// A button: a block with a word on it.
fn button(sheet: &mut Sheet<Act>, at: Vec2, size: Vec2, label: &str, act: Act) {
    tab(sheet, at, size, label, false, act);
}

/// A button that stays lit while it is the one that is chosen. What cannot be pressed is flat.
fn tab(sheet: &mut Sheet<Act>, at: Vec2, size: Vec2, label: &str, lit: bool, act: Act) {
    let (mat, shade) = if lit { (Mat::Malachite, 2.0 * FINE) } else { (Mat::LacquerLit, PLAIN) };
    let still = matches!(act, Act::Look);
    sheet.add(at.x, at.y, 6.3, if still { What::Card(size, mat, 0.6 * shade) } else { What::Cell(size, mat, shade) });
    sheet.centred(at.x, at.y + ON_BLOCK, 1.0, if still { Mat::SilkDim } else { Mat::Silk }, label);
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

/// Something to set, to be read across: its name, and what it is at. The whole row is one block.
fn row(sheet: &mut Sheet<Act>, left: f32, wide: f32, y: f32, label: &str, value: &str, act: Act) {
    let (at, size) = (Vec2::new(left + wide / 2.0, y), Vec2::new(wide, BUTTON));
    sheet.add(at.x, at.y, 6.3, What::Cell(size, Mat::LacquerLit, PLAIN));
    sheet.text(left + 8.0, y + ON_BLOCK, 1.0, Mat::Silk, label);
    sheet.centred(left + wide - VALUE / 2.0, y + ON_BLOCK, 1.0, Mat::Gold, value);
    sheet.buttons.push((at, size, act));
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
    /// The skill tree of the hero, and the points of each branch.
    skills: Skills,
    points: [u16; 5],
    mastery: Option<&'a Mastery>,
    trial: trial::Here,
    roots: roots::Here,
    /// The combinations the hero has done, and who was there.
    found: &'a [(Combo, Vec<String>)],
}

/// All that the map shows, in points from the middle of the board.
#[derive(Default)]
struct Map {
    picture: u32,
    trees: Vec<(RegionId, Vec2, Known)>,
    /// Friends, the hero, and where they were beaten.
    signs: Vec<(Sign, Vec2)>,
    /// The names of friends, by their signs.
    tags: Vec<(String, Vec2)>,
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

/// Where the map is on its board.
const MAP: Vec2 = Vec2::new(0.0, (MARGIN - HEADER) / 2.0);

/// Half the space a tree and a smaller sign need on the map.
const TREE_ROOM: f32 = 11.0;
const SIGN_ROOM: f32 = 8.0;
/// How far a crowded sign can move, in gaps between cells.
const STEPS_ASIDE: i32 = 6;

/// Keep the arrow on the hero. At a heart-tree the signs can be almost on top of one
/// another. Try the nearest free spot within one sign, never across the map.
fn pin(taken: &mut Vec<(Vec2, f32)>, at: Vec2, room: f32) -> Vec2 {
    let clear = |p: Vec2| {
        ((p - MAP).abs() + room).cmplt(WINDOW / 2.0).all()
            && taken.iter().all(|(other, size)| (p - *other).abs().max_element() >= room + size)
    };
    let mut spot = at.round();
    if !clear(spot) {
        let ways = [Vec2::Y, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X, Vec2::ONE, -Vec2::ONE, Vec2::new(1.0, -1.0), Vec2::new(-1.0, 1.0)];
        if let Some(free) = (1..=STEPS_ASIDE).flat_map(|i| ways.map(|way| spot + way * (i as f32 * GAP))).find(|p| clear(*p)) {
            spot = free;
        }
    }
    taken.push((spot, room));
    spot
}

fn map(chart: &Chart, place: &World, regions: &Regions, hero: (&Body, &Vitals), found: Seeds, friends: &[(Vec3, String)]) -> Map {
    let (body, vitals) = hero;
    let (at, scale) = (body.at.xz(), ZOOMS[chart.zoom]);
    // On the ground as it is drawn, the hero's being in the middle.
    let level = chart.lift(place.terrain, at);
    let to_board = |p: Vec2| MAP + chart::flat(p, at, scale) + Vec2::Y * (chart.lift(place.terrain, p) - level);
    let reach = WINDOW.length() * 0.75 * scale;
    let inside = |p: &Vec2| ((*p - MAP).abs() * 2.0 + 20.0).cmplt(WINDOW).all();
    let known: Vec<_> = trees(&place.terrain, regions, chart, at, reach).into_iter().filter(|(_, heart, _)| inside(&to_board(*heart))).collect();
    let mut signs: Vec<(Sign, Vec2)> = friends.iter().map(|(friend, _)| (Sign::Friend, friend.xz())).collect();
    signs.extend(chart.fell.map(|fell| (Sign::Fell, fell.xz())));
    signs.extend(places(&place.terrain, regions, chart, at, reach).into_iter().map(|spot| (spot.sign, spot.at.xz())));
    signs.push((facing(body.yaw), at));
    // Once the first planting has told where it lies, the First Tree is on the edge of any map.
    let first = place.terrain.first_tree();
    let tree = to_board(place.terrain.heart(first));
    let mut edge = None;
    if progress(regions, first).planted > 0 && !inside(&tree) {
        let way = tree - MAP;
        let share = ((WINDOW / 2.0 - 13.0) / way.abs().max(Vec2::splat(1.0))).min_element();
        edge = Some((Sign::Tree, MAP + way * share));
    }
    let mut taken = vec![(MAP, SIGN_ROOM)];
    let tags = friends.iter().map(|(friend, name)| (name.clone(), to_board(friend.xz()))).filter(|(_, p)| inside(p)).collect();
    Map {
        tags,
        picture: chart.count,
        names: known.iter().map(|(id, heart, _)| (words::land(place.terrain.character(*id)), heart.distance(at))).collect(),
        about: known.iter().map(|(id, ..)| words::about(&place.terrain, regions, found, *id)).collect(),
        trees: known.into_iter().map(|(id, heart, known)| (id, pin(&mut taken, to_board(heart), TREE_ROOM), known)).collect(),
        signs: signs.into_iter().map(|(sign, p)| (sign, if let Sign::Hero(_) = sign { MAP } else { to_board(p) })).chain(edge).filter(|(_, p)| inside(p)).map(|(sign, p)| {
            let at = match sign {
                Sign::Hero(_) => MAP,
                Sign::Tree => pin(&mut taken, p, TREE_ROOM),
                _ => pin(&mut taken, p, SIGN_ROOM),
            };
            (sign, at)
        }).collect(),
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
    if page == Page::Skills {
        tree::lay(&mut out, menu, seen);
        return out;
    }
    if page == Page::Book {
        book::lay(&mut out, seen);
        return out;
    }
    let Vec2 { x: width, y: mut high } = size(page);
    let door = &menu.door;
    match page {
        Page::Pause if !door.guest => high += BUTTON + GAP,
        Page::Invite => high = invite_high(door),
        Page::Gifts => high = roots::gifts_high(&seen.roots),
        Page::Depths => high = roots::end_high(&seen.roots),
        _ => {}
    }
    out.add(0.0, 0.0, 0.0, What::Wood(Vec2::new(width, high)));
    // The edges of everything on the board.
    let (left, right, low) = (MARGIN - width / 2.0, width / 2.0 - MARGIN, MARGIN - high / 2.0);
    let inner = right - left;
    match page {
        Page::Bag | Page::Tree | Page::Skills | Page::Book => {}
        Page::Grow => {
            let top = out.header(width, high, if menu.giving { words::GIVE } else if menu.last { "What will the world become?" } else { "What will this forest become?" });
            let end = action(&mut out, right, high, 50.0, "Close", Act::Close);
            if menu.triable {
                action(&mut out, end, high, 50.0, "Trials", Act::Go(Page::Trial));
            }
            let found = |seed: Seed| seen.arms.found.has(seed);
            // The one that was chosen, or else the one that is pointed at. The first button closes.
            let shown = menu.sure.or(menu.focus.checked_sub(1 + menu.triable as usize).and_then(|i| Seed::ALL.get(i).copied())).unwrap_or(Seed::ALL.into_iter().find(|seed| found(*seed)).unwrap_or(Seed::Frost));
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
            if found(shown) && menu.giving {
                let y = out.wrapped(left, y, inner, Mat::Silk, words::OFFER) - BETWEEN;
                out.wrapped(left, y, inner, Mat::Silk, &words::deeper(shown, seen.arms.seeds.trees(shown) + 1));
            } else if found(shown) && menu.last {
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
                    button(&mut out, Vec2::new(right - 74.0, row), Vec2::new(148.0, BUTTON), &words::confirm_grow(seed, menu.giving), Act::Grow(seed));
                }
                None => {}
            }
        }
        Page::Trial => {
            let top = out.header(width, high, "Trial");
            action(&mut out, right, high, 50.0, "Close", Act::Close);
            trial::lay(&mut out, menu, seen, top);
        }
        Page::Roots => {
            let top = out.header(width, high, "The Roots");
            action(&mut out, right, high, 50.0, "Close", Act::Close);
            roots::enter(&mut out, seen, top);
        }
        Page::Gifts => {
            let top = out.header(width, high, "Choose a gift");
            // The time left, where the other boards have their way out: this one has none.
            // Alone nobody waits, and there is none.
            if seen.roots.left > 0.0 {
                let left = format!("{:.0} s", seen.roots.left.ceil());
                out.text(right - letters::width(&left) as f32, head(high) - CAPS / 2.0, 1.0, Mat::Gold, left);
            }
            roots::gifts(&mut out, menu, seen, top);
        }
        Page::Depths => {
            let top = out.header(width, high, "The run is over");
            action(&mut out, right, high, 50.0, "Close", Act::Close);
            roots::end(&mut out, seen, top);
        }
        Page::Map => {
            let Some(map) = seen.map else { return out };
            out.header(width, high, "Map");
            let end = action(&mut out, right, high, 50.0, "Close", Act::Close);
            let end = action(&mut out, end, high, 24.0, "+", if map.closest { Act::Look } else { Act::Zoom(-1) });
            action(&mut out, end, high, 24.0, "-", if map.widest { Act::Look } else { Act::Zoom(1) });
            out.add(MAP.x, MAP.y, 5.6, What::Slab(WINDOW + 2.0, Mat::LacquerLit));
            out.add(MAP.x, MAP.y, 5.72, What::Slab(WINDOW, Mat::Lacquer));
            out.add(MAP.x, MAP.y, 6.25, What::Map(map.picture));
            for (id, at, known) in &map.trees {
                out.add(at.x, at.y, 10.0, match known {
                    Known::Afar => What::Sign(Sign::Afar, 1.6),
                    Known::Reached => What::Sign(Sign::Tree, 1.6),
                    Known::Planted(seed) => What::Kept(*seed, 21.0),
                });
                out.buttons.push((*at, Vec2::splat(24.0), Act::Travel(*id)));
            }
            for (i, (sign, at)) in map.signs.iter().enumerate() {
                out.add(at.x, at.y, 13.0 + i as f32 * 0.1, What::Sign(*sign, 1.4));
            }
            for (name, at) in &map.tags {
                let (wide, y) = (letters::width(name) as f32, at.y + SIGN_ROOM + 4.0);
                out.add(at.x, y, 14.0, What::Card(Vec2::new(wide + 2.0 * BETWEEN, CAPS + 2.0 * GAP), Mat::Lacquer, PLAIN));
                // Above its own card, where `centred` would hide it under.
                out.add((at.x - wide / 2.0).round(), (y - CAPS / 2.0).round(), 15.0, What::Text(name.clone(), 1.0, Mat::Silk));
            }
            let chosen = menu.focus.checked_sub(TREES).filter(|i| *i < map.trees.len());
            if let Some(((id, at, known), (name, far))) = chosen.and_then(|i| map.trees.get(i).zip(map.names.get(i))) {
                // A card beside the tree: its land, what it holds, and whether one can go.
                let mut lines = vec![(Mat::Silk, format!("{name}, {:.0} m", (far / 10.0).round() * 10.0))];
                lines.extend(chosen.and_then(|i| map.about.get(i)).into_iter().flatten().map(|(dim, says)| (if *dim { Mat::SilkDim } else { Mat::Silk }, says.clone())));
                match known {
                    _ if *id == map.here => lines[0].1 = format!("{name}, you are here"),
                    Known::Afar => {}
                    _ if map.may => lines.push((Mat::Gold, "Click to travel there.".into())),
                    _ => lines.push((Mat::SilkDim, "Rest at a heart-tree to travel.".into())),
                }
                let wide = lines.iter().map(|(_, says)| letters::width(says)).max().unwrap_or(0) as f32;
                let card = Vec2::new(wide + 2.0 * (BETWEEN + 2.0), CAPS + (lines.len() - 1) as f32 * LINE + 2.0 * (BETWEEN + 2.0));
                // Above the tree, or under it where the map ends.
                let room = (WINDOW - card) / 2.0 - GAP;
                let up = card.y / 2.0 + 16.0;
                let y = if at.y + up > MAP.y + room.y { at.y - up } else { at.y + up };
                let middle = (Vec2::new(at.x, y) - MAP).clamp(-room, room).round() + MAP;
                out.add(middle.x, middle.y, 18.0, What::Card(card, Mat::Lacquer, PLAIN));
                for (i, (mat, says)) in lines.into_iter().enumerate() {
                    out.add((middle.x - wide / 2.0).round(), (middle.y + card.y / 2.0 - BETWEEN - 1.0 - CAPS).round() - i as f32 * LINE, 19.0, What::Text(says, 1.0, mat));
                }
            }
        }
        Page::Pause => {
            let top = out.header(width, high, "Paused");
            let pitch = BUTTON + GAP;
            let mut ways = vec![("Continue", Act::Close), ("Bag", Act::Go(Page::Bag)), ("Map", Act::Go(Page::Map)), ("Skills", Act::Go(Page::Skills)), ("Feats", Act::Go(Page::Feats)), ("Settings", Act::Go(Page::Settings))];
            if !door.guest {
                ways.insert(5, ("Invite friends", Act::Go(Page::Invite)));
            }
            let count = ways.len() as f32;
            for (i, (label, act)) in ways.into_iter().enumerate() {
                button(&mut out, Vec2::new(0.0, top - BUTTON / 2.0 - i as f32 * pitch), Vec2::new(inner, BUTTON), label, act);
            }
            // The two ways out, a group apart, as wide together as the others.
            let row = top - count * pitch + GAP - GROUP - BUTTON / 2.0;
            let half = (inner - BETWEEN) / 2.0;
            for (x, label, act) in [(left + half / 2.0, "Leave to title", Act::Leave), (right - half / 2.0, "Quit the game", Act::Quit)] {
                button(&mut out, Vec2::new(x, row), Vec2::new(half, BUTTON), label, act);
            }
        }
        Page::Invite => {
            let top = out.header(width, high, "Invite friends");
            action(&mut out, right, high, 50.0, "Back", Act::Go(Page::Pause));
            if !door.open {
                out.centred(0.0, top - CAPS, 1.0, Mat::SilkDim, if door.failed { "The world could not be opened." } else { "Opening" });
                return out;
            }
            let mut y = top;
            // The code, or without one the address at home, large enough to be read out.
            if let Some((big, scale)) = shown(door) {
                if door.code.is_none() {
                    out.centred(0.0, y - CAPS, 1.0, Mat::SilkDim, "Same network");
                    y -= CAPS + GROUP;
                }
                y -= scale * CAPS;
                out.centred(0.0, y, scale, Mat::Gold, big);
                y -= GROUP + BUTTON / 2.0;
                button(&mut out, Vec2::new(0.0, y), Vec2::new(80.0, BUTTON), "Copy", Act::Copy);
                y -= BUTTON / 2.0 + GROUP;
            } else {
                out.centred(0.0, y - CAPS, 1.0, Mat::SilkDim, "No home network found.");
                y -= CAPS + GROUP;
            }
            if let (Some(_), Some(address)) = (&door.code, &door.address) {
                y -= CAPS;
                out.centred(0.0, y, 1.0, Mat::SilkDim, format!("Same network: {address}"));
                y -= GROUP;
            }
            // Who is there, one under the other.
            if !door.friends.is_empty() {
                for name in &door.friends {
                    y -= CAPS;
                    out.centred(0.0, y, 1.0, Mat::Silk, name.clone());
                    y -= BETWEEN;
                }
                y += BETWEEN - GROUP;
            }
            button(&mut out, Vec2::new(0.0, y - BUTTON / 2.0), Vec2::new(inner, BUTTON), "Close to friends", Act::CloseWorld);
        }
        Page::Lost => {
            let top = out.header(width, high, "Connection lost");
            out.centred(0.0, top - CAPS, 1.0, Mat::SilkDim, "Trying again.");
            button(&mut out, Vec2::new(0.0, low + BUTTON / 2.0), Vec2::new(inner, BUTTON), "Cancel", Act::GoHome);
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
            if !seen.at_root {
                out.centred(0.0, low, 1.0, Mat::SilkDim, "A choice is only changed at a heart-tree.");
            }
        }
        Page::Settings => {
            let set = seen.settings;
            let top = out.header(width, high, "Settings");
            action(&mut out, right, high, 50.0, "Back", Act::Go(Page::Pause));
            let word = |on: bool| if on { "Yes" } else { "No" }.to_string();
            let rows = [
                ("Mouse speed", format!("< {:.0}% >", set.mouse * 100.0), Act::Mouse),
                ("Invert the camera", word(set.flip), Act::Flip),
                ("Shake the camera on hits", word(set.shake), Act::Shake),
                ("Shadows (slower)", word(set.shadows), Act::Shadows),
                ("Smooth edges (slower)", word(set.smooth), Act::Smooth),
                ("Full screen", word(set.fullscreen), Act::Fullscreen),
                ("Animate the menus", word(set.lively), Act::Lively),
                ("Small map in the corner", word(set.map_corner), Act::Round),
                ("Tips", word(set.taught < tips::COUNT || set.moments != tips::ALL_MOMENTS || set.goals), Act::Tips),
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
            let rows = [("Everything", set.volume_all), ("Effects", set.volume_effects), ("Music", set.volume_music)];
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
        }
    }
    out
}

/// What a friend is given: the code, or else the address at home, and how large it is written.
fn shown(door: &Door) -> Option<(String, f32)> {
    door.code.clone().map(|code| (code, 3.0)).or_else(|| door.address.clone().map(|address| (address, 2.0)))
}

/// The same steps as the board that invites goes down by.
fn invite_high(door: &Door) -> f32 {
    if !door.open {
        return HEADER + CAPS + MARGIN;
    }
    let big = match shown(door) {
        Some((_, scale)) => scale * CAPS + GROUP + BUTTON + GROUP + if door.code.is_none() { CAPS + GROUP } else { 0.0 },
        None => CAPS + GROUP,
    };
    let at_home = if door.code.is_some() && door.address.is_some() { CAPS + GROUP } else { 0.0 };
    let friends = match door.friends.len() {
        0 => 0.0,
        there => there as f32 * (CAPS + BETWEEN) - BETWEEN + GROUP,
    };
    HEADER + big + at_home + friends + BUTTON + MARGIN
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
    me: Res<crate::Me>,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<Settings>,
    (place, regions): (Res<Place>, Res<Regions>),
    heroes: Query<(&Player, &Body, &Vitals, &Arms)>,
    (chests, lanterns): (Query<(Entity, &Chest)>, Query<(Entity, &Lantern)>),
    fallen: Query<(Entity, &Fallen)>,
    mut menu: ResMut<Menu>,
) {
    let Some((_, body, vitals, arms)) = heroes.iter().find(|(player, ..)| **player == me.0) else { return };
    menu.at_root = body.at.distance(place.0.around(body.at).rest) < REST_REACH && !vitals.is_down();
    menu.settled = vitals.calm >= SETTLED;
    // The feats open on what is in hand.
    if menu.page != Some(Page::Feats) {
        menu.tab = Weapon::HELD.iter().position(|kind| *kind == arms.weapon()).unwrap_or(0);
    }
    let near = in_reach(body.at, place.0.around(body.at).rest, Some(place.0.around(body.at).heart_tree), chests.iter(), fallen.iter().filter(|(_, gift)| gift.for_player(me.0)), lanterns.iter());
    let asked = !menu.is_open() && settings.just_pressed(&keys, Do::Reach);
    menu.asked = asked && menu.at_root && near == Some(Near::Root);
    if asked {
        menu.giving = regions.may_give(me.0, place.0.around(body.at).id);
    }
    menu.plants = asked && near == Some(Near::Tree) && !vitals.is_down() && (menu.giving || regions.awaits(arms, place.0.around(body.at)).is_some());
    menu.last = place.0.around(body.at).id == place.0.terrain.first_tree();
    menu.triable = near == Some(Near::Tree) && !vitals.is_down() && may_be_tried(&regions, place.0.around(body.at));
    menu.tries = asked && !menu.plants && menu.triable;
}

#[allow(clippy::too_many_arguments)]
fn steer(
    me: Res<crate::Me>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut menu: ResMut<Menu>,
    mut settings: ResMut<Settings>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut moved: MessageReader<CursorMoved>,
    projection: Single<&Projection, With<Camera3d>>,
    mut heroes: Query<(&Player, &mut Intent, &Arms, Option<&Skills>)>,
    (mut chart, wheel, motion): (ResMut<Chart>, Res<AccumulatedMouseScroll>, Option<Res<AccumulatedMouseMotion>>),
    (mut exit, mut session): (MessageWriter<AppExit>, Option<ResMut<Session>>),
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
            menu.focus = 1 + menu.triable as usize;
        }
        None if menu.tries => {
            menu.go(Some(Page::Trial));
            menu.focus = trial::CALL;
        }
        None if bag => {
            menu.go(Some(Page::Bag));
            menu.focus = HAND;
        }
        None if maps => menu.go(Some(Page::Map)),
        None => {}
        // Nothing but giving up leaves this one.
        Some(Page::Lost) if escape => chosen = Some(Act::GoHome),
        // The first press only lets go of what is held.
        Some(_) if escape && (menu.held_up().is_some() || menu.picked.is_some() || menu.spell.is_some()) => (menu.grip, menu.picked, menu.pressing, menu.spell, menu.carry) = (None, None, None, None, None),
        Some(page) if escape => menu.go(match page {
            Page::Settings | Page::Invite => Some(Page::Pause),
            Page::Keys | Page::Sound => Some(Page::Settings),
            Page::Skills => Some(menu.from),
            Page::Book => Some(Page::Skills),
            _ => None,
        }),
        Some(Page::Bag | Page::Tree | Page::Grow | Page::Trial) if bag || settings.just_pressed(&keys, Do::Reach) => menu.go(None),
        Some(Page::Map) if maps => menu.go(None),
        Some(Page::Roots | Page::Depths) if settings.just_pressed(&keys, Do::Reach) => menu.go(None),
        Some(page) => {
            if page == Page::Roots {
                for key in keys.get_just_pressed() {
                    menu.number = roots::typed(menu.number, *key).unwrap_or(menu.number);
                }
            }
            // The three gifts also go by the keys 1, 2 and 3.
            if page == Page::Gifts {
                let digits = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3];
                chosen = chosen.or(digits.iter().position(|key| keys.just_pressed(*key)).map(|which| Act::Gift(which as u8)));
            }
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
                    menu.by_keys = true;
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
                Some(pointed(view_of(&projection), wide(menu.page), fine(Some(window.physical_height() as f32)), at))
            });
            let under = over.and_then(|over| menu.buttons.iter().position(|(at, size, _)| ((over - *at).abs() * 2.0).cmplt(*size).all()));
            if moved.read().count() > 0 {
                (menu.by_keys, menu.over) = (false, under.is_some());
                menu.focus = under.unwrap_or(menu.focus);
            }
            let left = (mouse.just_pressed(MouseButton::Left), mouse.pressed(MouseButton::Left), mouse.just_released(MouseButton::Left));
            menu.down = left.1 && under == Some(menu.focus) && menu.held_up().is_none() && menu.carried().is_none();
            if matches!(page, Page::Bag | Page::Tree) {
                chosen = chosen.or(handle(me.0, menu, &mut heroes, &keys, left, (over, under)));
                // Dragged around the hero of the bag, they turn.
                if left.1
                    && menu.pressing.is_none()
                    && under.is_none()
                    && over.is_some_and(|over| ((over - bag::DRAGS.0).abs() * 2.0).cmplt(bag::DRAGS.1).all())
                    && let Some(motion) = &motion
                {
                    menu.spin += motion.delta.x * 0.012;
                }
            } else if page == Page::Skills {
                if let Some((.., arms, skills)) = heroes.iter().find(|(player, ..)| **player == me.0) {
                    let (arms, skills) = (arms.clone(), skills.copied().unwrap_or_default());
                    let (clicked, asked) = tree::handle(menu, &skills, &arms, left, (over, under));
                    chosen = chosen.or(clicked);
                    if asked.is_some() {
                        wish(me.0, &mut heroes, |intent, _| intent.lesson = asked);
                    }
                    bind_keys(me.0, menu, &mut heroes, &settings, &keys);
                }
            } else if left.0
                && let Some(under) = under
            {
                menu.focus = under;
                chosen = menu.buttons.get(under).map(|(.., act)| *act);
                if let (Some(over), Some((at, size, _))) = (over, menu.buttons.get(under)) {
                    // The left half of the value lowers it, anywhere else on the row raises it.
                    let value = at.x + size.x / 2.0 - VALUE / 2.0;
                    step = if (value - VALUE / 2.0..value).contains(&over.x) { -1.0 } else { 1.0 };
                }
            }
            if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space) {
                menu.by_keys = true;
                chosen = menu.buttons.get(menu.focus).map(|(.., act)| *act);
            }
        }
    }
    moved.clear();
    menu.pressed = chosen.is_some_and(|act| act != Act::Look && (menu.may_change() || !matches!(act, Act::Use(_) | Act::Seed(_) | Act::Socket(_))));

    match chosen {
        None | Some(Act::Look) => {}
        // Taken if the rules agree: they alone know.
        Some(Act::Knot(skill)) => {
            let skills = heroes.iter().find(|(player, ..)| **player == me.0).and_then(|(.., skills)| skills.copied()).unwrap_or_default();
            if !skills.has(skill) {
                wish(me.0, &mut heroes, |intent, _| intent.lesson = Some(Lesson::Take(skill)));
            } else if menu.at_root && let Some(spell) = skill.teaches() {
                menu.spell = (menu.spell != Some(spell)).then_some(spell);
            }
        }
        Some(Act::Root(seed)) => {
            let found = heroes.iter().any(|(player, _, arms, _)| *player == me.0 && arms.found.has(seed));
            if menu.at_root && found {
                let spell = Spell::of(seed);
                menu.spell = (menu.spell != Some(spell)).then_some(spell);
            }
        }
        Some(Act::Key(key)) => {
            let spell = menu.spell.take();
            wish(me.0, &mut heroes, |intent, _| intent.lesson = Some(Lesson::Bind(key as u8, spell)));
        }
        Some(Act::Forget(seed)) => wish(me.0, &mut heroes, |intent, _| intent.lesson = Some(Lesson::Forget(seed))),
        Some(Act::Go(page)) => {
            if page == Page::Skills && was != Some(Page::Book) {
                menu.from = was.unwrap_or(Page::Pause);
            }
            if page == Page::Invite
                && let Some(session) = &mut session
            {
                session.ask = Some(Ask::Invite);
            }
            menu.go(Some(page));
            menu.focus = match page {
                Page::Trial => trial::CALL,
                Page::Bag => HAND,
                Page::Tree => SHELF,
                _ => 0,
            };
        }
        Some(Act::Close) => menu.go(None),
        Some(Act::Draw) => menu.number = roots::drawn(menu.number, menu.number as f32 * 0.37),
        Some(Act::Down) => {
            let number = menu.number.max(1);
            wish(me.0, &mut heroes, |intent, _| intent.roots = Some(Below::Enter(number)));
            menu.go(None);
        }
        Some(Act::Follow) => {
            wish(me.0, &mut heroes, |intent, _| intent.roots = Some(Below::Join));
            menu.go(None);
        }
        Some(Act::Gift(which)) => wish(me.0, &mut heroes, |intent, _| intent.roots = Some(Below::Pick(which))),
        Some(Act::Surface) => {
            wish(me.0, &mut heroes, |intent, _| intent.roots = Some(Below::Leave));
            menu.go(None);
        }
        // Only a real window has a clipboard.
        Some(Act::Copy) => {
            if windows.single().is_ok()
                && let Some((text, _)) = shown(&menu.door)
            {
                clipboard::set(&text);
            }
        }
        Some(Act::CloseWorld) => {
            if let Some(session) = &mut session {
                session.ask = Some(Ask::Shut);
            }
            menu.go(Some(Page::Pause));
        }
        Some(Act::GoHome) => {
            if let Some(session) = &mut session {
                session.ask = Some(Ask::GoHome);
            }
            menu.go(None);
        }
        Some(Act::Leave) => {
            menu.go(None);
            menu.leave = true;
        }
        Some(Act::Quit) => drop(exit.write(AppExit::Success)),
        // Clicked again, a thing goes back: the bag stays open to try them on.
        Some(Act::Use(own)) if menu.may_change() => wish(me.0, &mut heroes, |intent, _| intent.hold = Some(own)),
        Some(Act::Seed(seed)) if menu.may_change() => {
            let mut waits = false;
            let was = menu.picked;
            wish(me.0, &mut heroes, |intent, arms| {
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
        Some(Act::Socket(socket)) if menu.may_change() => {
            let picked = menu.picked.take();
            wish(me.0, &mut heroes, |intent, arms| match picked {
                Some(seed) => (intent.plant, intent.socket) = (Some(seed), Some(socket as u8)),
                // What is in it comes out.
                None => intent.plant = arms.in_socket(socket),
            });
        }
        Some(Act::Use(_) | Act::Seed(_) | Act::Socket(_)) => {}
        Some(Act::Zoom(way)) => chart.zoom = chart.zoom.saturating_add_signed(way as isize).min(ZOOMS.len() - 1),
        Some(Act::Travel(to)) => {
            if menu.leads.contains(&to) {
                wish(me.0, &mut heroes, |intent, _| intent.travel = Some(to));
                menu.go(None);
            }
        }
        // On to the button that plants it.
        Some(Act::Harden(hardship)) => menu.trial = chosen_hardships(menu.trial ^ hardship.bit()),
        Some(Act::Call) => {
            let mask = menu.trial;
            wish(me.0, &mut heroes, |intent, _| intent.trial = Some(mask));
            menu.go(None);
        }
        Some(Act::Choose(seed)) => (menu.sure, menu.focus) = (Some(seed), 1 + menu.triable as usize + Seed::ALL.len()),
        Some(Act::Grow(seed)) => {
            wish(me.0, &mut heroes, |intent, _| intent.grow = Some(seed));
            menu.go(None);
        }
        Some(Act::Tab(tab)) => menu.tab = tab,
        Some(Act::Pick(feat, pick)) => wish(me.0, &mut heroes, |intent, _| intent.choose = Some((feat, pick))),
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
        Some(Act::Round) => settings.map_corner ^= true,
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
    if menu.freed == menu.is_open() {
        return;
    }
    // The mouse goes to the menu, then back to the game if it had it.
    let Ok((_, mut cursor)) = windows.single_mut() else { return };
    menu.freed = menu.is_open();
    if menu.is_open() {
        menu.had_mouse = cursor.grab_mode != CursorGrabMode::None;
        (cursor.grab_mode, cursor.visible) = (CursorGrabMode::None, true);
    } else if menu.had_mouse {
        (cursor.grab_mode, cursor.visible) = (CursorGrabMode::Locked, false);
    }
}

/// Like everything else, the menu only writes wishes.
fn wish(me: Player, heroes: &mut Query<(&Player, &mut Intent, &Arms, Option<&Skills>)>, wants: impl FnOnce(&mut Intent, &Arms)) {
    if let Some((_, mut intent, arms, _)) = heroes.iter_mut().find(|(player, ..)| **player == me) {
        wants(&mut intent, arms);
    }
}

/// A spell key pressed over a spell of the tree: that is its key from now on.
fn bind_keys(me: Player, menu: &mut Menu, heroes: &mut Query<(&Player, &mut Intent, &Arms, Option<&Skills>)>, settings: &Settings, keys: &ButtonInput<KeyCode>) {
    let spell = menu.spell.or(match menu.buttons.get(menu.focus).map(|(.., act)| *act) {
        Some(Act::Root(seed)) => Some(Spell::of(seed)),
        Some(Act::Knot(skill)) => skill.teaches(),
        _ => None,
    });
    let Some(spell) = spell.filter(|_| menu.at_root) else { return };
    for (place, key) in Do::SPELLS.into_iter().enumerate() {
        if settings.just_pressed(keys, key) {
            menu.spell = None;
            wish(me, heroes, |intent, _| intent.lesson = Some(Lesson::Bind(place as u8, Some(spell))));
        }
    }
}

/// The mouse in the bag, and the keys that act on what is pointed at. A thing is chosen when the
/// button is let go over it, because until then it could be dragged: onto a key, onto the hero, or
/// out of the bag. `left` says whether the button went down, is down, or came up.
fn handle(me: Player, menu: &mut Menu, heroes: &mut Query<(&Player, &mut Intent, &Arms, Option<&Skills>)>, keys: &ButtonInput<KeyCode>, left: (bool, bool, bool), (over, under): (Option<Vec2>, Option<usize>)) -> Option<Act> {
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
        (menu.outside, menu.on_hero) = (bag::outside(over), bag::on_hero(over));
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

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn draw(
    me: Res<crate::Me>,
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut menu: ResMut<Menu>,
    (settings, labels, delve, last, delving): (Res<Settings>, Res<Labels>, Res<Delve>, Res<Last>, Query<(&Player, Option<&Identity>, Option<&Deepest>, Option<&Delver>)>),
    heroes: Query<(&Player, &Arms, &Body, &Vitals, Option<&Mastery>, Option<&Identity>, Option<&Skills>, Option<&Book>)>,
    (mut chart, place, regions, trials): (ResMut<Chart>, Res<Place>, Res<Regions>, Res<Trials>),
    projection: Single<&Projection, With<Camera3d>>,
    mut board: Single<(&mut Hung, &mut Transform)>,
    leaf: Single<Entity, With<Leaf>>,
    mut hand: Single<(Entity, &mut Transform), (With<Hand>, Without<Hung>)>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut carved: ResMut<Carved>,
    mut meshes: ResMut<Assets<Mesh>>,
    chips: Res<Chips>,
    mut huds: ResMut<Assets<HudMaterial>>,
) {
    let (board, drawn) = &mut *board;
    let Some((_, arms, body, vitals, mastery, _, skills, written)) = heroes.iter().find(|(player, ..)| **player == me.0) else { return };
    let map = (menu.page == Some(Page::Map)).then(|| {
        chart.draw(place.0.terrain, body.at.xz(), &mut carved, &mut meshes);
        let friends: Vec<(Vec3, String)> = heroes.iter().filter(|(player, ..)| **player != me.0).map(|(_, _, friend, _, _, who, _, _)| (friend.at, who.map_or_else(String::new, |who| who.name.clone()))).collect();
        map(&chart, &place.0, &regions, (body, vitals), arms.found, &friends)
    });
    menu.leads = map.as_ref().filter(|map| map.may).map_or(Vec::new(), |map| map.trees.iter().filter(|(id, _, known)| *known != Known::Afar && *id != map.here).map(|(id, ..)| *id).collect());
    let site = place.0.around(body.at);
    let others = || heroes.iter().map(|(_, _, body, vitals, ..)| (body, vitals));
    let trial = trial::Here {
        best: regions.best.get(&(site.id.x, site.id.y)).copied().unwrap_or(0),
        quiet: trials.running.is_none() && at_peace(site.heart_tree, others(), []),
        company: others().filter(|(body, vitals)| !vitals.is_down() && body.at.distance(site.heart_tree) <= NEAR).count() > 1,
    };
    let dead = Vec::new();
    let delvers: Vec<(Player, Option<String>, u32, Option<&Delver>)> = if matches!(menu.page, Some(Page::Roots | Page::Gifts | Page::Depths)) {
        delving.iter().map(|(player, who, deepest, delver)| (*player, who.map(|who| who.name.clone()), deepest.map_or(0, |deepest| deepest.0), delver)).collect()
    } else {
        dead
    };
    let below = roots::here(me.0, menu.number, &delve, &regions, &last, &delvers);
    let seen = Seen { roots: below, trial, arms, at_root: menu.at_root, may_take: menu.at_root || menu.settled, settings: &settings, labels: &labels, map: map.as_ref(), hero: (vitals.health_most, vitals.stamina_most), mastery, skills: skills.copied().unwrap_or_default(), points: Seed::ALL.map(|seed| skills.map_or(0, |skills| skills.points(&regions, me.0, seed))), found: written.map_or(&[][..], |book| &book.found) };
    // What was last pointed at is still told when the mouse moves off it.
    if let Some(act @ (Act::Knot(_) | Act::Root(_))) = menu.buttons.get(menu.focus).map(|(.., act)| *act) {
        menu.knot = Some(act);
    }
    let unit = fine(windows.single().ok().map(|window| window.physical_height() as f32));
    carved.spin = menu.spin;
    let (lively, dt) = (settings.lively, time.delta_secs().min(0.05));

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
        new.unit = unit;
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
            hang(&mut commands, *leaf, &new, same, &mut carved, &mut meshes, &chips, &board.ink);
            board.sheet = Some(new);
        }
    } else if board.sheet.is_some() && board.fade.shown == 0.0 {
        commands.entity(*leaf).despawn_related::<Children>();
        (board.sheet, board.page, board.turn) = (None, None, None);
    }
    if board.turn.as_ref().is_some_and(|turn| turn.age >= 1.0) {
        board.turn = None;
    }

    // The light belongs to the page that is seen, and to what can be chosen on it.
    let on_edge = board.turn.as_ref().is_some_and(|turn| turn.age < 0.5);
    if menu.is_open() {
        let lit = menu.buttons.get(menu.focus).filter(|(.., act)| (menu.over || menu.by_keys) && !on_edge && *act != Act::Look);
        carved.pointed = lit.map(|(at, ..)| *at);
        (carved.down, carved.at_once) = (menu.down, menu.by_keys || !lively);
    } else if board.sheet.is_some() {
        carved.pointed = None;
    }

    // What is carried hangs under the mouse, in front of everything.
    let held = menu.held_up();
    if board.carries != held {
        board.carries = held;
        commands.entity(hand.0).despawn_related::<Children>();
        let what = match held {
            Some(Held::Seed(seed)) => Some(What::Kept(seed, 25.0)),
            Some(Held::Own(own)) => bag::lifted(arms, own),
            None => None,
        };
        if let Some(what) = what {
            let mut out = Sheet::<()> { unit, ..default() };
            out.add(0.0, 0.0, 0.0, what);
            hang(&mut commands, hand.0, &out, None, &mut carved, &mut meshes, &chips, &board.ink);
        }
    }
    let near = seen_at(HAND_AT * unit);
    *hand.1 = match menu.grip.filter(|grip| grip.up) {
        Some(grip) => Transform::from_translation((grip.at * near).extend(HAND_AT)).with_scale(Vec3::splat(near)),
        None => Transform::from_scale(Vec3::ZERO),
    };

    board.fade.go(menu.is_open(), lively, dt);
    board.fade.paint(&board.ink, &mut huds);
    **drawn = hung_by(view_of(&projection), Vec2::ZERO, wide(board.page), unit);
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
    // Only a little: the hero is still out there.
    let shade = board.fade.shown * VEILED;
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
fn wait(guest: Option<Res<sylva_net::Guest>>, menu: Res<Menu>, heroes: Query<&Intent, With<Player>>, mut time: ResMut<Time<Virtual>>) {
    let asked = heroes.iter().any(|intent| intent.plant.is_some() || intent.hold.is_some() || intent.toss.is_some() || intent.grow.is_some() || intent.travel.is_some() || intent.choose.is_some() || intent.lesson.is_some() || intent.roots.is_some());
    // The end of a run is read while the hero is still being put together at the way in.
    let waits = menu.is_open() && menu.page != Some(Page::Depths) && !asked && guest.is_none() && heroes.iter().count() < 2;
    if waits != time.is_paused() {
        if waits { time.pause() } else { time.unpause() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use crate::board::assert_spaced;
    use sylva_sim::{arms::{BAG, BAGS, Weapon}, wear::Wear};

    #[test]
    fn menus_wait_only_for_a_lone_hero() {
        let mut world = bevy::prelude::World::new();
        world.insert_resource(Menu { page: Some(Page::Grow), ..default() });
        world.init_resource::<Time<Virtual>>();
        for id in 1..=4 {
            world.spawn((Player(id), Intent::default()));
            world.run_system_once(wait).unwrap();
            assert_eq!(world.resource::<Time<Virtual>>().is_paused(), id == 1);
        }
    }

    #[test]
    fn the_hero_and_nearby_places_leave_the_tree_visible() {
        let mut taken = vec![(MAP, SIGN_ROOM)];
        pin(&mut taken, MAP, TREE_ROOM);
        for _ in 0..4 {
            pin(&mut taken, MAP, SIGN_ROOM);
        }
        for (i, (at, room)) in taken.iter().enumerate() {
            for (other, size) in &taken[..i] {
                assert!((*at - *other).abs().max_element() >= room + size);
            }
        }
    }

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
            tags: vec![("Wren".into(), Vec2::new(60.0, 0.0))],
            ..default()
        };
        let full = Door { guest: false, friends: vec!["Wwwwwwwwwwwwww".into(); 3], open: true, code: Some("KMPT-7QXA".into()), address: Some("192.168.100.200:65535".into()), failed: false };
        let doors = [full.clone(), Door { code: None, friends: Vec::new(), ..full.clone() }, Door { address: None, code: None, ..full.clone() }, Door { guest: true, ..default() }, Door { failed: true, ..default() }];
        for door in &doors {
            for page in [Page::Pause, Page::Invite, Page::Lost] {
                let menu = Menu { page: Some(page), door: door.clone(), ..default() };
                let sheet = sheet(&menu, page, &Seen { roots: default(), trial: default(), arms: &dressed[0], at_root: true, may_take: false, settings: &Settings::default(), labels: &Labels::default(), map: None, hero: (240.0, 100.0), mastery: None, skills: Default::default(), points: [0; 5], found: &[] });
                assert_spaced(&sheet, &format!("{page:?}, open {}, guest {}", door.open, door.guest));
            }
        }
        for page in [Page::Bag, Page::Tree, Page::Grow, Page::Map, Page::Pause, Page::Settings, Page::Keys, Page::Sound, Page::Feats, Page::Skills] {
            for (focus, arms) in (0..SHELF + COLUMNS * ROWS).flat_map(|focus| dressed.iter().map(move |arms| (focus, arms))) {
                let filter = [Filter::All, Filter::Weapons, Filter::Clothes][focus % 3];
                let menu = Menu { page: Some(page), giving: focus % 2 == 1, focus, row: focus % 5, rows: 12, sure: (focus > 9).then_some(Seed::Frost), filter, ..default() };
                let sheet = sheet(&menu, page, &Seen { roots: default(), trial: default(), arms, at_root: true, may_take: focus % 3 == 0, settings: &Settings::default(), labels: &Labels::default(), map: Some(&map), hero: (240.0, 100.0), mastery: None, skills: Default::default(), points: [0; 5], found: &[] });
                assert_spaced(&sheet, &format!("{page:?}, focus {focus}, {filter:?}"));
            }
        }
    }

    #[test]
    fn the_boards_of_the_roots_fit_whatever_they_tell() {
        use crate::roots::words;
        use sylva_sim::roots::{Boon, Row};
        let arms = Arms::hero();
        let taken: Vec<(Boon, u8)> = Boon::ALL.into_iter().map(|boon| (boon, 9)).collect();
        let row = Row { seat: 0, kills: 9999, dealt: 999_999, helped: 99, falls: 99, found: 99 };
        let last = roots::Ending { number: 999_999, depth: 99, seconds: 5999.0, lost: true, rows: vec![("A very long name".into(), row); 4] };
        let mut here: Vec<roots::Here> = vec![
            roots::Here::default(),
            roots::Here { number: 999_999, best: 99, world: 99, running: Some(999_999), last: Some(last), ..default() },
        ];
        // Every gift on a card, with much or nothing taken before.
        for (i, three) in Boon::ALL.windows(3).enumerate() {
            let offer = Some([three[0], three[1], three[2]]);
            here.push(roots::Here { offer, left: 30.0, may_leave: i % 2 == 0, taken: if i % 3 == 0 { Vec::new() } else { taken.clone() }, ..default() });
        }
        for boon in Boon::ALL {
            assert!(!words::boon(boon)[0].is_empty());
        }
        for (i, here) in here.into_iter().enumerate() {
            for page in [Page::Roots, Page::Gifts, Page::Depths] {
                let menu = Menu { page: Some(page), focus: i % 4, ..default() };
                let sheet = sheet(&menu, page, &Seen { roots: here.clone(), trial: default(), arms: &arms, at_root: true, may_take: false, settings: &Settings::default(), labels: &Labels::default(), map: None, hero: (100.0, 100.0), mastery: None, skills: Default::default(), points: [0; 5], found: &[] });
                assert_spaced(&sheet, &format!("roots {page:?} {i}"));
            }
        }
    }

    #[test]
    fn the_board_of_a_trial_fits_whatever_is_chosen() {
        let arms = Arms::hero();
        for (mask, company, quiet) in (0..=u8::MAX).flat_map(|mask| [(mask, false, true), (mask, true, false)]) {
            for focus in [0, 1, 6, 8, trial::CALL] {
                let menu = Menu { page: Some(Page::Trial), trial: mask, focus, ..default() };
                let here = trial::Here { best: mask % 21, quiet, company };
                let sheet = sheet(&menu, Page::Trial, &Seen { roots: default(), trial: here, arms: &arms, at_root: true, may_take: false, settings: &Settings::default(), labels: &Labels::default(), map: None, hero: (100.0, 100.0), mastery: None, skills: Default::default(), points: [0; 5], found: &[] });
                assert_spaced(&sheet, &format!("trial {mask}, {focus}"));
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
                let sheet = sheet(&menu, Page::Feats, &Seen { roots: default(), trial: default(), arms: &arms, at_root: true, may_take: false, settings: &Settings::default(), labels: &Labels::default(), map: None, hero: (100.0, 100.0), mastery, skills: Default::default(), points: [0; 5], found: &[] });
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
        let around = || (-3..=3).flat_map(|x| (-3..=3).map(move |y| RegionId::new(x, y))).chain((-4..=4).map(|y| RegionId::new(12, y)));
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
                        let sheet = sheet(&menu, Page::Map, &Seen { roots: default(), trial: default(), arms: &arms, at_root: false, may_take: false, settings: &Settings::default(), labels: &Labels::default(), map: Some(&map), hero: (100.0, 100.0), mastery: None, skills: Default::default(), points: [0; 5], found: &[] });
                        assert_spaced(&sheet, &format!("world {world}, {id}, {:?}", map.about));
                    }
                }
            }
        }
    }

    /// Presses, pulls and lets go, as a hand would.
    #[test]
    fn the_mouse_drags_and_clicks() {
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
        let sheet = sheet(&Menu { page: Some(Page::Bag), ..default() }, Page::Bag, &Seen { roots: default(), trial: default(), arms: &arms, at_root: false, may_take: true, settings: &Settings::default(), labels: &Labels::default(), map: None, hero: (100.0, 100.0), mastery: None, skills: Default::default(), points: [0; 5], found: &[] });
        app.world_mut().spawn((Player(0), Intent::default(), arms));
        app.insert_resource(Menu { page: Some(Page::Bag), settled: true, buttons: sheet.buttons.clone(), ..default() });
        // Goes down at one place, up at another. Says what was chosen and what was wished for.
        let mut pull = |from: Vec2, to: Vec2, key: Option<KeyCode>| {
            let chosen = std::sync::Arc::new(std::sync::Mutex::new(None));
            let says = chosen.clone();
            app.world_mut().run_system_once(move |mut menu: ResMut<Menu>, mut heroes: Query<(&Player, &mut Intent, &Arms, Option<&Skills>)>| {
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

    /// Opens the bag, takes the better staff, changes a key, and leaves without attacking.
    #[test]
    fn the_keyboard_is_enough() {
        let mut app = App::new();
        app.insert_resource(crate::Me(Player(0)));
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
        let mut arms = Arms::hero();
        arms.bag.insert(0, Gear { power: 15, ..Gear::worn(Weapon::Staff) });
        let hero = app.world_mut().spawn((Player(0), Intent::default(), arms.clone())).id();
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
                let sheet = sheet(&menu, page, &Seen { roots: default(), trial: default(), arms: &arms, at_root: false, may_take: true, settings: &settings, labels: &labels, map: None, hero: (100.0, 100.0), mastery: None, skills: Default::default(), points: [0; 5], found: &[] });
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
        assert_eq!((taken.0, taken.3), (Some(Page::Bag), Some(Own::Gear(0))), "the bag stays open, to try another");
        let closed = press(KeyCode::KeyI);
        assert_eq!(closed.0, None);
        assert!(closed.2, "the key that closes the board does nothing else");
        assert_eq!(press(KeyCode::Escape).0, Some(Page::Pause));
        for _ in 0..6 {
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
        for _ in 0..6 {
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
