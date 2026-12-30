//! A small board that says what was just picked up, and what it is good for.

use crate::{
    bossbar,
    chart::Sign,
    board::{BETWEEN, CAPS, Carved, Fade, HIGH, KEY, LINE, MARGIN, ROW, Sheet, What, fine, hang, hung_by, key_wide, view_of},
    effects::Chips,
    letters,
    look::HudMaterial,
    menu::Menu,
    relief,
    settings::{Do, Labels, Settings},
    titles::Face,
    words,
};
use sylva_sim::ending::{KINDS, TO_OPEN};
use bevy::prelude::*;
use std::collections::VecDeque;
use sylva_worldgen::GreatKind;
use sylva_sim::{
    skills::{Skills, Spell},
    fight::Vitals,
    gardener::Gardener,
    mastery::{Earned, Feat},
    book::{Combo, Discovered},
    Body, Place, Player, SimSystems,
    arms::{Arms, Gear, Seed},
    finds::{Lantern, Solved},
    goal::Goal,
    loot::{Chest, Fallen, Gift, Near, Picked, in_reach},
    reasons::{Quarry, prize},
    region::{Gave, Planted, Regions},
    wear::Piece,
    wild::Reached,
    trials::{Called, Over},
};
use std::collections::HashSet;
use sylva_worldgen::{Character, Dweller, FindKind, Law, Mat, RegionId, Terrain};

pub struct NoticePlugin;

impl Plugin for NoticePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Notices>().add_systems(PostStartup, spawn).add_systems(Update, (listen, show).chain().after(SimSystems));
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Notice {
    /// A friend came, or else went.
    Friend(Tag, bool),
    /// A friend gave a seed of their own to the tree.
    Gave(Tag, Seed),
    /// A trial of this score began, or ended: won, lost, and whether the score is the best yet.
    Called(u8),
    Tried(bool, u8, bool),
    /// Walked into a land with this law.
    Law(Law),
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
    /// A combination was found, for the first time of this hero.
    Combo(Combo),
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
    /// Came into a great place, and whether its keeper is gone.
    Place(GreatKind, bool),
}

/// A hero's name, small enough to be passed around.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tag {
    letters: [u8; sylva_net::NAME_MOST],
    long: u8,
}

impl Tag {
    pub fn new(name: &str) -> Self {
        let mut letters = [0; sylva_net::NAME_MOST];
        let name = sylva_net::named(name);
        letters[..name.len()].copy_from_slice(name.as_bytes());
        Self { letters, long: name.len() as u8 }
    }

    pub fn name(&self) -> &str {
        std::str::from_utf8(&self.letters[..self.long as usize]).unwrap_or("")
    }
}

#[derive(Resource, Default)]
pub struct Notices {
    pub waiting: VecDeque<Notice>,
    /// One hangs at the top of the view.
    pub up: bool,
    /// The land has other laws than a moment ago: the one that hangs is no longer true.
    left: bool,
}

#[derive(Component, Default)]
struct Hung {
    age: f32,
    size: Vec2,
    sheet: Option<Sheet<()>>,
    fade: Fade,
    ink: Handle<HudMaterial>,
    /// What hangs tells the law of a land.
    law: bool,
}

/// Wrap prose before it stretches across the sky.
const COLUMN: f32 = 244.0;
/// How wide the picture of the thing is, and the least a notice is high.
const PICTURE: f32 = 32.0;
const LEAST: f32 = 56.0;
const LASTS: f32 = 7.0;
/// How high the sign of a board of one line is.
const SIGN: f32 = 26.0;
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
    (mut earned, mut discovered): (MessageReader<Earned>, MessageReader<Discovered>),
    (mut called, mut over): (MessageReader<Called>, MessageReader<Over>),
    (mut given, names, mut within, mut entered): (MessageReader<Gave>, Query<&sylva_net::Identity>, Local<Option<(i32, RegionId)>>, Local<HashSet<(i32, RegionId)>>),
) {
    if let Some((_, body, _)) = heroes.iter().find(|(player, ..)| **player == me.0) {
        let land = place.0.terrain;
        let here = (land.seed, land.region(body.at.xz()));
        let before = within.replace(here);
        if before != Some(here) {
            let had = before.filter(|(seed, _)| *seed == land.seed).map(|(_, id)| land.laws(id)).unwrap_or_default();
            let laws = land.laws(here.1);
            if laws != had {
                // Whoever crosses fast is not told of lands already left behind.
                notices.waiting.retain(|notice| !matches!(notice, Notice::Law(_)));
                notices.left = true;
                notices.waiting.extend(laws.iter().map(Notice::Law));
            }
        }
    }
    for call in called.read() {
        notices.waiting.push_back(Notice::Called(call.score));
    }
    for over in over.read() {
        notices.waiting.push_back(Notice::Tried(over.won, over.score, over.better));
    }
    for gave in given.read() {
        if let Ok(who) = names.get(gave.by) {
            notices.waiting.push_back(Notice::Gave(Tag::new(&who.name), gave.seed));
        }
    }
    for told in discovered.read() {
        if players.get(told.by) == Ok(&me.0) {
            notices.waiting.push_back(Notice::Combo(told.combo));
        }
    }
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
    if let Some((_, body, _)) = heroes.iter().find(|(player, ..)| **player == me.0) {
        let land = place.0.terrain;
        let id = land.region(body.at.xz());
        if let Some(great) = land.known_great(id).flatten()
            && great.covers(body.at.xz(), 2.0)
            && entered.insert((land.seed, id))
        {
            notices.waiting.push_back(Notice::Place(great.kind, regions.conquered.contains(&(id.x, id.y))));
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
    if let Some(Near::Gift(gift)) = in_reach(body.at, place.0.around(body.at).rest, regions.awaits(arms, place.0.around(body.at)), chests.iter(), fallen.iter().filter(|(_, gift)| gift.for_player(me.0)), lanterns.iter())
        && fallen.get(gift).is_ok_and(|(_, fallen)| !fallen.gift.fits(arms))
    {
        notices.waiting.push_back(Notice::Full);
    }
}

/// The board is as high as what it says: the thing at the left, its name, what it does, and the
/// key that does something about it. Also says how much room it takes.
fn sheet(notice: Notice, arms: &Arms, skills: Skills, settings: &Settings, labels: &Labels) -> (Sheet<()>, Vec2) {
    let key = |what: Do, does: &str| Some((Some(what), does.to_string()));
    let picture;
    if let Notice::Goal(goal, seed) = notice {
        return line(&words::goal(goal, &Terrain { seed }));
    }
    let (title, text, help): (String, String, Option<(Option<Do>, String)>) = match notice {
        Notice::Called(score) => return line(&format!("A trial of {score} begins.")),
        Notice::Tried(false, ..) => return line("The trial is lost. Nothing is taken."),
        Notice::Tried(true, score, true) => return line(&format!("{score} is the best won here. A weapon waits by the tree.")),
        Notice::Tried(true, ..) => return line("The trial is won."),
        Notice::Law(law) => return line(words::decree(law)),
        Notice::Gave(tag, seed) => return line(&format!("{} gives {} to the tree.", tag.name(), words::seed(seed).to_lowercase())),
        Notice::Friend(tag, came) => return line(&format!("{} {}", tag.name(), if came { "is here." } else { "has left." })),
        Notice::Seed(seed) => {
            picture = (16.0, What::Seed(seed, 32.0));
            let spell = Spell::of(seed);
            let help = match skills.keys.iter().position(|key| *key == Some(spell)) {
                Some(place) => Some((Some(Do::SPELLS[place]), format!("casts it, for {}", words::costs(spell, skills.taken)))),
                None => Some((None, "Put it on a key at a heart-tree.".into())),
            };
            (format!("{} seed", words::seed(seed)), words::spell(spell, arms.weapon()).to_string(), help)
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
        Notice::Combo(combo) => {
            picture = (9.0, What::Slab(Vec2::splat(20.0), Mat::Gold));
            (words::combo(combo).into(), "Written in your book of combinations.".into(), Some((None, "Pause, Skills, then Book.".into())))
        }
        Notice::Fruit => {
            picture = (9.0, What::Slab(Vec2::splat(20.0), Mat::Glow));
            ("Heart-fruit".into(), "More health, for good.".into(), None)
        }
        Notice::Wear(piece) => {
            let wear = piece.wear;
            picture = (20.0, What::Wear(piece, 30.0));
            let help = if arms.outfit.at(wear.spot()) == Some(piece) { None } else { key(Do::Bag, &format!("put {} on", words::it(wear))) };
            // What it gives, in a few words: enemies are behind this board, and the bag tells the rest.
            let [text, _] = words::trade(&piece);
            (format!("{} ({})", words::wear(wear), words::rank(words::piece_rank(&piece)).to_lowercase()), text, help)
        }
        Notice::HeartSeed => {
            picture = (16.0, What::HeartSeed(34.0));
            ("Heart-seed".into(), "Plant it in the great tree with the round gate.".into(), None)
        }
        Notice::Grown(seed) => {
            picture = (16.0, What::Seed(seed, 32.0));
            let name = words::seed(seed);
            (format!("{name} grows in the heart-tree"), format!("{} The enemies here have changed too.", words::deeper(seed, arms.seeds.trees(seed))), None)
        }
        Notice::Reached(character, far) => {
            picture = (9.0, What::Sign(Sign::Tree, 2.0));
            let foes = if far > 1 { "Enemies are stronger here." } else { "" };
            // The biome in small, under a name of its own.
            let land = character.map(|character| words::biome(character.biome())).filter(|name| *name != words::land(character));
            let land = land.map(|name| format!("{name}. ")).unwrap_or_default();
            (words::land(character).into(), format!("{land}{foes}"), key(Do::Map, "open the map"))
        }
        Notice::Told => {
            picture = (9.0, What::Sign(Sign::Waystone, 3.0));
            ("The waystone wakes".into(), "Every place and chest here is now on your map.".into(), key(Do::Map, "open the map"))
        }
        Notice::Bag(room) => {
            picture = (9.0, What::Sign(Sign::Bag, 3.0));
            ("A larger bag".into(), format!("Your bag now has {room} places."), key(Do::Bag, "open it"))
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
            picture = (9.0, What::Sign(Sign::Tree, 2.0));
            let (to_open, needed) = (TO_OPEN as u8, KINDS as u8);
            let (title, text) = match () {
                _ if broken < to_open => (format!("A root breaks, {broken} of {to_open}"), format!("{} more to open the First Tree, far to the {bearing}.", to_open - broken)),
                _ if kinds < needed => ("One knot still holds".into(), format!("Plant {needed} kinds of seed. You have planted {kinds}.")),
                _ => ("The way to the First Tree is open".into(), format!("It waits to the {bearing}.")),
            };
            (title, text, key(Do::Map, "open the map"))
        }
        Notice::Place(kind, won) => {
            picture = (9.0, What::Sign(Sign::Great(kind), 3.0));
            (kind.name().into(), kind.design().says[usize::from(won)].into(), None)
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
            ("No room left".into(), "Drop something to take this.".into(), key(Do::Bag, "open your bag"))
        }
    };
    let names = Face::Head.wrap(&title, COLUMN as i32);
    let name = names.iter().map(|line| Face::Head.width(line)).max().unwrap_or(0) as f32;
    let lines = if text.trim().is_empty() { Vec::new() } else { balanced(text.trim()) };
    let help = help.map(|(what, says)| {
        let label = what.map(|what| labels.of(settings.key(what)));
        let long = letters::width(&says) as f32 + label.as_ref().map_or(0.0, |key| key_wide(key) + BETWEEN);
        (label, says, long)
    });
    // Keep the key by the name when they fit on one line.
    let hint = help.as_ref().map_or(0.0, |(_, _, long)| *long);
    let beside = help.is_some() && names.len() == 1 && name + 2.0 * BETWEEN + hint <= COLUMN;
    let column = longest(&lines).max(if beside { name + 2.0 * BETWEEN + hint } else { name.max(hint) });
    let head = if beside { KEY } else { Face::Head.caps() + ROW * (names.len() - 1) as f32 };
    let foot = if help.is_some() && !beside { BETWEEN + KEY } else { 0.0 };
    // A name can be all there is to say.
    let body = if lines.is_empty() { 0.0 } else { BETWEEN + CAPS + LINE * (lines.len() - 1) as f32 };
    let high = head + body + foot;
    let size = Vec2::new(2.0 * MARGIN + PICTURE + BETWEEN + column, (2.0 * MARGIN + high).max(LEAST));
    let mut out = Sheet::default();
    out.add(0.0, 0.0, 0.0, What::Wood(size));
    let (z, what) = picture;
    let left = MARGIN - size.x / 2.0;
    out.add(left + PICTURE / 2.0, 0.0, z, what);
    let x = left + PICTURE + BETWEEN;
    let top = high / 2.0;
    let mut y = top - Face::Head.caps();
    if beside {
        y -= ((KEY - Face::Head.caps()) / 2.0).round();
    }
    for name in names {
        out.carve(x, y, Face::Head, Mat::Silk, name);
        y -= ROW;
    }
    y = top - head - BETWEEN - CAPS;
    for line in lines {
        out.text(x, y, 1.0, Mat::Silk, line);
        y -= LINE;
    }
    if let Some((label, says, long)) = help {
        let (x, middle) = if beside { (x + column - long, top - KEY / 2.0) } else { (x, -top + KEY / 2.0) };
        let after = label.map_or(0.0, |key| out.keycap(x, middle, &key) + BETWEEN);
        out.text(x + after, middle - CAPS / 2.0, 1.0, Mat::SilkDim, says);
    }
    (out, size)
}

/// Find the narrowest column that keeps the same number of lines, so a last word
/// need not stand alone. This runs once when a notice arrives.
fn balanced(text: &str) -> Vec<String> {
    let mut lines = letters::wrap(text, COLUMN as i32);
    if lines.len() > 1 {
        let (mut low, mut high) = (0, COLUMN as i32);
        while high - low > 1 {
            let mid = (low + high) / 2;
            let trial = letters::wrap(text, mid);
            if trial.len() == lines.len() {
                high = mid;
                lines = trial;
            } else {
                low = mid;
            }
        }
    }
    lines
}

fn longest(lines: &[String]) -> f32 {
    lines.iter().map(|line| letters::width(line)).max().unwrap_or(0) as f32
}

/// A low board with a sign and a few words: what there is to do next.
fn line(says: &str) -> (Sheet<()>, Vec2) {
    let lines = balanced(says);
    let high = SIGN.max(CAPS + (lines.len() - 1) as f32 * LINE);
    let size = Vec2::new(SIGN + BETWEEN + longest(&lines), high) + 2.0 * MARGIN;
    let mut out = Sheet::default();
    out.add(0.0, 0.0, 0.0, What::Wood(size));
    let left = MARGIN - size.x / 2.0;
    out.add(left + SIGN / 2.0, 0.0, 9.0, What::Sign(Sign::Tree, 2.0));
    let top = (lines.len() - 1) as f32 * LINE / 2.0 - CAPS / 2.0;
    for (i, says) in lines.into_iter().enumerate() {
        out.text(left + SIGN + BETWEEN, top - i as f32 * LINE, 1.0, Mat::Silk, says);
    }
    (out, size)
}

#[allow(clippy::too_many_arguments)]
fn show(
    me: Res<crate::Me>,
    mut commands: Commands,
    time: Res<Time<Real>>,
    menu: Res<Menu>,
    settings: Res<Settings>,
    labels: Res<Labels>,
    heroes: Query<(&Player, &Arms, Option<&Skills>)>,
    windows: Query<&Window>,
    keepers: Query<(&Gardener, &Vitals)>,
    projection: Single<&Projection, With<Camera3d>>,
    mut board: Single<(Entity, &mut Hung, &mut Transform)>,
    mut notices: ResMut<Notices>,
    mut carved: ResMut<Carved>,
    mut meshes: ResMut<Assets<Mesh>>,
    chips: Res<Chips>,
    mut huds: ResMut<Assets<HudMaterial>>,
) {
    let Some((_, arms, skills)) = heroes.iter().find(|(player, ..)| **player == me.0) else { return };
    let (root, board, drawn) = &mut *board;
    let board: &mut Hung = board;
    let dt = time.delta_secs().min(0.05);
    if !menu.is_open() {
        board.age += dt;
    }
    if std::mem::take(&mut notices.left) && board.law {
        board.age = LASTS;
    }
    // Others are waiting: each one stays long enough to be read.
    let lasts = if notices.waiting.is_empty() { LASTS } else { 4.5 };
    let up = board.sheet.is_some() && board.age < lasts && !menu.is_open();
    board.fade.go(up, settings.lively, dt);
    board.fade.paint(&board.ink, &mut huds);
    if !up && board.fade.shown == 0.0 && !menu.is_open() {
        if board.sheet.take().is_some() {
            commands.entity(*root).despawn_related::<Children>();
        }
        if let Some(notice) = notices.waiting.pop_front() {
            board.law = matches!(notice, Notice::Law(_));
            let (new, size) = sheet(notice, arms, skills.copied().unwrap_or_default(), &settings, &labels);
            board.size = size;
            board.sheet = Some(new);
            board.age = 0.0;
        }
    }
    notices.up = board.sheet.is_some();
    let Some(sheet) = &mut board.sheet else {
        drawn.scale = Vec3::ZERO;
        return;
    };
    let view = view_of(&projection);
    let unit = fine(windows.single().ok().map(|window| window.physical_height() as f32));
    // Hang from the top edge, below the Gardener's name while its bar is up.
    let under = if keepers.iter().any(|(keeper, vitals)| bossbar::shown(keeper, vitals)) { bossbar::depth(view) } else { 0.0 };
    let top = ((0.5 - under) * HIGH / unit).floor() - MARGIN;
    // Only a narrow view needs to give up the centre to clear the map.
    let room = (HIGH * view.x / view.y / unit - board.size.x) / 2.0 - MARGIN;
    let shift = (relief::CORNER - room).max(0.0).ceil();
    let at = if shift <= room {
        Vec2::new(-shift, top - board.size.y / 2.0)
    } else {
        // In portrait there may only be room below the map and its two lines.
        Vec2::new(0.0, (HIGH / (2.0 * unit)).floor() - relief::CORNER - 2.0 * ROW - board.size.y / 2.0)
    };
    if sheet.unit != unit || sheet.from_middle != at {
        sheet.unit = unit;
        sheet.from_middle = at;
        hang(&mut commands, *root, sheet, None, &mut carved, &mut meshes, &chips, &board.ink);
    }
    **drawn = hung_by(view, at, board.size.x + 2.0 * MARGIN, unit);
    drawn.scale *= board.fade.size();
}

#[cfg(test)]
mod tests {
    use super::*;
    use sylva_sim::arms::{Knack, Weapon};
    use sylva_worldgen::Biome;

    #[test]
    fn the_last_word_of_a_notice_has_company() {
        let lines = balanced("This land is free of its guardian. Your bag now has 30 places.");
        assert_eq!(lines.len(), 2);
        assert!(lines[1].contains("30 places."));
    }

    #[test]
    fn short_goals_leave_the_sky_open() {
        let (_, size) = line("Rest here.");
        assert_eq!(size.x, 2.0 * MARGIN + SIGN + BETWEEN + letters::width("Rest here.") as f32);
    }

    #[test]
    fn every_notice_fits() {
        let mut arms = Arms::hero();
        let mut all = vec![Notice::Carved(1), Notice::Carved(5), Notice::Root(1, 1, "north-west"), Notice::Root(5, 2, "south-east"), Notice::Root(5, 3, "north"), Notice::Turned(Dweller::Gardener), Notice::Turned(Dweller::Elder), Notice::Turned(Dweller::Lion), Notice::Fruit, Notice::HeartSeed, Notice::Full, Notice::Told, Notice::Place(GreatKind::Fort, false), Notice::Place(GreatKind::Fort, true), Notice::Place(GreatKind::Temple, false), Notice::Place(GreatKind::Temple, true), Notice::Bag(48), Notice::Reached(Some(Character::OldWood), 0), Notice::Reached(Some(Character::WhiteFields), 7), Notice::Reached(None, 6), Notice::Goal(Goal::Road, 7), Notice::Goal(Goal::Rest, 7), Notice::Goal(Goal::Next { biome: Biome::RedCanyon, way: Vec2::new(-0.7, 0.7), told: None }, 7)];
        all.extend((0..60).map(|i| Notice::Goal(Goal::Next { biome: Biome::CloudSea, way: Vec2::new(-0.7, -0.7), told: Some((RegionId::new(1 + i % 8, i / 8), true)) }, 7 + i / 8)));
        for kind in Weapon::HELD {
            all.extend(Knack::ALL.into_iter().chain(Seed::ALL.map(Knack::grown)).map(|knack| Notice::Gear(Gear { knack: Some(knack), slots: 3, power: 20, rank: sylva_sim::arms::Rank::Rare, kind, temper: Some((sylva_sim::arms::Temper::Keen, 50)) })));
        }
        all.extend(Seed::ALL.map(Notice::Seed));
        all.extend(Seed::ALL.map(Notice::Grown));
        all.extend(Law::ALL.map(Notice::Law));
        all.extend([Notice::Called(20), Notice::Tried(false, 3, false), Notice::Tried(true, 20, true), Notice::Tried(true, 3, false)]);
        let mut luck = sylva_sim::loot::Luck::new(3);
        for wear in sylva_sim::wear::Wear::ALL {
            all.extend((0..12).map(|_| Notice::Wear(luck.sew(wear, 0.7))));
        }
        // The named items, which no chance gives: each with every charm it can be found with.
        for wear in sylva_sim::wear::Wear::NAMED {
            let charms = std::iter::once(None).chain(sylva_sim::wear::Charm::ALL.map(Some));
            all.extend(charms.map(|charm| Notice::Wear(sylva_sim::wear::Piece { charm, ..sylva_sim::wear::Piece::plain(wear) })));
        }
        for kind in Weapon::HELD {
            all.extend([Knack::LateSting, Knack::RamsFall, Knack::Wandering].map(|knack| Notice::Gear(Gear { knack: Some(knack), slots: 3, power: 20, rank: sylva_sim::arms::Rank::Rare, kind, temper: Some((sylva_sim::arms::Temper::Keen, 50)) })));
        }
        all.extend((0..30).map(|_| Notice::Gear(luck.find(0.3, 9))));
        all.extend((0..60).map(|i| Notice::Wanted(7 + i / 8, RegionId::new(1 + i % 8, i / 8))));
        for kind in Weapon::HELD {
            arms.gear.kind = kind;
            for notice in &all {
                let (sheet, size) = sheet(*notice, &arms, Default::default(), &Settings::default(), &Labels::default());
                crate::board::assert_spaced(&sheet, &format!("{notice:?}"));
                // Clear of the hero, who stands in the lower half.
                assert!(size.y + MARGIN < HIGH / 2.0, "{notice:?}: {size}");
            }
        }
    }
}
