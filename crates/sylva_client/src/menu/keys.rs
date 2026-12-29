//! What key does what. The key that is waited for is heard in `steer`.

use super::{UNSAID, Act, Board, Frame, Hands, Menu, Page, Seen, action, button, frame, row};
use crate::board::{BETWEEN, CAPS, GROUP, ROW, Sheet, TITLE, head};
use crate::settings::Do;
use bevy::prelude::*;

pub(super) const BOARD: Board = Board {
    wide: WIDE,
    lay,
    escape: |menu, _| menu.go(Some(Page::Settings)),
    act,
    ..UNSAID
};

const WIDE: f32 = 440.0;

fn lay(out: &mut Sheet<Act>, menu: &Menu, seen: &Seen) {
    let Frame { width, high, left, right, inner, .. } = frame(out, WIDE, 238.0 - GROUP - CAPS);
    let top = out.header(width, high, "Keys");
    // The keys come first among the buttons, then the header from left to right.
    let column = (inner - BETWEEN) / 2.0;
    let back = right - 50.0 - BETWEEN;
    button(out, Vec2::new(back - 41.0, head(high)), Vec2::new(82.0, TITLE), "Start over", Act::ResetKeys);
    action(out, right, high, 50.0, "Back", Act::Go(Page::Settings));
    for (i, (what, label, _)) in Do::ALL.into_iter().enumerate() {
        let (x, y) = (left + (i / 9) as f32 * (column + BETWEEN), top - ROW / 2.0 - (i % 9) as f32 * ROW);
        let key = if menu.listens == Some(what) { "Press a key".into() } else { seen.labels.of(seen.settings.key(what)) };
        row(out, x, column, y, label, &key, Act::Bind(what));
    }
}

fn act(act: Act, _: f32, menu: &mut Menu, hands: &mut Hands) {
    match act {
        Act::Bind(what) => menu.listens = Some(what),
        Act::ResetKeys => hands.settings.reset_keys(),
        _ => {}
    }
}
