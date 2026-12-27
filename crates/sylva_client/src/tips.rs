//! Teaches the keys in the first minutes: one thing at a time, when it is of use, and gone as soon
//! as it was done. Whoever does not care is left alone after a while.

use crate::{
    board::{Carved, Fade, Sheet, What, hang, hung, view_of},
    effects::Chips,
    letters,
    look::HudMaterial,
    menu::{Menu, Page},
    settings::{Do, Labels, Settings},
};
use bevy::prelude::*;
use sylva_sim::{Body, Place, Player, SimSystems, fight::Vitals, foe::Foe, risk::Flasks};
use sylva_worldgen::Mat;

pub struct TipsPlugin;

impl Plugin for TipsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn).add_systems(Update, show.after(SimSystems));
    }
}

enum Piece {
    Key(Do),
    /// A key that never changes, or a mouse button.
    Fixed(&'static str),
    Word(&'static str),
}

struct Tip {
    pieces: &'static [Piece],
    /// Only of use when there is somebody to fight.
    foe: bool,
}

use Piece::{Fixed, Key, Word};

const TIPS: [Tip; COUNT] = [
    Tip { pieces: &[Key(Do::Ahead), Key(Do::Left), Key(Do::Back), Key(Do::Right), Word("to walk, and the mouse to look around")], foe: false },
    Tip { pieces: &[Key(Do::Run), Word("to run,"), Key(Do::Jump), Word("to jump")], foe: false },
    Tip { pieces: &[Fixed("Left click"), Word("to attack, hold"), Fixed("Right click"), Word("to hit harder")], foe: true },
    Tip { pieces: &[Key(Do::Roll), Word("to roll: nothing can hurt you while you do")], foe: true },
    Tip { pieces: &[Key(Do::Lock), Word("to keep your eyes on an enemy")], foe: true },
    Tip { pieces: &[Key(Do::Bag), Word("for your bag,"), Fixed("Esc"), Word("to pause")], foe: false },
    Tip { pieces: &[Word("Enemies learn: change between"), Fixed("Left click"), Word("and"), Fixed("Right click")], foe: true },
    Tip { pieces: &[Key(Do::Map), Word("for the map: great trees lead to each other")], foe: false },
];
pub const COUNT: usize = 8;
/// Two more that do not wait their turn: they come when what they teach is needed.
const FLASK: Tip = Tip { pieces: &[Key(Do::Drink), Word("to drink: health never comes back alone")], foe: false };
const REST: Tip = Tip { pieces: &[Key(Do::Reach), Word("by a great tree or its root to rest")], foe: false };
const OF_FLASK: usize = COUNT;
const OF_REST: usize = COUNT + 1;
/// How close to the root or the heart-tree the tip about rest comes, in metres.
const BY_TREE: f32 = 8.0;
/// The one about the bag, which is learnt with the game stopped.
const OF_BAG: usize = 5;
const OF_MAP: usize = 7;

/// How close an enemy has to be, in metres.
const CLOSE: f32 = 15.0;
/// Nobody is told the same thing for longer, in seconds.
const PATIENCE: f32 = 25.0;
const TALL: f32 = 36.0;

#[derive(Component, Default)]
struct Hung {
    sheet: Option<Sheet<()>>,
    step: usize,
    wide: f32,
    fade: Fade,
    ink: Handle<HudMaterial>,
    /// How long it was up, and how long each half of what it asks for was done.
    age: f32,
    did: [f32; 2],
}

fn spawn(mut commands: Commands, camera: Single<Entity, With<Camera3d>>, mut huds: ResMut<Assets<HudMaterial>>) {
    commands.spawn((Hung { ink: huds.add(HudMaterial::default()), ..default() }, Transform::from_scale(Vec3::ZERO), Visibility::default(), ChildOf(*camera)));
}

/// The board is as wide as what it says.
fn sheet(tip: &Tip, settings: &Settings, labels: &Labels) -> (Sheet<()>, f32) {
    const GAP: f32 = 6.0;
    let cut: Vec<(String, bool)> = tip
        .pieces
        .iter()
        .map(|piece| match piece {
            Key(what) => (labels.of(settings.key(*what)), true),
            Fixed(name) => (name.to_string(), true),
            Word(words) => (words.to_string(), false),
        })
        .collect();
    let long = |(text, key): &(String, bool)| {
        let long = letters::width(text) as f32;
        if *key { (long + 10.0).max(17.0) } else { long }
    };
    let total = cut.iter().map(long).sum::<f32>() + GAP * (cut.len() - 1) as f32;
    let wide = total + 36.0;
    let mut out = Sheet::default();
    out.add(0.0, 0.0, 0.0, What::Wood(Vec2::new(wide, TALL)));
    let mut x = -total / 2.0;
    for piece in &cut {
        let long = long(piece);
        let (text, key) = piece;
        let middle = x + long / 2.0;
        if *key {
            out.add(middle, 0.0, 6.5, What::Slab(Vec2::new(long, 17.0), Mat::BarkDark));
            out.add(middle, 0.5, 7.0, What::Slab(Vec2::new(long - 2.0, 14.0), Mat::Flower));
        }
        out.centred(middle, -3.0, 1.0, Mat::Ink, text.as_str());
        x += long + GAP;
    }
    (out, wide)
}

#[allow(clippy::too_many_arguments)]
fn show(
    mut commands: Commands,
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    menu: Res<Menu>,
    mut settings: ResMut<Settings>,
    labels: Res<Labels>,
    heroes: Query<(&Player, &Body, &Vitals, &Flasks)>,
    place: Res<Place>,
    foes: Query<&Body, With<Foe>>,
    projection: Single<&Projection, With<Camera3d>>,
    mut board: Single<(Entity, &mut Hung, &mut Transform)>,
    mut carved: ResMut<Carved>,
    mut meshes: ResMut<Assets<Mesh>>,
    chips: Res<Chips>,
    mut huds: ResMut<Assets<HudMaterial>>,
) {
    let (root, board, drawn) = &mut *board;
    if settings.taught >= COUNT && settings.drank && settings.rested && board.sheet.is_none() {
        return;
    }
    let Some((_, body, vitals, flasks)) = heroes.iter().find(|(player, ..)| **player == Player(0)) else { return };
    let site = place.0.around(body.at);
    let by_tree = body.at.distance(site.rest) < BY_TREE || body.at.distance(site.heart_tree) < BY_TREE;
    let step = match () {
        _ if !settings.drank && vitals.health < vitals.health_most * 0.5 && flasks.left() > 0 => OF_FLASK,
        _ if !settings.rested && by_tree && (flasks.used > 0 || vitals.health < vitals.health_most) => OF_REST,
        _ => settings.taught,
    };
    let dt = time.delta_secs().min(0.05);
    let playing = !menu.is_open() && !vitals.is_down();
    let tip = match step {
        OF_FLASK => Some(&FLASK),
        OF_REST => Some(&REST),
        _ => TIPS.get(step),
    };
    let of_use = tip.is_some_and(|tip| !tip.foe || foes.iter().any(|foe| foe.at.distance(body.at) < CLOSE));
    // The last one leaves before the next one comes.
    let up = of_use && playing && (board.sheet.is_none() || board.step == step);

    if let Some(tip) = tip.filter(|_| up) {
        let (new, wide) = sheet(tip, &settings, &labels);
        // Also when a key turns out to have another name on this keyboard.
        if board.sheet.as_ref() != Some(&new) {
            hang(&mut commands, *root, &new, None, &mut carved, &mut meshes, &chips, &board.ink);
            if board.step != step {
                (board.age, board.did) = (0.0, [0.0; 2]);
            }
            (board.sheet, board.step, board.wide) = (Some(new), step, wide);
        }
        board.age += dt;
    }

    // What is done counts even before it is asked for, once its turn has come.
    let held = |what| settings.pressed(&keys, what);
    let done: [(bool, f32); 2] = match step {
        0 => [([Do::Ahead, Do::Left, Do::Back, Do::Right].into_iter().any(held), 1.6), (true, 0.0)],
        1 => [(held(Do::Run), 0.8), (held(Do::Jump), 0.01)],
        2 => [(mouse.pressed(MouseButton::Left) || held(Do::Light), 0.01), (mouse.pressed(MouseButton::Right) || held(Do::Heavy), 0.3)],
        3 => [(held(Do::Roll), 0.01), (true, 0.0)],
        4 => [(held(Do::Lock) || mouse.pressed(MouseButton::Middle), 0.01), (true, 0.0)],
        OF_BAG => [(menu.page == Some(Page::Bag), 0.01), (true, 0.0)],
        OF_MAP => [(menu.page == Some(Page::Map), 0.01), (true, 0.0)],
        OF_FLASK => [(held(Do::Drink), 0.01), (true, 0.0)],
        OF_REST => [(held(Do::Reach), 0.01), (true, 0.0)],
        // Nothing to try: it stays for as long as it takes to read.
        _ => [(up, 6.0), (true, 0.0)],
    };
    let mut over = false;
    if tip.is_some() && (playing || step == OF_BAG || step == OF_MAP) {
        for (did, (now, _)) in board.did.iter_mut().zip(done) {
            *did += if now { dt } else { 0.0 };
        }
        let learnt = board.did.iter().zip(done).all(|(did, (_, enough))| *did >= enough);
        if learnt && (board.age > 1.2 || !of_use) || board.age > PATIENCE {
            match step {
                OF_FLASK => settings.drank = true,
                OF_REST => settings.rested = true,
                _ => settings.taught += 1,
            }
            (board.age, board.did) = (0.0, [0.0; 2]);
            over = true;
        }
    }

    board.fade.go(up && !over, settings.lively, dt);
    board.fade.paint(&board.ink, &mut huds);
    if !up && board.fade.shown == 0.0 && board.sheet.take().is_some() {
        commands.entity(*root).despawn_related::<Children>();
    }
    **drawn = hung(view_of(&projection), Vec2::new(0.0, -180.0 + TALL / 2.0 + 10.0), board.wide + 20.0);
    drawn.scale *= if board.sheet.is_some() { board.fade.size() } else { 0.0 };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tips_leave_room_for_the_bars() {
        for tip in TIPS.iter().chain([&FLASK, &REST]) {
            let (sheet, wide) = sheet(tip, &Settings::default(), &Labels::default());
            assert!(wide < 350.0, "{wide}");
            assert!(sheet.things.iter().all(|(at, _)| at.x.abs() < wide / 2.0));
        }
    }
}
