//! The bag, the pause and the settings. The game waits while one of them is open, and
//! lets one tick through whenever something was asked of it.
//!
//! Each page has a file of its own, which says what it is in a `Board`: how it is laid out, what
//! its keys and mouse do and what its buttons ask for. To add a page: its name in `Page`, its
//! file, and its line in `board`.

mod bag;
mod book;
mod feats;
mod grow;
mod invite;
mod keys;
mod lost;
mod map;
mod pause;
pub mod roots;
mod settings;
mod sound;
mod tree;
mod trial;

pub use bag::{Filter, Sort};
use bag::{COLUMNS, HAND, ROWS, SHELF};

use crate::{
    coop::Session,
    chart::Chart,
    board::{BETWEEN, BUTTON, Carved, FINE, Fade, MARGIN, PLAIN, Sheet, TITLE, What, fine, hang, head, hung_by, pointed, seen_at, view_of},
    effects::Chips,
    look::{BiomeFile, HudMaterial, VEIL_AFTER},
    settings::{Do, Labels, Settings},
    title::Stays,
};
use bevy::{
    ecs::system::SystemParam,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    light::NotShadowCaster,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use crate::roots::Last;
use sylva_sim::{
    roots::{Deepest, Delve, Delver},
    skills::{Skill, Skills, Spell},
    arms::Weapon,
    mastery::Mastery,
    Body, Intent, Place, Player,
    arms::{Arms, Gear, Own, Seed},
    fight::Vitals,
    finds::Lantern,
    loot::{Chest, Fallen, Near, REST_REACH, SETTLED, in_reach},
    region::Regions,
    wear::Piece,
};
use sylva_net::Identity;
use sylva_sim::{
    book::{Book, Combo},
    trials::{Hardship, Trials, may_be_tried},
};
use sylva_worldgen::{Mat, RegionId};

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
    /// What the map shows, read while it is open.
    map: map::Map,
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

    /// Something can be changed: by a heart-tree, or out of a fight.
    fn may_change(&self) -> bool {
        self.at_root || self.settled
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

/// Where the edges of a board are, from its middle.
struct Frame {
    width: f32,
    high: f32,
    left: f32,
    right: f32,
    low: f32,
    inner: f32,
}

/// The wood of a board, and the edges of everything on it.
fn frame(out: &mut Sheet<Act>, width: f32, high: f32) -> Frame {
    out.add(0.0, 0.0, 0.0, What::Wood(Vec2::new(width, high)));
    let (left, right, low) = (MARGIN - width / 2.0, width / 2.0 - MARGIN, MARGIN - high / 2.0);
    Frame { width, high, left, right, low, inner: right - left }
}

/// One page: what it looks like and what can be done on it.
struct Board {
    /// How wide it is, in points.
    wide: f32,
    lay: fn(&mut Sheet<Act>, &Menu, &Seen),
    /// What it works out or keeps, each frame before it is laid.
    ready: fn(&mut Menu, &Seen, &mut Drawing),
    /// The button that is chosen when a button leads here.
    focus: usize,
    /// What else happens when a button leads here, from this page.
    enter: fn(&mut Menu, Option<Page>, &mut Hands),
    /// What escape does.
    escape: fn(&mut Menu, &mut Option<Act>),
    /// The keys of the game that close it too.
    closes: &'static [Do],
    /// Keys and wheel of its own.
    keys: fn(&mut Menu, &Hands, &mut Option<Act>),
    /// Its cells are those of the bag, which scrolls when the arrows leave what is seen.
    scrolls: bool,
    /// What the mouse chooses, and which way it moves a value.
    mouse: fn(&mut Menu, &mut Hands, &Pointer, &mut Option<Act>, &mut f32),
    /// What its own buttons do. `Go`, `Close` and `Look` mean the same on every page.
    act: fn(Act, f32, &mut Menu, &mut Hands),
}

/// What a page has when it says nothing else.
const UNSAID: Board = Board {
    wide: 0.0,
    lay: |_, _, _| {},
    ready: |_, _, _| {},
    focus: 0,
    enter: |_, _, _| {},
    escape: |menu, _| menu.go(None),
    closes: &[],
    keys: |_, _, _| {},
    scrolls: false,
    mouse: click,
    act: |_, _, _, _| {},
};

/// Every page.
fn board(page: Page) -> &'static Board {
    match page {
        Page::Bag => &bag::BAG,
        Page::Tree => &bag::TREE,
        Page::Grow => &grow::BOARD,
        Page::Trial => &trial::BOARD,
        Page::Map => &map::BOARD,
        Page::Pause => &pause::BOARD,
        Page::Settings => &settings::BOARD,
        Page::Keys => &keys::BOARD,
        Page::Sound => &sound::BOARD,
        Page::Feats => &feats::BOARD,
        Page::Skills => &tree::BOARD,
        Page::Book => &book::BOARD,
        Page::Invite => &invite::BOARD,
        Page::Lost => &lost::BOARD,
        Page::Roots => &roots::WAY,
        Page::Gifts => &roots::GIFTS,
        Page::Depths => &roots::END,
    }
}

/// The width that must always fit in the window.
fn wide(page: Option<Page>) -> f32 {
    match page {
        Some(page) => board(page).wide + 20.0,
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

/// What every page may read of the hero and of the game.
struct Seen<'a> {
    me: Player,
    arms: &'a Arms,
    body: &'a Body,
    vitals: &'a Vitals,
    at_root: bool,
    may_take: bool,
    settings: &'a Settings,
    labels: &'a Labels,
    /// The skill tree of the hero, and the points of each branch.
    skills: Skills,
    points: [u16; 5],
    mastery: Option<&'a Mastery>,
    /// The combinations the hero has done, and who was there.
    found: &'a [(Combo, Vec<String>)],
    place: &'a Place,
    regions: &'a Regions,
    trials: &'a Trials,
    delve: &'a Delve,
    last: &'a Last,
    /// Everyone who is here, the hero too.
    heroes: &'a [Hero<'a>],
    delvers: &'a [(Player, Option<String>, u32, Option<&'a Delver>)],
}

struct Hero<'a> {
    player: Player,
    who: Option<&'a Identity>,
    body: &'a Body,
    vitals: &'a Vitals,
}

fn sheet(menu: &Menu, page: Page, seen: &Seen) -> Sheet<Act> {
    let mut out = Sheet::default();
    (board(page).lay)(&mut out, menu, seen);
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

type Heroes<'w, 's> = Query<'w, 's, (&'static Player, &'static mut Intent, &'static Arms, Option<&'static Skills>)>;

/// What a press may act on.
#[derive(SystemParam)]
struct Hands<'w, 's> {
    me: Res<'w, crate::Me>,
    heroes: Heroes<'w, 's>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    settings: ResMut<'w, Settings>,
    chart: ResMut<'w, Chart>,
    wheel: Res<'w, AccumulatedMouseScroll>,
    motion: Option<Res<'w, AccumulatedMouseMotion>>,
    exit: MessageWriter<'w, AppExit>,
    session: Option<ResMut<'w, Session>>,
    windows: Query<'w, 's, (&'static Window, &'static mut CursorOptions), With<PrimaryWindow>>,
}

impl Hands<'_, '_> {
    fn wish(&mut self, wants: impl FnOnce(&mut Intent, &Arms)) {
        wish(self.me.0, &mut self.heroes, wants);
    }
}

/// Where the mouse is and what its button does.
struct Pointer {
    /// Whether the button went down, is down, or came up.
    left: (bool, bool, bool),
    over: Option<Vec2>,
    /// The button under it.
    under: Option<usize>,
}

/// A click chooses what is under it.
fn click(menu: &mut Menu, _: &mut Hands, pointer: &Pointer, chosen: &mut Option<Act>, step: &mut f32) {
    if pointer.left.0
        && let Some(under) = pointer.under
    {
        menu.focus = under;
        *chosen = menu.buttons.get(under).map(|(.., act)| *act);
        if let (Some(over), Some((at, size, _))) = (pointer.over, menu.buttons.get(under)) {
            // The left half of the value lowers it, anywhere else on the row raises it.
            let value = at.x + size.x / 2.0 - VALUE / 2.0;
            *step = if (value - VALUE / 2.0..value).contains(&over.x) { -1.0 } else { 1.0 };
        }
    }
}

/// With no menu open, what was asked for opens one.
fn open(menu: &mut Menu, hands: &Hands) {
    let settings = &hands.settings;
    let (page, focus) = if hands.keys.just_pressed(KeyCode::Escape) {
        (Page::Pause, 0)
    } else if menu.asked {
        (Page::Tree, SHELF)
    } else if menu.plants {
        (Page::Grow, 1 + menu.triable as usize)
    } else if menu.tries {
        (Page::Trial, trial::CALL)
    } else if settings.just_pressed(&hands.keys, Do::Bag) {
        (Page::Bag, HAND)
    } else if settings.just_pressed(&hands.keys, Do::Map) {
        (Page::Map, 0)
    } else {
        return;
    };
    menu.go(Some(page));
    menu.focus = focus;
}

/// The arrows move the choice, or change the value they are on.
fn arrows(menu: &mut Menu, keys: &ButtonInput<KeyCode>, board: &Board, chosen: &mut Option<Act>, step: &mut f32) {
    let ways = [(KeyCode::ArrowUp, Vec2::Y), (KeyCode::ArrowDown, Vec2::NEG_Y), (KeyCode::ArrowLeft, Vec2::NEG_X), (KeyCode::ArrowRight, Vec2::X)];
    // Left and right change the value of these, instead of leaving them.
    let slider = menu.buttons.get(menu.focus).map(|(.., act)| *act).filter(|act| matches!(act, Act::Mouse | Act::Volume(_)));
    for (key, way) in ways {
        if keys.just_pressed(key) {
            menu.by_keys = true;
            if slider.is_some() && way.x != 0.0 {
                (*chosen, *step) = (slider, way.x);
            } else {
                // Over the edge of what is seen, the bag follows.
                let row = menu.focus.checked_sub(SHELF).filter(|i| board.scrolls && *i < COLUMNS * ROWS).map(|i| i / COLUMNS);
                let edge = way.y > 0.0 && row == Some(0) && menu.row > 0 || way.y < 0.0 && row == Some(ROWS - 1) && menu.row + ROWS < menu.rows;
                if edge {
                    menu.scroll(-way.y as isize);
                    continue;
                }
                menu.focus = next(&menu.buttons, menu.focus, way);
            }
        }
    }
}

fn steer(mouse: Res<ButtonInput<MouseButton>>, mut menu: ResMut<Menu>, mut moved: MessageReader<CursorMoved>, projection: Single<&Projection, With<Camera3d>>, mut hands: Hands) {
    let menu = &mut *menu;
    let was = menu.page;
    (menu.just_closed, menu.pressed) = (false, false);
    let escape = hands.keys.just_pressed(KeyCode::Escape);

    // A key is being chosen: nothing else listens.
    if let Some(what) = menu.listens {
        if let Some(key) = hands.keys.get_just_pressed().next() {
            if *key == KeyCode::Escape || hands.settings.bind(what, *key) {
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
        None => open(menu, &hands),
        // The first press only lets go of what is held.
        Some(_) if escape && (menu.held_up().is_some() || menu.picked.is_some() || menu.spell.is_some()) => (menu.grip, menu.picked, menu.pressing, menu.spell, menu.carry) = (None, None, None, None, None),
        Some(page) if escape => (board(page).escape)(menu, &mut chosen),
        Some(page) if board(page).closes.iter().any(|key| hands.settings.just_pressed(&hands.keys, *key)) => menu.go(None),
        Some(page) => {
            let board = board(page);
            (board.keys)(menu, &hands, &mut chosen);
            arrows(menu, &hands.keys, board, &mut chosen, &mut step);
            // The mouse only takes over when it moves.
            let over = hands.windows.single().ok().and_then(|(window, _)| {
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
            (board.mouse)(menu, &mut hands, &Pointer { left, over, under }, &mut chosen, &mut step);
            if hands.keys.just_pressed(KeyCode::Enter) || hands.keys.just_pressed(KeyCode::Space) {
                menu.by_keys = true;
                chosen = menu.buttons.get(menu.focus).map(|(.., act)| *act);
            }
        }
    }
    moved.clear();
    menu.pressed = chosen.is_some_and(|act| act != Act::Look && (menu.may_change() || !matches!(act, Act::Use(_) | Act::Seed(_) | Act::Socket(_))));

    match chosen {
        None | Some(Act::Look) => {}
        Some(Act::Go(page)) => {
            (board(page).enter)(menu, was, &mut hands);
            menu.go(Some(page));
            menu.focus = board(page).focus;
        }
        Some(Act::Close) => menu.go(None),
        Some(act) => {
            if let Some(page) = was {
                (board(page).act)(act, step, menu, &mut hands);
            }
        }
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
    let Ok((_, mut cursor)) = hands.windows.single_mut() else { return };
    menu.freed = menu.is_open();
    if menu.is_open() {
        menu.had_mouse = cursor.grab_mode != CursorGrabMode::None;
        (cursor.grab_mode, cursor.visible) = (CursorGrabMode::None, true);
    } else if menu.had_mouse {
        (cursor.grab_mode, cursor.visible) = (CursorGrabMode::Locked, false);
    }
}

/// Like everything else, the menu only writes wishes.
fn wish(me: Player, heroes: &mut Heroes, wants: impl FnOnce(&mut Intent, &Arms)) {
    if let Some((_, mut intent, arms, _)) = heroes.iter_mut().find(|(player, ..)| **player == me) {
        wants(&mut intent, arms);
    }
}



/// What hanging a board takes. The map is drawn with the same.
#[derive(SystemParam)]
struct Drawing<'w> {
    chart: ResMut<'w, Chart>,
    carved: ResMut<'w, Carved>,
    meshes: ResMut<'w, Assets<Mesh>>,
    chips: Res<'w, Chips>,
}

/// Lays out the page that is open and hangs it, turning the board over when the page changes.
fn hang_page(commands: &mut Commands, menu: &mut Menu, board: &mut Hung, leaf: Entity, seen: &Seen, drawing: &mut Drawing, unit: f32, lively: bool) {
    let Drawing { carved, meshes, chips, .. } = drawing;
    if let Some(page) = menu.page {
        let mut new = sheet(menu, page, seen);
        // A weapon may have left the bag.
        if menu.focus >= new.buttons.len() {
            menu.focus = new.buttons.len() - 1;
            new = sheet(menu, page, seen);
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
            hang(commands, leaf, &new, same, carved, meshes, chips, &board.ink);
            board.sheet = Some(new);
        }
    } else if board.sheet.is_some() && board.fade.shown == 0.0 {
        commands.entity(leaf).despawn_related::<Children>();
        (board.sheet, board.page, board.turn) = (None, None, None);
    }
    if board.turn.as_ref().is_some_and(|turn| turn.age >= 1.0) {
        board.turn = None;
    }
}

/// What is carried hangs under the mouse, in front of everything.
fn carry(commands: &mut Commands, menu: &Menu, board: &mut Hung, hand: (Entity, &mut Transform), arms: &Arms, drawing: &mut Drawing, unit: f32) {
    let Drawing { carved, meshes, chips, .. } = drawing;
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
            hang(commands, hand.0, &out, None, carved, meshes, chips, &board.ink);
        }
    }
    let near = seen_at(HAND_AT * unit);
    *hand.1 = match menu.grip.filter(|grip| grip.up) {
        Some(grip) => Transform::from_translation((grip.at * near).extend(HAND_AT)).with_scale(Vec3::splat(near)),
        None => Transform::from_scale(Vec3::ZERO),
    };
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn draw(
    me: Res<crate::Me>,
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut menu: ResMut<Menu>,
    (settings, labels, delve, last, delving): (Res<Settings>, Res<Labels>, Res<Delve>, Res<Last>, Query<(&Player, Option<&Identity>, Option<&Deepest>, Option<&Delver>)>),
    heroes: Query<(&Player, &Arms, &Body, &Vitals, Option<&Mastery>, Option<&Identity>, Option<&Skills>, Option<&Book>)>,
    (place, regions, trials): (Res<Place>, Res<Regions>, Res<Trials>),
    projection: Single<&Projection, With<Camera3d>>,
    mut board: Single<(&mut Hung, &mut Transform)>,
    leaf: Single<Entity, With<Leaf>>,
    mut hand: Single<(Entity, &mut Transform), (With<Hand>, Without<Hung>)>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut drawing: Drawing,
    mut huds: ResMut<Assets<HudMaterial>>,
) {
    let (board, drawn) = &mut *board;
    let Some((_, arms, body, vitals, mastery, _, skills, written)) = heroes.iter().find(|(player, ..)| **player == me.0) else { return };
    let company: Vec<Hero> = heroes.iter().map(|(player, _, body, vitals, _, who, ..)| Hero { player: *player, who, body, vitals }).collect();
    let delvers: Vec<(Player, Option<String>, u32, Option<&Delver>)> = if matches!(menu.page, Some(Page::Roots | Page::Gifts | Page::Depths)) {
        delving.iter().map(|(player, who, deepest, delver)| (*player, who.map(|who| who.name.clone()), deepest.map_or(0, |deepest| deepest.0), delver)).collect()
    } else {
        Vec::new()
    };
    let seen = Seen { me: me.0, arms, body, vitals, at_root: menu.at_root, may_take: menu.at_root || menu.settled, settings: &settings, labels: &labels, skills: skills.copied().unwrap_or_default(), points: Seed::ALL.map(|seed| skills.map_or(0, |skills| skills.points(&regions, me.0, seed))), mastery, found: written.map_or(&[][..], |book| &book.found), place: &place, regions: &regions, trials: &trials, delve: &delve, last: &last, heroes: &company, delvers: &delvers };
    if let Some(page) = menu.page {
        (self::board(page).ready)(&mut menu, &seen, &mut drawing);
    }
    let unit = fine(windows.single().ok().map(|window| window.physical_height() as f32));
    drawing.carved.spin = menu.spin;
    let (lively, dt) = (settings.lively, time.delta_secs().min(0.05));

    if let Some(turn) = &mut board.turn {
        turn.age += dt / TURNS_IN;
    }
    hang_page(&mut commands, &mut menu, board, *leaf, &seen, &mut drawing, unit, lively);

    // The light belongs to the page that is seen, and to what can be chosen on it.
    let on_edge = board.turn.as_ref().is_some_and(|turn| turn.age < 0.5);
    if menu.is_open() {
        let lit = menu.buttons.get(menu.focus).filter(|(.., act)| (menu.over || menu.by_keys) && !on_edge && *act != Act::Look);
        drawing.carved.pointed = lit.map(|(at, ..)| *at);
        (drawing.carved.down, drawing.carved.at_once) = (menu.down, menu.by_keys || !lively);
    } else if board.sheet.is_some() {
        drawing.carved.pointed = None;
    }

    carry(&mut commands, &menu, board, (hand.0, &mut hand.1), arms, &mut drawing, unit);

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

/// A game to read, for the tests that lay boards out.
#[cfg(test)]
mod fixture {
    use super::*;

    pub(super) struct Fixture {
        place: Place,
        regions: Regions,
        trials: Trials,
        delve: Delve,
        last: Last,
        settings: Settings,
        labels: Labels,
        body: Body,
        vitals: Vitals,
    }

    impl Fixture {
        pub(super) fn new() -> Self {
            let body = Body::new(Vec3::ZERO);
            let vitals = Vitals::hero(Vec3::ZERO);
            Fixture { place: Place(sylva_worldgen::World::new(7)), regions: default(), trials: default(), delve: default(), last: default(), settings: default(), labels: default(), body, vitals }
        }

        pub(super) fn seen<'a>(&'a self, arms: &'a Arms, at_root: bool, may_take: bool) -> Seen<'a> {
            Seen { me: Player(0), arms, body: &self.body, vitals: &self.vitals, at_root, may_take, settings: &self.settings, labels: &self.labels, skills: default(), points: [0; 5], mastery: None, found: &[], place: &self.place, regions: &self.regions, trials: &self.trials, delve: &self.delve, last: &self.last, heroes: &[], delvers: &[] }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::chart::Known;
    use super::bag::WORN;
    use super::fixture::Fixture;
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
    fn everything_fits_on_the_board() {
        let fixture = Fixture::new();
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
        let map = map::Map {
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
                let sheet = sheet(&menu, page, &fixture.seen(&dressed[0], true, false));
                assert_spaced(&sheet, &format!("{page:?}, open {}, guest {}", door.open, door.guest));
            }
        }
        for page in [Page::Bag, Page::Tree, Page::Grow, Page::Map, Page::Pause, Page::Settings, Page::Keys, Page::Sound, Page::Feats, Page::Skills] {
            for (focus, arms) in (0..SHELF + COLUMNS * ROWS).flat_map(|focus| dressed.iter().map(move |arms| (focus, arms))) {
                let filter = [Filter::All, Filter::Weapons, Filter::Clothes][focus % 3];
                let menu = Menu { page: Some(page), giving: focus % 2 == 1, focus, row: focus % 5, rows: 12, map: map.clone(), sure: (focus > 9).then_some(Seed::Frost), filter, ..default() };
                let sheet = sheet(&menu, page, &fixture.seen(arms, true, focus % 3 == 0));
                assert_spaced(&sheet, &format!("{page:?}, focus {focus}, {filter:?}"));
            }
        }
    }

    /// Opens the bag, takes the better staff, changes a key, and leaves without attacking.
    #[test]
    fn the_keyboard_is_enough() {
        let fixture = Fixture::new();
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
            let settings = world.resource::<Settings>().clone();
            let mut menu = world.resource_mut::<Menu>();
            if let Some(page) = menu.page {
                let sheet = sheet(&menu, page, &Seen { settings: &settings, ..fixture.seen(&arms, false, true) });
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
