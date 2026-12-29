//! The pause.

use super::{UNSAID, Act, Board, Frame, Hands, Menu, Page, Seen, button, frame};
use crate::board::{BETWEEN, BUTTON, CAPS, GAP, GROUP, Sheet};
use bevy::prelude::*;

pub(super) const BOARD: Board = Board {
    wide: WIDE,
    lay,
    act,
    ..UNSAID
};

const WIDE: f32 = 224.0;

fn lay(out: &mut Sheet<Act>, menu: &Menu, _: &Seen) {
    let door = &menu.door;
    let mut high = 180.0 + 2.0 * (BUTTON + GAP) - GROUP - CAPS;
    if !door.guest {
        high += BUTTON + GAP;
    }
    let Frame { width, high, left, right, inner, .. } = frame(out, WIDE, high);
    let top = out.header(width, high, "Paused");
    let pitch = BUTTON + GAP;
    let mut ways = vec![("Continue", Act::Close), ("Bag", Act::Go(Page::Bag)), ("Map", Act::Go(Page::Map)), ("Skills", Act::Go(Page::Skills)), ("Feats", Act::Go(Page::Feats)), ("Settings", Act::Go(Page::Settings))];
    if !door.guest {
        ways.insert(5, ("Invite friends", Act::Go(Page::Invite)));
    }
    let count = ways.len() as f32;
    for (i, (label, act)) in ways.into_iter().enumerate() {
        button(out, Vec2::new(0.0, top - BUTTON / 2.0 - i as f32 * pitch), Vec2::new(inner, BUTTON), label, act);
    }
    // The two ways out, a group apart, as wide together as the others.
    let row = top - count * pitch + GAP - GROUP - BUTTON / 2.0;
    let half = (inner - BETWEEN) / 2.0;
    for (x, label, act) in [(left + half / 2.0, "Leave to title", Act::Leave), (right - half / 2.0, "Quit the game", Act::Quit)] {
        button(out, Vec2::new(x, row), Vec2::new(half, BUTTON), label, act);
    }
}

fn act(act: Act, _: f32, menu: &mut Menu, hands: &mut Hands) {
    match act {
        Act::Leave => {
            menu.go(None);
            menu.leave = true;
        }
        Act::Quit => drop(hands.exit.write(AppExit::Success)),
        _ => {}
    }
}
