//! A small board that says what was just picked up, and what it is good for.

use crate::{
    chart::Sign,
    board::{BETWEEN, CAPS, Carved, Fade, KEY, LINE, MARGIN, Sheet, What, key_wide, hang, hung, view_of},
    effects::Chips,
    letters,
    look::HudMaterial,
    menu::Menu,
    settings::{Do, Labels, Settings},
    words,
};
use sylva_sim::ending::{KINDS, TO_OPEN};
use bevy::prelude::*;
use std::collections::VecDeque;
use sylva_sim::{
    mastery::{Earned, Feat},
    Body, Place, Player, SimSystems,
    arms::{Arms, Gear, Seed},
    finds::{Lantern, Solved},
    goal::Goal,
    loot::{Chest, Fallen, Gift, Near, Picked, in_reach},
    reasons::{Quarry, prize},
    region::{Planted, Regions},
    wear::Piece,
    wild::Reached,
};
use std::collections::HashSet;
use sylva_worldgen::{Character, Dweller, FindKind, Mat, RegionId, Terrain};

pub struct NoticePlugin;

impl Plugin for NoticePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Notices>().add_systems(PostStartup, spawn).add_systems(Update, (listen, show).chain().after(SimSystems));
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Notice {
    Guest,
    Seed(Seed),
    Gear(Gear),
    Fruit,
    Wear(Piece),
    HeartSeed,
    /// What the region was just planted with.
    Grown(Seed),
    Full,
    /// A feat of mastery was just done.
    Feat(Feat),
    /// A guardian fell, and the bag now holds this much.
    Bag(usize),
    /// Came to a heart-tree for the first time, and how far from the start it is.
    Reached(Option<Character>, u32),
    /// A waystone told where everything is.
    Told,
    /// How an enemy takes a spell, told once.
    Lesson(&'static str, &'static str),
    /// This guardian has changed, and its ground with it.
    Turned(Dweller),
    /// What an old stone says, by its number.
    Carved(u8),
    /// Roots of the First Tree that have broken, kinds of seed planted, and where the tree lies.
    Root(u8, u8, &'static str),
    /// What there is to do next, in one line, in the world of this seed.
    Goal(Goal, i32),
    /// Came near the one who is wanted in this region of the world of this seed.
    Wanted(i32, RegionId),
}

#[derive(Resource, Default)]
pub struct Notices {
    pub waiting: VecDeque<Notice>,
    /// One hangs at the top of the view.
    pub up: bool,
}

#[derive(Component, Default)]
struct Hung {
    now: Option<Notice>,
    age: f32,
    high: f32,
    fade: Fade,
    ink: Handle<HudMaterial>,
}

const WIDE: f32 = 306.0;
/// How wide the picture of the thing is, and the least a notice is high.
const PICTURE: f32 = 32.0;
const LEAST: f32 = 56.0;
/// From the middle of the view to its top edge: under the compass and the name it shows.
const UNDER: f32 = 130.0;
const LASTS: f32 = 7.0;
/// How high the sign of a board of one line is.
const SIGN: f32 = 18.0;
/// How close one comes to the wanted to be told of them, in metres.
const MET: f32 = 26.0;
/// Seconds left to look at a region that changes, before the board says what it means.
const AFTER: f32 = 4.0;

fn spawn(mut commands: Commands, camera: Single<Entity, With<Camera3d>>, mut huds: ResMut<Assets<HudMaterial>>) {
    commands.spawn((Hung { ink: huds.add(HudMaterial::default()), ..default() }, Transform::from_scale(Vec3::ZERO), Visibility::default(), ChildOf(*camera)));
}

fn listen(
    me: Res<crate::Me>,
    mut news: MessageReader<Picked>,
    heroes: Query<(&Player, &Body, &Arms)>,
    (chests, fallen, lanterns): (Query<(Entity, &Chest)>, Query<(Entity, &Fallen)>, Query<(Entity, &Lantern)>),
    (keys, settings, place, regions): (Res<ButtonInput<KeyCode>>, Res<Settings>, Res<Place>, Res<Regions>),
    (mut planted, mut reached, mut grown, mut held, time, mut solved): (MessageReader<Planted>, MessageReader<Reached>, Local<Option<(Seed, f32)>>, Local<(usize, i32)>, Res<Time>, MessageReader<Solved>),
    mut notices: ResMut<Notices>,
    mut menu: ResMut<Menu>,
    players: Query<&Player>,
    (wanted, mut met): (Query<(&Quarry, &Body)>, Local<HashSet<(i32, RegionId)>>),
    mut earned: MessageReader<Earned>,
) {
    for feat in earned.read() {
        if players.get(feat.by) == Ok(&me.0) {
            notices.waiting.push_back(Notice::Feat(feat.feat));
        }
    }
    for picked in news.read() {
        if !picked.new || players.get(picked.by) != Ok(&me.0) {
            continue;
        }
        notices.waiting.push_back(match picked.gift {
            Gift::Seed(seed) => Notice::Seed(seed),
            Gift::Gear(gear) => {
                menu.fresh.push(gear);
                Notice::Gear(gear)
            }
            Gift::HeartFruit => Notice::Fruit,
            Gift::Wear(piece) => {
                menu.fresh_clothes.push(piece);
                Notice::Wear(piece)
            }
            Gift::HeartSeed => Notice::HeartSeed,
        });
    }
    for reached in reached.read() {
        if players.get(reached.by) == Ok(&me.0) {
            let land = place.0.terrain;
            notices.waiting.push_back(Notice::Reached(land.character(reached.region), land.far(reached.region)));
        }
    }
    if solved.read().any(|found| found.kind == FindKind::Waystone) {
        notices.waiting.push_back(Notice::Told);
        notices.waiting.push_back(Notice::Carved((regions.read.len().saturating_sub(1) % words::CARVED.len()) as u8));
    }
    if let Some((_, body, _)) = heroes.iter().find(|(player, ..)| **player == me.0) {
        for (quarry, at) in &wanted {
            let near = at.at.distance(body.at) < MET;
            if near && met.insert((place.0.terrain.seed, quarry.region)) {
                notices.waiting.push_back(Notice::Wanted(place.0.terrain.seed, quarry.region));
            }
        }
    }
    if let Some(planted) = planted.read().last() {
        *grown = Some((planted.seed, 0.0));
    }
    // The change is worth more than words: they come after it.
    if let Some((seed, age)) = &mut *grown {
        *age += time.delta_secs();
        if *age > AFTER {
            notices.waiting.push_back(Notice::Grown(*seed));
            *grown = None;
        }
    }
    // Reached for something there is no room for.
    let Some((_, body, arms)) = heroes.iter().find(|(player, ..)| **player == me.0) else { return };
    // Nothing to say about the one they set out with, in this world.
    let before = std::mem::replace(&mut *held, (arms.room(), place.0.terrain.seed));
    if before.0 != 0 && before.1 == place.0.terrain.seed && arms.room() > before.0 {
        notices.waiting.push_back(Notice::Bag(arms.room()));
    }
    if menu.is_open() || !settings.just_pressed(&keys, Do::Reach) || notices.waiting.contains(&Notice::Full) {
        return;
    }
    if let Some(Near::Gift(gift)) = in_reach(body.at, place.0.around(body.at).rest, regions.awaits(arms, place.0.around(body.at)), chests.iter(), fallen.iter(), lanterns.iter())
        && fallen.get(gift).is_ok_and(|(_, fallen)| !fallen.gift.fits(arms))
    {
        notices.waiting.push_back(Notice::Full);
    }
}

/// The board is as high as what it says: the thing at the left, its name, what it does, and the
/// key that does something about it. Also says how high.
fn sheet(notice: Notice, arms: &Arms, settings: &Settings, labels: &Labels) -> (Sheet<()>, f32) {
    let key = |what: Do, does: &str| Some((Some(what), does.to_string()));
    let picture;
    if let Notice::Goal(goal, seed) = notice {
        return line(&words::goal(goal, &Terrain { seed }));
    }
    let (title, text, help): (String, String, Option<(Option<Do>, String)>) = match notice {
        Notice::Guest => return line("You are a guest. Nothing you do here will be saved."),
        Notice::Seed(seed) => {
            picture = (16.0, What::Seed(seed, 32.0));
            let help = match arms.socket_of(seed) {
                Some(slot) => Some((Some(Do::SPELLS[slot.min(2)]), format!("casts it, for {}", words::costs(seed)))),
                None => key(Do::Bag, "your weapon is full: open your bag"),
            };
            (format!("{} seed", words::seed(seed)), words::spell(seed, arms.weapon()).to_string(), help)
        }
        Notice::Gear(gear) => {
            picture = (20.0, What::Gear(gear, if gear.kind == sylva_sim::arms::Weapon::Staff { 38.0 } else { 28.0 }));
            let than = match gear.power as i32 - arms.gear.power as i32 {
                gap @ 1.. if gear.kind == arms.weapon() => format!(" ({gap} more than yours)"),
                _ => String::new(),
            };
            (format!("{} ({})", words::gear(&gear), words::rank(gear.rank).to_lowercase()), format!("Power {}{than}", gear.power), if gear.kind == arms.weapon() { key(Do::Bag, "look at it") } else { Some((None, "It waits at the heart-tree.".into())) })
        }
        Notice::Feat(feat) => {
            picture = (9.0, What::Slab(Vec2::splat(20.0), Mat::Glow));
            ("Feat done".into(), format!("{}.", words::feat(feat)), Some((None, "Choose what it changes: pause, then Feats.".into())))
        }
        Notice::Fruit => {
            picture = (9.0, What::Slab(Vec2::splat(20.0), Mat::Glow));
            ("Heart-fruit".into(), "You have more health, for good.".into(), None)
        }
        Notice::Wear(piece) => {
            let wear = piece.wear;
            picture = (20.0, What::Wear(piece, 30.0));
            let help = if arms.outfit.at(wear.spot()) == Some(piece) { Some((None, format!("You wear {}.", words::it(wear)))) } else { key(Do::Bag, &format!("put {} on", words::it(wear))) };
            // What it gives, in a few words: enemies are behind this board, and the bag tells the rest.
            let [text, _] = words::trade(&piece);
            (format!("{} ({})", words::wear(wear), words::rank(words::piece_rank(&piece)).to_lowercase()), text, help)
        }
        Notice::HeartSeed => {
            picture = (16.0, What::HeartSeed(34.0));
            ("Heart-seed".into(), "Plant it in the great tree with the round gate, and choose what this forest becomes.".into(), None)
        }
        Notice::Grown(seed) => {
            picture = (16.0, What::Seed(seed, 32.0));
            let name = words::seed(seed);
            (format!("{name} grows in the heart-tree"), format!("{} Beware: the enemies here have changed too. Rest here for a weapon of this ground.", words::deeper(seed, arms.seeds.trees(seed))), None)
        }
        Notice::Reached(character, far) => {
            picture = (9.0, What::Sign(Sign::Tree, 3.0));
            let foes = if far > 1 { " Enemies are stronger this far away." } else { "" };
            // The biome in small, under a name of its own.
            let land = character.map(|character| words::biome(character.biome())).filter(|name| *name != words::land(character));
            let land = land.map(|name| format!("{name}. ")).unwrap_or_default();
            (words::land(character).into(), format!("{land}You wake here after a fall, and can travel here.{foes}"), key(Do::Map, "open the map"))
        }
        Notice::Told => {
            picture = (9.0, What::Sign(Sign::Waystone, 3.0));
            ("The waystone wakes".into(), "Every place and every hidden chest of this region is now on your map.".into(), key(Do::Map, "open the map"))
        }
        Notice::Bag(room) => {
            picture = (9.0, What::Sign(Sign::Bag, 3.0));
            ("A larger bag".into(), format!("This land is free of its guardian. Your bag now has {room} places."), key(Do::Bag, "open it"))
        }
        Notice::Lesson(title, text) => {
            picture = (9.0, What::Slab(Vec2::splat(20.0), Mat::Ochre));
            (title.into(), text.into(), None)
        }
        Notice::Turned(kind) => {
            picture = (9.0, What::Sign(Sign::Mask, 3.0));
            let (title, text) = words::turned(kind);
            (title.into(), text.into(), None)
        }
        Notice::Carved(line) => {
            picture = (9.0, What::Sign(Sign::Waystone, 3.0));
            ("Carved on the stone".into(), words::CARVED[line as usize].into(), None)
        }
        Notice::Root(broken, kinds, bearing) => {
            picture = (9.0, What::Sign(Sign::Tree, 3.0));
            let (to_open, needed) = (TO_OPEN as u8, KINDS as u8);
            let (title, text) = match () {
                _ if broken < to_open => (format!("A root breaks, {broken} of {to_open}"), format!("Far to the {bearing}, one of the roots that close the First Tree has died back.")),
                _ if kinds < needed => ("One knot still holds".into(), format!("The roots ask for {needed} kinds of seed. You have planted {kinds}.")),
                _ => ("The way to the First Tree is open".into(), format!("It waits to the {bearing}, under its keeper.")),
            };
            (title, text, key(Do::Map, "open the map"))
        }
        Notice::Wanted(seed, region) => {
            picture = (9.0, What::Sign(Sign::Wanted, 3.0));
            let land = Terrain { seed };
            match land.wanted(region) {
                Some(it) => (format!("Wanted: {}", it.name), format!("A {} that {}. It leaves {}.", words::dweller(it.kind), words::odd(it.odd), words::prize(prize(&land, region))), None),
                None => ("Wanted".into(), String::new(), None),
            }
        }
        // Laid out above.
        Notice::Goal(..) => unreachable!("a board of one line"),
        Notice::Full => {
            picture = (9.0, What::Slab(Vec2::splat(20.0), Mat::Warn));
            ("No room left".into(), "Drop something from your bag to take this.".into(), key(Do::Bag, "open your bag"))
        }
    };
    let column = WIDE - 2.0 * MARGIN - PICTURE - BETWEEN;
    let lines = letters::wrap(&text, column as i32);
    // Beside the name when there is room for both, so that the board stays low.
    let beside = help.as_ref().and_then(|(what, says)| {
        let long = letters::width(says) as f32 + what.map_or(0.0, |what| key_wide(&labels.of(settings.key(what))) + BETWEEN);
        (long + 2.0 * BETWEEN + letters::width(&title) as f32 <= column).then_some(WIDE / 2.0 - MARGIN - long)
    });
    let foot = if help.is_some() && beside.is_none() { BETWEEN + KEY } else { 0.0 };
    // A key is taller than the letters beside it.
    let lower = if beside.is_some() { (KEY - CAPS) / 2.0 } else { 0.0 };
    let high = (2.0 * MARGIN + CAPS + lower * 1.5 + 14.0 + (lines.len() as f32 - 1.0) * LINE + foot).max(LEAST);
    let mut out = Sheet::default();
    out.add(0.0, 0.0, 0.0, What::Wood(Vec2::new(WIDE, high)));
    let (z, what) = picture;
    out.add(MARGIN - WIDE / 2.0 + PICTURE / 2.0, 0.0, z, what);
    let x = MARGIN - WIDE / 2.0 + PICTURE + BETWEEN;
    let top = high / 2.0 - MARGIN - CAPS - lower;
    out.text(x, top, 1.0, Mat::Silk, title);
    let mut y = top - 14.0 - lower / 2.0;
    for line in lines {
        out.text(x, y, 1.0, Mat::Silk, line);
        y -= LINE;
    }
    if let Some((what, says)) = help {
        let (x, middle) = beside.map_or((x, y + LINE - BETWEEN - KEY / 2.0), |x| (x, top + CAPS / 2.0));
        let after = what.map_or(0.0, |what| out.keycap(x, middle, &labels.of(settings.key(what))) + BETWEEN);
        out.text(x + after, middle - CAPS / 2.0, 1.0, Mat::SilkDim, says);
    }
    (out, high)
}

/// A low board with a sign and a few words: what there is to do next.
fn line(says: &str) -> (Sheet<()>, f32) {
    let lines = letters::wrap(says, (WIDE - 2.0 * MARGIN - PICTURE - BETWEEN) as i32);
    let high = 2.0 * MARGIN + SIGN.max(CAPS + (lines.len() as f32 - 1.0) * LINE);
    let mut out = Sheet::default();
    out.add(0.0, 0.0, 0.0, What::Wood(Vec2::new(WIDE, high)));
    out.add(MARGIN - WIDE / 2.0 + PICTURE / 2.0, 0.0, 9.0, What::Sign(Sign::Tree, 2.0));
    let top = (lines.len() as f32 - 1.0) * LINE / 2.0 - CAPS / 2.0;
    for (i, says) in lines.into_iter().enumerate() {
        out.text(MARGIN - WIDE / 2.0 + PICTURE + BETWEEN, top - i as f32 * LINE, 1.0, Mat::Silk, says);
    }
    (out, high)
}

#[allow(clippy::too_many_arguments)]
fn show(
    me: Res<crate::Me>,
    mut commands: Commands,
    time: Res<Time<Real>>,
    menu: Res<Menu>,
    settings: Res<Settings>,
    labels: Res<Labels>,
    heroes: Query<(&Player, &Arms)>,
    projection: Single<&Projection, With<Camera3d>>,
    mut board: Single<(Entity, &mut Hung, &mut Transform)>,
    mut notices: ResMut<Notices>,
    mut carved: ResMut<Carved>,
    mut meshes: ResMut<Assets<Mesh>>,
    chips: Res<Chips>,
    mut huds: ResMut<Assets<HudMaterial>>,
) {
    let Some((_, arms)) = heroes.iter().find(|(player, _)| **player == me.0) else { return };
    let (root, board, drawn) = &mut *board;
    let dt = time.delta_secs().min(0.05);
    if !menu.is_open() {
        board.age += dt;
    }
    // Others are waiting: each one stays long enough to be read.
    let lasts = if notices.waiting.is_empty() { LASTS } else { 4.5 };
    let up = board.now.is_some() && board.age < lasts && !menu.is_open();
    board.fade.go(up, settings.lively, dt);
    board.fade.paint(&board.ink, &mut huds);
    if !up && board.fade.shown == 0.0 && !menu.is_open() {
        if board.now.take().is_some() {
            commands.entity(*root).despawn_related::<Children>();
        }
        if let Some(notice) = notices.waiting.pop_front() {
            let (mut sheet, high) = sheet(notice, arms, &settings, &labels);
            sheet.from_middle = Vec2::new(0.0, UNDER - high / 2.0);
            board.high = high;
            hang(&mut commands, *root, &sheet, None, &mut carved, &mut meshes, &chips, &board.ink);
            (board.now, board.age) = (Some(notice), 0.0);
        }
    }
    notices.up = board.now.is_some();
    let y = UNDER - board.high / 2.0;
    **drawn = hung(view_of(&projection), Vec2::new(0.0, y), WIDE + 20.0);
    drawn.scale *= board.fade.size();
    if board.now.is_none() {
        drawn.scale = Vec3::ZERO;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sylva_sim::arms::{Knack, Weapon};
    use sylva_worldgen::Biome;

    #[test]
    fn every_notice_fits() {
        let mut arms = Arms::hero();
        let mut all = vec![Notice::Carved(1), Notice::Carved(5), Notice::Root(1, 1, "north-west"), Notice::Root(5, 2, "south-east"), Notice::Root(5, 3, "north"), Notice::Turned(Dweller::Gardener), Notice::Turned(Dweller::Elder), Notice::Turned(Dweller::Lion), Notice::Fruit, Notice::HeartSeed, Notice::Full, Notice::Told, Notice::Bag(48), Notice::Reached(Some(Character::OldWood), 0), Notice::Reached(Some(Character::WhiteFields), 7), Notice::Reached(None, 6), Notice::Goal(Goal::Road, 7), Notice::Goal(Goal::Rest, 7), Notice::Goal(Goal::Next { biome: Biome::RedCanyon, way: Vec2::new(-0.7, 0.7), told: None }, 7)];
        all.extend((0..60).map(|i| Notice::Goal(Goal::Next { biome: Biome::CloudSea, way: Vec2::new(-0.7, -0.7), told: Some((RegionId::new(1 + i % 8, i / 8), true)) }, 7 + i / 8)));
        for kind in Weapon::HELD {
            all.extend(Knack::ALL.into_iter().chain(Seed::ALL.map(Knack::grown)).map(|knack| Notice::Gear(Gear { knack: Some(knack), slots: 3, power: 20, rank: sylva_sim::arms::Rank::Rare, kind, temper: Some((sylva_sim::arms::Temper::Keen, 50)) })));
        }
        all.extend(Seed::ALL.map(Notice::Seed));
        all.extend(Seed::ALL.map(Notice::Grown));
        let mut luck = sylva_sim::loot::Luck::new(3);
        for wear in sylva_sim::wear::Wear::ALL {
            all.extend((0..12).map(|_| Notice::Wear(luck.sew(wear, 0.7))));
        }
        all.extend((0..30).map(|_| Notice::Gear(luck.find(0.3, 9))));
        all.extend((0..60).map(|i| Notice::Wanted(7 + i / 8, RegionId::new(1 + i % 8, i / 8))));
        for kind in Weapon::HELD {
            arms.gear.kind = kind;
            for notice in &all {
                let (sheet, high) = sheet(*notice, &arms, &Settings::default(), &Labels::default());
                crate::board::assert_spaced(&sheet, &format!("{notice:?}"));
                // Clear of the hero, who stands in the lower half.
                assert!(UNDER - high > 0.0, "{notice:?}: {high}");
            }
        }
    }
}
