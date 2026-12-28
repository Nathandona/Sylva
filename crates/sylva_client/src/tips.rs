//! Teaches the keys in the first minutes: one thing at a time, when it is of use, and gone as soon
//! as it was done. Whoever does not care is left alone after a while.

use crate::{
    board::{BETWEEN, CAPS, Carved, Fade, HIGH, MARGIN, Sheet, What, fine, hang, hung_by, key_wide, view_of},
    effects::Chips,
    row::clear_of,
    letters,
    look::HudMaterial,
    menu::{Menu, Page},
    settings::{Do, Labels, Settings},
};
use bevy::prelude::*;
use sylva_sim::{Body, Place, Player, SimSystems, arms::{Arms, Weapon}, fight::{Fighter, Vitals}, foe::{Brain, Foe, Mood}, risk::Flasks, spell::{Dodged, Returned}, shield::{Guarded, Stopped}};
use sylva_worldgen::{Dweller, Mat};

pub struct TipsPlugin;

impl Plugin for TipsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn).add_systems(Update, show.after(SimSystems).run_if(not(resource_exists::<crate::journey::AtTitle>)));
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

/// Those that come when what they are about first matters, whatever was learnt before. Each has a
/// bit in `Settings::moments`.
const MOMENTS: [Tip; 10] = [
    Tip { pieces: &[Word("Your blows draw sap, the amber bar. Spells need it.")], foe: false },
    Tip { pieces: &[Key(Do::Spell1), Word("to cast your spell")], foe: false },
    Tip { pieces: &[Key(Do::Roll), Word("at the last moment: a perfect dodge gives sap")], foe: true },
    Tip { pieces: &[Key(Do::Drink), Word("to drink: health never comes back alone")], foe: false },
    Tip { pieces: &[Key(Do::Reach), Word("by a great tree or its root to rest")], foe: false },
    Tip { pieces: &[Word("Jump, then"), Key(Do::Jump), Word("again in the air to open your leaf")], foe: false },
    Tip { pieces: &[Word("Walk into a cliff to climb it,"), Key(Do::Jump), Word("leaps off")], foe: false },
    Tip { pieces: &[Fixed("Left click"), Word("as a thorn reaches you, to send it back")], foe: true },
    Tip { pieces: &[Word("Hold"), Fixed("Right click"), Word("to raise your shield")], foe: true },
    Tip { pieces: &[Word("Raise it just as a blow lands to parry")], foe: true },
];
const OF_SAP: usize = 0;
const OF_SPELL: usize = 1;
const OF_DODGE: usize = 2;
const OF_FLASK: usize = 3;
const OF_REST: usize = 4;
const OF_GLIDER: usize = 5;
const OF_CLIMB: usize = 6;
const OF_BACK: usize = 7;
const OF_GUARD: usize = 8;
const OF_PARRY: usize = 9;
/// From this close a thistle that takes aim is worth a word, and a boulder calls for a roll.
const AIMED: f32 = 13.0;
const ROLLED: f32 = 12.0;
/// A guardian that fights this close leaves no room for any word but those that keep one alive.
const GUARDED: f32 = 30.0;
/// The step of the tips that teaches to roll.
const OF_ROLL: usize = 3;
/// A drop this deep this far ahead calls for the leaf, and a wall this high this close for hands.
const DROP: (f32, f32) = (6.0, 5.0);
const CLIFF: (f32, f32) = (2.0, 2.0);
/// Which is told first when several have found their moment: what keeps one alive.
const FIRST: [usize; 10] = [OF_FLASK, OF_REST, OF_GUARD, OF_PARRY, OF_BACK, OF_SAP, OF_SPELL, OF_DODGE, OF_GLIDER, OF_CLIMB];
/// How close to the root or the heart-tree the tip about rest comes, in metres.
const BY_TREE: f32 = 8.0;
pub const ALL_MOMENTS: u16 = u16::MAX >> (16 - MOMENTS.len());
/// What all of them were before the one about thorns, and before those about the shield: an older
/// file that says so had heard enough.
pub const OLDER_MOMENTS: [u16; 2] = [127, 255];
/// The dodge is only told to whoever knows how to roll, and faces a blow this close, in metres.
const KNOWS_ROLL: usize = 4;
const THREATENED: f32 = 5.0;
/// The one about the bag, which is learnt with the game stopped.
const OF_BAG: usize = 5;
const OF_MAP: usize = 7;

/// How close an enemy has to be, in metres.
const CLOSE: f32 = 15.0;
/// Nobody is told the same thing for longer, in seconds.
const PATIENCE: f32 = 25.0;
const TALL: f32 = 31.0;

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
    /// The one that waits for its moment and has found it.
    moment: Option<usize>,
}

fn spawn(mut commands: Commands, camera: Single<Entity, With<Camera3d>>, mut huds: ResMut<Assets<HudMaterial>>) {
    commands.spawn((Hung { ink: huds.add(HudMaterial::default()), ..default() }, Transform::from_scale(Vec3::ZERO), Visibility::default(), ChildOf(*camera)));
}

/// The board is as wide as what it says.
fn sheet(tip: &Tip, settings: &Settings, labels: &Labels) -> (Sheet<()>, f32) {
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
        if *key { key_wide(text) } else { long }
    };
    let total = cut.iter().map(long).sum::<f32>() + BETWEEN * (cut.len() - 1) as f32;
    let wide = total + 2.0 * MARGIN;
    let mut out = Sheet::default();
    out.add(0.0, 0.0, 0.0, What::Wood(Vec2::new(wide, TALL)));
    let mut x = -total / 2.0;
    for piece in &cut {
        let long = long(piece);
        let (text, key) = piece;
        if *key {
            out.keycap(x, 0.0, text);
        } else {
            out.text(x, -CAPS / 2.0, 1.0, Mat::Silk, text.as_str());
        }
        x += long + BETWEEN;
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
    (me, labels): (Res<crate::Me>, Res<Labels>),
    heroes: Query<(Entity, &Player, &Body, &Vitals, &Arms, &Flasks, &Fighter)>,
    foes: Query<(&Body, &Fighter, &Foe, &Brain)>,
    (mut dodged, mut returned, place, windows, mut guarded): (MessageReader<Dodged>, MessageReader<Returned>, Res<Place>, Query<&Window>, MessageReader<Guarded>),
    projection: Single<&Projection, With<Camera3d>>,
    mut board: Single<(Entity, &mut Hung, &mut Transform)>,
    mut carved: ResMut<Carved>,
    mut meshes: ResMut<Assets<Mesh>>,
    chips: Res<Chips>,
    mut huds: ResMut<Assets<HudMaterial>>,
) {
    let (root, board, drawn) = &mut *board;
    let Some((hero, _, body, vitals, arms, flasks, own)) = heroes.iter().find(|(_, player, ..)| **player == me.0) else { return };
    let dt = time.delta_secs().min(0.05);
    let (fighter_spells, taken) = (own.spells, own.skills);
    let playing = !menu.is_open() && !vitals.is_down();
    let slipped = dodged.read().filter(|dodge| dodge.by == hero).count() > 0;
    let sent_back = returned.read().filter(|back| back.by == hero).count() > 0;
    let stops: Vec<Stopped> = guarded.read().filter(|stop| stop.by == hero).map(|stop| stop.how).collect();
    let knight = arms.weapon() == Weapon::Sword;
    let guardian = foes.iter().any(|(foe, _, Foe(kind), brain)| kind.guards() && brain.mood != Mood::Rest && foe.at.distance(body.at) < GUARDED);
    if board.moment.is_none() {
        let cheapest = fighter_spells.iter().flatten().map(|spell| spell.cost(taken)).fold(f32::MAX, f32::min);
        let threatened = || foes.iter().any(|(foe, fighter, ..)| fighter.winding_up() && foe.at.distance(body.at) < THREATENED);
        // Only the push of the staff sends shots back.
        let aimed_at = arms.weapon() == Weapon::Staff && foes.iter().any(|(foe, fighter, Foe(kind), _)| *kind == Dweller::Thistle && fighter.winding_up() && foe.at.distance(body.at) < AIMED);
        let site = place.0.around(body.at);
        let by_tree = body.at.distance(site.rest) < BY_TREE || body.at.distance(site.heart_tree) < BY_TREE;
        let rise = |far: f32| {
            let p = body.at.xz() + body.forward() * far;
            place.0.floor(p.x, p.y, body.at.y) - body.at.y
        };
        let now = [
            vitals.sap > 0.0 && vitals.sap < cheapest && cheapest < f32::MAX,
            vitals.sap >= cheapest,
            settings.taught >= KNOWS_ROLL && threatened(),
            vitals.health < vitals.health_most * 0.5 && flasks.left() > 0,
            by_tree && (flasks.used > 0 || vitals.health < vitals.health_most),
            body.grounded && rise(DROP.1) < -DROP.0,
            body.grounded && rise(CLIFF.1) > CLIFF.0,
            aimed_at,
            knight && threatened(),
            // Once a blow was stopped, the finer art.
            knight && stops.contains(&Stopped::Block),
        ];
        board.moment = FIRST.into_iter().find(|i| now[*i] && settings.moments & 1 << i == 0).filter(|_| playing);
    }
    // Numbered after the others.
    let step = board.moment.map_or(settings.taught, |moment| COUNT + moment);
    if step >= COUNT && board.moment.is_none() && board.sheet.is_none() {
        return;
    }
    let tip = board.moment.map_or(TIPS.get(step), |moment| MOMENTS.get(moment));
    let near = |foe: &Body| foe.at.distance(body.at) < CLOSE;
    // To roll is told in front of what rolls, or of a blow on its way.
    let of_use = tip.is_some_and(|tip| match () {
        _ if board.moment.is_some() || !tip.foe => true,
        _ if step == OF_ROLL => foes.iter().any(|(foe, fighter, Foe(kind), _)| *kind == Dweller::Boulder && foe.at.distance(body.at) < ROLLED || fighter.winding_up() && near(foe)),
        _ => foes.iter().any(|(foe, ..)| near(foe)),
    });
    // The last one leaves before the next one comes.
    let allowed = !guardian || matches!(step, OF_ROLL) || step == COUNT + OF_FLASK || step == COUNT + OF_DODGE;
    let up = of_use && playing && allowed && (board.sheet.is_none() || board.step == step);

    // Just above the row at the foot of the view, and under the hero.
    let pixels = windows.single().ok().map(|window| window.physical_height() as f32);
    let unit = fine(pixels);
    let at = Vec2::new(0.0, ((clear_of(pixels) - HIGH / 2.0) / unit).round() + TALL / 2.0);
    if let Some(tip) = tip.filter(|_| up) {
        let (mut new, wide) = sheet(tip, &settings, &labels);
        new.unit = unit;
        new.from_middle = at;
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
        _ if step == COUNT + OF_SPELL => [(Do::SPELLS.into_iter().any(held), 0.01), (true, 0.0)],
        _ if step == COUNT + OF_DODGE => [(slipped, 0.0001), (true, 0.0)],
        _ if step == COUNT + OF_FLASK => [(held(Do::Drink), 0.01), (true, 0.0)],
        _ if step == COUNT + OF_REST => [(held(Do::Reach), 0.01), (true, 0.0)],
        _ if step == COUNT + OF_GLIDER => [(body.gliding, 0.01), (true, 0.0)],
        _ if step == COUNT + OF_CLIMB => [(body.climbing.is_some(), 0.01), (true, 0.0)],
        _ if step == COUNT + OF_BACK => [(sent_back, 0.0001), (true, 0.0)],
        _ if step == COUNT + OF_GUARD => [(held(Do::Heavy) || mouse.pressed(MouseButton::Right), 0.3), (true, 0.0)],
        _ if step == COUNT + OF_PARRY => [(stops.contains(&Stopped::Parry), 0.0001), (true, 0.0)],
        // Nothing to try: it stays for as long as it takes to read.
        _ => [(up, 6.0), (true, 0.0)],
    };
    if tip.is_some() && (playing && allowed || step == OF_BAG || step == OF_MAP) {
        for (did, (now, _)) in board.did.iter_mut().zip(done) {
            *did += if now { dt } else { 0.0 };
        }
        let learnt = board.did.iter().zip(done).all(|(did, (_, enough))| *did >= enough);
        // The one about sap only has to be read.
        let read = step == COUNT + OF_SAP && board.age > 7.0;
        if learnt && (board.age > 1.2 || !of_use) && step != COUNT + OF_SAP || read || board.age > PATIENCE {
            match board.moment.take() {
                Some(moment) => settings.moments |= 1 << moment,
                None => settings.taught += 1,
            }
            (board.age, board.did) = (0.0, [0.0; 2]);
        }
    }

    let current = board.moment.map_or(settings.taught, |moment| COUNT + moment);
    board.fade.go(up && current == step, settings.lively, dt);
    board.fade.paint(&board.ink, &mut huds);
    if !up && board.fade.shown == 0.0 && board.sheet.take().is_some() {
        commands.entity(*root).despawn_related::<Children>();
    }
    **drawn = hung_by(view_of(&projection), at, board.wide + 2.0 * MARGIN, unit);
    drawn.scale *= if board.sheet.is_some() { board.fade.size() } else { 0.0 };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tips_leave_room_for_the_row() {
        for tip in TIPS.iter().chain(&MOMENTS) {
            let (sheet, wide) = sheet(tip, &Settings::default(), &Labels::default());
            assert!(wide < 350.0, "{wide}");
            crate::board::assert_spaced(&sheet, "a tip");
        }
    }
}
