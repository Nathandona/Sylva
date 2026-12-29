//! The settings.

use super::{UNSAID, Act, Board, Frame, Hands, Menu, Page, Seen, action, button, frame, row};
use crate::board::{BETWEEN, BUTTON, ROW, Sheet};
use crate::tips;
use bevy::prelude::*;

pub(super) const BOARD: Board = Board {
    wide: WIDE,
    lay,
    escape: |menu, _| menu.go(Some(Page::Pause)),
    act,
    ..UNSAID
};

const WIDE: f32 = 360.0;

fn lay(out: &mut Sheet<Act>, _: &Menu, seen: &Seen) {
    let Frame { width, high, left, right, low, inner } = frame(out, WIDE, 247.0);
    let set = seen.settings;
    let top = out.header(width, high, "Settings");
    action(out, right, high, 50.0, "Back", Act::Go(Page::Pause));
    let word = |on: bool| if on { "Yes" } else { "No" }.to_string();
    let rows = [
        ("Mouse speed", format!("< {:.0}% >", set.mouse * 100.0), Act::Mouse),
        ("Invert the camera", word(set.flip), Act::Flip),
        ("Shake the camera on hits", word(set.shake), Act::Shake),
        ("Shadows (slower)", word(set.shadows), Act::Shadows),
        ("Smooth edges (slower)", word(set.smooth), Act::Smooth),
        ("Full screen", word(set.fullscreen), Act::Fullscreen),
        ("Animate the menus", word(set.lively), Act::Lively),
        ("Small map in the corner", word(set.map_corner), Act::Round),
        ("Tips", word(set.taught < tips::COUNT || set.moments != tips::ALL_MOMENTS || set.goals), Act::Tips),
    ];
    for (i, (label, value, act)) in rows.into_iter().enumerate() {
        row(out, left, inner, top - ROW / 2.0 - i as f32 * ROW, label, &value, act);
    }
    let half = (inner - BETWEEN) / 2.0;
    button(out, Vec2::new(left + half / 2.0, low + BUTTON / 2.0), Vec2::new(half, BUTTON), "Sound", Act::Go(Page::Sound));
    button(out, Vec2::new(right - half / 2.0, low + BUTTON / 2.0), Vec2::new(half, BUTTON), "Change the keys", Act::Go(Page::Keys));
}

/// `step` says which way a value goes.
fn act(act: Act, step: f32, _: &mut Menu, hands: &mut Hands) {
    let settings = &mut hands.settings;
    match act {
        Act::Mouse => settings.mouse = ((settings.mouse * 10.0 + step).round() / 10.0).clamp(0.2, 3.0),
        Act::Flip => settings.flip ^= true,
        Act::Shake => settings.shake ^= true,
        Act::Shadows => settings.shadows ^= true,
        Act::Smooth => settings.smooth ^= true,
        Act::Fullscreen => settings.fullscreen ^= true,
        Act::Lively => settings.lively ^= true,
        Act::Round => settings.map_corner ^= true,
        Act::Tips => {
            let teaching = settings.taught < tips::COUNT || settings.moments != tips::ALL_MOMENTS || settings.goals;
            (settings.taught, settings.moments) = if teaching { (tips::COUNT, tips::ALL_MOMENTS) } else { (0, 0) };
            settings.goals = !teaching;
        }
        _ => {}
    }
}
