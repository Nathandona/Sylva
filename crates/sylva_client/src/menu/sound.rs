//! How loud everything is.

use super::{UNSAID, Act, Board, Frame, Hands, Menu, Page, Seen, action, frame, row};
use crate::board::{ROW, Sheet};

pub(super) const BOARD: Board = Board {
    wide: WIDE,
    lay,
    escape: |menu, _| menu.go(Some(Page::Settings)),
    act,
    ..UNSAID
};

const WIDE: f32 = 360.0;

fn lay(out: &mut Sheet<Act>, _: &Menu, seen: &Seen) {
    let Frame { width, high, left, right, inner, .. } = frame(out, WIDE, 111.0);
    let set = seen.settings;
    let top = out.header(width, high, "Sound");
    action(out, right, high, 50.0, "Back", Act::Go(Page::Settings));
    let rows = [("Everything", set.volume_all), ("Effects", set.volume_effects), ("Music", set.volume_music)];
    for (i, (label, volume)) in rows.into_iter().enumerate() {
        row(out, left, inner, top - ROW / 2.0 - i as f32 * ROW, label, &format!("< {:.0}% >", volume * 100.0), Act::Volume(i as u8));
    }
}

fn act(act: Act, step: f32, _: &mut Menu, hands: &mut Hands) {
    if let Act::Volume(which) = act {
        let settings = &mut hands.settings;
        let volume = match which {
            0 => &mut settings.volume_all,
            1 => &mut settings.volume_effects,
            _ => &mut settings.volume_music,
        };
        *volume = ((*volume * 10.0 + step).round() / 10.0).clamp(0.0, 1.0);
    }
}
