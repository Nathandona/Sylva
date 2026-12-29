//! The line to a friend's world was lost, and is being tried again.

use super::{UNSAID, Act, Board, Frame, Hands, Menu, Seen, button, frame};
use crate::board::{BUTTON, CAPS, GROUP, HEADER, MARGIN, Sheet};
use crate::coop::Ask;
use bevy::prelude::*;
use sylva_worldgen::Mat;

pub(super) const BOARD: Board = Board {
    wide: WIDE,
    lay,
    // Nothing but giving up leaves this one.
    escape: |_, chosen| *chosen = Some(Act::GoHome),
    act,
    ..UNSAID
};

const WIDE: f32 = 240.0;

fn lay(out: &mut Sheet<Act>, _: &Menu, _: &Seen) {
    let Frame { width, high, low, inner, .. } = frame(out, WIDE, HEADER + CAPS + GROUP + BUTTON + MARGIN);
    let top = out.header(width, high, "Connection lost");
    out.centred(0.0, top - CAPS, 1.0, Mat::SilkDim, "Trying again.");
    button(out, Vec2::new(0.0, low + BUTTON / 2.0), Vec2::new(inner, BUTTON), "Cancel", Act::GoHome);
}

fn act(act: Act, _: f32, menu: &mut Menu, hands: &mut Hands) {
    if act == Act::GoHome {
        if let Some(session) = &mut hands.session {
            session.ask = Some(Ask::GoHome);
        }
        menu.go(None);
    }
}
