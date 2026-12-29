//! The world is open to friends: how to reach it, and who is there.

use super::{UNSAID, Act, Board, Door, Frame, Hands, Menu, Page, Seen, action, button, frame};
use crate::board::{BETWEEN, BUTTON, CAPS, GROUP, HEADER, MARGIN, Sheet};
use crate::clipboard;
use crate::coop::Ask;
use bevy::prelude::*;
use sylva_worldgen::Mat;

pub(super) const BOARD: Board = Board {
    wide: WIDE,
    lay,
    enter,
    escape: |menu, _| menu.go(Some(Page::Pause)),
    act,
    ..UNSAID
};

const WIDE: f32 = 300.0;

fn lay(out: &mut Sheet<Act>, menu: &Menu, _: &Seen) {
    let door = &menu.door;
    let Frame { width, high, right, inner, .. } = frame(out, WIDE, invite_high(door));
    let top = out.header(width, high, "Invite friends");
    action(out, right, high, 50.0, "Back", Act::Go(Page::Pause));
    if !door.open {
        out.centred(0.0, top - CAPS, 1.0, Mat::SilkDim, if door.failed { "The world could not be opened." } else { "Opening" });
        return;
    }
    let mut y = top;
    // The code, or without one the address at home, large enough to be read out.
    if let Some((big, scale)) = shown(door) {
        if door.code.is_none() {
            out.centred(0.0, y - CAPS, 1.0, Mat::SilkDim, "Same network");
            y -= CAPS + GROUP;
        }
        y -= scale * CAPS;
        out.centred(0.0, y, scale, Mat::Gold, big);
        y -= GROUP + BUTTON / 2.0;
        button(out, Vec2::new(0.0, y), Vec2::new(80.0, BUTTON), "Copy", Act::Copy);
        y -= BUTTON / 2.0 + GROUP;
    } else {
        out.centred(0.0, y - CAPS, 1.0, Mat::SilkDim, "No home network found.");
        y -= CAPS + GROUP;
    }
    if let (Some(_), Some(address)) = (&door.code, &door.address) {
        y -= CAPS;
        out.centred(0.0, y, 1.0, Mat::SilkDim, format!("Same network: {address}"));
        y -= GROUP;
    }
    // Who is there, one under the other.
    if !door.friends.is_empty() {
        for name in &door.friends {
            y -= CAPS;
            out.centred(0.0, y, 1.0, Mat::Silk, name.clone());
            y -= BETWEEN;
        }
        y += BETWEEN - GROUP;
    }
    button(out, Vec2::new(0.0, y - BUTTON / 2.0), Vec2::new(inner, BUTTON), "Close to friends", Act::CloseWorld);
}

/// What a friend is given: the code, or else the address at home, and how large it is written.
fn shown(door: &Door) -> Option<(String, f32)> {
    door.code.clone().map(|code| (code, 3.0)).or_else(|| door.address.clone().map(|address| (address, 2.0)))
}

/// The same steps as the board that invites goes down by.
fn invite_high(door: &Door) -> f32 {
    if !door.open {
        return HEADER + CAPS + MARGIN;
    }
    let big = match shown(door) {
        Some((_, scale)) => scale * CAPS + GROUP + BUTTON + GROUP + if door.code.is_none() { CAPS + GROUP } else { 0.0 },
        None => CAPS + GROUP,
    };
    let at_home = if door.code.is_some() && door.address.is_some() { CAPS + GROUP } else { 0.0 };
    let friends = match door.friends.len() {
        0 => 0.0,
        there => there as f32 * (CAPS + BETWEEN) - BETWEEN + GROUP,
    };
    HEADER + big + at_home + friends + BUTTON + MARGIN
}

/// Coming here opens the world.
fn enter(_: &mut Menu, _: Option<Page>, hands: &mut Hands) {
    if let Some(session) = &mut hands.session {
        session.ask = Some(Ask::Invite);
    }
}

fn act(act: Act, _: f32, menu: &mut Menu, hands: &mut Hands) {
    match act {
        // Only a real window has a clipboard.
        Act::Copy => {
            if hands.windows.single().is_ok()
                && let Some((text, _)) = shown(&menu.door)
            {
                clipboard::set(&text);
            }
        }
        Act::CloseWorld => {
            if let Some(session) = &mut hands.session {
                session.ask = Some(Ask::Shut);
            }
            menu.go(Some(Page::Pause));
        }
        _ => {}
    }
}
