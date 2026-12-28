//! The title screen: the glade of the last journey seen at rest, the name of the game carved over
//! a few hanging boards, the three journeys, and the way into the world and back.

pub mod walk;

use crate::{
    board::{BETWEEN, BUTTON, CAPS, Carved, FINE, GAP, GROUP, HEADER, MARGIN, PLAIN, Sheet, TITLE, What, fine, hang, head, hung, hung_by, pointed, seen_at, view_of},
    camera::{self, Orbit},
    capture::Capture,
    chart::Chart,
    relief::CompassSystems,
    effects::Chips,
    journey::{self, AtTitle, Open, SLOTS},
    look::{HudMaterial, Sky},
    menu::{self, Menu, MenuSystems, Page as MenuPage},
    meshing::mesh_of,
    rest, save, titles::Face,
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
    Journeys,
    New,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Continue,
    New,
    Journeys,
    Settings,
    Quit,
    Play(usize),
    Erase(usize),
    Begin(usize),
    Roll,
    Start,
    Back,
}

/// A journey as the boards tell it.
#[derive(Clone, Copy, Debug)]
struct Card {
    facts: save::Facts,
    seed: i32,
    played_last: u64,
}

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
    reason: Option<String>,
    /// How large the points of the lacquer boards are (`fine`), what the mouse does to the
    /// chosen button, and whether a key chose it.
    unit: f32,
    down: bool,
    by_keys: bool,
    root: Option<std::path::PathBuf>,
    page: Page,
    focus: usize,
    /// Asked once to erase this one.
    sure: Option<usize>,
    cards: [Option<Card>; SLOTS],
    /// The slot and the world of the journey that is being made.
    slot: usize,
    seed: i32,
    typed: bool,
    /// Sent to the journeys because they are all taken.
    full: bool,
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
    /// What `sound.rs` listens to: the page, the chosen board, whether erasing was asked once, the
    /// world of a new journey, and whether the voxels are on their way.
    pub fn heard(&self) -> (u8, usize, bool, i32, bool) {
        (self.page as u8, self.focus, self.sure.is_some(), self.seed, self.going.is_some_and(|going| !going.done))
    }

    /// Reads again what there is on disk.
    fn read(&mut self) {
        let Some(root) = &self.root else { return };
        self.cards = std::array::from_fn(|i| {
            let slot = i + 1;
            journey::taken(root, slot).then(|| Card { facts: save::facts(&journey::save_file(root, slot)), seed: journey::seed(root, slot), played_last: journey::played_last(root, slot) })
        });
    }

    fn go(&mut self, page: Page) {
        (self.page, self.focus, self.sure) = (page, 0, None);
    }

    /// To the page of a new journey, or to the journeys when there is no room.
    fn new_journey(&mut self, slot: Option<usize>) {
        match slot.or_else(|| self.cards.iter().position(Option::is_none).map(|i| i + 1)) {
            Some(slot) => {
                (self.slot, self.seed, self.typed, self.full) = (slot, journey::roll(journey::now() ^ std::process::id() as u64), false, false);
                self.go(Page::New);
                // Begin is what most want.
                self.focus = 1;
            }
            None => {
                self.go(Page::Journeys);
                self.full = true;
            }
        }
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
) {
    front.read();
    front.reason = std::env::var("SYLVA_RETURN").ok();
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
            "title-journeys" => Some(Page::Journeys),
            "title-new" => Some(Page::New),
            name => name.starts_with("title").then_some(Page::Main),
        });
        match page {
            Some(page) => {
                commands.insert_resource(AtTitle);
                commands.insert_resource(Quiet);
                foes.iter().for_each(|foe| commands.entity(foe).despawn());
                if front.page != page || title.is_none() {
                    front.settled = false;
                    let facts = |rests_in, planted, seeds, played, weapon, power| save::Facts { rests_in, planted, seeds, played, weapon, power };
                    front.cards = [
                        Some(Card { facts: facts((0, 0), 1, 3, 4300.0, Weapon::Staff, 12), seed: 7, played_last: journey::now() }),
                        Some(Card { facts: facts((0, -1), 4, 5, 19000.0, Weapon::Daggers, 27), seed: 48213, played_last: journey::now() - 200_000 }),
                        None,
                    ];
                    front.go(page);
                    (front.glide, front.slot, front.seed) = (0.0, 3, 48213);
                    if page == Page::New {
                        front.focus = 1;
                    }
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

fn time_of(seconds: f64) -> Option<String> {
    let minutes = (seconds / 60.0) as u64;
    match (minutes / 60, minutes % 60) {
        (0, 0) => None,
        (0, minutes) => Some(format!("{minutes} min")),
        (hours, minutes) => Some(format!("{hours} h {minutes:02}")),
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

fn place_of(card: &Card) -> &'static str {
    let id = RegionId::new(card.facts.rests_in.0, card.facts.rests_in.1);
    words::land(Terrain { seed: card.seed }.character(id))
}

/// Where the hero is, for how long, and with what.
fn short(card: &Card) -> String {
    let weapon = words::kind(card.facts.weapon);
    let parts = [Some(place_of(card).into()), time_of(card.facts.played), Some(format!("{weapon} {}", card.facts.power))];
    parts.into_iter().flatten().collect::<Vec<String>>().join(", ")
}

/// A button of the two boards that are not of wood.
fn small(out: &mut Sheet<Act>, at: Vec2, wide: f32, label: &str, act: Act) {
    chip(out, at, Vec2::new(wide, BUTTON), label, act);
}

fn chip(out: &mut Sheet<Act>, at: Vec2, size: Vec2, label: &str, act: Act) {
    out.add(at.x, at.y, 6.3, What::Cell(size, Mat::LacquerLit, PLAIN));
    out.centred(at.x, at.y - 2.0, 1.0, Mat::Silk, label);
    out.buttons.push((at, size, act));
}

/// The width that must always fit in the window, in the points of the page: the first one stands
/// beside the hero, under a name that has the points of the view.
fn wide(page: Page, unit: f32) -> f32 {
    if page == Page::Main { WIDE / unit } else { WIDE }
}

fn sheet(front: &Front, open: Option<usize>) -> Sheet<Act> {
    let mut out = Sheet::default();
    match front.page {
        Page::Main => {
            let going = open.and_then(|slot| front.cards.get(slot - 1)).copied().flatten();
            let going = going.or_else(|| front.cards.iter().flatten().next().copied());
            let mut entries: Vec<(&str, Act)> = vec![("New journey", Act::New), ("Journeys", Act::Journeys), ("Settings", Act::Settings), ("Quit", Act::Quit)];
            if going.is_none() {
                entries[0].0 = "Begin a journey";
            }
            // One board under the name, of the same blocks as every other.
            const ENTRY: f32 = 22.0;
            const LARGE: f32 = 42.0;
            out.unit = if front.unit > 0.0 { front.unit } else { fine(None) };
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
            if let Some(card) = going {
                out.carve(left, y - 19.0, Face::Head, Mat::Silk, "Continue");
                out.text(left, y - 33.0, 1.0, Mat::Silk, short(&card));
                y -= first;
            }
            for (label, _) in entries {
                out.text(left, y - ENTRY / 2.0 - 2.0, 1.0, Mat::Silk, label);
                y -= ENTRY + GAP;
            }
            if let Some(reason) = &front.reason {
                let wide = crate::letters::width(reason) as f32;
                let y = top - size.y - GROUP - ENTRY / 2.0;
                out.add(x, y, 0.0, What::Wood(Vec2::new(wide + 2.0 * MARGIN, ENTRY)));
                out.text((x - wide / 2.0).round(), y - 2.0, 1.0, Mat::Silk, reason.clone());
            }
        }
        Page::Journeys => {
            // Three journeys under the header, and why one was sent here when there is no room.
            const CARD: f32 = 42.0;
            let said = if front.full { GROUP + CAPS } else { 0.0 };
            out.unit = if front.unit > 0.0 { front.unit } else { fine(None) };
            let size = Vec2::new(420.0, HEADER + 3.0 * CARD + 2.0 * GAP + said + MARGIN);
            out.add(0.0, 0.0, 0.0, What::Wood(size));
            let (left, right) = (MARGIN - size.x / 2.0, size.x / 2.0 - MARGIN);
            let top = out.header(size.x, size.y, "Journeys");
            for (i, card) in front.cards.iter().enumerate() {
                let (slot, y) = (i + 1, top - CARD / 2.0 - i as f32 * (CARD + GAP));
                out.add(0.0, y, 6.2, What::Card(Vec2::new(right - left, CARD), Mat::LacquerLit, 0.6));
                let (words_at, end) = (left + 10.0, right - 10.0);
                match card {
                    Some(card) => {
                        out.carve(words_at, y + 4.0, Face::Head, Mat::Silk, place_of(card));
                        let sure = front.sure == Some(slot);
                        let planted = (card.facts.planted > 0).then(|| many(card.facts.planted, "region") + " planted");
                        let seeds = (card.facts.seeds > 0).then(|| many(card.facts.seeds, "seed"));
                        let facts: Vec<String> = planted.into_iter().chain(seeds).chain([days_ago(card.played_last)]).collect();
                        // Asked twice: the card itself says what the second press does.
                        let line = if sure { "Press again to erase it.".into() } else { facts.join(", ") };
                        out.text(words_at, y - 12.0, 1.0, if sure { Mat::Warn } else { Mat::SilkDim }, line);
                        small(&mut out, Vec2::new(end - 58.0 - BETWEEN - 26.0, y), 52.0, "Play", Act::Play(slot));
                        small(&mut out, Vec2::new(end - 29.0, y), 58.0, if sure { "Sure?" } else { "Erase" }, Act::Erase(slot));
                    }
                    None => {
                        out.carve(words_at, y - 5.0, Face::Head, Mat::SilkDim, "Empty");
                        small(&mut out, Vec2::new(end - 45.0, y), 90.0, "New journey", Act::Begin(slot));
                    }
                }
            }
            if front.full {
                out.centred(0.0, MARGIN - size.y / 2.0, 1.0, Mat::Silk, "Erase one to begin another.");
            }
            // As high as the title beside it.
            chip(&mut out, Vec2::new(right - 29.0, head(size.y)), Vec2::new(58.0, TITLE), "Back", Act::Back);
        }
        Page::New => {
            // The world and the way to another, a word about it, then the way back and the way on.
            const NUMBER: f32 = 32.0;
            out.unit = if front.unit > 0.0 { front.unit } else { fine(None) };
            let size = Vec2::new(330.0, HEADER + NUMBER + BETWEEN + CAPS + GROUP + BUTTON + MARGIN);
            out.add(0.0, 0.0, 0.0, What::Wood(size));
            let (left, right, low) = (MARGIN - size.x / 2.0, size.x / 2.0 - MARGIN, MARGIN - size.y / 2.0);
            let top = out.header(size.x, size.y, "New journey");
            out.carve(left, top - NUMBER, Face::Title, Mat::Silk, "World");
            out.carve(left + Face::Title.width("World") as f32 + 9.0, top - NUMBER, Face::Number, Mat::Silk, front.seed.to_string());
            out.text(left, top - NUMBER - BETWEEN - CAPS, 1.0, Mat::SilkDim, "Type a number to change it.");
            small(&mut out, Vec2::new(right - 40.0, top - NUMBER / 2.0), 80.0, "Roll another", Act::Roll);
            const BACK: f32 = 80.0;
            let begin = right - left - BACK - BETWEEN;
            let row = low + BUTTON / 2.0;
            small(&mut out, Vec2::new(right - begin / 2.0, row), begin, "Begin", Act::Start);
            small(&mut out, Vec2::new(left + BACK / 2.0, row), BACK, "Back", Act::Back);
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
    (settings, open, time): (Res<Settings>, Option<Res<Open>>, Res<Time<Real>>),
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
    let open = open.and_then(|open| open.slot);
    let unit = fine(windows.single().ok().map(|(window, _)| window.physical_height() as f32));
    if front.unit != unit {
        front.unit = unit;
    }
    let Sheet { buttons, unit, .. } = sheet(&front, open);
    front.focus = front.focus.min(buttons.len().saturating_sub(1));
    let mut focus = front.focus;
    let ways = [(KeyCode::ArrowUp, Do::Ahead, Vec2::Y), (KeyCode::ArrowDown, Do::Back, Vec2::NEG_Y), (KeyCode::ArrowLeft, Do::Left, Vec2::NEG_X), (KeyCode::ArrowRight, Do::Right, Vec2::X)];
    for (arrow, walk, way) in ways {
        if keys.just_pressed(arrow) || settings.just_pressed(&keys, walk) {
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
    if front.page == Page::New {
        for key in typed.iter().filter(|key| key.state.is_pressed()) {
            match &key.logical_key {
                Key::Character(text) => {
                    for digit in text.chars().filter_map(|c| c.to_digit(10)) {
                        // The first figure typed replaces what was rolled.
                        let before = if front.typed { front.seed } else { 0 };
                        if before < 100_000 {
                            (front.seed, front.typed) = (before * 10 + digit as i32, true);
                        }
                    }
                }
                Key::Backspace => (front.seed, front.typed) = (front.seed / 10, true),
                _ => {}
            }
        }
    }
    let clicked = mouse.just_pressed(MouseButton::Left) && under.is_some();
    let pressed = keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space) || settings.just_pressed(&keys, Do::Reach);
    let act = if keys.just_pressed(KeyCode::Escape) {
        (front.page != Page::Main).then_some(Act::Back)
    } else if clicked || pressed {
        buttons.get(under.filter(|_| clicked).unwrap_or(front.focus)).map(|(.., act)| *act)
    } else {
        None
    };
    let Some(act) = act else { return };
    let go = |open: Option<Open>, then: Then| Some(Going { open, then, age: 0.0, done: false });
    match act {
        Act::Continue => match open {
            Some(slot) => {
                if let Some(root) = &front.root
                    && let Err(error) = journey::visit(root, slot)
                {
                    warn!("could not note which journey is played: {error}");
                }
                commands.remove_resource::<AtTitle>();
                commands.remove_resource::<Quiet>();
                menu.title = false;
                menu.swallow();
            }
            None => {}
        },
        Act::New => front.new_journey(None),
        Act::Journeys => {
            front.full = false;
            front.go(Page::Journeys);
        }
        Act::Settings => menu.go(Some(MenuPage::Settings)),
        Act::Quit => drop(exit.write(AppExit::Success)),
        Act::Back => front.go(Page::Main),
        Act::Begin(slot) => front.new_journey(Some(slot)),
        Act::Roll => {
            front.seed = journey::roll(journey::now() ^ (front.seed as u64) << 20);
            front.typed = false;
        }
        Act::Play(slot) => {
            let Some(card) = front.cards[slot - 1] else { return };
            if let Some(root) = &front.root
                && let Err(error) = journey::visit(root, slot)
            {
                warn!("could not note which journey is played: {error}");
            }
            let another = (open != Some(slot)).then_some(Open { slot: Some(slot), seed: card.seed });
            front.going = go(another, Then::Play);
        }
        Act::Start => {
            let (slot, seed) = (front.slot, front.seed);
            let Some(root) = front.root.clone() else { return };
            match journey::begin(&root, slot, seed) {
                Ok(()) => front.going = go(Some(Open { slot: Some(slot), seed }), Then::Arrive),
                Err(error) => warn!("could not begin a journey: {error}"),
            }
        }
        Act::Erase(slot) if front.sure != Some(slot) => front.sure = Some(slot),
        Act::Erase(slot) => {
            let Some(root) = front.root.clone() else { return };
            if let Err(error) = journey::erase(&root, slot) {
                warn!("could not move the journey aside: {error}");
            }
            front.sure = None;
            front.full = false;
            front.read();
            // The world behind was that of the journey that is gone.
            if open == Some(slot) {
                let next = journey::last(&root);
                let seed = next.map_or(journey::FIRST_SEED, |slot| journey::seed(&root, slot));
                front.going = go(Some(Open { slot: next, seed }), Then::Title(Page::Journeys));
            }
        }
    }
}

/// From the pause menu: the journey is saved, and comes back as the title screen.
fn leave(mut front: ResMut<Front>, mut menu: ResMut<Menu>, open: Option<Res<Open>>) {
    if std::mem::take(&mut menu.leave) && front.going.is_none() {
        front.going = open.map(|open| Going { open: Some(*open), then: Then::Title(Page::Main), age: 0.0, done: false });
    }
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
    let new = sheet(&front, open.and_then(|open| open.slot));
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
    world.resource_mut::<Front>().going = Some(Going { open: Some(Open { slot: None, seed }), then, age: 0.0, done: false });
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
        save::keep_now(world);
        world.resource_mut::<Chart>().flush();
        let left = world.resource::<Front>().root.clone().zip(world.get_resource::<Open>().and_then(|open| open.slot));
        if let Some((root, slot)) = left
            && let Err(error) = journey::visit(&root, slot)
        {
            warn!("could not note when the journey was left: {error}");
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

    fn card() -> Card {
        Card { facts: save::Facts { rests_in: (0, 0), planted: 2, seeds: 1, played: 4320.0, weapon: Weapon::Staff, power: 9 }, seed: 7, played_last: journey::now() }
    }

    #[test]
    fn continue_is_first_and_says_which() {
        let front = Front { cards: [None, Some(card()), None], ..default() };
        let sheet = sheet(&front, Some(2));
        assert_eq!(sheet.buttons[0].2, Act::Continue);
        // The first glade has one of the calm characters, by the seed of the world.
        let home = words::land(Terrain { seed: 7 }.character(IVec2::ZERO));
        assert_eq!(short(&card()), format!("{home}, 1 h 12, staff 9"));
        assert_eq!(sheet.buttons.len(), 5);
        let empty = self::sheet(&Front::default(), None);
        assert_eq!((empty.buttons[0].2, empty.buttons.len()), (Act::New, 4));
    }

    #[test]
    fn a_full_shelf_leads_to_the_journeys() {
        let mut front = Front { cards: [Some(card()); 3], ..default() };
        front.new_journey(None);
        assert_eq!((front.page, front.full), (Page::Journeys, true));
        front.cards[1] = None;
        front.new_journey(None);
        assert_eq!((front.page, front.slot), (Page::New, 2));
    }

    #[test]
    fn the_name_and_the_boards_can_be_cut() {
        let long = Card { facts: save::Facts { planted: 6, seeds: 5, ..card().facts }, played_last: 0, ..card() };
        for (page, sure, full) in [(Page::Main, None, false), (Page::Journeys, None, false), (Page::Journeys, Some(1), false), (Page::Journeys, None, true), (Page::New, None, false)] {
            let front = Front { page, sure, full, seed: 999_999, cards: [Some(long), Some(card()), (full).then_some(card())], ..default() };
            crate::board::assert_spaced(&sheet(&front, Some(1)), "title");
        }
        (0..NAME.len()).for_each(|i| assert!(!letter(i).parts.is_empty()));
        for page in [Page::Main, Page::Journeys, Page::New] {
            let front = Front { page, cards: [Some(card()), Some(card()), None], full: true, ..default() };
            let sheet = sheet(&front, Some(1));
            for (at, size, _) in sheet.buttons {
                assert!((at.abs() + size / 2.0).cmple(Vec2::new(wide(page, sheet.unit) / 2.0, 180.0 / sheet.unit)).all(), "{page:?}");
            }
        }
    }
}
