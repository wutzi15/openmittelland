use super::*;
use crate::{gfx::{Frame, Presenter}, prefs::Look};

/// Frame times of Extras "Bild" on real screens: a still screen, a moving pointer, and the whole picture changing
/// every frame (Kontor and Handel map in turn, as a battle or a film would).
/// `cargo test --release -p mad-app real_present_bench -- --ignored --nocapture`
#[test]
#[ignore]
fn real_present_bench() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let frame = |g: &Game, mouse: (i32, i32)| {
        let mut f = Frame::new(assets.palette);
        if let Some(c) = g.draw(&mut f, &assets, mouse) {
            f.blit(&assets.icon(c.icon())[0], mouse.0, mouse.1);
        }
        f
    };
    let kontor: Vec<Frame> = (0..8).map(|i| frame(&g, (100 + 7 * i, 200 + 5 * i))).collect();
    g.room = Some(Room::Handel);
    let map = frame(&g, (60, 440));
    for (dw, dh, integer) in [(1920, 1080, true), (2560, 1440, true), (3840, 2160, true), (3840, 2160, false)] {
        let mut out = vec![0u32; dw * dh];
        for look in [Look::Original, Look::Smooth, Look::Text, Look::Xbrz] {
            let mut p = Presenter::default();
            let mut ms = |frames: &[&Frame]| {
                p.present(frames[0], &mut out, dw, dh, integer, look);
                let t = std::time::Instant::now();
                for i in 0..40 {
                    p.present(frames[i % frames.len()], &mut out, dw, dh, integer, look);
                }
                t.elapsed().as_secs_f64() * 1000.0 / 40.0
            };
            let (still, pointer, all) = (ms(&[&kontor[0]]), ms(&kontor.iter().collect::<Vec<_>>()), ms(&[&kontor[0], &map]));
            println!("{dw}x{dh}{} {look:?}: still {still:.2} ms, pointer {pointer:.2} ms, whole picture {all:.2} ms", if integer { "" } else { " fit" });
        }
    }
}
