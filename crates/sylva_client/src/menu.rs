//! The bag, the seeds, the pause and the settings. The game waits while one of them is open, and
//! lets one tick through whenever something was asked of it.

use crate::{
    board::{Carved, Sheet, What, hang, hung, pointed, view_of},
    effects::Chips,
    letters,
    look::HudInk,
    settings::{Do, Labels, Settings},
    words,
};
use bevy::{
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use sylva_sim::{
    Body, Intent, Place, Player,
    arms::{Arms, BAG, Gear, SLOTS_LIMIT, Seed, Weapon},
    loot::REST_REACH,
};
use sylva_worldgen::Mat;

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Menu>()
            .add_systems(PostStartup, spawn)
            .add_systems(PreUpdate, (steer, draw, wait).chain().after(bevy::input::InputSystems));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Weapons,
    Seeds,
    Pause,
    Settings,
    Keys,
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
    buttons: Vec<(Vec2, Vec2, Act)>,
}

impl Menu {
    pub fn is_open(&self) -> bool {
        self.page.is_some()
    }

    fn go(&mut self, page: Option<Page>) {
        (self.page, self.focus, self.listens) = (page, 0, None);
        self.buttons.clear();
    }
}

pub fn closed(menu: Res<Menu>) -> bool {
    !menu.is_open() && !menu.just_closed
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Go(Page),
    Close,
    Quit,
    Hold(usize),
    Plant(Seed),
    Mouse,
    Flip,
    Shake,
    Shadows,
    Smooth,
    Fullscreen,
    Bind(Do),
    ResetKeys,
    /// Only there to be looked at.
    Look,
}

#[derive(Component, Default)]
struct Hung {
    sheet: Option<Sheet<Act>>,
    shown: f32,
}

const WIDE: f32 = 440.0;
const TALL: f32 = 264.0;

fn spawn(mut commands: Commands, camera: Single<Entity, With<Camera3d>>) {
    commands.spawn((Hung::default(), Transform::from_scale(Vec3::ZERO), Visibility::default(), ChildOf(*camera)));
}

/// A button of the size of its words, with the look it has when chosen.
fn button(sheet: &mut Sheet<Act>, focus: usize, at: Vec2, size: Vec2, label: &str, act: Act) {
    let chosen = sheet.buttons.len() == focus;
    sheet.add(at.x, at.y, 6.5, What::Slab(size, if chosen { Mat::Ochre } else { Mat::Earth }));
    if !chosen {
        sheet.add(at.x, at.y, 7.0, What::Slab(size - 2.0, Mat::Path));
    }
    let z = 8.0;
    let wide = letters::width(label) as f32;
    sheet.add((at.x - wide / 2.0).round(), at.y - 3.5, z, What::Text(label.into(), 1.0, Mat::Ink));
    sheet.buttons.push((at, size, act));
}

/// Knots in the wood, as many as seeds fit in, with those that are planted.
fn knots(sheet: &mut Sheet<Act>, x: f32, y: f32, gear: &Gear, planted: &[Seed]) {
    for i in 0..SLOTS_LIMIT {
        let x = x + i as f32 * 19.0;
        let open = i < gear.slots;
        sheet.add(x, y, 6.8, What::Slab(Vec2::splat(if open { 16.0 } else { 6.0 }), if open { Mat::Ink } else { Mat::Earth }));
        if let Some(seed) = planted.get(i).filter(|_| open) {
            sheet.add(x, y, 9.0, What::Seed(*seed, 14.0));
        }
    }
}

struct Seen<'a> {
    arms: &'a Arms,
    at_root: bool,
    settings: &'a Settings,
    labels: &'a Labels,
}

fn sheet(menu: &Menu, page: Page, seen: &Seen) -> Sheet<Act> {
    let mut out = Sheet::default();
    let focus = menu.focus;
    out.add(0.0, 0.0, 0.0, What::Wood(Vec2::new(WIDE, TALL)));
    let top = TALL / 2.0 - 30.0;
    let left = -WIDE / 2.0 + 22.0;
    let bag = seen.labels.of(seen.settings.key(Do::Bag));
    match page {
        Page::Weapons | Page::Seeds => {
            out.text(left, top, 2.0, Mat::Ink, if page == Page::Weapons { "Weapons" } else { "Seeds" });
            let (other, name) = if page == Page::Weapons { (Page::Seeds, "Seeds") } else { (Page::Weapons, "Weapons") };
            button(&mut out, focus, Vec2::new(WIDE / 2.0 - 116.0, top + 5.0), Vec2::new(74.0, 17.0), name, Act::Go(other));
            button(&mut out, focus, Vec2::new(WIDE / 2.0 - 48.0, top + 5.0), Vec2::new(50.0, 17.0), "Close", Act::Close);
            out.add(0.0, top - 11.0, 6.5, What::Slab(Vec2::new(WIDE - 40.0, 1.0), Mat::Earth));
            if page == Page::Weapons { weapons(&mut out, focus, seen, left, top - 30.0) } else { seeds(&mut out, focus, seen, left, top - 26.0, &bag) }
        }
        Page::Pause => {
            out.centred(0.0, top - 14.0, 3.0, Mat::Ink, "Paused");
            for (i, (label, act)) in [("Continue", Act::Close), ("Bag", Act::Go(Page::Weapons)), ("Settings", Act::Go(Page::Settings)), ("Quit the game", Act::Quit)].into_iter().enumerate() {
                button(&mut out, focus, Vec2::new(0.0, top - 52.0 - i as f32 * 28.0), Vec2::new(150.0, 21.0), label, act);
            }
            out.centred(0.0, -TALL / 2.0 + 18.0, 1.0, Mat::Bark, "Seeds, weapons and health are saved by themselves.");
        }
        Page::Settings => {
            let set = seen.settings;
            out.text(left, top, 2.0, Mat::Ink, "Settings");
            button(&mut out, focus, Vec2::new(WIDE / 2.0 - 48.0, top + 5.0), Vec2::new(50.0, 17.0), "Back", Act::Go(Page::Pause));
            out.add(0.0, top - 11.0, 6.5, What::Slab(Vec2::new(WIDE - 40.0, 1.0), Mat::Earth));
            let word = |on: bool| if on { "Yes" } else { "No" }.to_string();
            let rows = [
                ("Mouse speed", format!("< {:.0}% >", set.mouse * 100.0), Act::Mouse),
                ("Turn the camera upside down with the mouse", word(set.flip), Act::Flip),
                ("Shake the camera on hits", word(set.shake), Act::Shake),
                ("Shadows (the game runs faster without)", word(set.shadows), Act::Shadows),
                ("Smooth edges (the game runs faster without)", word(set.smooth), Act::Smooth),
                ("Full screen", word(set.fullscreen), Act::Fullscreen),
            ];
            for (i, (label, value, act)) in rows.into_iter().enumerate() {
                let y = top - 32.0 - i as f32 * 25.0;
                out.text(left, y, 1.0, Mat::Ink, label);
                button(&mut out, focus, Vec2::new(WIDE / 2.0 - 63.0, y + 3.5), Vec2::new(80.0, 18.0), &value, act);
            }
            button(&mut out, focus, Vec2::new(0.0, -TALL / 2.0 + 26.0), Vec2::new(150.0, 20.0), "Change the keys", Act::Go(Page::Keys));
        }
        Page::Keys => {
            out.text(left, top, 2.0, Mat::Ink, "Keys");
            button(&mut out, focus, Vec2::new(WIDE / 2.0 - 120.0, top + 5.0), Vec2::new(82.0, 17.0), "Start over", Act::ResetKeys);
            button(&mut out, focus, Vec2::new(WIDE / 2.0 - 48.0, top + 5.0), Vec2::new(50.0, 17.0), "Back", Act::Go(Page::Settings));
            out.add(0.0, top - 11.0, 6.5, What::Slab(Vec2::new(WIDE - 40.0, 1.0), Mat::Earth));
            for (i, (what, label, _)) in Do::ALL.into_iter().enumerate() {
                let (x, y) = (left + (i / 8) as f32 * 204.0, top - 30.0 - (i % 8) as f32 * 21.0);
                out.text(x, y, 1.0, Mat::Ink, label);
                let key = if menu.listens == Some(what) { "Press a key".into() } else { seen.labels.of(seen.settings.key(what)) };
                button(&mut out, focus, Vec2::new(x + 146.0, y + 3.5), Vec2::new(82.0, 17.0), &key, Act::Bind(what));
            }
            out.centred(0.0, -TALL / 2.0 + 15.0, 1.0, Mat::Bark, "The mouse buttons always attack, and the arrows turn the camera.");
        }
    }
    out
}

/// Power as a row of notches, and how it compares.
fn weapons(out: &mut Sheet<Act>, focus: usize, seen: &Seen, left: f32, top: f32) {
    let arms = seen.arms;
    // The two buttons above come first.
    let rows: Vec<&Gear> = std::iter::once(&arms.gear).chain(&arms.bag).collect();
    for (i, gear) in rows.iter().enumerate() {
        let y = top - i as f32 * 18.5;
        let chosen = out.buttons.len() == focus;
        let size = Vec2::new(188.0, 16.0);
        let at = Vec2::new(left + size.x / 2.0, y + 3.5);
        if chosen {
            out.add(at.x, at.y, 6.5, What::Slab(size, Mat::Ochre));
        }
        out.text(left + 16.0, y, 1.0, Mat::Ink, words::gear(gear));
        if i == 0 {
            // In hand: a seal of cinnabar.
            out.add(left + 7.0, y + 3.5, 7.0, What::Slab(Vec2::splat(7.0), Mat::Cinnabar));
        }
        let better = i > 0 && gear.kind == arms.weapon() && gear.power > arms.gear.power;
        let power = format!("{}{}", if better { "+ " } else { "" }, gear.power);
        out.text(left + 180.0 - letters::width(&power) as f32, y, 1.0, Mat::Ink, power);
        out.buttons.push((at, size, if i == 0 { Act::Look } else { Act::Hold(i - 1) }));
    }
    let which = focus.saturating_sub(2).min(rows.len() - 1);
    let gear = rows[which];
    let x = left + 206.0;
    out.add(left + 197.0, top - 78.0, 6.5, What::Slab(Vec2::new(1.0, 180.0), Mat::Earth));
    out.add(WIDE / 2.0 - 42.0, top - 36.0, 20.0, What::Gear(*gear, if gear.kind == Weapon::Staff { 92.0 } else { 66.0 }));
    out.text(x, top, 1.0, Mat::Ink, words::gear(gear));
    out.text(x, top - 20.0, 2.0, Mat::Ink, format!("{}", gear.power));
    out.text(x + 28.0, top - 18.0, 1.0, Mat::Bark, "power");
    let planted: Vec<Seed> = if which == 0 { arms.planted().collect() } else { Vec::new() };
    knots(out, x + 8.0, top - 38.0, gear, &planted);
    out.text(x, top - 62.0, 1.0, Mat::Bark, if gear.slots == 1 { "Holds one seed".into() } else { format!("Holds {} seeds", gear.slots) });
    let mut y = top - 88.0;
    if let Some(knack) = gear.knack {
        y = out.wrapped(x, y, 180.0, Mat::Ink, words::knack(knack)) - 6.0;
    }
    let help = match () {
        _ if which == 0 => "This is the one in your hands.",
        _ if gear.kind == arms.weapon() || seen.at_root => "Press Enter or click to use it.",
        _ => "To change to another kind of weapon, go to the root of the heart-tree.",
    };
    y = out.wrapped(x, y, 180.0, Mat::Bark, help);
    if arms.may_toss(which.wrapping_sub(1)) {
        out.wrapped(x, y, 180.0, Mat::Bark, "Press X to throw it away.");
    }
    if arms.bag.len() >= BAG {
        out.text(left, -TALL / 2.0 + 14.0, 1.0, Mat::CinnabarDark, "Your bag is full.");
    }
}

fn seeds(out: &mut Sheet<Act>, focus: usize, seen: &Seen, left: f32, top: f32, bag: &str) {
    let arms = seen.arms;
    let wide = (WIDE - 44.0) / Seed::ALL.len() as f32;
    for (i, seed) in Seed::ALL.into_iter().enumerate() {
        let at = Vec2::new(left + wide * (i as f32 + 0.5), top - 30.0);
        let size = Vec2::new(wide - 6.0, 78.0);
        let chosen = out.buttons.len() == focus;
        let planted = arms.seeds.has(seed);
        out.add(at.x, at.y, 6.3, What::Slab(size, if chosen { Mat::Ochre } else { Mat::Earth }));
        if !chosen {
            out.add(at.x, at.y, 6.6, What::Slab(size - 2.0, Mat::Path));
        }
        let found = arms.found.has(seed);
        if planted {
            out.add(at.x, at.y + 8.0, 6.9, What::Slab(Vec2::splat(48.0), Mat::Ink));
        }
        out.add(at.x, at.y + 8.0, 16.0, if found { What::Seed(seed, 40.0) } else { What::Shade(seed, 40.0) });
        out.centred(at.x, at.y - 32.0, 1.0, Mat::Ink, if found { words::seed(seed) } else { "?" });
        out.buttons.push((at, size, if found { Act::Plant(seed) } else { Act::Look }));
    }
    let seed = Seed::ALL[focus.saturating_sub(2).min(Seed::ALL.len() - 1)];
    let y = top - 92.0;
    if arms.found.has(seed) {
        out.text(left, y, 1.0, Mat::Ink, words::seed(seed));
        out.text(left, y - 18.0, 1.0, Mat::Bark, "Staff");
        out.wrapped(left + 50.0, y - 18.0, 340.0, Mat::Ink, words::effect(seed, Weapon::Staff));
        out.text(left, y - 34.0, 1.0, Mat::Bark, "Daggers");
        out.wrapped(left + 50.0, y - 34.0, 340.0, Mat::Ink, words::effect(seed, Weapon::Daggers));
        let key = seen.labels.of(seen.settings.key(Do::plant(seed)));
        let does = if arms.seeds.has(seed) { "take it out" } else { "plant it" };
        out.text(left, y - 54.0, 1.0, Mat::Bark, format!("Press Enter or click to {does}, or {key} at any time."));
    } else {
        out.text(left, y, 1.0, Mat::Ink, words::clue(seed));
    }
    let slots = arms.gear.slots;
    let holds = format!("Your {} {} {}.", words::gear(&arms.gear).to_lowercase(), if arms.weapon() == Weapon::Daggers { "hold" } else { "holds" }, if slots == 1 { "one seed".into() } else { format!("{slots} seeds") });
    out.text(left, -TALL / 2.0 + 15.0, 1.0, Mat::Bark, format!("{holds} {bag} closes the bag."));
    knots(out, WIDE / 2.0 - 70.0, -TALL / 2.0 + 22.0, &arms.gear, &arms.planted().collect::<Vec<_>>());
}

/// The closest button in a direction.
fn next(buttons: &[(Vec2, Vec2, Act)], focus: usize, way: Vec2) -> usize {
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
    mut exit: MessageWriter<AppExit>,
) {
    let menu = &mut *menu;
    let was = menu.page;
    menu.just_closed = false;
    let bag = settings.just_pressed(&keys, Do::Bag);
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
        None if escape => menu.go(Some(Page::Pause)),
        None if bag => {
            menu.go(Some(Page::Weapons));
            menu.focus = 2;
        }
        None => {}
        Some(page) if escape => menu.go(match page {
            Page::Settings => Some(Page::Pause),
            Page::Keys => Some(Page::Settings),
            _ => None,
        }),
        Some(Page::Weapons | Page::Seeds) if bag => menu.go(None),
        Some(page) => {
            let ways = [(KeyCode::ArrowUp, Vec2::Y), (KeyCode::ArrowDown, Vec2::NEG_Y), (KeyCode::ArrowLeft, Vec2::NEG_X), (KeyCode::ArrowRight, Vec2::X)];
            let on_mouse_speed = menu.buttons.get(menu.focus).is_some_and(|(.., act)| *act == Act::Mouse);
            for (key, way) in ways {
                if keys.just_pressed(key) {
                    if on_mouse_speed && way.x != 0.0 {
                        (chosen, step) = (Some(Act::Mouse), way.x);
                    } else {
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
            if page == Page::Weapons
                && keys.just_pressed(KeyCode::KeyX)
                && let Some((.., Act::Hold(which))) = menu.buttons.get(menu.focus)
            {
                own(&mut heroes, |intent| intent.toss = Some(*which));
            }
        }
    }
    moved.clear();

    match chosen {
        None | Some(Act::Look) => {}
        Some(Act::Go(page)) => {
            menu.go(Some(page));
            // Straight to the list in the bag.
            menu.focus = if matches!(page, Page::Weapons | Page::Seeds) { 2 } else { 0 };
        }
        Some(Act::Close) => menu.go(None),
        Some(Act::Quit) => drop(exit.write(AppExit::Success)),
        Some(Act::Hold(which)) => {
            own(&mut heroes, |intent| intent.hold = Some(which));
            menu.focus = 2;
        }
        Some(Act::Plant(seed)) => own(&mut heroes, |intent| intent.plant = Some(seed)),
        Some(Act::Mouse) => settings.mouse = ((settings.mouse * 10.0 + step).round() / 10.0).clamp(0.2, 3.0),
        Some(Act::Flip) => settings.flip ^= true,
        Some(Act::Shake) => settings.shake ^= true,
        Some(Act::Shadows) => settings.shadows ^= true,
        Some(Act::Smooth) => settings.smooth ^= true,
        Some(Act::Fullscreen) => settings.fullscreen ^= true,
        Some(Act::Bind(what)) => menu.listens = Some(what),
        Some(Act::ResetKeys) => settings.reset_keys(),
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
fn own(heroes: &mut Query<(&Player, &mut Intent)>, wish: impl FnOnce(&mut Intent)) {
    if let Some((_, mut intent)) = heroes.iter_mut().find(|(player, _)| **player == Player(0)) {
        wish(&mut intent);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut menu: ResMut<Menu>,
    settings: Res<Settings>,
    labels: Res<Labels>,
    place: Res<Place>,
    heroes: Query<(&Player, &Arms, &Body)>,
    projection: Single<&Projection, With<Camera3d>>,
    mut hung_: Single<(Entity, &mut Hung, &mut Transform)>,
    mut carved: ResMut<Carved>,
    mut meshes: ResMut<Assets<Mesh>>,
    chips: Res<Chips>,
    ink: Res<HudInk>,
) {
    let (root, hung_, drawn) = &mut *hung_;
    let Some((_, arms, body)) = heroes.iter().find(|(player, ..)| **player == Player(0)) else { return };
    let seen = Seen { arms, at_root: body.at.distance(place.0.rest) < REST_REACH, settings: &settings, labels: &labels };
    if let Some(page) = menu.page {
        let mut new = sheet(&menu, page, &seen);
        // A weapon may have left the bag.
        if menu.focus >= new.buttons.len() {
            menu.focus = new.buttons.len() - 1;
            new = sheet(&menu, page, &seen);
        }
        if hung_.sheet.as_ref() != Some(&new) {
            hang(&mut commands, *root, &new, &mut carved, &mut meshes, &chips, &ink);
            menu.buttons.clone_from(&new.buttons);
            hung_.sheet = Some(new);
        }
    } else if hung_.sheet.is_some() && hung_.shown < 0.01 {
        commands.entity(*root).despawn_related::<Children>();
        hung_.sheet = None;
    }
    // It drops into the view, and goes back up.
    let wanted = menu.is_open() as i32 as f32;
    hung_.shown += (wanted - hung_.shown) * (1.0 - (-16.0 * time.delta_secs().min(0.05)).exp());
    **drawn = hung(view_of(&projection), Vec2::new(0.0, (1.0 - hung_.shown) * 330.0), WIDE + 20.0);
}

/// Alone, the world can wait. It still moves for the tick that grants a wish.
fn wait(menu: Res<Menu>, heroes: Query<&Intent, With<Player>>, mut time: ResMut<Time<Virtual>>) {
    let asked = heroes.iter().any(|intent| intent.plant.is_some() || intent.hold.is_some() || intent.toss.is_some());
    let waits = menu.is_open() && !asked;
    if waits != time.is_paused() {
        if waits { time.pause() } else { time.unpause() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_fits_on_the_board() {
        let mut arms = Arms::hero();
        Seed::ALL.into_iter().for_each(|seed| arms.found.toggle(seed));
        let mut luck = sylva_sim::loot::Luck::new(5);
        arms.bag = (0..BAG).map(|_| luck.find(0.5)).collect();
        for page in [Page::Weapons, Page::Seeds, Page::Pause, Page::Settings, Page::Keys] {
            for focus in 0..18 {
                let menu = Menu { page: Some(page), focus, ..default() };
                let sheet = sheet(&menu, page, &Seen { arms: &arms, at_root: false, settings: &Settings::default(), labels: &Labels::default() });
                for (at, what) in &sheet.things {
                    let (from, to) = match what {
                        What::Text(text, size, _) => (at.x, at.x + letters::width(text) as f32 * size),
                        What::Slab(size, _) => (at.x - size.x / 2.0, at.x + size.x / 2.0),
                        _ => continue,
                    };
                    assert!(from >= -WIDE / 2.0 + 10.0 && to <= WIDE / 2.0 - 10.0 && at.y.abs() < TALL / 2.0 - 8.0, "{page:?}: {what:?} at {at}");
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
            .add_systems(Update, steer);
        app.world_mut().spawn((Camera3d::default(), Projection::default()));
        let hero = app.world_mut().spawn((Player(0), Intent::default())).id();
        let mut arms = Arms::hero();
        arms.bag.insert(0, Gear { power: 15, ..Gear::worn(Weapon::Staff) });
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
                let sheet = sheet(&menu, page, &Seen { arms: &arms, at_root: false, settings: &settings, labels: &labels });
                menu.buttons = sheet.buttons;
            }
            let menu = world.resource::<Menu>();
            let state = (menu.page, menu.focus, menu.is_open() || menu.just_closed);
            let wishes = world.get::<Intent>(hero).unwrap();
            (state.0, state.1, state.2, wishes.hold, wishes.toss, settings.key(Do::Reach))
        };
        assert_eq!((press(KeyCode::KeyI).0, press(KeyCode::ArrowDown).1), (Some(Page::Weapons), 3));
        assert_eq!(press(KeyCode::Enter).3, Some(0));
        assert_eq!(press(KeyCode::ArrowDown).1, 3);
        assert_eq!(press(KeyCode::KeyX).4, Some(0));
        let shut = press(KeyCode::KeyI);
        assert!(shut.0.is_none() && shut.2, "the key that closes it does nothing else");
        assert_eq!(press(KeyCode::Escape).0, Some(Page::Pause));
        press(KeyCode::ArrowDown);
        press(KeyCode::ArrowDown);
        assert_eq!(press(KeyCode::Enter).0, Some(Page::Settings));
        press(KeyCode::ArrowUp);
        for _ in 0..12 {
            press(KeyCode::ArrowDown);
        }
        assert_eq!(press(KeyCode::Enter).0, Some(Page::Keys));
        assert_eq!(press(KeyCode::Escape).0, Some(Page::Settings));
        assert_eq!(press(KeyCode::Escape).0, Some(Page::Pause));
        assert!(press(KeyCode::Escape).0.is_none());
    }
}
