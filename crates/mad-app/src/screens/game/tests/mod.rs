use super::*;

mod battles;
mod election;
mod extras;
mod menu_forms;
mod misc;
mod playtest;
mod present;
mod questions;
mod reports;
mod saves;
mod scenes;
mod stats;

pub(crate) fn test_assets() -> Option<Assets> {
    let root = std::env::var("MAD_DATA").ok()?;
    let mut a = Assets::load(root.into(), None, None, None).unwrap();
    a.user_saves = std::env::temp_dir().join(format!("mad-app-game-{}-{:?}", std::process::id(), std::thread::current().id()));
    // the defaults, not the user's prefs.txt
    a.prefs = std::cell::RefCell::new(crate::prefs::Prefs::default());
    Some(a)
}

/// The Kontor of `st` with no window open.
pub(crate) fn kontor_frame(assets: &Assets, st: State) -> crate::gfx::Frame {
    let mut g = Game::start(assets, st);
    g.popups.clear();
    let mut frame = crate::gfx::Frame::new(assets.palette);
    g.draw(&mut frame, assets, (320, 240));
    frame
}

pub(super) fn ctx_for<'a>(assets: &'a Assets, audio: &'a mut crate::audio::Audio) -> Ctx<'a> {
    Ctx { assets, audio, music_dir: None }
}

/// With `MAD_SHOT_DIR` set, writes the current frame there (visual check of dialogs that a
/// scripted UI run cannot reach).
pub(super) fn shot(g: &Game, assets: &Assets, name: &str) {
    shot_at(g, assets, name, (630, 470));
}

pub(super) fn shot_at(g: &Game, assets: &Assets, name: &str, mouse: (i32, i32)) {
    let Ok(dir) = std::env::var("MAD_SHOT_DIR") else { return };
    let mut frame = crate::gfx::Frame::new(assets.palette);
    g.draw(&mut frame, assets, mouse);
    crate::gfx::write_screenshot(&format!("{dir}/{name}.png"), &frame).unwrap();
}
