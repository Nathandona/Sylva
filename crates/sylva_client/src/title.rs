//! The title screen: the glade of the last journey seen at rest, the name of the game carved over
//! a few hanging boards, the heroes and the worlds, the way to a friend's, and the way into a world
//! and back.

pub mod walk;

use crate::{
    board::{BETWEEN, BUTTON, CAPS, Carved, FINE, GAP, GROUP, HEADER, LINE, MARGIN, PLAIN, Sheet, TITLE, What, fine, hang, head, hung, hung_by, pointed, seen_at, view_of},
    camera::{self, Orbit},
    capture::Capture,
    chart::Chart,
    relief::CompassSystems,
    effects::Chips,
    journey::{self, AtTitle, Open, SLOTS, Shelf},
    coop::{self, Ask, Session},
    clipboard,
    look::{HudMaterial, Sky},
    menu::{self, Menu, MenuSystems, Page as MenuPage},
    meshing::mesh_of,
    rest, save::{self, HeroFacts, WorldFacts}, titles::Face,
    settings::{Do, Settings},
    words,
};
use bevy::{
    input::keyboard::{Key, KeyboardInput},
    light::NotShadowCaster,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use sylva_sim::{
    Body, Place, Player,
    arms::Weapon,
    fight::{ARRIVAL, Vitals},
    foe::Foe,
    hours::Clock,
    wild::Quiet,
};
use sylva_worldgen::{Assembly, Mat, Part, RegionId, Terrain, VoxelModel, noise::hash, woods::{Kind, TILE}};

/// Points from side to side that always fit in the window.
const WIDE: f32 = 660.0;
/// The middle of the column of boards, left of the middle of the view.
const COLUMN: f32 = -178.0;
/// Seconds from the title to the game.
const GLIDE: f32 = 1.2;
/// Seconds for the voxels to cover the view, to wait behind them, and to leave.
const COVERS: f32 = 0.35;
const HOLDS: f32 = 0.12;
const CLEARS: f32 = 0.45;
/// How much the title looks through a longer lens than the game.
const LENS: f32 = 46.0;
/// The camera stands at least this far from the heart-tree, and this far behind the hero.
const FROM_TREE: f32 = 30.0;
const BEHIND: f32 = 13.0;
/// Its height above the ground, and the height it looks at beside the tree.
const RAISED: f32 = 3.6;
const LOOKS_AT: f32 = 6.8;
/// How far to the left of the tree it looks, for one metre of distance: the tree stands right of
/// the middle, and the boards have room.
const ASIDE: f32 = 0.2;
/// Voxels of the large letters, in points.
const CARVED: f32 = 2.9;
const HIGH_NAME: f32 = 101.0;
/// The top of the board under it.
const UNDER_NAME: f32 = 50.0;

pub struct TitlePlugin {
    /// Without it, as in pictures, nothing is read or written.
    pub root: Option<std::path::PathBuf>,
    /// Shown as soon as the game starts.
    pub opens: bool,
}

impl Plugin for TitlePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Front { root: self.root.clone(), glide: 1.0, ..default() })
            .add_systems(PostStartup, spawn.after(save::load))
            .add_systems(PreUpdate, (steer, leave).chain().after(MenuSystems))
            .add_systems(Update, (pose, (draw, wipe).chain()))
            .add_systems(PostUpdate, (shot, tuck).chain().after(camera::follow).after(CompassSystems).before(TransformSystems::Propagate))
            .add_systems(Last, switch);
        if self.opens {
            app.insert_resource(AtTitle).insert_resource(Quiet);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Page {
    #[default]
    Main,
    Heroes,
    NewHero,
    Worlds,
    NewWorld,
    Join,
    Reaching,
}

impl Page {
    /// Something is typed on it, so that letters are not keys.
    fn types(self) -> bool {
        matches!(self, Page::NewHero | Page::NewWorld | Page::Join)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Continue,
    Play,
    Friend,
    Settings,
    Quit,
    Choose(usize),
    NewHero(usize),
    EraseHero(usize),
    World(usize),
    NewWorld(usize),
    EraseWorld(usize),
    Rename,
    Create,
    Roll,
    Start,
    As(usize),
    Paste,
    Connect,
    Cancel,
    Back,
}

/// A hero as the boards tell them.
#[derive(Clone, Debug)]
struct Hero {
    facts: HeroFacts,
}

/// A world as the boards tell it.
#[derive(Clone, Copy, Debug)]
struct Land {
    facts: WorldFacts,
    seed: i32,
    played_last: u64,
}

/// The longest code or address that can be typed.
const CODE_MOST: usize = 40;

/// What comes once the view is covered.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Then {
    /// Back to the title screen.
    Title(Page),
    /// Into a journey, as it was left.
    Play,
    /// Into a new one.
    Arrive,
}

#[derive(Clone, Copy, Debug)]
struct Going {
    /// The world to load, if another one or the same one afresh.
    open: Option<Open>,
    then: Then,
    age: f32,
    done: bool,
}

#[derive(Resource, Default)]
pub struct Front {
    /// Why one is back here, after a visit.
    reason: Option<&'static str>,
    /// How large the points of the lacquer boards are (`fine`), what the mouse does to the
    /// chosen button, and whether a key chose it.
    unit: f32,
    down: bool,
    by_keys: bool,
    root: Option<std::path::PathBuf>,
    page: Page,
    focus: usize,
    /// Asked once to erase this one: a hero, or a world.
    sure: Option<Act>,
    heroes: [Option<Hero>; SLOTS],
    worlds: [Option<Land>; SLOTS],
    /// The hero who was chosen, and the slot of what is being made.
    hero: usize,
    slot: usize,
    name: String,
    seed: i32,
    typed: bool,
    code: String,
    /// A new hero is on the way to a friend, not to a world of their own.
    for_friend: bool,
    /// 0 on the title screen, 1 in the game.
    glide: f32,
    /// The hour of the title screen, which stands still.
    hour: f64,
    /// Where its camera stands.
    vantage: Vec2,
    /// Hero, camera and hour were set for the title screen of this world.
    settled: bool,
    going: Option<Going>,
    /// The hero has yet to be made of voxels.
    arrives: bool,
}

impl Front {
    /// What `sound.rs` listens to: the page, the chosen board, whether erasing was asked once, what
    /// is typed, and whether the voxels are on their way.
    pub fn heard(&self) -> (u8, usize, bool, i32, bool) {
        let typed = self.seed.wrapping_add((self.name.len() + 32 * self.code.len()) as i32);
        (self.page as u8, self.focus, self.sure.is_some(), typed, self.going.is_some_and(|going| !going.done))
    }

    /// Reads again what there is on disk.
    fn read(&mut self) {
        let Some(root) = &self.root else { return };
        self.heroes = std::array::from_fn(|i| {
            let slot = i + 1;
            journey::taken(root, Shelf::Heroes, slot).then(|| Hero { facts: save::hero_facts(&journey::hero_file(root, slot)) })
        });
        self.worlds = std::array::from_fn(|i| {
            let slot = i + 1;
            journey::taken(root, Shelf::Worlds, slot).then(|| {
                let card = journey::card(root, Shelf::Worlds, slot);
                Land { facts: save::world_facts(&journey::world_file(root, slot)), seed: card.seed, played_last: card.played_last }
            })
        });
    }

    fn go(&mut self, page: Page) {
        (self.page, self.focus, self.sure) = (page, 0, None);
    }

    /// The first hero there is, if `wanted` is not one.
    fn hero_near(&self, wanted: Option<usize>) -> Option<usize> {
        let is = |slot: usize| (1..=SLOTS).contains(&slot) && self.heroes[slot - 1].is_some();
        wanted.filter(|slot| is(*slot)).or_else(|| (1..=SLOTS).find(|slot| is(*slot)))
    }

    /// To a page where a hero or a world is picked, on the one played last.
    fn pick(&mut self, page: Page, open: Option<Open>, settings: &Settings) {
        self.go(page);
        let wanted = match page {
            Page::Heroes => self.hero_near(open.and_then(|open| open.hero)).map(Act::Choose),
            _ => open.and_then(|open| open.world).map(Act::World),
        };
        let _ = settings;
        self.focus = sheet(self, open).buttons.iter().position(|(.., act)| Some(*act) == wanted).unwrap_or(0);
    }

    fn new_hero(&mut self, slot: usize) {
        let dice = journey::fresh_id();
        (self.slot, self.name, self.typed) = (slot, journey::suggest(dice).into(), false);
        self.go(Page::NewHero);
        // Create is what most want.
        self.focus = 2;
    }

    fn new_world(&mut self, slot: usize) {
        (self.slot, self.seed, self.typed) = (slot, journey::roll(journey::now() ^ std::process::id() as u64), false);
        self.go(Page::NewWorld);
        self.focus = 2;
    }

    fn join_page(&mut self, open: Option<Open>) {
        let Some(hero) = self.hero_near(Some(self.hero).filter(|hero| *hero > 0).or(open.and_then(|open| open.hero))) else {
            self.for_friend = true;
            return self.new_hero(1);
        };
        self.hero = hero;
        self.go(Page::Join);
        let sheet = sheet(self, open);
        self.focus = sheet.buttons.iter().position(|(.., act)| *act == Act::Connect).unwrap_or(0);
    }
}

/// Stays on the camera from one world to the next, and is seen on the title screen.
#[derive(Component)]
pub struct Stays;

/// Hidden for the title screen, to be shown again.
#[derive(Component)]
struct Tucked;

#[derive(Component, Default)]
struct Hung {
    sheet: Option<Sheet<Act>>,
    ink: Handle<HudMaterial>,
}

#[derive(Component)]
struct Leaf;

#[derive(Component)]
struct Name;

/// One voxel of those that cover the view, and when it comes.
#[derive(Component)]
struct Chunk {
    at: Vec2,
    waits: f32,
}

#[derive(Component, Default)]
struct Cover;

/// Strokes of a letter, on a grid 19 high.
const NAME: [(f32, &[&[(f32, f32)]]); 5] = [
    (12.0, &[&[(11.0, 16.0), (8.5, 18.0), (4.5, 18.0), (1.5, 16.0), (1.5, 13.0), (3.5, 11.0), (8.5, 8.5), (10.5, 6.5), (10.5, 3.0), (8.0, 1.0), (4.0, 1.0), (1.0, 3.0)]]),
    (13.0, &[&[(1.0, 18.0), (3.0, 13.5), (6.5, 9.5), (10.0, 13.5), (12.0, 18.0)], &[(6.5, 9.5), (6.5, 0.5)]]),
    (10.0, &[&[(1.5, 18.0), (1.5, 1.2), (9.5, 1.2), (9.8, 3.5)]]),
    (13.0, &[&[(1.0, 18.0), (6.5, 0.8), (12.0, 18.0)]]),
    (13.0, &[&[(0.8, 0.5), (6.5, 18.2), (12.2, 0.5)], &[(3.5, 6.5), (9.5, 6.5)]]),
];
/// Leaves of the sprout that grows from the second letter: middle, length, width and slant.
const LEAVES: [(f32, f32, f32, f32, f32); 3] = [(14.6, 21.0, 3.6, 1.9, 0.55), (10.4, 22.3, 3.0, 1.6, 2.3), (-0.8, 20.2, 2.4, 1.3, 2.7)];

fn from_line(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let along = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    p.distance(a.lerp(b, along))
}

/// A letter cut thick from pale wood, heavier at its foot, with a dark rim of bark.
fn letter(which: usize) -> Assembly {
    const PAD: i32 = 5;
    let (wide, strokes) = NAME[which];
    let wood = move |x: i32, y: i32| {
        let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
        let thick = 1.55 + 0.55 * (1.0 - p.y / 19.0).clamp(0.0, 1.0);
        strokes.iter().any(|line| line.windows(2).any(|two| from_line(p, two[0].into(), two[1].into()) < thick))
    };
    let leaf = move |x: i32, y: i32| {
        let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
        LEAVES.iter().filter(|_| which == 1).find_map(|&(lx, ly, long, broad, slant)| {
            let q = Vec2::from_angle(-slant).rotate(p - Vec2::new(lx, ly));
            let thin = broad * (1.0 - (q.x / long).powi(2));
            (q.x.abs() < long && q.y.abs() < thin).then_some(if q.y.abs() < 0.45 { Mat::LeafDark } else if q.y > 0.0 { Mat::Sprout } else { Mat::LeafLight })
        })
    };
    let near = move |x: i32, y: i32, far: i32| (-far..=far).any(|dx| (-far..=far).any(|dy| dx.abs() + dy.abs() <= far + far / 2 && (wood(x + dx, y + dy) || leaf(x + dx, y + dy).is_some())));
    let size = IVec3::new(wide as i32 + PAD * 2, 19 + PAD * 2, 6);
    let model = VoxelModel::from_fn(size, |p| {
        let (x, y) = (p.x - PAD, p.y - PAD);
        match p.z {
            // The rim, and its shadow a little lower.
            0 => near(x, y + 1, 2).then_some(Mat::Ink),
            1 => near(x, y, 1).then_some(Mat::BarkDark),
            2 | 3 => wood(x, y).then_some(Mat::Bark).or_else(|| leaf(x, y)),
            4 => wood(x, y).then(|| {
                if !wood(x, y - 1) || !wood(x + 1, y) {
                    Mat::Earth
                } else if hash(x + which as i32 * 17, y / 3, 11) > 0.86 {
                    // Grain.
                    Mat::Ochre
                } else {
                    Mat::Path
                }
            }),
            // Leaves lie over the wood.
            _ => (which == 1).then(|| leaf(x, y)).flatten(),
        }
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::new(size.x as f32 / 2.0, PAD as f32 + 9.5, 0.0), Vec3::ZERO, Quat::IDENTITY, 1.0));
    out
}

fn spawn(
    mut commands: Commands,
    camera: Single<Entity, With<Camera3d>>,
    chips: Res<Chips>,
    mut huds: ResMut<Assets<HudMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut front: ResMut<Front>,
    title: Option<Res<AtTitle>>,
    session: Res<Session>,
) {
    front.read();
    // Started to join: the boards say so from the first frame.
    if matches!(session.ask, Some(Ask::Join { .. })) {
        front.go(Page::Reaching);
    }
    front.glide = if title.is_some() { 0.0 } else { 1.0 };
    let ink = huds.add(HudMaterial::default());
    commands.spawn((Stays, Hung { ink: ink.clone(), ..default() }, Transform::from_scale(Vec3::ZERO), Visibility::default(), ChildOf(*camera))).with_children(|board| {
        board.spawn((Leaf, Transform::default(), Visibility::default()));
        board.spawn((Name, Transform::default(), Visibility::default())).with_children(|name| {
            let gap = 3.6;
            let mut x = -(NAME.iter().map(|(wide, _)| wide + gap).sum::<f32>() - gap) / 2.0;
            for (i, (wide, _)) in NAME.iter().enumerate() {
                let at = Vec3::new((x + wide / 2.0) * CARVED, 0.0, 0.0);
                name.spawn((Mesh3d(meshes.add(mesh_of(&letter(i)))), MeshMaterial3d(ink.clone()), Transform::from_translation(at).with_scale(Vec3::new(CARVED, CARVED, CARVED * 0.8)), NotShadowCaster));
                x += wide + gap;
            }
        });
    });
    // The voxels that cover the view while one world gives way to another.
    let wipe = huds.add(HudMaterial::default());
    commands.spawn((Stays, Cover, Transform::from_scale(Vec3::ZERO), Visibility::default(), ChildOf(*camera))).with_children(|cover| {
        const CELL: f32 = 24.0;
        for row in -8..=8 {
            for column in -15..=15 {
                let dice = hash(column, row, 41);
                let mat = [Mat::BarkDark, Mat::BarkDark, Mat::Bark, Mat::MossDark, Mat::Ink][(hash(column, row, 43) * 4.99) as usize];
                let at = Vec2::new(column as f32, row as f32) * CELL;
                // From the edges towards the middle.
                let waits = (1.0 - (at / Vec2::new(360.0, 200.0)).length().min(1.0)) * 0.6 + dice * 0.4;
                cover.spawn((Chunk { at, waits }, chips.of(mat), MeshMaterial3d(wipe.clone()), Transform::from_scale(Vec3::ZERO), NotShadowCaster));
            }
        }
    });
}

/// Where the hero rests on the title screen, looking at the great tree.
fn face_tree(terrain: &Terrain, body: &mut Body, orbit: &mut Orbit) {
    let heart = terrain.heart(terrain.region(body.at.xz()));
    let back = (body.at.xz() - heart).normalize_or(Vec2::Y);
    let yaw = back.x.atan2(back.y);
    body.yaw = yaw;
    (orbit.yaw, orbit.pitch) = (yaw, -0.1);
}

/// On the title screen, the hero is turned to the tree and the hour stands still. In pictures, the
/// view that is asked for says what is shown.
#[allow(clippy::too_many_arguments)]
fn pose(
    me: Res<crate::Me>,
    mut commands: Commands,
    mut front: ResMut<Front>,
    title: Option<Res<AtTitle>>,
    capture: Option<Res<Capture>>,
    place: Res<Place>,
    mut heroes: Query<(&Player, &mut Body, &mut Vitals)>,
    (mut orbit, mut clock, mut menu): (ResMut<Orbit>, ResMut<Clock>, ResMut<Menu>),
    foes: Query<Entity, With<Foe>>,
) {
    if let Some(capture) = &capture {
        let page = capture.current().and_then(|(view, _)| match view.name {
            "title-heroes" => Some(Page::Heroes),
            "title-newhero" => Some(Page::NewHero),
            "title-worlds" => Some(Page::Worlds),
            "title-new" => Some(Page::NewWorld),
            "title-join" => Some(Page::Join),
            "title-reach" => Some(Page::Reaching),
            name => name.starts_with("title").then_some(Page::Main),
        });
        match page {
            Some(page) => {
                commands.insert_resource(AtTitle);
                commands.insert_resource(Quiet);
                foes.iter().for_each(|foe| commands.entity(foe).despawn());
                let refused = capture.current().is_some_and(|(view, _)| view.name == "title-refused");
                if front.page != page || title.is_none() || refused != front.reason.is_some() {
                    front.settled = false;
                    pretend(&mut front, page);
                    front.reason = refused.then(|| words::lost(sylva_net::Loss::Full));
                }
            }
            None => {
                commands.remove_resource::<AtTitle>();
                front.glide = 1.0;
            }
        }
    }
    menu.title = title.is_some();
    if title.is_none() {
        front.settled = false;
        return;
    }
    if capture.is_some_and(|capture| capture.current().is_some_and(|(_, frame)| frame < 20)) {
        front.settled = false;
    }
    let Some((_, mut body, mut vitals)) = heroes.iter_mut().find(|(player, ..)| **player == me.0) else { return };
    if !front.settled {
        front.settled = true;
        face_tree(&place.0.terrain, &mut body, &mut orbit);
        front.hour = clock.played;
        front.vantage = vantage(&place, body.at);
    }
    clock.played = front.hour;
    // Nothing can hurt them here.
    vitals.health = vitals.health_most;
}

/// Why one is back, or why nothing happened, on a small board that hangs from `top`.
fn said(out: &mut Sheet<Act>, x: f32, top: f32, wide: f32, reason: &str) {
    let room = wide - 2.0 * MARGIN;
    let lines = crate::letters::wrap(reason, room as i32);
    let high = 2.0 * MARGIN + (lines.len() - 1) as f32 * LINE + CAPS;
    out.add(x, top - high / 2.0, 0.0, What::Wood(Vec2::new(wide, high)));
    for (i, line) in lines.into_iter().enumerate() {
        out.centred(x, top - MARGIN - CAPS - i as f32 * LINE, 1.0, Mat::Silk, line);
    }
}

/// Heroes and worlds that are only there for pictures.
fn pretend(front: &mut Front, page: Page) {
    let hero = |name: &str, weapon, power, seeds| Some(Hero { facts: HeroFacts { name: name.into(), weapon, power, seeds } });
    front.heroes = [hero("Wren", Weapon::Staff, 12, 3), hero("Moss", Weapon::Daggers, 27, 5), hero("Juniper", Weapon::Sword, 9, 0), None, None, None];
    let land = |rests_in, planted, seed, ago| Some(Land { facts: WorldFacts { rests_in, planted, played: 4300.0 }, seed, played_last: journey::now() - ago });
    front.worlds = [land((0, 0), 1, 7, 0), land((0, -1), 4, 48213, 200_000), None, None, None, None];
    front.go(page);
    (front.glide, front.slot, front.hero, front.seed) = (0.0, 3, 1, 48213);
    (front.name, front.code) = ("Sorrel".into(), "KMPT-7QXA".into());
    if matches!(page, Page::NewHero | Page::NewWorld) {
        front.focus = 2;
    }
}

/// How much stands between the camera and what it should see: trunks and their crowns close to
/// the line to the hero, and to the first half of the way to the tree.
fn hidden(place: &Place, from: Vec2, hero: Vec2, heart: Vec2) -> usize {
    let terrain = place.0.terrain;
    let small = |kind: Kind| matches!(kind, Kind::Tuft | Kind::Fern | Kind::Flowers | Kind::Mushrooms | Kind::Sage);
    let (low, high) = (from.min(heart) - 8.0, from.max(heart) + 8.0);
    let (low, high) = ((low / TILE).floor().as_ivec2(), (high / TILE).floor().as_ivec2());
    let wild = (low.x..=high.x).flat_map(|x| (low.y..=high.y).map(move |z| IVec2::new(x, z))).flat_map(|tile| terrain.trees(tile));
    let sown = place.0.around(hero.extend(0.0).xzy()).placements.iter().copied();
    wild.chain(sown)
        .filter(|plant| !small(plant.kind))
        .map(|plant| plant.at.xz())
        .filter(|at| from_line(*at, from, hero) < 4.5 || from_line(*at, from, from.lerp(heart, 0.6)) < 4.5)
        .count()
}

/// Where the camera of the title screen stands: behind the hero as seen from the tree, or a little
/// aside or closer if the forest is in the way.
fn vantage(place: &Place, hero: Vec3) -> Vec2 {
    let terrain = place.0.terrain;
    let heart = terrain.heart(terrain.region(hero.xz()));
    let back = (hero.xz() - heart).normalize_or(Vec2::Y);
    let right = Vec2::new(back.y, -back.x);
    let behind = (hero.xz().distance(heart) + BEHIND).max(FROM_TREE) - hero.xz().distance(heart);
    let spots = [1.0, 0.65, 0.4].into_iter().flat_map(|share| [0.0, 3.0, -3.0, 6.0, -6.0].map(|aside| hero.xz() + back * behind * share + right * aside));
    spots.min_by_key(|spot| hidden(place, *spot, hero.xz(), heart)).unwrap_or(hero.xz() + back * behind)
}

/// The camera of the title screen: what it stands on, what it looks at.
fn composed(place: &Place, hero: Vec3, spot: Vec2, t: f32) -> Transform {
    let terrain = place.0.terrain;
    let heart = terrain.heart(terrain.region(hero.xz()));
    let back = (spot - heart).normalize_or(Vec2::Y);
    let right = Vec2::new(back.y, -back.x);
    let away = spot.distance(heart);
    let stands = spot + right * (t * 0.07).sin() * 1.4;
    // Never in a hill, and high enough to see over what lies in front.
    let ground = (0..6).map(|i| terrain.surface(stands.x - back.x * i as f32 * 2.0, stands.y - back.y * i as f32 * 2.0)).fold(f32::MIN, f32::max);
    let from = Vec3::new(stands.x, ground.max(hero.y) + RAISED + (t * 0.05).sin() * 0.35, stands.y);
    let aim = heart - right * away * ASIDE;
    let at = Vec3::new(aim.x, terrain.surface(heart.x, heart.y) + LOOKS_AT, aim.y);
    Transform::from_translation(from).looking_at(at, Vec3::Y)
}

/// Draws the camera from the title to its place behind the hero.
fn shot(
    me: Res<crate::Me>,
    time: Res<Time<Real>>,
    front: Res<Front>,
    place: Res<Place>,
    heroes: Query<(&Player, &Body)>,
    camera: Single<(&mut Transform, &mut Projection), With<Camera3d>>,
    mut sky: Single<&mut Transform, (With<Sky>, Without<Camera3d>)>,
) {
    let Some((_, body)) = heroes.iter().find(|(player, _)| **player == me.0) else { return };
    let (mut drawn, mut projection) = camera.into_inner();
    let there = crate::board::ease_out(front.glide);
    if let Projection::Perspective(lens) = &mut *projection {
        let fov = LENS.lerp(58.0, there).to_radians();
        if lens.fov != fov {
            lens.fov = fov;
        }
    }
    if front.glide >= 1.0 {
        return;
    }
    let title = composed(&place, body.at, front.vantage, time.elapsed_secs());
    drawn.translation = title.translation.lerp(drawn.translation, there);
    drawn.rotation = title.rotation.slerp(drawn.rotation, there);
    sky.translation = drawn.translation;
}

/// The bars and the small map wait out of sight, then come in from their edge.
fn tuck(
    mut commands: Commands,
    front: Res<Front>,
    camera: Single<Entity, With<Camera3d>>,
    mut huds: Query<(Entity, &ChildOf, &mut Transform, &mut Visibility, Has<Tucked>), Without<Stays>>,
    mut hints: Query<&mut Transform, (With<rest::Hint>, Without<ChildOf>)>,
) {
    let title = front.glide < 1.0;
    if title {
        hints.iter_mut().for_each(|mut hint| hint.scale = Vec3::ZERO);
    }
    for (entity, child, mut drawn, mut shown, tucked) in &mut huds {
        if child.parent() != *camera {
            continue;
        }
        if front.glide < 0.25 {
            if !tucked && *shown != Visibility::Hidden {
                commands.entity(entity).insert(Tucked);
                *shown = Visibility::Hidden;
            }
        } else if tucked {
            commands.entity(entity).remove::<Tucked>();
            *shown = Visibility::Inherited;
        }
        if title {
            let left = 1.0 - crate::board::ease_out((front.glide - 0.25) / 0.75);
            let way = drawn.translation.xy().signum() * Vec2::new(1.0, 1.0);
            drawn.translation += (way * left * 0.09).extend(0.0);
        }
    }
}

fn days_ago(then: u64) -> String {
    match journey::now().saturating_sub(then) / 86_400 {
        _ if then == 0 => "not yet played".into(),
        0 => "played today".into(),
        1 => "played yesterday".into(),
        days => format!("played {days} days ago"),
    }
}

fn many(count: usize, one: &str) -> String {
    format!("{count} {one}{}", if count == 1 { "" } else { "s" })
}

fn place_of(land: &Land) -> &'static str {
    let id = RegionId::new(land.facts.rests_in.0, land.facts.rests_in.1);
    words::land(Terrain { seed: land.seed }.character(id))
}

fn of_hero(hero: &Hero) -> String {
    let mut weapon = words::kind(hero.facts.weapon).to_string();
    weapon[..1].make_ascii_uppercase();
    let seeds = (hero.facts.seeds > 0).then(|| many(hero.facts.seeds, "seed"));
    std::iter::once(format!("{weapon} {}", hero.facts.power)).chain(seeds).collect::<Vec<_>>().join(", ")
}

fn of_world(land: &Land) -> String {
    let planted = (land.facts.planted > 0).then(|| many(land.facts.planted, "region") + " planted");
    std::iter::once(format!("World {}", land.seed)).chain(planted).chain([days_ago(land.played_last)]).collect::<Vec<_>>().join(", ")
}

/// A button of the boards that are not of wood.
fn small(out: &mut Sheet<Act>, at: Vec2, wide: f32, label: &str, act: Act) {
    chip(out, at, Vec2::new(wide, BUTTON), label, act);
}

fn chip(out: &mut Sheet<Act>, at: Vec2, size: Vec2, label: &str, act: Act) {
    lit(out, at, size, label, false, act);
}

/// A button that stays lit while it is the one chosen.
fn lit(out: &mut Sheet<Act>, at: Vec2, size: Vec2, label: &str, on: bool, act: Act) {
    let (mat, shade) = if on { (Mat::Malachite, 2.0 * FINE) } else { (Mat::LacquerLit, PLAIN) };
    out.add(at.x, at.y, 6.3, What::Cell(size, mat, shade));
    out.centred(at.x, at.y - 2.0, 1.0, Mat::Silk, label);
    out.buttons.push((at, size, act));
}

/// The width that must always fit in the window, in the points of the page: the first one stands
/// beside the hero, under a name that has the points of the view.
fn wide(page: Page, unit: f32) -> f32 {
    if page == Page::Main { WIDE / unit } else { WIDE }
}

/// A place to type in: what is there, large, with where the next letter goes.
fn field(out: &mut Sheet<Act>, at: Vec2, wide: f32, typed: &str, empty: &str) {
    const HIGH: f32 = 26.0;
    out.add(at.x, at.y, 6.3, What::Card(Vec2::new(wide, HIGH), Mat::LacquerLit, 0.6));
    if typed.is_empty() {
        out.centred(at.x, at.y - 2.0, 1.0, Mat::SilkDim, empty);
    } else {
        let text = format!("{typed}_");
        // As large as fits.
        let size = if crate::letters::width(&text) as f32 * 2.0 + 12.0 <= wide { 2.0 } else { 1.0 };
        out.centred(at.x, at.y - 3.5 * size, size, Mat::Silk, text);
    }
}

/// How wide the boards of heroes and worlds are, and how high each of them.
const SHELVES: f32 = 420.0;
const CARD: f32 = 42.0;

/// The heroes, or the worlds, and one place for the next while there is room.
fn shelf(out: &mut Sheet<Act>, title: &str, sure: Option<Act>, cards: [Option<(String, String)>; SLOTS], play: fn(usize) -> Act, new: (&str, fn(usize) -> Act), erase: fn(usize) -> Act) {
    let empty = cards.iter().position(Option::is_none);
    let rows: Vec<_> = cards.into_iter().enumerate().filter(|(i, card)| card.is_some() || Some(*i) == empty).collect();
    let size = Vec2::new(SHELVES, HEADER + rows.len() as f32 * (CARD + GAP) - GAP + MARGIN);
    out.add(0.0, 0.0, 0.0, What::Wood(size));
    let (left, right) = (MARGIN - size.x / 2.0, size.x / 2.0 - MARGIN);
    let top = out.header(size.x, size.y, title);
    for (row, (i, card)) in rows.into_iter().enumerate() {
        let (slot, y) = (i + 1, top - CARD / 2.0 - row as f32 * (CARD + GAP));
        out.add(0.0, y, 6.2, What::Card(Vec2::new(right - left, CARD), Mat::LacquerLit, 0.6));
        let (words_at, end) = (left + 10.0, right - 10.0);
        match card {
            Some((name, line)) => {
                out.carve(words_at, y + 4.0, Face::Head, Mat::Silk, name);
                let asked = sure == Some(erase(slot));
                out.text(words_at, y - 12.0, 1.0, Mat::SilkDim, line);
                small(out, Vec2::new(end - 58.0 - BETWEEN - 26.0, y), 52.0, "Play", play(slot));
                small(out, Vec2::new(end - 29.0, y), 58.0, if asked { "Sure?" } else { "Erase" }, erase(slot));
            }
            None => small(out, Vec2::new(0.0, y), 110.0, new.0, new.1(slot)),
        }
    }
    chip(out, Vec2::new(right - 29.0, head(size.y)), Vec2::new(58.0, TITLE), "Back", Act::Back);
}

fn sheet(front: &Front, open: Option<Open>) -> Sheet<Act> {
    let mut out = Sheet::default();
    out.unit = if front.unit > 0.0 { front.unit } else { fine(None) };
    match front.page {
        Page::Main => {
            let going = open.and_then(|open| {
                let hero = front.heroes.get(open.hero?.checked_sub(1)?)?.as_ref()?;
                let land = front.worlds.get(open.world?.checked_sub(1)?)?.as_ref()?;
                Some(format!("{}, {}", hero.facts.name, place_of(land)))
            });
            let entries = [("Play", Act::Play), ("Join a friend", Act::Friend), ("Settings", Act::Settings), ("Quit", Act::Quit)];
            // One board under the name, of the same blocks as every other.
            const ENTRY: f32 = 22.0;
            const LARGE: f32 = 42.0;
            let first = if going.is_some() { LARGE + GAP } else { 0.0 };
            let size = Vec2::new(250.0, 2.0 * MARGIN + first + entries.len() as f32 * (ENTRY + GAP) - GAP);
            let (x, top) = ((COLUMN / out.unit).round(), (UNDER_NAME / out.unit).round());
            out.add(x, top - size.y / 2.0, 0.0, What::Wood(size));
            let wide = size.x - 2.0 * MARGIN;
            let mut y = top - MARGIN;
            let mut block = |y: f32, high: f32, (mat, shade): (Mat, f32), act: Act| {
                let at = Vec2::new(x, y - high / 2.0);
                out.add(at.x, at.y, 6.3, What::Cell(Vec2::new(wide, high), mat, shade));
                out.buttons.push((at, Vec2::new(wide, high), act));
            };
            let left = x - wide / 2.0 + 10.0;
            if going.is_some() {
                block(y, LARGE, (Mat::Malachite, 2.0 * FINE), Act::Continue);
            }
            for (i, (_, act)) in entries.iter().enumerate() {
                block(y - first - i as f32 * (ENTRY + GAP), ENTRY, (Mat::LacquerLit, PLAIN), *act);
            }
            if let Some(line) = going {
                out.carve(left, y - 19.0, Face::Head, Mat::Silk, "Continue");
                out.text(left, y - 33.0, 1.0, Mat::Silk, line);
                y -= first;
            }
            for (label, _) in entries {
                out.text(left, y - ENTRY / 2.0 - 2.0, 1.0, Mat::Silk, label);
                y -= ENTRY + GAP;
            }
            if let Some(reason) = front.reason {
                said(&mut out, x, top - size.y - GROUP, size.x, reason);
            }
        }
        Page::Heroes => {
            let cards = std::array::from_fn(|i| front.heroes[i].as_ref().map(|hero| (hero.facts.name.clone(), of_hero(hero))));
            shelf(&mut out, "Heroes", front.sure, cards, Act::Choose, ("New hero", Act::NewHero), Act::EraseHero);
        }
        Page::Worlds => {
            let cards = std::array::from_fn(|i| front.worlds[i].as_ref().map(|land| (place_of(land).to_string(), of_world(land))));
            shelf(&mut out, "Worlds", front.sure, cards, Act::World, ("New world", Act::NewWorld), Act::EraseWorld);
        }
        Page::NewHero => {
            const NAMED: f32 = 26.0;
            let size = Vec2::new(330.0, HEADER + NAMED + GROUP + BUTTON + MARGIN);
            out.add(0.0, 0.0, 0.0, What::Wood(size));
            let (left, right, low) = (MARGIN - size.x / 2.0, size.x / 2.0 - MARGIN, MARGIN - size.y / 2.0);
            let top = out.header(size.x, size.y, "New hero");
            field(&mut out, Vec2::new(0.0, top - NAMED / 2.0), right - left, &front.name, "Name");
            const BACK: f32 = 80.0;
            let row = low + BUTTON / 2.0;
            let half = (right - left - BACK - 2.0 * BETWEEN) / 2.0;
            small(&mut out, Vec2::new(left + BACK / 2.0, row), BACK, "Back", Act::Back);
            small(&mut out, Vec2::new(left + BACK + BETWEEN + half / 2.0, row), half, "Another name", Act::Rename);
            small(&mut out, Vec2::new(right - half / 2.0, row), half, "Create", Act::Create);
        }
        Page::NewWorld => {
            const NUMBER: f32 = 32.0;
            let size = Vec2::new(330.0, HEADER + NUMBER + GROUP + BUTTON + MARGIN);
            out.add(0.0, 0.0, 0.0, What::Wood(size));
            let (left, right, low) = (MARGIN - size.x / 2.0, size.x / 2.0 - MARGIN, MARGIN - size.y / 2.0);
            let top = out.header(size.x, size.y, "New world");
            out.carve(left, top - NUMBER, Face::Number, Mat::Silk, front.seed.to_string());
            const BACK: f32 = 80.0;
            let row = low + BUTTON / 2.0;
            let half = (right - left - BACK - 2.0 * BETWEEN) / 2.0;
            small(&mut out, Vec2::new(left + BACK / 2.0, row), BACK, "Back", Act::Back);
            small(&mut out, Vec2::new(left + BACK + BETWEEN + half / 2.0, row), half, "Roll another", Act::Roll);
            small(&mut out, Vec2::new(right - half / 2.0, row), half, "Begin", Act::Start);
        }
        Page::Join => {
            // Who goes, then where.
            const FIELD: f32 = 26.0;
            let heroes: Vec<(usize, &Hero)> = front.heroes.iter().enumerate().filter_map(|(i, hero)| Some((i + 1, hero.as_ref()?))).collect();
            let rows = heroes.len().div_ceil(3).max(1) as f32;
            let size = Vec2::new(SHELVES, HEADER + rows * (BUTTON + GAP) - GAP + GROUP + FIELD + GROUP + BUTTON + MARGIN);
            out.add(0.0, 0.0, 0.0, What::Wood(size));
            let (left, right, low) = (MARGIN - size.x / 2.0, size.x / 2.0 - MARGIN, MARGIN - size.y / 2.0);
            let top = out.header(size.x, size.y, "Join a friend");
            let third = (right - left - 2.0 * GAP) / 3.0;
            for (i, (slot, hero)) in heroes.iter().enumerate() {
                let at = Vec2::new(left + third / 2.0 + (i % 3) as f32 * (third + GAP), top - BUTTON / 2.0 - (i / 3) as f32 * (BUTTON + GAP));
                lit(&mut out, at, Vec2::new(third, BUTTON), &hero.facts.name, *slot == front.hero, Act::As(*slot));
            }
            let y = top - rows * (BUTTON + GAP) + GAP - GROUP - FIELD / 2.0;
            field(&mut out, Vec2::new(0.0, y), right - left, &front.code, "Code or address");
            let row = low + BUTTON / 2.0;
            let half = (right - left - BETWEEN) / 2.0;
            small(&mut out, Vec2::new(left + half / 2.0, row), half, "Paste", Act::Paste);
            small(&mut out, Vec2::new(right - half / 2.0, row), half, "Join", Act::Connect);
            chip(&mut out, Vec2::new(right - 29.0, head(size.y)), Vec2::new(58.0, TITLE), "Back", Act::Back);
        }
        Page::Reaching => {
            let size = Vec2::new(250.0, HEADER + BUTTON + MARGIN);
            out.add(0.0, 0.0, 0.0, What::Wood(size));
            out.header(size.x, size.y, "Joining");
            small(&mut out, Vec2::new(0.0, MARGIN - size.y / 2.0 + BUTTON / 2.0), size.x - 2.0 * MARGIN, "Cancel", Act::Cancel);
        }
    }
    out
}

/// Arrows or the walking keys, Enter or the key that opens, Escape, and the mouse: as in the menus.
#[allow(clippy::too_many_arguments)]
fn steer(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut typed: MessageReader<KeyboardInput>,
    mut moved: MessageReader<CursorMoved>,
    (settings, open, time, mut session): (Res<Settings>, Option<Res<Open>>, Res<Time<Real>>, ResMut<Session>),
    mut front: ResMut<Front>,
    mut menu: ResMut<Menu>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    projection: Single<&Projection, With<Camera3d>>,
    (title, deaf): (Option<Res<AtTitle>>, Option<Res<Deaf>>),
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    if deaf.is_some() {
        return;
    }
    let typed: Vec<KeyboardInput> = typed.read().cloned().collect();
    let stirred = moved.read().count() > 0;
    if title.is_none() {
        // On the way into the world, walking cuts it short.
        if front.glide < 1.0 {
            let walks = [Do::Ahead, Do::Back, Do::Left, Do::Right].into_iter().any(|key| settings.pressed(&keys, key));
            front.glide = if walks { 1.0 } else { (front.glide + time.delta_secs().min(0.05) / GLIDE).min(1.0) };
        }
        return;
    }
    if let Ok((_, mut cursor)) = windows.single_mut()
        && cursor.grab_mode != CursorGrabMode::None
    {
        (cursor.grab_mode, cursor.visible) = (CursorGrabMode::None, true);
    }
    // The settings have the keys, or the view is covered.
    if menu.is_open() || front.going.is_some() || !menu::closed_but_title(&menu) {
        return;
    }
    let open = open.map(|open| *open);
    let unit = fine(windows.single().ok().map(|(window, _)| window.physical_height() as f32));
    if front.unit != unit {
        front.unit = unit;
    }
    let Sheet { buttons, unit, .. } = sheet(&front, open);
    front.focus = front.focus.min(buttons.len().saturating_sub(1));
    let mut focus = front.focus;
    let types = front.page.types();
    let ways = [(KeyCode::ArrowUp, Do::Ahead, Vec2::Y), (KeyCode::ArrowDown, Do::Back, Vec2::NEG_Y), (KeyCode::ArrowLeft, Do::Left, Vec2::NEG_X), (KeyCode::ArrowRight, Do::Right, Vec2::X)];
    for (arrow, walk, way) in ways {
        // Where something is typed, letters are only letters.
        if keys.just_pressed(arrow) || !types && settings.just_pressed(&keys, walk) {
            focus = menu::next(&buttons, focus, way);
            front.by_keys = true;
        }
    }
    let over = windows.single().ok().and_then(|(window, _)| Some(pointed(view_of(&projection), wide(front.page, unit), unit, window.cursor_position()? / window.size())));
    let under = over.and_then(|over| buttons.iter().position(|(at, size, _)| ((over - *at).abs() * 2.0).cmplt(*size).all()));
    if stirred {
        focus = under.unwrap_or(focus);
        front.by_keys = false;
    }
    front.down = mouse.pressed(MouseButton::Left) && under == Some(focus);
    if focus != front.focus {
        (front.focus, front.sure) = (focus, None);
    }
    let control = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    let mut paste = types && control && keys.just_pressed(KeyCode::KeyV);
    for key in typed.iter().filter(|key| types && !control && key.state.is_pressed()) {
        front.type_in(&key.logical_key);
    }
    let clicked = mouse.just_pressed(MouseButton::Left) && under.is_some();
    let pressed = keys.just_pressed(KeyCode::Enter) || !types && (keys.just_pressed(KeyCode::Space) || settings.just_pressed(&keys, Do::Reach));
    let act = if keys.just_pressed(KeyCode::Escape) {
        match front.page {
            Page::Main => None,
            Page::Reaching => Some(Act::Cancel),
            _ => Some(Act::Back),
        }
    } else if clicked || pressed {
        buttons.get(under.filter(|_| clicked).unwrap_or(front.focus)).map(|(.., act)| *act)
    } else {
        None
    };
    // Into the world of the journey that is open, or first into another.
    let enter = obey(&mut front, &mut menu, &mut session, &mut exit, act, open, &settings, &mut paste);
    // Only a real window has a clipboard: nothing without one may read the user's.
    if paste && front.page == Page::Join && windows.single().is_ok() && let Some(text) = clipboard::get() {
        front.code = text.trim().chars().filter(|c| !c.is_whitespace()).take(CODE_MOST).collect();
        front.reason = None;
    }
    let Some(there) = enter else { return };
    if let Some(root) = &front.root
        && let Err(error) = journey::visit(root, there.hero, there.world)
    {
        warn!("could not note what is played: {error}");
    }
    let same = open == Some(there);
    if same && act == Some(Act::Continue) {
        commands.remove_resource::<AtTitle>();
        commands.remove_resource::<Quiet>();
        menu.title = false;
        menu.swallow();
    } else {
        front.going = go((!same).then_some(there), Then::Play);
    }
}

fn go(open: Option<Open>, then: Then) -> Option<Going> {
    Some(Going { open, then, age: 0.0, done: false })
}

/// Does what was chosen. Says which world to go into, if one was.
#[allow(clippy::too_many_arguments)]
fn obey(front: &mut Front, menu: &mut Menu, session: &mut Session, exit: &mut MessageWriter<AppExit>, act: Option<Act>, open: Option<Open>, settings: &Settings, paste: &mut bool) -> Option<Open> {
    let root = front.root.clone();
    if act.is_some() && act != Some(Act::Paste) {
        front.reason = None;
    }
    let mut enter = None;
    match act {
        None => {}
        Some(Act::Continue) => enter = open,
        Some(Act::Play) => {
            front.for_friend = false;
            front.pick(Page::Heroes, open, settings);
        }
        Some(Act::Friend) => front.join_page(open),
        Some(Act::Settings) => menu.go(Some(MenuPage::Settings)),
        Some(Act::Quit) => drop(exit.write(AppExit::Success)),
        Some(Act::Back) => match front.page {
            Page::Worlds => front.pick(Page::Heroes, open, settings),
            Page::NewHero if front.for_friend => front.go(Page::Main),
            Page::NewHero => front.pick(Page::Heroes, open, settings),
            Page::NewWorld => front.pick(Page::Worlds, open, settings),
            _ => front.go(Page::Main),
        },
        Some(Act::Choose(slot)) => {
            front.hero = slot;
            front.pick(Page::Worlds, open, settings);
        }
        Some(Act::NewHero(slot)) => front.new_hero(slot),
        Some(Act::Rename) => {
            let before = front.name.clone();
            let mut dice = journey::fresh_id();
            while journey::suggest(dice) == before {
                dice = dice.wrapping_add(1);
            }
            (front.name, front.typed) = (journey::suggest(dice).into(), false);
        }
        Some(Act::Create) => {
            if let Some(root) = &root {
                match journey::new_hero(root, front.slot, &front.name) {
                    Ok(()) => {
                        front.read();
                        front.hero = front.slot;
                        match front.for_friend {
                            true => front.join_page(open),
                            false => front.pick(Page::Worlds, open, settings),
                        }
                        front.for_friend = false;
                    }
                    Err(error) => warn!("could not make a hero: {error}"),
                }
            }
        }
        Some(Act::NewWorld(slot)) => front.new_world(slot),
        Some(Act::Roll) => {
            front.seed = journey::roll(journey::now() ^ (front.seed as u64) << 20);
            front.typed = false;
        }
        Some(Act::World(slot)) => {
            if let Some(land) = front.worlds[slot - 1] {
                enter = Some(Open { hero: Some(front.hero), world: Some(slot), seed: land.seed });
            }
        }
        Some(Act::Start) => {
            if let Some(root) = &root {
                let (slot, seed) = (front.slot, front.seed);
                match journey::new_world(root, slot, seed) {
                    Ok(()) => {
                        if let Err(error) = journey::visit(root, Some(front.hero), Some(slot)) {
                            warn!("could not note what is played: {error}");
                        }
                        front.going = go(Some(Open { hero: Some(front.hero), world: Some(slot), seed }), Then::Arrive);
                    }
                    Err(error) => warn!("could not begin a world: {error}"),
                }
            }
        }
        Some(act @ (Act::EraseHero(_) | Act::EraseWorld(_))) if front.sure != Some(act) => front.sure = Some(act),
        Some(act @ (Act::EraseHero(slot) | Act::EraseWorld(slot))) => {
            if let Some(root) = &root {
                let shelf = if matches!(act, Act::EraseHero(_)) { Shelf::Heroes } else { Shelf::Worlds };
                if let Err(error) = journey::erase(root, shelf, slot) {
                    warn!("could not move it aside: {error}");
                }
                front.sure = None;
                front.read();
                // What stood behind the title is gone.
                let gone = open.is_some_and(|open| if shelf == Shelf::Heroes { open.hero == Some(slot) } else { open.world == Some(slot) });
                if gone {
                    let (hero, world) = journey::last(root);
                    let seed = world.map_or(journey::FIRST_SEED, |slot| journey::card(root, Shelf::Worlds, slot).seed);
                    front.going = go(Some(Open { hero, world, seed }), Then::Title(front.page));
                }
            }
        }
        Some(Act::As(slot)) => front.hero = slot,
        Some(Act::Paste) => *paste = true,
        Some(Act::Connect) => {
            if let Some(to) = coop::way(&front.code) {
                session.ask = Some(Ask::Join { hero: Some(front.hero), to });
                front.go(Page::Reaching);
            }
        }
        Some(Act::Cancel) => session.ask = Some(Ask::GoHome),
    }
    enter
}

impl Front {
    /// A key on a page where something is typed.
    fn type_in(&mut self, key: &Key) {
        match (self.page, key) {
            (Page::NewWorld, Key::Character(text)) => {
                for digit in text.chars().filter_map(|c| c.to_digit(10)) {
                    // The first figure typed replaces what was rolled.
                    let before = if self.typed { self.seed } else { 0 };
                    if before < 100_000 {
                        (self.seed, self.typed) = (before * 10 + digit as i32, true);
                    }
                }
            }
            (Page::NewWorld, Key::Backspace) => (self.seed, self.typed) = (self.seed / 10, true),
            (Page::NewHero, Key::Character(_) | Key::Space | Key::Backspace) => {
                if !self.typed {
                    self.name.clear();
                    self.typed = true;
                }
                match key {
                    Key::Backspace => drop(self.name.pop()),
                    Key::Space if !self.name.is_empty() => self.name.push(' '),
                    Key::Character(text) => self.name.extend(text.chars().filter(char::is_ascii_alphanumeric)),
                    _ => {}
                }
                self.name.truncate(sylva_net::NAME_MOST);
            }
            (Page::Join, Key::Character(text)) => {
                self.code.extend(text.chars().filter(|c| c.is_ascii_alphanumeric() || ".:-[]".contains(*c)));
                self.code.truncate(CODE_MOST);
            }
            (Page::Join, Key::Backspace) => drop(self.code.pop()),
            _ => {}
        }
    }
}

/// From the pause menu: all is saved, and one's own world comes back as the title screen.
fn leave(mut front: ResMut<Front>, mut menu: ResMut<Menu>, mut session: ResMut<Session>, open: Option<Res<Open>>) {
    if !std::mem::take(&mut menu.leave) || front.going.is_some() {
        return;
    }
    if session.away() {
        session.ask = Some(Ask::GoHome);
    } else {
        front.going = open.map(|open| Going { open: Some(*open), then: Then::Title(Page::Main), age: 0.0, done: false });
    }
}

/// Into a friend's world, which has just been laid behind the boards.
pub fn enter(world: &mut World) {
    if let Some(mut front) = world.get_resource_mut::<Front>() {
        front.going = Some(Going { open: None, then: Then::Play, age: 0.0, done: false });
    } else {
        world.remove_resource::<AtTitle>();
        world.remove_resource::<Quiet>();
        world.resource_mut::<Menu>().title = false;
    }
}

/// Home again after a visit, with a word about why if there is one to say.
pub fn back(world: &mut World, said: Option<&'static str>) {
    world.resource_mut::<Menu>().title = true;
    let Some(mut front) = world.get_resource_mut::<Front>() else { return };
    front.read();
    front.go(Page::Main);
    (front.reason, front.glide, front.settled, front.going) = (said, 0.0, false, None);
}

/// Hangs the boards of the title screen, which leave to the left on the way into the world.
#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    front: Res<Front>,
    menu: Res<Menu>,
    open: Option<Res<Open>>,
    projection: Single<&Projection, With<Camera3d>>,
    mut board: Single<(&mut Hung, &mut Transform)>,
    leaf: Single<Entity, With<Leaf>>,
    mut name: Single<&mut Transform, (With<Name>, Without<Hung>)>,
    mut carved: ResMut<Carved>,
    mut meshes: ResMut<Assets<Mesh>>,
    chips: Res<Chips>,
) {
    let (board, drawn) = &mut *board;
    let gone = crate::board::ease_out(front.glide);
    if front.glide >= 1.0 || menu.is_open() {
        drawn.scale = Vec3::ZERO;
        return;
    }
    // Pictures have no files: as if the first of each was played last.
    let pictured = front.root.is_none().then_some(Open { hero: Some(1), world: Some(1), seed: 0 });
    let new = sheet(&front, pictured.or(open.map(|open| *open)));
    if board.sheet.as_ref() != Some(&new) {
        hang(&mut commands, *leaf, &new, board.sheet.as_ref(), &mut carved, &mut meshes, &chips, &board.ink);
        board.sheet = Some(new);
    }
    let sheet = board.sheet.as_ref();
    carved.pointed = sheet.and_then(|sheet| sheet.buttons.get(front.focus)).map(|(at, ..)| *at);
    (carved.down, carved.at_once) = (front.down, front.by_keys);
    let unit = sheet.map_or(1.0, |sheet| sheet.unit);
    **drawn = hung_by(view_of(&projection), Vec2::new(-460.0 * gone / unit, 0.0), wide(front.page, unit), unit);
    let shown = (front.page == Page::Main) as i32 as f32;
    // The letters stand out of the plane of the boards, and lean to the edge without this.
    let near = seen_at(14.0);
    **name = Transform::from_xyz(COLUMN * near / unit, HIGH_NAME * near / unit, 0.0).with_scale(Vec3::splat(shown * near / unit));
}

/// Voxels swallow the view, and give it back.
fn wipe(
    time: Res<Time<Real>>,
    mut front: ResMut<Front>,
    projection: Single<&Projection, With<Camera3d>>,
    mut cover: Single<&mut Transform, (With<Cover>, Without<Chunk>)>,
    mut chunks: Query<(&Chunk, &mut Transform)>,
) {
    let Some(going) = &mut front.going else {
        cover.scale = Vec3::ZERO;
        return;
    };
    // The frame that builds a world is a long one.
    going.age += time.delta_secs().min(1.0 / 30.0);
    let age = going.age;
    let share = if age < COVERS { age / COVERS } else { 1.0 - ((age - COVERS - HOLDS) / CLEARS).clamp(0.0, 1.0) };
    **cover = hung(view_of(&projection), Vec2::ZERO, WIDE);
    // In front of the boards.
    cover.translation *= 0.7;
    cover.scale *= 0.7;
    for (chunk, mut drawn) in &mut chunks {
        let size = ((share * 1.6 - chunk.waits) / 0.6).clamp(0.0, 1.0);
        drawn.translation = chunk.at.extend(hash(chunk.at.x as i32, chunk.at.y as i32, 5) * 6.0);
        drawn.scale = Vec3::splat(27.0 * size);
        drawn.rotation = Quat::from_rotation_z((1.0 - size) * 1.2);
    }
    if age > COVERS + HOLDS + CLEARS {
        front.going = None;
        cover.scale = Vec3::ZERO;
    }
}

/// For the monkey: nobody is at the title screen's keys.
#[derive(Resource)]
pub struct Deaf;

/// The same way from one world to another as from the boards: to the title screen, or into a new
/// journey.
pub fn turn_over(world: &mut World, seed: i32, to_title: bool) {
    let then = if to_title { Then::Title(Page::Main) } else { Then::Arrive };
    world.resource_mut::<Front>().going = Some(Going { open: Some(Open { hero: None, world: None, seed }), then, age: 0.0, done: false });
}

/// Behind the voxels, one world gives way to another.
fn switch(world: &mut World) {
    let me = world.resource::<crate::Me>().0;
    let front = world.resource::<Front>();
    if front.arrives && front.going.is_none_or(|going| going.age > COVERS + HOLDS) {
        let mut heroes = world.query::<(&Player, &mut Vitals)>();
        if let Some((_, mut vitals)) = heroes.iter_mut(world).find(|(player, _)| **player == me) {
            vitals.arriving = ARRIVAL;
        }
        world.resource_mut::<Front>().arrives = false;
    }
    let Some(going) = world.resource::<Front>().going.filter(|going| !going.done && going.age >= COVERS) else { return };
    if !world.contains_resource::<AtTitle>() {
        // Guests are sent home first, so that their part is written with the rest.
        if going.open.is_some() || matches!(going.then, Then::Title(_)) {
            sylva_net::close(world);
        }
        save::keep_now(world);
        world.resource_mut::<Chart>().flush();
        let left = world.resource::<Front>().root.clone().zip(world.get_resource::<Open>().copied());
        if let Some((root, open)) = left
            && let Err(error) = journey::visit(&root, open.hero, open.world)
        {
            warn!("could not note when the world was left: {error}");
        }
    }
    let title = matches!(going.then, Then::Title(_));
    if title {
        world.insert_resource(AtTitle);
        world.insert_resource(Quiet);
    } else {
        world.remove_resource::<AtTitle>();
        world.remove_resource::<Quiet>();
    }
    if let Some(open) = going.open {
        journey::reset(world, open);
    }
    world.resource_mut::<Menu>().title = title;
    let mut front = world.resource_mut::<Front>();
    front.read();
    front.settled = false;
    front.going = Some(Going { done: true, ..going });
    match going.then {
        Then::Title(page) => {
            front.go(page);
            front.glide = 0.0;
        }
        Then::Play | Then::Arrive => {
            front.glide = 1.0;
            front.page = Page::Main;
            front.focus = 0;
            front.arrives = going.then == Then::Arrive;
            // Looking the way the hero looks.
            let mut heroes = world.query::<(&Player, &Body)>();
            let me = world.resource::<crate::Me>().0;
            let yaw = heroes.iter(world).find(|(player, _)| **player == me).map(|(_, body)| body.yaw);
            if let Some(yaw) = yaw {
                let mut orbit = world.resource_mut::<Orbit>();
                (orbit.yaw, orbit.pitch) = (yaw + 0.12, -0.12);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> Front {
        let mut front = Front::default();
        pretend(&mut front, Page::Main);
        front.heroes = std::array::from_fn(|_| Some(Hero { facts: HeroFacts { name: "Wwwwwwwwwwwwww".into(), weapon: Weapon::Daggers, power: 90, seeds: 5 } }));
        front.worlds = std::array::from_fn(|i| Some(Land { facts: WorldFacts { rests_in: (i as i32, 0), planted: 6, played: 9000.0 }, seed: 99_999, played_last: 0 }));
        front
    }

    const OPEN: Option<Open> = Some(Open { hero: Some(1), world: Some(1), seed: 7 });

    #[test]
    fn continue_is_first_and_says_who_goes_where() {
        let mut front = Front::default();
        pretend(&mut front, Page::Main);
        let sheet = sheet(&front, OPEN);
        assert_eq!(sheet.buttons[0].2, Act::Continue);
        let home = words::land(Terrain { seed: 7 }.character(IVec2::ZERO));
        assert!(sheet.things.iter().any(|(_, what)| *what == What::Text(format!("Wren, {home}"), 1.0, Mat::Silk)));
        assert_eq!(sheet.buttons.len(), 5);
        let empty = self::sheet(&Front::default(), None);
        assert_eq!((empty.buttons[0].2, empty.buttons.len()), (Act::Play, 4));
    }

    #[test]
    fn typing_names_and_codes() {
        let mut front = Front { page: Page::NewHero, name: "Wren".into(), ..default() };
        for key in ["A", "s", "h", "!"] {
            front.type_in(&Key::Character(key.into()));
        }
        assert_eq!(front.name, "Ash", "the first letter replaces the one that was offered");
        front.page = Page::Join;
        for key in ["1", "9", "2", ".", "x", " "] {
            front.type_in(&Key::Character(key.into()));
        }
        front.type_in(&Key::Backspace);
        assert_eq!(front.code, "192.");
    }

    #[test]
    fn a_friend_is_joined_with_the_hero_played_last() {
        let mut front = full();
        front.hero = 0;
        front.join_page(Some(Open { hero: Some(4), world: None, seed: 7 }));
        assert_eq!((front.page, front.hero), (Page::Join, 4));
        let mut none = Front::default();
        none.join_page(None);
        assert_eq!((none.page, none.for_friend), (Page::NewHero, true));
    }

    #[test]
    fn the_name_and_the_boards_can_be_cut() {
        let pages = [Page::Main, Page::Heroes, Page::NewHero, Page::Worlds, Page::NewWorld, Page::Join, Page::Reaching];
        for page in pages {
            let mut fronts = [full(), Front::default(), Front::default()];
            pretend(&mut fronts[1], page);
            fronts[0].page = page;
            (fronts[0].seed, fronts[0].code, fronts[0].name) = (999_999, "W".repeat(CODE_MOST), "Wwwwwwwwwwwwww".into());
            fronts[0].reason = Some(words::lost(sylva_net::Loss::Full));
            fronts[2].page = page;
            for front in &fronts {
                let sheet = sheet(front, OPEN);
                crate::board::assert_spaced(&sheet, &format!("{page:?}"));
                for (at, size, _) in sheet.buttons {
                    assert!((at.abs() + size / 2.0).cmple(Vec2::new(wide(page, sheet.unit) / 2.0, 180.0 / sheet.unit)).all(), "{page:?}");
                }
            }
        }
        (0..NAME.len()).for_each(|i| assert!(!letter(i).parts.is_empty()));
    }
}
