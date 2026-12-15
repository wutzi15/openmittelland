//! Ours (Extras "Spielstand-Vorschau"): a sidecar `<save>.png` next to a save (`GAME1.DAT.png`,
//! `HISTORY/1605.DAT.png`). It is a 160×120 RGB thumbnail of the screen at saving time with one iTXt chunk
//! `OpenMittelland` of `key=value` lines: `year=1605`, `saved=<Unix seconds>`, `house=<name>` per human.
//! The save itself is never touched, so it stays readable by the original.

use std::path::{Path, PathBuf};

use crate::{assets::Assets, gfx::{Frame, H, W}, text};

pub const TW: usize = 160;
pub const TH: usize = 120;
const KEY: &str = "OpenMittelland";

#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    pub year: u16,
    pub houses: Vec<String>,
    /// Unix seconds; `None` without a sidecar.
    pub saved: Option<i64>,
    /// TW × TH RGB; `None` without a sidecar.
    pub thumb: Option<Vec<u8>>,
}

/// `<save>.png`.
pub fn sidecar(save: &Path) -> PathBuf {
    let mut s = save.as_os_str().to_owned();
    s.push(".png");
    s.into()
}

/// The frame shrunk to TW × TH by 4×4 box averages, RGB.
pub fn thumb(frame: &Frame) -> Vec<u8> {
    let px = |i: usize| {
        let v = frame.pixels[i];
        if frame.hicolor {
            let [_, r, g, b] = crate::gfx::rgb555_to_u32(v).to_be_bytes();
            [r, g, b]
        } else {
            frame.palette[v as usize & 255]
        }
    };
    let (sx, sy) = (W / TW, H / TH);
    let mut out = Vec::with_capacity(TW * TH * 3);
    for y in 0..TH {
        for x in 0..TW {
            let mut s = [0usize; 3];
            for dy in 0..sy {
                for dx in 0..sx {
                    let c = px((y * sy + dy) * W + x * sx + dx);
                    (0..3).for_each(|k| s[k] += c[k] as usize);
                }
            }
            out.extend(s.map(|v| (v / (sx * sy)) as u8));
        }
    }
    out
}

/// The human players' names in a game, as Unicode.
fn houses(st: &mad_sim::State) -> Vec<String> {
    st.humans().map(|p| st.names[st.persons[p].name() as usize].iter().take_while(|&&b| b != 0).filter_map(|&b| crate::input::from_cp437(b)).collect()).collect()
}

/// Writes the sidecar of `save`: `thumb` (TW × TH RGB) and the game's year and houses, saved at `saved`.
pub fn write(save: &Path, st: &mad_sim::State, thumb: &[u8], saved: i64) -> std::io::Result<()> {
    let mut meta = format!("year={}\nsaved={saved}\n", st.year);
    houses(st).iter().for_each(|h| meta.push_str(&format!("house={h}\n")));
    let mut enc = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(sidecar(save))?), TW as u32, TH as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.add_itxt_chunk(KEY.into(), meta).map_err(std::io::Error::other)?;
    enc.write_header().and_then(|mut w| w.write_image_data(thumb)).map_err(std::io::Error::other)
}

/// The sidecar of `save`; `None` when it is missing or unreadable.
fn read_sidecar(save: &Path) -> Option<Preview> {
    let f = std::fs::File::open(sidecar(save)).ok()?;
    let mut r = png::Decoder::new(std::io::BufReader::new(f)).read_info().ok()?;
    let info = r.info();
    if (info.width, info.height, info.color_type, info.bit_depth) != (TW as u32, TH as u32, png::ColorType::Rgb, png::BitDepth::Eight) {
        return None;
    }
    let meta = info.utf8_text.iter().find(|c| c.keyword == KEY)?.get_text().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    r.next_frame(&mut buf).ok()?;
    buf.truncate(TW * TH * 3);
    let mut p = Preview { year: 0, houses: vec![], saved: None, thumb: Some(buf) };
    for (k, v) in meta.lines().filter_map(|l| l.split_once('=')) {
        match k {
            "year" => p.year = v.parse().ok()?,
            "saved" => p.saved = v.parse().ok(),
            "house" => p.houses.push(v.into()),
            _ => {}
        }
    }
    (p.year > 0).then_some(p)
}

/// The preview of `save`: its sidecar, else what the save itself tells (year, houses); `None` for no readable save.
pub fn read(save: &Path) -> Option<Preview> {
    if !save.is_file() {
        return None;
    }
    read_sidecar(save).or_else(|| {
        let st = mad_sim::State::from_game_dat(&std::fs::read(save).ok()?, 1).ok()?;
        Some(Preview { year: st.year, houses: houses(&st), saved: None, thumb: None })
    })
}

/// Seconds since 1970.
pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// `[year, month, day, hour, minute]` of Unix seconds in local time.
#[cfg(unix)]
fn local(secs: i64) -> Option<[i32; 5]> {
    let t = secs as libc::time_t;
    // SAFETY: `localtime_r` writes only into `tm`, which outlives the call.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&t, &mut tm).is_null() };
    ok.then_some([tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min])
}

#[cfg(windows)]
fn local(secs: i64) -> Option<[i32; 5]> {
    // the C runtime's `struct tm`: nine ints
    #[repr(C)]
    #[derive(Default)]
    struct Tm([i32; 9]);
    unsafe extern "C" {
        fn _localtime64_s(tm: *mut Tm, t: *const i64) -> i32;
    }
    let mut tm = Tm::default();
    // SAFETY: `_localtime64_s` writes only into `tm`, which outlives the call.
    let ok = unsafe { _localtime64_s(&mut tm, &secs) } == 0;
    let [_, min, hour, mday, mon, year, ..] = tm.0;
    ok.then_some([year + 1900, mon + 1, mday, hour, min])
}

#[cfg(not(any(unix, windows)))]
fn local(_: i64) -> Option<[i32; 5]> {
    None
}

/// "15.12.2026 14:03" in local time.
pub fn when(secs: i64) -> Option<String> {
    let [y, mo, d, h, mi] = local(secs)?;
    Some(format!("{d:02}.{mo:02}.{y} {h:02}:{mi:02}"))
}

/// The thumbnail in `frame`'s colours: exact in hicolor, else the nearest palette entries. The last result is kept,
/// as the same thumbnail is drawn every frame.
fn pixels(frame: &Frame, rgb: &[u8]) -> Vec<u16> {
    type Last = Option<(Vec<u8>, mad_assets::palette::Palette, bool, Vec<u16>)>;
    thread_local!(static LAST: std::cell::RefCell<Last> = const { std::cell::RefCell::new(None) });
    LAST.with_borrow_mut(|last| {
        if let Some((r, p, hi, px)) = last
            && (r.as_slice(), &*p, *hi) == (rgb, &frame.palette, frame.hicolor)
        {
            return px.clone();
        }
        let px = convert(frame, rgb);
        *last = Some((rgb.to_vec(), frame.palette, frame.hicolor, px.clone()));
        px
    })
}

fn convert(frame: &Frame, rgb: &[u8]) -> Vec<u16> {
    let mut cache = std::collections::HashMap::new();
    rgb.chunks(3)
        .map(|c| {
            let c = [c[0], c[1], c[2]];
            if frame.hicolor {
                return crate::gfx::rgb555(c);
            }
            *cache.entry(c).or_insert_with(|| {
                let d = |p: &[u8; 3]| (0..3).map(|k| (p[k] as i32 - c[k] as i32).pow(2)).sum::<i32>();
                (0..256).min_by_key(|&i| d(&frame.palette[i])).unwrap_or(0) as u16
            })
        })
        .collect()
}

/// `label` cut to `w` pixels with "..", for the slot names beside the preview.
pub fn fit(assets: &Assets, mut label: Vec<u8>, w: i32) -> Vec<u8> {
    let width = |s: &[u8]| s.iter().map(|&b| assets.font.advance[b as usize] as i32).sum::<i32>();
    if width(&label) <= w {
        return label;
    }
    while !label.is_empty() && width(&label) + width(b"..") > w {
        label.pop();
    }
    label.extend(b"..");
    label
}

/// Width a slot name may take beside the preview.
pub const NAME_W: i32 = 300;

/// Width of the preview column.
pub const COL_W: i32 = 210;

/// The preview in the column `[x, y, COL_W, h]`: the thumbnail on top in a dark frame (an empty frame without one),
/// under it the year, the houses and the time saved, centred. Houses that do not fit are counted ("+2").
pub fn draw(frame: &mut Frame, assets: &Assets, p: &Preview, [x, y, h]: [i32; 3]) {
    let (tx, ty) = (x + (COL_W - TW as i32) / 2, y + 14);
    let dark = [40, 24, 8];
    match &p.thumb {
        Some(rgb) => {
            frame.fill_rgb([tx - 2, ty - 2, TW as i32 + 4, TH as i32 + 4], dark);
            for (k, &v) in pixels(frame, rgb).iter().enumerate() {
                let (px, py) = (tx + (k % TW) as i32, ty + (k / TW) as i32);
                if (0..W as i32).contains(&px) && (0..H as i32).contains(&py) {
                    frame.pixels[py as usize * W + px as usize] = v;
                }
            }
        }
        None => {
            frame.outline_rgb([tx - 2, ty - 2, TW as i32 + 4, TH as i32 + 4], dark);
            let none: Vec<u8> = format!("$C{}", assets.prefs.borrow().tr("ohne Bild", "no picture")).chars().filter_map(crate::input::cp437).collect();
            text::draw(frame, &assets.font, &text::layout(&assets.font, &none, &[], &[], COL_W, &[]), x, ty + TH as i32 / 2 - text::INSET - text::LINE_H / 2);
        }
    }
    let saved = p.saved.and_then(when).map(|s| s + "$N").unwrap_or_default();
    let top = ty + TH as i32 + 2 - text::INSET;
    for shown in (0..=p.houses.len()).rev() {
        let mut who = p.houses[..shown].join(", ");
        if shown < p.houses.len() {
            who.push_str(&format!("{}+{}", if shown > 0 { " " } else { "" }, p.houses.len() - shown));
        }
        let src: Vec<u8> = format!("$CAnno {}$N{who}$N{saved}", p.year).chars().filter_map(crate::input::cp437).collect();
        let laid = text::layout(&assets.font, &src, &[], &[], COL_W, &[]);
        if top + laid.height + text::INSET / 2 <= y + h || shown == 0 {
            text::draw(frame, &assets.font, &laid, x, top);
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mad-preview-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn game() -> mad_sim::State {
        let ps = [mad_sim::world::HumanSetup { name: "Hinz".into(), ..mad_sim::world::HumanSetup::test(3) }, mad_sim::world::HumanSetup { name: "Kunz".into(), hotkey: b'b', ..mad_sim::world::HumanSetup::test(4) }];
        mad_sim::State::new_game(3, 3, &ps).unwrap()
    }

    /// A sidecar reads back as written; the save's own bytes are not touched.
    #[test]
    fn round_trip() {
        let d = tmp("rt");
        let st = game();
        let save = d.join("GAME1.DAT");
        let bytes = st.to_game_dat();
        std::fs::write(&save, &bytes).unwrap();
        let rgb: Vec<u8> = (0..TW * TH * 3).map(|i| (i * 7) as u8).collect();
        write(&save, &st, &rgb, 1_765_800_000).unwrap();
        assert_eq!(sidecar(&save), d.join("GAME1.DAT.png"));
        let p = read(&save).unwrap();
        assert_eq!(p, Preview { year: st.year, houses: vec!["Hinz".into(), "Kunz".into()], saved: Some(1_765_800_000), thumb: Some(rgb) });
        assert_eq!(std::fs::read(&save).unwrap(), bytes);
        assert!(when(1_765_800_000).unwrap().contains(".2025 "));
        std::fs::remove_dir_all(&d).ok();
    }

    /// Without a sidecar, or with a broken one, the save's year and houses show; no save, no preview.
    #[test]
    fn missing_or_corrupt() {
        let d = tmp("bad");
        let st = game();
        let save = d.join("GAME2.DAT");
        assert_eq!(read(&save), None);
        std::fs::write(&save, st.to_game_dat()).unwrap();
        let bare = Preview { year: st.year, houses: vec!["Hinz".into(), "Kunz".into()], saved: None, thumb: None };
        assert_eq!(read(&save).as_ref(), Some(&bare));
        for junk in [&b""[..], b"\x89PNG\r\n\x1a\nnonsense", &[0xFF; 300]] {
            std::fs::write(sidecar(&save), junk).unwrap();
            assert_eq!(read(&save).as_ref(), Some(&bare));
        }
        // a PNG of another size or without the chunk is no sidecar either
        let mut enc = png::Encoder::new(std::fs::File::create(sidecar(&save)).unwrap(), 2, 2);
        enc.set_color(png::ColorType::Rgb);
        enc.write_header().unwrap().write_image_data(&[0; 12]).unwrap();
        assert_eq!(read(&save).as_ref(), Some(&bare));
        // a broken save with no sidecar: nothing
        std::fs::write(&save, b"short").unwrap();
        std::fs::remove_file(sidecar(&save)).unwrap();
        assert_eq!(read(&save), None);
        std::fs::remove_dir_all(&d).ok();
    }
}
