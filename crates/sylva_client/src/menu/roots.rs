//! The boards of the Roots: the way down at the First Tree, the gift to take after a room, and
//! what a run was once it is over.

use super::{UNSAID, Act, Board, Frame, Hands, Menu, Page, Seen, action, button, frame};
use crate::board::head;
use crate::settings::Do;
use sylva_sim::roots::Ask as Below;
use crate::{
    board::{BETWEEN, BUTTON, CAPS, GAP, GROUP, HEADER, LINE, MARGIN, PLAIN, Sheet, What},
    letters,
    roots::{Last, words},
    titles::Face,
};
use bevy::prelude::*;
use sylva_sim::{
    Body, Place, Player,
    fight::Vitals,
    region::Regions,
    roots::{Boon, CHOOSE, Delve, Delver, MOUTH_REACH, Row, Stage, mouth_of, open},
};
use sylva_worldgen::{Mat, noise::hash};

/// Numbers are chosen or drawn below this.
const NUMBERS: u32 = 1_000_000;
/// A card of a gift.
const CARD: Vec2 = Vec2::new(128.0, 84.0);
/// Lines of the gifts already taken that are shown under the three.
const TAKEN_LINES: usize = 2;
/// The columns of the end of a run: how wide the name is, and each count after it.
const NAME: f32 = 96.0;
const COUNT: f32 = 52.0;
const HEADS: [&str; 5] = ["Felled", "Damage", "Helped", "Fell", "Found"];

pub const ENTER: Vec2 = Vec2::new(240.0, HEADER + Face::Title.caps() + 2.0 * GROUP + BUTTON + GROUP + CAPS + BETWEEN + CAPS + GROUP + BUTTON + MARGIN);
pub const GIFTS_WIDE: f32 = 3.0 * CARD.x + 2.0 * GAP + 2.0 * MARGIN;
pub const END_WIDE: f32 = NAME + 5.0 * COUNT + 2.0 * MARGIN;

pub(super) const WAY: Board = Board {
    wide: ENTER.x,
    lay: |out, menu, seen| way(out, &told(menu, seen)),
    closes: &[Do::Reach],
    keys: type_number,
    act,
    ..UNSAID
};

pub(super) const GIFTS: Board = Board {
    wide: GIFTS_WIDE,
    lay: |out, menu, seen| offered(out, menu, &told(menu, seen)),
    keys: digits,
    act,
    ..UNSAID
};

pub(super) const END: Board = Board {
    wide: END_WIDE,
    lay: |out, menu, seen| over(out, &told(menu, seen)),
    closes: &[Do::Reach],
    act,
    ..UNSAID
};

/// What the boards know of the runs and of who reads them.
#[derive(Clone, Default)]
pub struct Here {
    /// The number of the run that would be started.
    pub number: u32,
    pub best: u32,
    pub world: u32,
    /// A run is being played that one may follow.
    pub running: Option<u32>,
    pub offer: Option<[Boon; 3]>,
    /// Seconds left to choose.
    pub left: f32,
    pub may_leave: bool,
    pub taken: Vec<(Boon, u8)>,
    pub last: Option<Ending>,
}

/// The end of a run, with the names of those who were in it.
#[derive(Clone)]
pub struct Ending {
    pub number: u32,
    pub depth: u32,
    pub seconds: f32,
    pub lost: bool,
    pub rows: Vec<(String, Row)>,
}

fn taken_line(taken: &[(Boon, u8)]) -> String {
    let each: Vec<String> = taken.iter().map(|(boon, many)| if *many > 1 { format!("{} x{many}", words::boon(*boon)[0]) } else { words::boon(*boon)[0].into() }).collect();
    each.join(", ")
}

fn taken_lines(here: &Here) -> Vec<String> {
    if here.taken.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<String> = letters::wrap(&format!("Yours: {}", taken_line(&here.taken)), (GIFTS_WIDE - 2.0 * MARGIN) as i32);
    if lines.len() > TAKEN_LINES {
        lines.truncate(TAKEN_LINES);
        // The rest is many: say how many, not which.
        lines[TAKEN_LINES - 1] = format!("and more, {} gifts in all", here.taken.iter().map(|(_, many)| *many as u32).sum::<u32>());
    }
    lines
}

/// How high the board of the gifts is.
pub fn gifts_high(here: &Here) -> f32 {
    let taken = taken_lines(here).len();
    let taken = if taken == 0 { 0.0 } else { GROUP + CAPS + (taken - 1) as f32 * LINE };
    let leave = if here.may_leave { GROUP + BUTTON } else { 0.0 };
    HEADER + CARD.y + taken + leave + MARGIN
}

pub fn end_high(here: &Here) -> f32 {
    let rows = here.last.as_ref().map_or(1, |last| last.rows.len().max(1)) as f32;
    HEADER + Face::Title.caps() + GROUP + CAPS + GROUP + CAPS + rows * (BETWEEN + CAPS) + MARGIN
}

/// The way down, for what is known of the runs.
fn way(out: &mut Sheet<Act>, here: &Here) {
    let Frame { width, high, right, .. } = frame(out, ENTER.x, ENTER.y);
    let top = out.header(width, high, "The Roots");
    action(out, right, high, 50.0, "Close", Act::Close);
    let inner = ENTER.x - 2.0 * MARGIN;
    let mut y = top - Face::Title.caps();
    let number = here.running.unwrap_or(here.number).to_string();
    out.carve((-(Face::Title.width(&number) as f32) / 2.0).round(), y, Face::Title, Mat::Gold, number);
    y -= GROUP + BUTTON / 2.0;
    match here.running {
        Some(_) => out.centred(0.0, y - 2.0, 1.0, Mat::Silk, "A run is under way."),
        None => button(out, Vec2::new(0.0, y), Vec2::new(inner, BUTTON), "Another number, or type one", Act::Draw),
    }
    y -= BUTTON / 2.0 + GROUP + CAPS;
    let deep = |depth: u32| if depth == 0 { "not yet".into() } else { format!("room {depth}") };
    out.centred(0.0, y, 1.0, Mat::Silk, format!("Your deepest: {}", deep(here.best)));
    y -= BETWEEN + CAPS;
    out.centred(0.0, y, 1.0, Mat::SilkDim, format!("Deepest in this world: {}", deep(here.world)));
    let row = MARGIN + BUTTON / 2.0 - ENTER.y / 2.0;
    let (label, act) = if here.running.is_some() { ("Follow them at the next room", Act::Follow) } else { ("Go down", Act::Down) };
    button(out, Vec2::new(0.0, row), Vec2::new(inner, BUTTON), label, act);
}

/// The three gifts.
fn offered(out: &mut Sheet<Act>, menu: &Menu, here: &Here) {
    let Frame { width, high, right, .. } = frame(out, GIFTS_WIDE, gifts_high(here));
    let top = out.header(width, high, "Choose a gift");
    // The time left, where the other boards have their way out: this one has none.
    // Alone nobody waits, and there is none.
    if here.left > 0.0 {
        let left = format!("{:.0} s", here.left.ceil());
        out.text(right - letters::width(&left) as f32, head(high) - CAPS / 2.0, 1.0, Mat::Gold, left);
    }
    let left = MARGIN - GIFTS_WIDE / 2.0;
    let y = top - CARD.y / 2.0;
    if let Some(offer) = here.offer {
        for (i, boon) in offer.into_iter().enumerate() {
            let at = Vec2::new(left + CARD.x / 2.0 + i as f32 * (CARD.x + GAP), y);
            out.add(at.x, at.y, 6.3, What::Cell(CARD, if menu.focus == i + 1 { Mat::LacquerMarked } else { Mat::LacquerLit }, PLAIN));
            out.buttons.push((at, CARD, Act::Gift(i as u8)));
            let [name, says] = words::boon(boon);
            out.centred(at.x, top - 8.0 - CAPS, 1.0, Mat::Gold, name);
            let mut line = top - 8.0 - CAPS - GROUP - CAPS;
            for part in letters::wrap(says, (CARD.x - 2.0 * BETWEEN) as i32) {
                out.centred(at.x, line, 1.0, Mat::Silk, part);
                line -= LINE;
            }
            if let Some((_, many)) = here.taken.iter().find(|(other, _)| *other == boon) {
                out.centred(at.x, top - CARD.y + 7.0, 1.0, Mat::SilkDim, format!("Yours {many} already"));
            }
        }
    }
    let mut y = top - CARD.y - GROUP - CAPS;
    for line in taken_lines(here) {
        out.text(left, y, 1.0, Mat::SilkDim, line);
        y -= LINE;
    }
    if here.may_leave {
        let row = MARGIN + BUTTON / 2.0 - gifts_high(here) / 2.0;
        button(out, Vec2::new(0.0, row), Vec2::new(GIFTS_WIDE - 2.0 * MARGIN, BUTTON), "Go home with what you found", Act::Surface);
    }
}

/// What a run was.
fn over(out: &mut Sheet<Act>, here: &Here) {
    let Frame { width, high, right, .. } = frame(out, END_WIDE, end_high(here));
    let top = out.header(width, high, "The run is over");
    action(out, right, high, 50.0, "Close", Act::Close);
    let Some(last) = &here.last else { return };
    let (left, right) = (MARGIN - END_WIDE / 2.0, END_WIDE / 2.0 - MARGIN);
    let mut y = top - Face::Title.caps();
    out.carve(left, y, Face::Title, Mat::Gold, format!("Room {}", last.depth));
    let told = format!("{}   number {}", words::time(last.seconds), last.number);
    out.text(right - letters::width(&told) as f32, y, 1.0, Mat::Silk, told);
    y -= GROUP + CAPS;
    out.text(left, y, 1.0, Mat::SilkDim, if last.lost { "All fell. The gifts are gone, what was found is kept." } else { "Home, with what was found." });
    y -= GROUP + CAPS;
    let column = |i: usize| left + NAME + i as f32 * COUNT + COUNT;
    for (i, head) in HEADS.into_iter().enumerate() {
        out.text(column(i) - letters::width(head) as f32, y, 1.0, Mat::SilkDim, head);
    }
    for (name, row) in &last.rows {
        y -= BETWEEN + CAPS;
        out.text(left, y, 1.0, Mat::Silk, name.clone());
        let counts = [row.kills as u32, row.dealt, row.helped as u32, row.falls as u32, row.found as u32];
        for (i, count) in counts.into_iter().enumerate() {
            let count = count.to_string();
            out.text(column(i) - letters::width(&count) as f32, y, 1.0, Mat::Silk, count);
        }
    }
}

/// What the boards are told, of the game as it is.
fn told(menu: &Menu, seen: &Seen) -> Here {
    here(seen.me, menu.number, seen.delve, seen.regions, seen.last, seen.delvers)
}

/// What the boards are told, read from the game.
#[allow(clippy::type_complexity)]
pub fn here(
    me: Player,
    number: u32,
    delve: &Delve,
    regions: &Regions,
    last: &Last,
    heroes: &[(Player, Option<String>, u32, Option<&Delver>)],
) -> Here {
    let mine = heroes.iter().find(|(player, ..)| *player == me);
    let delver = mine.and_then(|(.., delver)| *delver);
    let run = delve.run.as_ref();
    let name = |seat: u8| {
        let hero = heroes.iter().find(|(player, ..)| player.0 == seat);
        match hero {
            Some((player, ..)) if *player == me => "You".into(),
            Some((_, Some(name), ..)) => name.clone(),
            _ => "A friend".into(),
        }
    };
    Here {
        number,
        best: mine.map_or(0, |(_, _, deepest, _)| *deepest),
        world: regions.deepest,
        running: run.filter(|run| !run.heroes.contains(&me.0)).map(|run| run.number),
        offer: delver.and_then(|delver| delver.offer),
        left: match run.map(|run| run.stage) {
            Some(Stage::Choose(left)) if heroes.len() > 1 => left,
            _ if heroes.len() > 1 => CHOOSE,
            _ => 0.0,
        },
        may_leave: run.is_some_and(|run| run.may_leave()),
        taken: delver.map_or_else(Vec::new, |delver| delver.taken().collect()),
        last: last.0.map(|ended| Ending {
            number: ended.number,
            depth: ended.depth,
            seconds: ended.seconds,
            lost: ended.lost,
            rows: ended.rows.iter().flatten().map(|row| (name(row.seat), *row)).collect(),
        }),
    }
}

/// A number nobody chose.
pub fn drawn(last: u32, salt: f32) -> u32 {
    1 + (hash(last as i32, (salt * 1000.0) as i32, 877) * (NUMBERS - 1) as f32) as u32
}

/// Typing a number on the board of the way down.
pub fn typed(number: u32, key: KeyCode) -> Option<u32> {
    const DIGITS: [[KeyCode; 2]; 10] = [
        [KeyCode::Digit0, KeyCode::Numpad0], [KeyCode::Digit1, KeyCode::Numpad1], [KeyCode::Digit2, KeyCode::Numpad2], [KeyCode::Digit3, KeyCode::Numpad3], [KeyCode::Digit4, KeyCode::Numpad4],
        [KeyCode::Digit5, KeyCode::Numpad5], [KeyCode::Digit6, KeyCode::Numpad6], [KeyCode::Digit7, KeyCode::Numpad7], [KeyCode::Digit8, KeyCode::Numpad8], [KeyCode::Digit9, KeyCode::Numpad9],
    ];
    if key == KeyCode::Backspace {
        return Some(number / 10);
    }
    let digit = DIGITS.iter().position(|keys| keys.contains(&key))? as u32;
    let more = number * 10 + digit;
    Some(if more < NUMBERS { more } else { digit })
}

/// Reaching at the mouth opens the way down, a gift to choose opens its board, and the end of a
/// run shows what it was.
#[allow(clippy::too_many_arguments)]
pub fn call(
    me: Res<crate::Me>,
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<crate::settings::Settings>,
    (place, regions, delve): (Res<Place>, Res<Regions>, Res<Delve>),
    heroes: Query<(&Player, &Body, &Vitals, Option<&Delver>)>,
    mut menu: ResMut<Menu>,
    mut last: ResMut<Last>,
    mut read: Local<bool>,
) {
    let Some((_, body, vitals, delver)) = heroes.iter().find(|(player, ..)| **player == me.0) else { return };
    let offered = delver.is_some_and(|delver| delver.offer.is_some());
    // The end of a run has been read once its board is left.
    if menu.page == Some(Page::Depths) {
        *read = true;
    } else if std::mem::take(&mut *read) {
        last.0 = None;
    }
    match menu.page {
        Some(Page::Gifts) if !offered => menu.go(None),
        Some(Page::Roots) if delver.is_some() => menu.go(None),
        None if offered => {
            menu.go(Some(Page::Gifts));
            menu.focus = 0;
        }
        None if last.0.is_some() && !*read => menu.go(Some(Page::Depths)),
        None if delver.is_none() && !vitals.is_down() && settings.just_pressed(&keys, crate::settings::Do::Reach) => {
            let near = body.at.distance(mouth_of(&place.0.terrain)) < MOUTH_REACH;
            if near && (open(&place, &regions) || delve.run.is_some()) {
                menu.go(Some(Page::Roots));
                if menu.number == 0 {
                    menu.number = drawn(1, time.elapsed_secs());
                }
                // The button that goes down.
                menu.focus = if delve.run.is_some() { 1 } else { 2 };
            }
        }
        _ => {}
    }
}

fn type_number(menu: &mut Menu, hands: &Hands, _: &mut Option<Act>) {
    for key in hands.keys.get_just_pressed() {
        menu.number = typed(menu.number, *key).unwrap_or(menu.number);
    }
}

/// The three gifts also go by the keys 1, 2 and 3.
fn digits(_: &mut Menu, hands: &Hands, chosen: &mut Option<Act>) {
    let digits = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3];
    *chosen = chosen.or(digits.iter().position(|key| hands.keys.just_pressed(*key)).map(|which| Act::Gift(which as u8)));
}

fn act(act: Act, _: f32, menu: &mut Menu, hands: &mut Hands) {
    match act {
        Act::Draw => menu.number = drawn(menu.number, menu.number as f32 * 0.37),
        Act::Down => {
            let number = menu.number.max(1);
            hands.wish(|intent, _| intent.roots = Some(Below::Enter(number)));
            menu.go(None);
        }
        Act::Follow => {
            hands.wish(|intent, _| intent.roots = Some(Below::Join));
            menu.go(None);
        }
        Act::Gift(which) => hands.wish(|intent, _| intent.roots = Some(Below::Pick(which))),
        Act::Surface => {
            hands.wish(|intent, _| intent.roots = Some(Below::Leave));
            menu.go(None);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;
    use crate::board::assert_spaced;

    #[test]
    fn the_boards_of_the_roots_fit_whatever_they_tell() {
        use crate::roots::words;
        use sylva_sim::roots::{Boon, Row};
        let taken: Vec<(Boon, u8)> = Boon::ALL.into_iter().map(|boon| (boon, 9)).collect();
        let row = Row { seat: 0, kills: 9999, dealt: 999_999, helped: 99, falls: 99, found: 99 };
        let last = Ending { number: 999_999, depth: 99, seconds: 5999.0, lost: true, rows: vec![("A very long name".into(), row); 4] };
        let mut here: Vec<Here> = vec![
            Here::default(),
            Here { number: 999_999, best: 99, world: 99, running: Some(999_999), last: Some(last), ..default() },
        ];
        // Every gift on a card, with much or nothing taken before.
        for (i, three) in Boon::ALL.windows(3).enumerate() {
            let offer = Some([three[0], three[1], three[2]]);
            here.push(Here { offer, left: 30.0, may_leave: i % 2 == 0, taken: if i % 3 == 0 { Vec::new() } else { taken.clone() }, ..default() });
        }
        for boon in Boon::ALL {
            assert!(!words::boon(boon)[0].is_empty());
        }
        for (i, here) in here.into_iter().enumerate() {
            for page in [Page::Roots, Page::Gifts, Page::Depths] {
                let menu = Menu { page: Some(page), focus: i % 4, ..default() };
                let mut sheet = Sheet::default();
                match page {
                    Page::Roots => way(&mut sheet, &here),
                    Page::Gifts => offered(&mut sheet, &menu, &here),
                    _ => over(&mut sheet, &here),
                }
                assert_spaced(&sheet, &format!("roots {page:?} {i}"));
            }
        }
    }
}
