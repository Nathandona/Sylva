//! The system's clipboard, for the code of a world. Kept open: on Linux, what was copied is served
//! by whoever copied it.

use bevy::prelude::warn;
use std::sync::Mutex;

static HELD: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);

fn with<T>(act: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>) -> Option<T> {
    let mut held = HELD.lock().ok()?;
    if held.is_none() {
        *held = arboard::Clipboard::new().map_err(|error| warn!("no clipboard: {error}")).ok();
    }
    act(held.as_mut()?).map_err(|error| warn!("clipboard: {error}")).ok()
}

pub fn get() -> Option<String> {
    with(|clipboard| clipboard.get_text())
}

pub fn set(text: &str) {
    with(|clipboard| clipboard.set_text(text));
}
