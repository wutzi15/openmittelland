//! In-game screens driven by `mad-sim`, per `docs/re/formats.md` §9: "Nächster Spieler", the
//! Erträge report, the Kontor with its banner. The Kontor menus (`menus.rs`) and the branch screen
//! (`branch.rs`) have no RE layout yet and are our own framed windows. Gaps: `docs/IMPL-GAPS.md`.

mod act;
mod battle;
mod battle_text;
mod branch;
mod draw;
mod elect;
mod form;
mod menus;
mod net;
mod report;
mod rooms;
mod scenes;
mod stats;
mod tips;
mod update;

use elect::{Elect, Held};
use form::{Action, Field, Form, Menu, Opt, OrderField, Plot, Popup, Pref};
use report::{answered, raw_line, report_lit, report_src, report_window};
use rooms::Room;

use super::{Ctx, Next, Screen, Window, menu};
use crate::{
    assets::Assets,
    gfx::Frame,
    input::{Cursor, Event, Input, Key, cp437},
    text,
};
use mad_sim::{Ask, Choices, Command, Event as SimEvent, State, state::{NOBODY, Person}};
use std::collections::VecDeque;

/// EXE name tables (`docs/re/rules-00-map.md`): u32 pointers stored relative to linear 0x80000.
mod names {
    pub const LOCATIONS: (u32, usize) = (0xB6194, 21);
    pub const OFFICES: (u32, usize) = (0xB4378, 34);
    pub const GOODS: (u32, usize) = (0xB6618, 15);
    pub const TITLES_M: (u32, usize) = (0xB6A58, 10);
    pub const TITLES_F: (u32, usize) = (0xB6A80, 10);
    pub const FIRST_M: (u32, usize) = (0xB4FB8, 117);
    pub const FIRST_F: (u32, usize) = (0xB531C, 70);
}

/// EXE strings used here (`docs/re/strings.md` addresses).
mod addr {
    pub const KONTOR: u32 = 0xBFD64;
    pub const ERTRAEGE: u32 = 0xBD9D8;
    pub const NEXT_PLAYER: u32 = 0xBD9AC;
    pub const KUPPLERIN: u32 = 0x9D9F9;
    pub const KUPPLERIN_OFFER: u32 = 0x9DB78;
    pub const KUPPLERIN_THIS_IS: u32 = 0x9DAD4;
    pub const KUPPLERIN_ADVICE: u32 = 0x9DBD0;
    pub const KUPPLERIN_LEAVE: u32 = 0x9DAB2;
    pub const NONE_PRODUCED: u32 = 0xBDA04;
    pub const EXPORTS: u32 = 0xBDA84;
    pub const NO_EXPORTS: u32 = 0xBDA98;
    pub const EXPORTS_BROUGHT: u32 = 0xBDAC4;
    pub const GIVEN_AWAY: u32 = 0xBDAF0;
    pub const GIVE_UP: u32 = 0xC026C;
    pub const END_TURN: u32 = 0xC02EC;
    pub const NOT_VISITED: u32 = 0xC0324;
    pub const NEIN: u32 = 0xC0260;
    pub const JA: u32 = 0xC0268;
}

const BANNER: u16 = 0x22;
const KONTOR_BG: u16 = 0xAB;
/// A 32 px `%j` icon's top is this far above its line's top (rules-46 §1: line y - 6; live A/B of the law book's
/// tab icons 2026-11-14, which an earlier capture had put at 5).
const ICON_DY: i32 = 6;
/// Plot map hit rects (map-local x1, y1, x2, y2, place), rules-29 §2 (EXE 0x86E88..0x86F50).
const MAP_RECTS: [(i32, i32, i32, i32, u8); 25] = [
    (248, 152, 283, 182, 0), (44, 154, 76, 184, 1), (107, 106, 140, 131, 2), (79, 223, 111, 248, 3), (306, 68, 341, 101, 4),
    (410, 86, 441, 113, 5), (409, 155, 436, 189, 6), (373, 230, 415, 260, 7), (257, 270, 286, 295, 8), (335, 167, 368, 193, 9),
    (364, 114, 419, 168, 14), (231, 198, 288, 242, 15), (199, 114, 259, 159, 16), (188, 94, 212, 110, 17), (78, 188, 112, 209, 18),
    (303, 229, 342, 269, 19), (389, 184, 415, 217, 20), (32, 67, 171, 249, 10), (171, 67, 225, 217, 10), (239, 65, 449, 121, 11),
    (369, 121, 449, 223, 11), (267, 180, 369, 225, 12), (201, 225, 449, 345, 12), (239, 147, 289, 181, 13), (289, 128, 365, 185, 13),
];
/// Highlight sprite origins per place 0..20, map-local (rules-29 §4, EXE 0x86E34/0x86E5E).
const MAP_HL: [(i32, i32); 21] = [
    (248, 152), (44, 154), (107, 106), (79, 223), (306, 68), (410, 86), (415, 161), (373, 230), (257, 270), (335, 167),
    (31, 65), (221, 63), (191, 167), (31, 62), (364, 114), (231, 198), (199, 114), (188, 94), (78, 188), (303, 229), (389, 184),
];
const NEXT_PLAYER_BG: u16 = 0xBB;
const KUPPLERIN_BG: u16 = 0xBD;
const GEM_DY: i32 = 0;
const BOOK: u16 = 0xD4;
/// Small goods sprites `0x14A + good` (`ICONKA`…), drawn at (text x, line y − 9) (§9.3).
const GOOD_SPRITE: u16 = 0x14A;

/// Banner items (§9.1): gold display, then the whole banner.
const GOLD_RECT: [i32; 4] = [18, 13, 220, 24];
const BANNER_RECT: [i32; 4] = [1, 0, 640, 72];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Spot {
    Truppen,
    Schreibstube,
    Spielstand,
    Bezahlung,
    Hinterzimmer,
    Handel,
    Kirche,
    GiveUp,
}

type SpotDef = (Spot, u32, (i32, i32), [i32; 4]);

/// Kontor label/hotspot pairs (§9.2): label string, label position, hotspot rect. A hotspot click
/// acts as its label (RE's recommended reading). Label x is taken as the text centre ([UNVERIFIED]:
/// "Geld zum Fenster hinauswerfen" at x = 464 only fits on screen that way).
const SPOTS: [SpotDef; 8] = [
    (Spot::Truppen, 0xC01FC, (364, 178), [337, 204, 54, 74]),
    (Spot::Schreibstube, 0xBFD6C, (502, 442), [311, 377, 300, 100]),
    (Spot::Spielstand, 0xC0210, (200, 176), [161, 200, 78, 50]),
    (Spot::Bezahlung, 0xC021C, (201, 283), [143, 307, 112, 78]),
    (Spot::Hinterzimmer, 0xBFD28, (86, 254), [39, 254, 84, 70]),
    (Spot::Handel, 0xC0228, (64, 366), [0, 350, 280, 130]),
    (Spot::Kirche, 0xBFFF0, (488, 169), [449, 192, 77, 108]),
    (Spot::GiveUp, 0xC0240, (464, 128), [576, 180, 62, 154]),
];
const KIRCHENEINTRITT: u32 = 0xC0230;

/// Ours: an info window for a save, CONFIG.DAT or prefs.txt that could not be written.
fn write_failed(assets: &Assets, e: &std::io::Error) -> Popup {
    eprintln!("write: {e}");
    let mut f = Form::new(b"$C");
    f.txt(assets.prefs.borrow().tr(&format!("Fehler beim Speichern: {e}"), &format!("Could not save: {e}")));
    f.popup(assets, 100, 440, None)
}

/// `rand(n)` of the presentation generator (an LCG of its own): display-only sound picks, never from the sim's RNG,
/// so replays and parity do not depend on what was shown (rules-73 §2, §3).
fn pres_rand(rng: &mut u32, n: u32) -> u32 {
    *rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*rng >> 16) % n.max(1)
}

fn hit([x, y, w, h]: [i32; 4], (mx, my): (i32, i32)) -> bool {
    mx >= x && mx < x + w && my >= y && my < y + h
}

/// 500000 -> "500.000": the EXE's `%d` puts thousands dots into every number.
fn dotted(n: impl std::fmt::Display) -> String {
    let s = n.to_string();
    let (sign, s) = s.split_at(usize::from(s.starts_with('-')));
    let mut out = sign.to_string();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// Plain text to CP437 with markup characters escaped.
/// Marks a `$h` highlight toggle inside a plain line (see [`plain`]).
const HL: char = '\u{1}';

fn t(s: &str) -> Vec<u8> {
    let mut out = vec![];
    for c in s.chars().filter_map(|c| if c == HL { Some(0x01) } else { cp437(c) }) {
        if c == 0x01 {
            out.extend(b"$h");
            continue;
        }
        if c == b'$' || c == b'%' {
            out.push(c);
        }
        out.push(c);
    }
    out
}

/// Line breaks at the ends of an EXE text, kept by [`plain`] as markers (`$N` → `NL`, `$Z` → `HALF`), printed back
/// by `report_src`: the original separates the Ereignisse events by the texts' own `$N$N` (live A/B 2026-11-22).
const NL: char = '\u{2}';
const HALF: char = '\u{3}';

/// The `$N`/`$Z` codes among the pure layout codes at the start and at the end of `src`, as markers.
fn edge_breaks(src: &[u8]) -> (String, String) {
    let mark = |c: u8| match c { b'N' => Some(NL), b'Z' => Some(HALF), _ => None };
    let skip = |c: u8| matches!(c, b'N' | b'Z' | b'L' | b'R' | b'C' | b'B' | b't' | b'g' | b'|' | b'H' | b'P');
    let (mut lead, mut i) = (String::new(), 0);
    while src.get(i) == Some(&b'$') {
        let mut j = i + 1;
        while src.get(j).is_some_and(u8::is_ascii_digit) {
            j += 1;
        }
        let Some(&c) = src.get(j).filter(|&&c| skip(c)) else { break };
        lead.extend(mark(c));
        i = j + 1;
    }
    let (mut trail, mut end) = (vec![], src.len());
    while let Some(k) = src[..end].iter().rposition(|&b| b == b'$') {
        let code = &src[k + 1..end];
        let Some((&c, digits)) = code.split_last() else { break };
        if !skip(c) || !digits.iter().all(u8::is_ascii_digit) || src[..k].ends_with(b"$") {
            break;
        }
        trail.extend(mark(c));
        end = k;
    }
    (lead, trail.into_iter().rev().collect())
}

/// EXE markup to one plain line: `$` codes dropped except `$h` (kept as [`HL`]) and the line breaks at both ends
/// (kept as [`NL`]/[`HALF`] markers), `$$` and `%%` unescaped.
fn plain(src: &[u8]) -> String {
    let (lead, trail) = edge_breaks(src);
    let mut out = String::new();
    let mut i = 0;
    while i < src.len() {
        match src[i] {
            b'$' if src.get(i + 1) == Some(&b'$') => {
                out.push('$');
                i += 2;
            }
            b'$' => {
                i += 1;
                let start = i;
                while src.get(i).is_some_and(u8::is_ascii_digit) {
                    i += 1;
                }
                // vertical gaps and line ends separate words
                if matches!(src.get(i), Some(b'Z' | b'N')) && start == i && !out.ends_with(' ') && !out.is_empty() {
                    out.push(' ');
                }
                if start == i && src.get(i) == Some(&b'h') {
                    out.push(HL);
                }
                // `$18c` is the superscript two (m²)
                if &src[start..i] == b"18" && src.get(i) == Some(&b'c') {
                    out.push('²');
                }
                i += 1;
            }
            b'%' if src.get(i + 1) == Some(&b'%') => {
                out.push('%');
                i += 2;
            }
            b => {
                out.extend(crate::input::from_cp437(b));
                i += 1;
            }
        }
    }
    format!("{lead}{}{trail}", out.trim())
}

/// Replaces the successive occurrences of `pat` by the successive `vals` (already escaped).
fn subst_seq(src: &[u8], pat: &[u8], vals: &[Vec<u8>]) -> Vec<u8> {
    let (mut out, mut i, mut k) = (vec![], 0, 0);
    while i < src.len() {
        if src[i..].starts_with(pat) && k < vals.len() {
            out.extend_from_slice(&vals[k]);
            k += 1;
            i += pat.len();
        } else {
            out.push(src[i]);
            i += 1;
        }
    }
    out
}

/// Fills the first `%s %s ... %d` triple still open in `src` (a monk line): two strings, then a number.
fn subst_seq_first(src: &[u8], strs: &[Vec<u8>; 2], num: &str) -> Vec<u8> {
    let mut out = src.to_vec();
    for v in strs {
        if let Some(i) = out.windows(2).position(|w| w == b"%s") {
            out.splice(i..i + 2, v.iter().copied());
        }
    }
    if let Some(i) = out.windows(2).position(|w| w == b"%d") {
        out.splice(i..i + 2, num.bytes());
    }
    out
}

/// Replaces the first remaining `%s` of `src` (an offer line of the book dialog).
fn subst_seq_first_one(src: &[u8], with: &[u8]) -> Vec<u8> {
    let mut out = src.to_vec();
    if let Some(i) = out.windows(2).position(|w| w == b"%s") {
        out.splice(i..i + 2, with.iter().copied());
    }
    out
}

/// Fills the first open `%w %s ... %d` ensemble line of the concert dialog.
fn subst_offer(src: &[u8], n: i32, quality: &[u8], price: i32) -> Vec<u8> {
    let mut out = src.to_vec();
    for (pat, val) in [(&b"%w"[..], n.to_string().into_bytes()), (b"%s", quality.to_vec()), (b"%d", price.to_string().into_bytes())] {
        if let Some(i) = out.windows(2).position(|w| w == pat) {
            out.splice(i..i + 2, val);
        }
    }
    out
}

/// Marks a caption with the speech line spoken when it appears (`$<code>S`, ignored by the layout). The code
/// packs the four name characters (base 36) and the number: `speech_load(c0, c1, c2, c3, n)` names
/// `<c0><c1><c2><c3><nnn>.WAV` (rules-16 §1).
fn voice(c: [u32; 4], n: u32) -> Vec<u8> {
    let v = c.iter().fold(0u64, |a, &x| a * 36 + u64::from(x)) * 1000 + u64::from(n);
    format!("${v}S").into_bytes()
}

/// Same for the narrator families written as one number, e.g. 229906 = (0, 2, 2, 9, 906).
fn speech(n: u32) -> Vec<u8> {
    voice([0, n / 100_000, n / 10_000 % 10, n / 1000 % 10], n % 1000)
}

/// Speech volume in percent: the EXE's default (`0x8457C`, rules-25 §2).
const SPEECH_GAIN: u32 = 160;

/// The EXE's speech gain on 8-bit unsigned PCM: `128 + (s - 128) * v / 100`, clipped to a byte (rules-25 §2).
pub(crate) fn speech_gain(mut wav: Vec<u8>, v: u32) -> Vec<u8> {
    let at = wav.windows(4).position(|w| w == b"data").map(|i| i + 8);
    let eight_bit = wav.get(34..36) == Some(&[8, 0]);
    if let (Some(at), true) = (at, eight_bit) {
        for s in &mut wav[at..] {
            *s = (128 + (*s as i32 - 128) * v as i32 / 100).clamp(0, 255) as u8;
        }
    }
    wav
}

/// The WAV name (without extension) a caption asks for, if any.
fn speech_of(src: &[u8]) -> Option<String> {
    const DIGITS: &[u8; 36] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let mut names = vec![];
    for (i, _) in src.iter().enumerate().filter(|&(_, &b)| b == b'$') {
        let rest = &src[i + 1..];
        let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
        if digits == 0 || rest.get(digits) != Some(&b'S') {
            continue;
        }
        let Some(v) = std::str::from_utf8(&rest[..digits]).ok().and_then(|d| d.parse::<u64>().ok()) else { continue };
        let (mut c, n) = (v / 1000, v % 1000);
        let mut name = [0u8; 4];
        for k in (0..4).rev() {
            name[k] = DIGITS[(c % 36) as usize];
            c /= 36;
        }
        names.push(format!("{}{n:03}", String::from_utf8_lossy(&name)));
    }
    (!names.is_empty()).then(|| names.join("+"))
}

/// A caption box that closes by itself (ours, `$<n>T`): `n` ms after its speech ends, or `idle` + `n` when no speech
/// plays (the callers' "idle → delay(2000), else until idle", rules-42 §2; `$<k>I` sets another idle wait, the
/// funeral's 3500), but not before `$<m>U` ms have passed (the mourners' "delay(2000), then until idle", rules-17
/// §4.3); clicks do nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Hold {
    after: u32,
    idle: u32,
    min: u32,
}

impl Hold {
    fn ms(self, speech_ms: u32) -> u32 {
        (if speech_ms > 0 { speech_ms } else { self.idle }).max(self.min) + self.after
    }
}

/// Ours, not an EXE code (layout ignores it): the scene box is a caption menu with no item; it shows the arrow and
/// only a right click closes it (the game-over words, live 2026-12-15).
const MENU_CAPTION: &[u8] = b"$!";

fn menu_caption(src: &[u8]) -> bool {
    src.starts_with(MENU_CAPTION)
}

fn hold_of(src: &[u8]) -> Option<Hold> {
    let mut h = Hold { after: 0, idle: 2000, min: 0 };
    let mut timed = false;
    for (i, _) in src.iter().enumerate().filter(|&(_, &b)| b == b'$') {
        let d = src[i + 1..].iter().take_while(|b| b.is_ascii_digit()).count();
        let Some(n) = (d > 0).then(|| std::str::from_utf8(&src[i + 1..i + 1 + d]).ok()?.parse().ok()).flatten() else { continue };
        match src.get(i + 1 + d) {
            Some(b'T') => (h.after, timed) = (n, true),
            Some(b'I') => h.idle = n,
            Some(b'U') => h.min = n,
            _ => {}
        }
    }
    timed.then_some(h)
}

/// Play length of a WAV in ms, from its header.
fn wav_ms(w: &[u8]) -> u32 {
    let rate = w.get(28..32).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()));
    let data = w.windows(4).position(|x| x == b"data").map_or(0, |i| w.len().saturating_sub(i + 8) as u64);
    if rate == 0 { 0 } else { (data * 1000 / u64::from(rate)) as u32 }
}

/// The lines of a `+`-joined speech name as one WAV: the first header with the data of all lines appended
/// (the original plays them back to back, rules-27 §2).
fn join_wavs(mut wavs: Vec<Vec<u8>>) -> Option<Vec<u8>> {
    let data = |w: &[u8]| w.windows(4).position(|x| x == b"data").map(|i| (i + 8, i + 8 + u32::from_le_bytes(w[i + 4..i + 8].try_into().unwrap()) as usize));
    let mut out = wavs.first()?.clone();
    let (at, end) = data(&out)?;
    out.truncate(end.min(out.len()));
    for w in wavs.drain(1..) {
        let (a, e) = data(&w)?;
        out.extend_from_slice(&w[a..e.min(w.len())]);
    }
    let n = (out.len() - at) as u32;
    out[at - 4..at].copy_from_slice(&n.to_le_bytes());
    let riff = (out.len() - 8) as u32;
    out[4..8].copy_from_slice(&riff.to_le_bytes());
    Some(out)
}

/// German genitive of a name or place: `+s`, but `'` after s, x, z [UNVERIFIED against `%2N0`/`%g`].
fn genitive(n: &str) -> String {
    if n.ends_with(['s', 'x', 'z', 'ß']) { format!("{n}'") } else { format!("{n}s") }
}

/// The pre-fight message window `win_open(120, 120, 400, 240, 0x8810)` (rules-52 §0.3).
const PREFIGHT_WIN: [i32; 4] = [120, 120, 400, 240];

/// Replaces each `pat` in EXE markup by already-escaped `with`.
/// A scene caption box (rules-15 §0.1): gold text that starts 2 px into the box (live A/B, plague).
fn caption(assets: &Assets, r: [i32; 4], src: &[u8]) -> Window {
    // a caption box prints its text 10 px above our window's inset; the full-screen window places its texts by `$nH`
    // (line 1 = y 36, rules-15 §3.2; live A/B 2026-11-22: the election header stood at y 36, ours at 26)
    Window::new(assets, r, &[b"$g", src].concat(), &[], &[], &[]).with_text_dy(if r == FULL { 0 } else { -10 })
}

/// Splits a `print` stream into its `$P` pages (empty ones dropped).
fn split_pages(s: &[u8]) -> Vec<Vec<u8>> {
    let mut out = vec![];
    let mut start = 0;
    let mut i = 0;
    while i + 1 < s.len() {
        if s[i] == b'$' && s[i + 1] == b'$' {
            i += 2;
            continue;
        }
        if s[i] == b'$' && s[i + 1] == b'P' {
            out.push(s[start..i].to_vec());
            start = i + 2;
            i += 2;
            continue;
        }
        i += 1;
    }
    out.push(s[start..].to_vec());
    out.retain(|p| p.iter().any(|b| b.is_ascii_alphanumeric()));
    out
}

fn subst(src: &[u8], pat: &[u8], with: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    let mut i = 0;
    while i < src.len() {
        if src[i..].starts_with(pat) {
            out.extend_from_slice(with);
            i += pat.len();
        } else {
            out.push(src[i]);
            i += 1;
        }
    }
    out
}

/// Answers sim questions from a script. The sim asks synchronously in the middle of a command;
/// the UI cannot block there, so when the script runs out on a question we have a dialog for, the
/// call is abandoned by unwinding (`NeedAnswer`), the question is shown, and the command is re-run
/// from the untouched state with the answer appended. This is exact because the sim is
/// deterministic (seeded RNG inside `State`, no clock). Questions without a dialog yet are
/// answered 0 and logged.
struct Scripted<'a> {
    answers: &'a [u32],
    pos: usize,
    log: Vec<String>,
    /// tactic questions past the script are answered "no change" without a dialog (rules-44 §2: the menu opens only on
    /// the hotkey) and kept here with their answer index, except those at `stop`, where a hotkey asked for them
    auto: Vec<(usize, Ask)>,
    stop: Vec<usize>,
    /// the events the sim offered to show before its next question (`Choices::show`)
    early: Vec<SimEvent>,
}

struct NeedAnswer(Ask);

fn has_dialog(q: &Ask) -> bool {
    matches!(q, Ask::BattleIntro { .. } | Ask::PreFight { .. } | Ask::OccupyCastle { .. } | Ask::Tactics { .. } | Ask::Match { .. } | Ask::ContinueAfterMission { .. } | Ask::Gift { .. } | Ask::GiveUpCourtship { .. } | Ask::Vows { .. } | Ask::WeddingFeast { .. } | Ask::BlackmailCanon { .. } | Ask::CanonVeto { .. } | Ask::ContinueSiege { .. } | Ask::SiegeWon { .. } | Ask::Vote { .. } | Ask::LeaderLost { .. } | Ask::JuryBribe { .. } | Ask::TrialWitnesses { .. } | Ask::TrialBribe { .. } | Ask::FencingLesson { .. } | Ask::JudgeVote { .. } | Ask::Sentence { .. } | Ask::ContestEntry { .. } | Ask::AuctionCatalog { .. } | Ask::AuctionLine { .. } | Ask::AttendAuction { .. } | Ask::ResidenceSwap { .. } | Ask::AuctionTick { .. } | Ask::AuctionRefused { .. } | Ask::Building { .. } | Ask::Plea | Ask::LoanOffer { .. } | Ask::BlackmailVerdict { .. } | Ask::BuyCastle { .. } | Ask::ConfirmCastleSale { .. } | Ask::AcceptDuel { .. } | Ask::Apologise { .. } | Ask::PickDirector { .. } | Ask::Plot { kind: 32 | 33 | 34 | 36 | 37 | 38 | 39 | 40 | 41 | 42 | 43 | 44 | 45 | 46 | 47 | 48 | 49, .. })
}

impl Choices for Scripted<'_> {
    fn ask(&mut self, q: &Ask) -> u32 {
        if !has_dialog(q) {
            self.log.push(format!("(Frage automatisch beantwortet: {q:?})"));
            // no dialog yet: decline what would spend money or start a duel, else the first option
            return 0;
        }
        if matches!(q, Ask::Tactics { .. }) && self.pos >= self.answers.len() && !self.stop.contains(&self.pos) {
            self.auto.push((self.pos, q.clone()));
            self.pos += 1;
            return 0;
        }
        let Some(&a) = self.answers.get(self.pos) else {
            // resume_unwind skips the panic hook: this is control flow, not an error.
            std::panic::resume_unwind(Box::new(NeedAnswer(q.clone())));
        };
        self.pos += 1;
        a
    }

    fn show(&mut self, ev: &[SimEvent]) {
        self.early = ev.to_vec();
    }
}

/// A command waiting for the player's answers (see [`Scripted`]); `None` = `State::run`.
struct Pending {
    cmd: Option<Command>,
    answers: Vec<u32>,
    ask: Ask,
}

pub struct Game {
    st: State,
    /// Ours: the state before the human's last turn end, kept with the Rückgängig option for one undo.
    undo: Option<Box<State>>,
    /// Ours: the game number this game was started with (not in the save, so unknown after a load).
    pub(super) seed: Option<u32>,
    /// Ours: why the MIDI music option plays the soundtrack (`Audio::midi_problem`), shown on the Extras page.
    midi_problem: Option<Option<String>>,
    /// Ours (Extras "Spielstand-Vorschau"): the last picture seen outside Spieloptionen, shrunk for a save's preview.
    view: std::cell::RefCell<Option<Vec<u8>>>,
    /// Ours: the open save or load menu's slot previews (Extras "Spielstand-Vorschau").
    previews: Vec<Option<crate::preview::Preview>>,
    tables: Tables,
    branch: Option<usize>,
    room: Option<Room>,
    popups: VecDeque<Popup>,
    /// Kontor entered this turn (for the entry music roll).
    entered: bool,
    /// sample effects waiting to be played (docs/re/rules-14), drained in `update`
    sounds: Vec<u8>,
    /// the debtors' tower ambience samples waiting to be played on scene voices (rules-73 §2), drained in `update`
    ambience: Vec<u8>,
    /// the presentation generator of the tower ambience (`pres_rand`)
    pres_rng: u32,
    /// Duel effect samples still to play, one list per taunt box (rules-25 §2): played when that box is clicked away.
    duel_fx: std::collections::VecDeque<Vec<(u16, u8)>>,
    /// Timed samples running: (ms left, sample).
    fx_due: Vec<(u32, u8)>,
    /// the speech caption last played, so a caption speaks once when it comes to the front
    spoken: Option<(usize, String)>,
    /// Picture of the open manoeuvre window (drawn once per opening).
    mv_pic: u16,
    /// Order book shown on the castle/camp screen, per place (static byte R+0x19, not saved: castles 1, camps 0, rules-00 §10).
    book_shown: [bool; 7],
    /// City named by the open indulgence offer.
    ablass_city: u8,
    /// Where the last Kontor hotspot was clicked: its label stays under the dialog it opened.
    spot_click: Option<(i32, i32)>,
    /// Spielstand: the viewer's tax and tithe (rules-28 §2) and the bar width per row.
    scores_tt: (i32, i32),
    /// The year that just ended, for the banners of its reports (see `shown_year`).
    report_year: Option<u16>,
    /// Office list favour bars (x, y, width), rules-31 §5.
    tree_bars: Vec<(i32, i32, i32)>,
    /// formats §8.7: the last hovered item index (0x84D4C, kept across windows) and whether the highlight is off
    /// since a click re-entered the menu unlit; it lights again only when the hovered index changes
    hover: Hover,
    /// The banner's gold display is a menu item (formats §9.1): lit under the pointer, and it stays lit under the
    /// bribery map it opens, which does not repaint the banner (live A/B)
    gold_hot: bool,
    /// Ours (`prefs.tooltips`): where the pointer rests and for how many ms.
    tip: Rest,
    /// rules-55 §15: 0x85CC0 "no branch visited this turn", set at the turn start, cleared when a branch screen opens
    /// (kept app-side: the replay rebuilds the sim state from commands, and opening a branch is no command)
    unvisited: bool,
    /// The rival's entry action in the office list (drawn highlighted at rest).
    tree_rival: Option<String>,
    /// Ours (`prefs.office_info`): every human's rival when the office tree opened.
    tree_rivals: Vec<usize>,
    /// Spinner values of the branch sub-windows (rules-34), reset when a window opens from the branch screen.
    amts: [u32; 4],
    /// The pre-fight window's page text before its question (rules-52).
    page: Vec<u8>,
    /// The open pre-fight question is the bribe menu (a re-ask after a commit keeps the other rows' amounts).
    bribing: bool,
    /// Selected bullet of a select-then-confirm list and the menu it belongs to.
    sel: Option<u32>,
    sel_menu: Option<Menu>,
    /// Icons of `%j` items for the open window: (menu, item index, icon id).
    form_icons: Vec<(Menu, usize, u16)>,
    /// The transporter window's picture (rules-34 §4).
    trans_pic: (Menu, u16),
    score_bars: Vec<i32>,
    /// Ours (`prefs.ledger`): one entry per finished year of a human, in order; empty after a load.
    ledger: Vec<LedgerYear>,
    /// Ours (`prefs.event_log`): (year, line) of every report line shown while the option was on; empty after a load.
    log: Vec<(u16, String)>,
    /// Ours (`prefs.stats`): every year end of this session, what the charts need beyond the ledger; empty after a load.
    stats: Vec<stats::StatYear>,
    /// Ours (`prefs.order_copy`): the four order slots copied from a branch screen (key C).
    clip: Option<[[u8; 8]; 4]>,
    /// `BranchCosts` of the running turn end, folded into the ledger at the next turn start.
    branch_costs: Vec<(u8, i32)>,
    /// Fanfare drawn for the last title charter (rules-27 §1).
    award_song: u8,
    /// The herald's fanfare (rules-12 §3.6), playing while the year-end pages are shown.
    herald_song: Option<u8>,
    /// Privileges menu: whose privileges are shown (0xFF the player) and the page (rules-38 §1.3, §1.4).
    priv_holder: u8,
    priv_page: u8,
    /// Privilege dialogs: the cost drawn by `PrivilegeView`, the city picked, the number entered.
    priv_cost: i32,
    priv_city: u8,
    priv_n: u32,
    /// The song the concert drew for the lute picture.
    lute_song: Option<u8>,
    /// The answer indices whose tactic questions open their menus (hotkeys pressed); kept from run to run until reached.
    tactic_stop: Vec<usize>,
    /// A queued tactic question earlier than the open one (its side pressed second, rules-73 §3.3): asked next.
    tactic_back: Option<usize>,
    /// The open menu's answer held back while that earlier question is asked; it follows that answer.
    tactic_held: Option<u32>,
    /// Erträge reveal (rules-50 §3): goods rows shown so far, ms the current harvest line has been up.
    ert_reveal: (usize, u32),
    /// The jury verdict's song (0x0B tower, the drawn fanfare on acquittal).
    jury_song: u8,
    /// The Kontor was left for a room that makes its loop start over (music roll, rules-39 §4).
    kontor_left: bool,
    /// The song and mode a screen's `Command::Music` / `KontorView` rolled, played by `update`.
    room_song: Option<(u8, u8)>,
    /// scanline reveal running over the front scene's picture (rules-16b §8), and the picture it belongs to
    reveal: Option<(u16, super::reveal::Reveal)>,
    revealed: Option<u16>,
    /// kind of the disaster scene being told (its branch and insurance captions use its picture)
    disaster: usize,
    /// how many popups were queued when the front court popup came up (`timers.court`)
    court_len: usize,
    /// Ours (`prefs.skip_lot`): the auction lot whose ticks are answered without waiting; 0xFF = the next lot.
    skip_lot: Option<u8>,
    /// Office-tree prices of the last `Command::OfficeTree` (rules-04 §2), per person slot.
    prices: Vec<u32>,
    bribe: u32,
    /// the name being typed: a save slot's (`save_edit`) or the child's being named
    entry: TextEntry,
    /// Births waiting for a name: slot, announcement (with its speech), cradle sound rolls (rules-19 §2.1).
    cradles: Vec<Cradle>,
    /// Church wedding progress inside one sim command (rules-15 §7.1): 1 = portal and priest shown, 2 = the
    /// vows were asked, 3 = a human canon said he has no objection. Back to 0 when the command commits.
    church: u8,
    /// (human, rival) drawn when the Bewerbung window opened (rules-64 §2)
    apply_rivals: Vec<(u8, u8)>,
    /// Persons as they were before the committed command (set while its events are reported).
    before: Option<Vec<Person>>,
    /// The player whose turn the committed command ended (set while its events are reported).
    turn_of: Option<usize>,
    /// (popup key, player): turn-end windows (bill, report) of a player whose turn is over; their banner and cash
    /// stay that player's until they close (hot seat, bankruptcy)
    owned: Vec<(usize, usize)>,
    /// A bankrupt player (person, as before, first name, dungeon scene key): the slot is cleared before the report is
    /// drawn, so the bill, the seizure lines and the scene name him from this.
    gone: Vec<(usize, Person, String, usize)>,
    /// A person shown as before an election or dismissal until its scene has left the screen: (person, as before,
    /// the scene). Without it the banner and the candidate lines would show the result before the vote.
    held: Vec<(usize, Person, Held)>,
    scroll: ReportScroll,
    /// Save slot whose name is being typed (the text goes to `entry`).
    save_edit: Option<u8>,
    /// Ours (network game): this update's input is another machine's (`Game::host_only`).
    remote: bool,
    pending: Option<Pending>,
    amount: u32,
    turn_end: TurnEnd,
    timers: Timers,
    cfg: Cfg,
}

/// The turn-end report window state while its questions are asked.
#[derive(Default)]
struct TurnEnd {
    /// The turn-end report window so far while its questions are asked (rules-63 §2, rules-13): the lines shown and
    /// the answered menus (`RAW` lines). The original prints the whole turn end into one window; each window here
    /// starts with this and continues at its end.
    window: Vec<String>,
    /// (report window identity, lines at its top that an earlier window of the same turn end already showed)
    continued: Option<(usize, usize)>,
    /// the question open in the turn-end report window (markup, item labels), as last built
    report_menu: Option<(Vec<u8>, Vec<Vec<u8>>)>,
    /// `report` runs for the turn-end lines shown before a question (`Choices::show`), the turn end goes on
    reporting_early: bool,
    /// events of the pending command already shown before its question (`Choices::show`)
    early_shown: usize,
    /// (person, title) awarded among the events shown before a question: the original draws the "Ereignisse"
    /// banner after the title award, the first thing of the settlement (rules-19 §4 step 1, formats §9.1 `%1N1`;
    /// live A/B 2026-11-22: "Bürger anna" from the citizen certificate on), while our state is still the old one
    early_title: Option<(usize, u8)>,
    /// the player's cash at the point a pending turn-end question was reached (the bill paid): the banner shows it
    pending_cash: Option<i32>,
    /// (report window identity, cash): the turn-end report's banner cash (`TurnEndCash`)
    turn_cash: Option<(usize, i32)>,
}

/// Running times of the screen, in ms.
#[derive(Default)]
struct Timers {
    /// time the front court popup has been shown (figure animation), see `court_len`
    court: u32,
    /// Running time of the screen, for idle animations (map flags).
    clock: u32,
    /// Time on the current scene box and its key (popups, boxes left), for `$<n>T` boxes.
    scene: Clock<(usize, usize)>,
    /// Length of the speech started last.
    speech: u32,
    /// Time since the current question appeared (drives the auctioneer's hammer frames).
    ask: u32,
    /// The cradle stays until the second baby sound has ended (rules-19 §2.1 step 10), ms left.
    cry: u32,
    /// Time in the current click wait and the wait it belongs to (see `wait_key`): the wheel cursor's clock.
    wait: Clock<Option<(usize, usize)>>,
    scroll: u32,
    /// The debtors' tower wait in tenths of a ms since the last BIOS tick, while the picture waits (rules-73 §2).
    tower: Option<u32>,
}

/// The CONFIG.DAT bytes the game screen mirrors.
struct Cfg {
    /// Option flag dword (CONFIG.DAT 0x17D), volume bars 0..=16, speech, film size, scrolling.
    opts: u32,
    /// Digital, music and speech volume as CONFIG.DAT stores them: 0x194, 0x195 (0..127), 0x278 (0..255) (rules-44 §1.2).
    vol: [u8; 3],
    /// Text speed 0..5 (CONFIG.DAT 0x0F3, rules-43 §2): the report scroll step `SCROLL_STEPS[speed]`.
    text_speed: u8,
    /// Config bytes the turn flow reads (§9.2, §9.3): end-turn flags `0x17D`, announce `0x17E`.
    end: u8,
    announce: bool,
    black_box: bool,
}

/// A running time and the thing it is timing.
#[derive(Default)]
struct Clock<K> {
    ms: u32,
    key: K,
}

/// formats §8.7: the last hovered item index and whether the highlight is off (see `Game::hover`).
struct Hover {
    item: Option<usize>,
    off: bool,
}

/// Where the pointer rests and for how many ms.
struct Rest {
    at: (i32, i32),
    ms: u32,
}

/// A birth waiting for a name (rules-19 §2.1): the child's slot, the announcement (with its speech), cradle sound rolls.
struct Cradle {
    slot: u8,
    said: Vec<u8>,
    cry: [u8; 2],
}

/// A name being typed (CP437), at most `max` chars: a save slot's 30, a child's 20.
struct TextEntry {
    buf: Vec<u8>,
    max: usize,
}

impl TextEntry {
    /// Types a printable char or deletes one on Backspace; false for any other event.
    fn edit(&mut self, e: Event) -> bool {
        match e {
            Event::Key(Key::Char(c)) if self.buf.len() < self.max && mad_assets::font::glyph_for_cp437(c).is_some() => self.buf.push(c),
            Event::Key(Key::Backspace) => _ = self.buf.pop(),
            _ => return false,
        }
        true
    }
}

/// Ours: a human's year in the ledger. `branches`: (city, sales revenue, wages + means + transport) per branch.
#[derive(Clone, Debug, PartialEq, Eq)]
struct LedgerYear {
    person: u8,
    year: u16,
    worth: i32,
    cash: i32,
    branches: Vec<(u8, i32, i32)>,
}

struct Tables {
    locations: Vec<String>,
    offices: Vec<String>,
    goods: Vec<String>,
    /// order-line words (EXE): verb per good, preposition per good, plural dative of the means
    verbs: Vec<String>,
    preps: Vec<String>,
    means_pl: Vec<String>,
    titles: [Vec<String>; 2],
    /// NPC first names (male, female), indexed by the person's name byte
    first: [Vec<String>; 2],
    /// chronicle text addresses for 1600..1699 (pointer table at 0xB518C; the 1600 entry was live-checked)
    chronicle: Vec<u32>,
    /// office nouns by text id (72 + o male, 1407 + o female), see `Assets::text_id`
    text_ids: std::collections::HashMap<u32, String>,
}

/// Fate kinds whose text needs at most a city and an amount: (kind, text id), rules-12 §3.9.
const FATE_IDS: &[(u8, u32)] = &[
    (0, 3270), (1, 3271), (2, 3272), (3, 3273), (6, 3275), (7, 3276), (8, 3277), (9, 3278), (10, 3279), (20, 3289), (22, 3291), (23, 3292),
    (26, 3293), (27, 3294), (28, 3295), (30, 3297), (31, 3298), (33, 3300), (34, 3301), (36, 3302), (38, 3304), (39, 3305), (40, 3306),
    (42, 3308), (43, 3309), (44, 3310), (49, 3315), (52, 3316), (55, 3319), (58, 3321), (70, 3333), (71, 3334),
    (74, 3337), (76, 3339), (37, 3303), (48, 3314), (69, 3332), (59, 3322), (60, 3323), (79, 3341), (80, 3342), (81, 3343), (83, 3345), (84, 3346), (88, 3350), (89, 3351),
    (15, 3284), (16, 3285), (90, 3352), (91, 3353), (92, 3354), (93, 3355), (96, 3358), (97, 3358),
];

const REPORT_BOX: [i32; 4] = [30, 110, 520, 290];
/// The full-screen window: scene texts with `$nH` print on its line n (rules-15 §3.2).
const FULL: [i32; 4] = [0, 0, 640, 480];
pub(super) const YEAR_BOX: [i32; 4] = [100, 126, 440, 300];

/// Scrolling report windows (rules-42 §1): the first view shows what fits; each click lets one more window
/// height of lines in, scrolling up `scroll_step` px every `SCROLL_MS` until the newest line sits at the bottom.
/// The text is kept, never cleared. The step is the text-speed option, CONFIG.DAT 0x0F3 (rules-43 §2); the original
/// steps once per overflow repaint with no timer (rules-56 §8: its speed is the machine's repaint rate); `SCROLL_MS` is our pacing.
const SCROLL_STEPS: [i32; 6] = [24, 12, 8, 6, 3, 1];
const SCROLL_MS: u32 = 17;

/// Report scroll state: offset, target offset, content bottom shown so far, the popup it belongs to.
#[derive(Default, Clone, Copy, PartialEq)]
struct ReportScroll {
    s: i32,
    target: i32,
    bottom: i32,
    key: usize,
}

impl Game {
    /// Takes a fresh or loaded state and advances it to the first human's Kontor.
    pub fn start(assets: &Assets, st: State) -> Self {
        let tables = Tables {
            locations: assets.name_table(names::LOCATIONS),
            verbs: assets.name_table((0xB65A0, 15)),
            preps: assets.name_table((0xB65A0 + 60, 15)),
            means_pl: assets.name_table((0xB4D0C, 15)),
            offices: assets.name_table(names::OFFICES),
            goods: assets.name_table(names::GOODS),
            titles: [assets.name_table(names::TITLES_M), assets.name_table(names::TITLES_F)],
            first: [assets.name_table(names::FIRST_M), assets.name_table(names::FIRST_F)],
            text_ids: (72..106).chain(1407..1441).map(|n| (n, assets.text_id(n).iter().filter_map(|&b| crate::input::from_cp437(b)).collect())).collect(),
            chronicle: assets.exe_bytes(0xB518C, 4 * 100).chunks(4).map(|c| 0x80000 + u32::from_le_bytes(c.try_into().unwrap())).collect(),
        };
        let cfg = |o: usize, default| assets.config.borrow().as_ref().map_or(default, |c| c.raw[o]);
        let mut st = st;
        st.house = assets.prefs.borrow().house();
        let mut g = Self {
            st,
            undo: None,
            seed: None,
            midi_problem: None,
            view: Default::default(),
            previews: vec![],
            tables,
            branch: None,
            room: None,
            popups: VecDeque::new(),
            entered: false,
            sounds: vec![],
            ambience: vec![],
            pres_rng: 0x2545_F491,
            duel_fx: Default::default(),
            fx_due: vec![],
            spoken: None,
            mv_pic: 0x199,
            book_shown: [true, true, true, false, false, false, false],
            ablass_city: 0,
            spot_click: None,
            scores_tt: (0, 0),
            report_year: None,
            tree_bars: vec![],
            hover: Hover { item: None, off: false },
            gold_hot: false,
            tip: Rest { at: (-1, -1), ms: 0 },
            unvisited: true, // a loaded game starts in a turn with no branch visited yet
            tree_rival: None,
            tree_rivals: vec![],
            amts: [0; 4],
            page: vec![],
            bribing: false,
            sel: None,
            sel_menu: None,
            form_icons: vec![],
            trans_pic: (Menu::Quit, 0),
            score_bars: vec![],
            ledger: vec![],
            log: vec![],
            stats: vec![],
            clip: None,
            branch_costs: vec![],
            award_song: 7,
            herald_song: None,
            priv_holder: 0xFF,
            priv_page: 0,
            priv_cost: 0,
            priv_city: 0,
            priv_n: 0,
            lute_song: None,
            jury_song: 0x0B,
            ert_reveal: (0, 0),
            tactic_stop: vec![],
            tactic_back: None,
            tactic_held: None,
            kontor_left: false,
            room_song: None,
            reveal: None,
            revealed: None,
            disaster: 0,
            court_len: 0,
            skip_lot: None,
            prices: vec![],
            bribe: 0,
            entry: TextEntry { buf: vec![], max: 20 },
            cradles: vec![],
            church: 0,
            apply_rivals: vec![],
            before: None,
            held: vec![],
            turn_of: None,
            owned: vec![],
            gone: vec![],
            scroll: ReportScroll::default(),
            turn_end: TurnEnd::default(),
            timers: Timers::default(),
            cfg: Cfg {
                opts: u32::from_le_bytes([cfg(0x17D, 0xFF), cfg(0x17E, 0xFF), cfg(0x17F, 0xFF), cfg(0x180, 0xFF)]),
                vol: [cfg(0x194, 127), cfg(0x195, 127), cfg(0x278, 175)],
                text_speed: cfg(0xF3, 2).min(5),
                end: cfg(0x17D, 0xFF),
                announce: cfg(0x17E, 0xFF) & 1 != 0,
                black_box: cfg(0x273, 0) != 0,
            },
            save_edit: None,
            remote: false,
            pending: None,
            amount: 0,
        };
        // Battles need the battlefield layouts; the sim reports `BattlePending` without them.
        if g.st.szenario.is_empty() {
            g.st.szenario = assets.read("SZENARIO.DAT").unwrap_or_else(|e| {
                eprintln!("SZENARIO.DAT: {e}");
                vec![]
            });
        }
        g.run_cmd(assets, None, vec![]);
        g
    }

    fn sim(&mut self, assets: &Assets, cmd: Command) {
        self.run_cmd(assets, Some(cmd), vec![]);
    }

    /// Runs `cmd` (or `State::run`) on a copy of the state with `answers`; commits on success,
    /// or parks it in `pending` and asks the next question.
    fn run_cmd(&mut self, assets: &Assets, cmd: Option<Command>, answers: Vec<u32>) {
        if self.popups.is_empty() {
            self.report_year = None;
        }
        let mut st = self.st.clone();
        let y0 = st.year;
        let mut ch = Scripted { answers: &answers, pos: 0, log: vec![], auto: vec![], stop: std::mem::take(&mut self.tactic_stop), early: vec![] };
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match &cmd {
            Some(c) => st.apply(c.clone(), &mut ch),
            None => st.run(&mut ch),
        }));
        if let Some((last, ask)) = ch.auto.last().cloned() {
            if let Err(e) = r
                && !e.is::<NeedAnswer>()
            {
                std::panic::resume_unwind(e);
            }
            // a fight went on without the player's say: show it and hold at its last tactic question, so a hotkey
            // can still go back to any activation (rules-44 §2); nothing of this run is kept
            for (at, q) in &ch.auto {
                match self.popups.iter_mut().find_map(|p| if let Popup::Battle(v) = p { v.live.then_some(v) } else { None }) {
                    Some(v) => v.extend(q, *at),
                    None => self.popups.push_front(Popup::Battle(Box::new(self.battle_view(assets, q, *at)))),
                }
            }
            let mut answers = answers;
            answers.resize(last, 0);
            self.pending = Some(Pending { cmd, answers, ask });
            self.timers.ask = 0;
            return;
        }
        match r {
            Ok(mut ev) => {
                let old = std::mem::replace(&mut self.st, st);
                if self.st.year != y0 {
                    self.report_year = Some(y0);
                }
                // the turn-end windows already shown before a question (`Choices::show`) are not shown again
                let n = std::mem::take(&mut self.turn_end.early_shown).min(ev.len());
                self.turn_end.early_title = None;
                ev.drain(..n);
                self.turn_of = (old.current < NOBODY).then_some(old.current as usize);
                self.before = Some(old.persons);
                self.report(assets, ev, ch.log);
                (self.before, self.turn_of, self.turn_end.pending_cash) = (None, None, None);
                self.church = 0;
            }
            Err(e) => match e.downcast::<NeedAnswer>() {
                Ok(q) => {
                    // turn-end windows the original shows before this question: up to the first battle, whose
                    // replay is still in the uncommitted state
                    let upto = ch.early.iter().position(|e| matches!(e, SimEvent::Battle { .. })).unwrap_or(ch.early.len());
                    let mut early_popups = 0;
                    if upto > self.turn_end.early_shown {
                        let new: Vec<SimEvent> = ch.early[self.turn_end.early_shown..upto].to_vec();
                        if let Some(c) = new.iter().rev().find_map(|e| match *e {
                            SimEvent::Bill { cash, .. } | SimEvent::TurnEndCash { cash, .. } => Some(cash),
                            _ => None,
                        }) {
                            self.turn_end.pending_cash = Some(c);
                        }
                        self.turn_end.early_shown = upto;
                        self.turn_end.early_title = new.iter().rev().find_map(|e| if let SimEvent::Title { person, title, .. } = e { Some((*person as usize, *title)) } else { None }).or(self.turn_end.early_title);
                        // they go before whatever was already waiting, in their own order
                        let waiting: Vec<Popup> = self.popups.drain(..).collect();
                        self.turn_end.reporting_early = true;
                        self.report(assets, new, vec![]);
                        self.turn_end.reporting_early = false;
                        early_popups = self.popups.len();
                        self.popups.extend(waiting);
                    }
                    if let Ask::BattleIntro { .. } = &q.0 {
                        // the field opens with the intro captions; the last click answers (rules-50 §1.2)
                        let v = self.battle_view(assets, &q.0, answers.len());
                        // after the turn-end windows shown just before it
                        self.popups.insert(early_popups, Popup::Battle(Box::new(v)));
                        self.pending = Some(Pending { cmd, answers, ask: q.0 });
                        self.timers.ask = 0;
                        return;
                    }
                    if let Ask::Vote { elector, ref candidates, for_, loc, seat, religion, ref rivals, privileged, ref votes } = q.0 {
                        // rules-15 §3.4: the vote is asked over the election screen, after the votes so far
                        let o = match loc { 0..=9 => seat as usize, 10..=12 => seat as usize + 10, _ => seat as usize + 23 };
                        let pic = Self::place_picture(loc, mad_sim::career::is_church_office(o), religion);
                        let view = self.election_screen(assets, (loc, seat), pic, candidates, rivals, privileged, votes, None, Some((elector, for_)));
                        match self.popups.iter_mut().find_map(|p| if let Popup::Election(el) = p { (el.key == view.key).then_some(el) } else { None }) {
                            Some(el) => el.continue_with(view),
                            None => self.popups.push_back(Popup::Election(Box::new(view))),
                        }
                        self.pending = Some(Pending { cmd, answers, ask: q.0 });
                        self.timers.ask = 0;
                        return;
                    }
                    if let Ask::OccupyCastle { attacker, defender, verdict, .. } = q.0 {
                        // rules-59 §2: the report's first page (title, verdict) comes before the question in its window
                        let head = self.battle_report_head(assets, attacker, defender, verdict);
                        if let Some(v) = self.popups.iter_mut().find_map(|p| if let Popup::Battle(v) = p { v.live.then_some(v) } else { None }) {
                            v.add_captions(vec![(battle::REPORT_RECT, head, true)]);
                        }
                    }
                    if let Ask::Tactics { person, .. } = &q.0 {
                        // the tactic menu lives on the battlefield, not in a form
                        // only the hotkey's question gets here: its frames are already shown
                        let name = self.person_name(*person);
                        let at = answers.len();
                        // the other side's queued question of this activation still to come (rules-73 §3.3)
                        self.tactic_stop = ch.stop.iter().copied().filter(|&s| s > at).collect();
                        match self.popups.iter_mut().find_map(|p| if let Popup::Battle(v) = p { v.live.then_some(v) } else { None }) {
                            Some(v) => v.open_menu(&q.0, name),
                            None => {
                                let mut v = self.battle_view(assets, &q.0, at);
                                v.open_menu(&q.0, name);
                                self.popups.push_front(Popup::Battle(Box::new(v)));
                            }
                        }
                        self.pending = Some(Pending { cmd, answers, ask: q.0 });
                        self.timers.ask = 0;
                        return;
                    }
                    if let Ask::PreFight { lines, q: pq, frames, .. } = &q.0 {
                        let (caps, page) = self.prefight_pages(assets, lines);
                        let at = answers.len();
                        let view = match self.popups.iter_mut().find_map(|p| if let Popup::Battle(v) = p { v.live.then_some(v) } else { None }) {
                            Some(v) => {
                                v.extend(&q.0, at);
                                Some(v)
                            }
                            None if !frames.is_empty() => {
                                self.popups.push_front(Popup::Battle(Box::new(self.battle_view(assets, &q.0, at))));
                                let Some(Popup::Battle(v)) = self.popups.front_mut() else { unreachable!() };
                                Some(v)
                            }
                            None => None,
                        };
                        let waits = match view {
                            Some(v) => {
                                v.add_captions(caps);
                                v.caption_open()
                            }
                            // no field (a human only owns a helper): plain windows that close on a click
                            None => {
                                for (r, src, _) in caps {
                                    self.popups.push_back(Form::new(&src).popup_at(r));
                                }
                                false
                            }
                        };
                        if *pq == mad_sim::fight::Parley::None {
                            if !waits {
                                let mut answers = answers;
                                answers.push(0);
                                return self.run_cmd(assets, cmd, answers);
                            }
                            self.pending = Some(Pending { cmd, answers, ask: q.0 });
                            self.timers.ask = 0;
                            return;
                        }
                        self.page = page;
                        // a commit clears its row's amount, the others keep theirs (rules-52 §3)
                        match (pq, answers.last()) {
                            (mad_sim::fight::Parley::Bribe { .. }, Some(&a)) if a > 0 && self.bribing => self.amts[((a - 1) >> 20) as usize & 3] = 0,
                            _ => self.amts = [0; 4],
                        }
                        self.bribing = matches!(pq, mad_sim::fight::Parley::Bribe { .. });
                    }
                    if let Ask::ContinueAfterMission { person, song } = q.0 {
                        if song != 0 {
                            self.lute_song = Some(song);
                        }
                        for scene in self.mission_success_scenes(assets, person as usize) {
                            self.popups.push_back(scene);
                        }
                    }
                    self.church_before(assets, &q.0);
                    if let Ask::Match { target, .. } = q.0 {
                        let intro = self.kupplerin_intro(assets, target as usize);
                        self.popups.push_back(Popup::Choice { rect: [10, 360, 620, 90], src: intro, items: vec![], acts: vec![], menu: Some(Menu::Kupplerin), gems: false });
                    }
                    if matches!(q.0, Ask::AuctionTick { blow: true, .. }) {
                        self.sounds.push(0x4B); // the hammer blow (rules-25 §1.3)
                    }
                    self.pending = Some(Pending { cmd, answers, ask: q.0 });
                    self.timers.ask = 0;
                    // rules-18 §4, §10: the plea starts at entry 7, the sentence at entry 2
                    self.amount = match self.pending.as_ref().map(|p| &p.ask) {
                        Some(Ask::Plea) => 7,
                        Some(Ask::Sentence { .. }) => 2,
                        _ => 0,
                    };
                    self.bribe = 0;
                    self.open(assets, Menu::Question);
                    // asked during a fight (leader lost, occupy): over the battlefield, which stays for the rest
                    // (the pre-fight window's question waits behind its pages, rules-52)
                    if matches!(self.popups.front(), Some(Popup::Battle(v)) if v.live && !v.caption_open())
                        && let Some(p) = self.popups.pop_back()
                    {
                        self.popups.push_front(p);
                    }
                }
                Err(e) => std::panic::resume_unwind(e),
            },
        }
    }

    /// Ours (`prefs.warnings`): the turn-start warnings of human `h` as one window, none when nothing is due.
    /// No RNG: the debt outlook runs on a copy, the order costs are the order book's forecast.
    fn warnings(&self, assets: &Assets, h: usize) -> Option<Popup> {
        let lines = self.warning_lines(assets, h);
        if lines.is_empty() {
            return None;
        }
        let pr = assets.prefs.borrow();
        let mut f = Form::new(b"$C^ ");
        f.txt(pr.tr("Warnung", "Warning")).raw(b" _$Z$L");
        for l in lines {
            f.txt(&l).raw(b"$N$Z");
        }
        Some(f.popup(assets, 100, 440, None))
    }

    /// Ours (`prefs.warnings`): seizure ahead, loans due, orders over the cash.
    fn warning_lines(&self, assets: &Assets, h: usize) -> Vec<String> {
        let pr = assets.prefs.borrow();
        let mut lines: Vec<String> = vec![];
        if let Some((debt, last)) = self.st.debt_outlook(h) {
            lines.push(pr.tr(&format!("Am Jahresende droht eine Pfändung: die Kasse liegt {} Taler unter dem erlaubten Minus.", dotted(debt)), &format!("A seizure threatens at the year's end: the cash is {} Taler below the allowed overdraft.", dotted(debt))).to_string());
            // ours (`prefs.debt_mercy`): the last branch is never seized, the creditors' jury judges instead
            if last && self.st.house.debt_mercy {
                lines.push(pr.tr("Die letzte Niederlassung bleibt Euch; es urteilen dann die Geschworenen.", "Your last branch stays yours; the jury judges instead.").to_string());
            } else if last {
                lines.push(pr.tr("Dabei kann Eure letzte Niederlassung verloren gehen!", "Your last branch may be taken!").to_string());
            }
        }
        for i in self.st.heap.all(56, h as u8, mad_sim::heap::ANY) {
            let r = &self.st.heap.recs[i];
            if r[3] <= 1 {
                let (who, amount, year) = (self.pref(r[4], 1, 3), dotted(mad_sim::heap::r32(r, 5)), self.st.year + r[3] as u16);
                lines.push(pr.tr(&format!("Der Kredit über {amount} Taler bei {who} wird {year} fällig."), &format!("The loan of {amount} Taler from {who} falls due in {year}.")).to_string());
            }
        }
        let cost: i32 = self.st.props_of(h, mad_sim::state::KIND_BRANCH).map(|b| self.order_cost(b)).sum();
        let cash = self.st.persons[h].cash();
        if cost > cash {
            lines.push(pr.tr(&format!("Die bestätigten Aufträge kosten {} Taler, in der Kasse sind {}.", dotted(cost), dotted(cash)), &format!("The confirmed orders cost {} Taler, the cash is {}.", dotted(cost), dotted(cash))).to_string());
        }
        lines
    }

    /// Writes the options back into CONFIG.DAT (`0x421A0`, rules-44 §1): option dword, text speed, volumes, film size.
    fn store_config(&self, assets: &Assets) -> std::io::Result<()> {
        let (opts, speed, vol, film) = (self.cfg.opts, self.cfg.text_speed, self.cfg.vol, self.cfg.black_box as u8);
        assets.write_config(|raw| {
            raw[0x17D..0x181].copy_from_slice(&opts.to_le_bytes());
            raw[0xF3] = speed;
            (raw[0x194], raw[0x195], raw[0x278], raw[0x273]) = (vol[0], vol[1], vol[2], film);
        })
    }

    /// Ours: the slot-5 autosave and CONFIG.DAT, as `Spiel beenden` and closing the window leave the game.
    fn save_on_exit(&self, assets: &Assets) {
        if let Err(e) = self.with_preview(assets, assets.write_save(5, &self.st.to_game_dat())).map(drop).and_then(|()| self.store_config(assets)) {
            eprintln!("autosave: {e}");
        }
    }

    /// Ours (Extras "Spielstand-Vorschau"): with the option on, the preview next to a save just written. A preview
    /// that cannot be written is only logged: the save itself stands.
    fn with_preview(&self, assets: &Assets, save: std::io::Result<std::path::PathBuf>) -> std::io::Result<std::path::PathBuf> {
        if let Ok(p) = &save
            && assets.prefs.borrow().save_preview
        {
            let blank = vec![0; crate::preview::TW * crate::preview::TH * 3];
            let view = self.view.borrow();
            if let Err(e) = crate::preview::write(p, &self.st, view.as_deref().unwrap_or(&blank), crate::preview::now()) {
                eprintln!("preview {}: {e}", p.display());
            }
        }
        save
    }

    /// `%kN<n>` of docs/re/rules-12 §1.5: case `k` (1 nominative .. 4 accusative), form `n` 0..6.
    /// The castle or camp property at place `k` (location 14 + k).
    pub(super) fn place_prop(&self, k: u8) -> Option<usize> {
        (0..mad_sim::state::PROPS).find(|&q| self.st.props[q].loc() == 14 + k && matches!(self.st.props[q].kind(), mad_sim::state::KIND_CASTLE | mad_sim::state::KIND_CAMP))
    }

    fn pref(&self, p: u8, k: u8, n: u8) -> String {
        let pi = p as usize;
        if pi >= self.st.persons.len() {
            return "Niemand".into();
        }
        let pr = self.shown(pi);
        let g = (pr.gender() & 1) as usize;
        let title_no = self.title_of(pi);
        let name = self.first_name(pi);
        let name = if k == 2 { genitive(&name) } else { name };
        let title = self.tables.titles[g].get(title_no.min(9)).cloned().unwrap_or_default();
        // untitled "Herr" takes an n outside the nominative
        let tx = if k != 1 && title_no == 0 { format!("{title}n") } else { title };
        // plain spaces: the original breaks inside person references (live A/B: "…Euch, Herrn / anna,", "Ratsherr in /
        // Bergstedt"); the earlier no-break reading came from the old wrap rule (rules-47 §8 explains that capture)
        const NB: char = ' ';
        let tn = format!("{tx}{NB}{name}");
        let place = {
            let b = pr.0[0x0E];
            let pre = ["aus", "zu", "von", "von und zu"][(b >> 6) as usize];
            format!("{tn}{NB}{pre}{NB}{}", self.loc(b & 0x3F))
        };
        let has_office = pr.idx() != 15;
        let office = if has_office {
            let o = mad_sim::laws::global_office(pr);
            let noun = if g == 1 { self.assets_text_id(1407 + o as u32) } else { self.assets_text_id(72 + o as u32) };
            format!("{noun}{NB}in{NB}{}", self.loc(pr.loc()))
        } else {
            format!("ohne{NB}Amt")
        };
        let office_name = if has_office {
            let o = mad_sim::laws::global_office(pr);
            format!("{}{NB}{name}", if g == 1 { self.assets_text_id(1407 + o as u32) } else { self.assets_text_id(72 + o as u32) })
        } else {
            name.clone()
        };
        match n {
            0 => name,
            1 => tn,
            2 => place,
            3 => office_name,
            4 => office,
            5 => format!("{tn}, {office}"),
            _ => format!("{place}, {office}"),
        }
    }

    /// `%kE` (k 1..4, count n, transporter type) and, with k = 5, `%1u` of one: "Eure 5 Karren", "Euren Karren", "ein Karren".
    fn transporters(&self, assets: &Assets, k: u8, n: u8, typ: u8) -> String {
        let id = 19 + typ as u32;
        let gender = match id { 20 | 23 => 2, 24 => 1, _ => 0 };
        let s = |b: Vec<u8>| -> String { b.iter().filter_map(|&c| crate::input::from_cp437(c)).collect() };
        if k == 5 {
            return format!("{} {}", s(assets.text_id(3 + gender)), s(assets.text_id(id)));
        }
        let row = (k as u32 - 1) % 4;
        if n == 1 {
            format!("{} {}", s(assets.text_id(row * 107 + 6 + gender)), s(assets.text_id(row * 107 + id)))
        } else {
            let prow = (k as u32 + 3) * 107;
            format!("{} {n} {}", s(assets.text_id(prow + 6 + gender)), s(assets.text_id(prow + id)))
        }
    }

    /// `%kW` (rules-12 §1.7): article, condition adjective, ending, noun and extension clause of a residence word.
    fn wform(&self, assets: &Assets, k: u8, word: u16) -> String {
        const GENDER: [u32; 10] = [1, 1, 2, 2, 2, 1, 0, 1, 1, 2];
        let level = (word & 0x1F).min(9) as u32;
        let ext = (word >> 5) & 7;
        let cond = ((word >> 8) / 21).min(4) as usize;
        let row = ((k as u32).saturating_sub(1)) % 4;
        let g = GENDER[level as usize];
        let id = |base: u32| assets.text_id(row * 107 + base);
        let s = |b: Vec<u8>| -> String { b.iter().filter_map(|&c| crate::input::from_cp437(c)).collect() };
        let article = s(id((if k <= 4 { 6 } else { 3 }) + g));
        let adj = assets.name_table((0xB6F8C, 5)).get(cond).cloned().unwrap_or_default();
        let ending = s(id(16 + g));
        let noun = s(id(58 + level));
        let clause = ["", " mit Park", " mit Nebengebäuden", " mit Park und Nebengebäuden", " mit weitläufigen Ländereien", " mit Park und weitläufigen Ländereien", " mit Nebengebäuden und weitläufigen Ländereien", " mit Park, Nebengebäuden und weitläufigen Ländereien"][ext as usize];
        format!("{article} {adj}{ending} {noun}{clause}")
    }

    fn assets_text_id(&self, n: u32) -> String {
        self.tables.text_ids.get(&n).cloned().unwrap_or_default()
    }

    fn person_name(&self, p: u8) -> String {
        let p = p as usize;
        if p >= self.st.persons.len() {
            return "Niemand".into();
        }
        let pr = self.shown(p);
        let title = &self.tables.titles[(pr.gender() & 1) as usize][self.title_of(p).min(9)];
        format!("{title} {}", self.first_name(p))
    }

    /// The title index of `p` as the screen shows it: a title awarded among the turn-end events shown before an open
    /// question counts already (`early_title`), else the held or current person's.
    fn title_of(&self, p: usize) -> usize {
        self.turn_end.early_title.filter(|e| e.0 == p).map_or(self.shown(p).title() as usize, |e| e.1 as usize)
    }

    /// First name: the player's typed name, or the EXE table entry of a computer person.
    fn first_name(&self, p: usize) -> String {
        if let Some(g) = self.gone.iter().find(|g| g.0 == p) {
            return g.2.clone();
        }
        let pr = &self.st.persons[p];
        if pr.human() {
            self.st.name_str(pr.name() as usize)
        } else {
            self.tables.first[(pr.gender() & 1) as usize].get(pr.name() as usize).cloned().unwrap_or_else(|| format!("Nr. {p}"))
        }
    }

    /// The credits screen; its picture and first line are drawn from the game RNG (rules-38 §6).
    fn credits(&mut self, ctx: &mut Ctx) -> Next {
        let (pic, idea) = (self.st.r(3), self.st.r(2));
        Next::Go(Box::new(super::credits::Credits::new(ctx.assets, pic, idea)))
    }

    /// The click wait the front popup is in (rules-41 §3: pages and captions closed by a click), keyed so that
    /// the next page or caption starts a new wait; `None` for menus, films, battles and self-closing captions.
    fn wait_key(&self) -> Option<(usize, usize)> {
        // the Kreditbuch with no loan has no item and waits with the wheel; with a loan its `%j` icons make it a menu
        // and the arrow shows (live 2026-12-15, `longrun/live-2026-12b/kb3.png`, `kb6.png`)
        if self.popups.is_empty() && self.room == Some(Room::Kreditbuch) {
            let h = self.me()?;
            return self.st.heap.all(56, h as u8, mad_sim::heap::ANY).is_empty().then_some((0, 3000));
        }
        let inner = match self.popups.front()? {
            Popup::Report(_) | Popup::YearReport(_) | Popup::Chronicle(_) if self.scroll.s < self.scroll.target => return None,
            Popup::Report(_) | Popup::YearReport(_) | Popup::Chronicle(_) => self.scroll.bottom as usize,
            // "Nächster Spieler" waits with the wheel too (live 2026-12-14, 4 to 24 s after it opened)
            Popup::Award(_) | Popup::Bill(..) | Popup::Will(_) | Popup::Ertraege { .. } | Popup::NextPlayer(_) => 0,
            Popup::Scene { boxes, .. } | Popup::Court { boxes, .. } if hold_of(&boxes[0].1).is_none() && !menu_caption(&boxes[0].1) => boxes.len(),
            // the election's click steps (candidate lines, result) show the wheel; votes and the prompt do not (live A/B)
            Popup::Election(el) if el.steps.get(el.pos).is_some_and(|st| !st.timed && !st.ask) => 1000 + el.pos,
            Popup::Battle(v) if let Some(k) = v.click_wait() => 2000 + k,
            _ => return None,
        };
        Some((self.popups.len(), inner))
    }

    /// Rectangle and full text height of a report at the front.
    fn report_geom(&self, assets: &Assets) -> Option<([i32; 4], i32)> {
        let rect = match self.popups.front()? {
            Popup::Report(_) => REPORT_BOX,
            Popup::YearReport(_) | Popup::Chronicle(_) => YEAR_BOX,
            _ => return None,
        };
        Some((rect, self.popups.front()?.window(assets, &[])?.laid.height))
    }

    /// Identity of a report popup (its line buffer), so the scroll state follows the popup and not the queue length.
    fn report_key(p: &Popup) -> usize {
        match p {
            Popup::Report(l) | Popup::YearReport(l) => l.as_ptr() as usize,
            Popup::Chronicle(src) => src.as_ptr() as usize,
            _ => 0,
        }
    }

    /// Identity of a bill, report or scene popup (its buffer), for `owned` and `gone`.
    fn owner_key(p: &Popup) -> usize {
        match p {
            Popup::Bill(src, _) => src.as_ptr() as usize,
            Popup::Scene { boxes, .. } => boxes.as_ptr() as usize,
            _ => Self::report_key(p),
        }
    }

    /// The player the banner and the cash show: the owner of a finished turn's window in front, else the current one.
    fn banner_person(&self) -> Option<usize> {
        let k = self.popups.front().map_or(0, Self::owner_key);
        self.owned.iter().find(|o| k != 0 && o.0 == k).map(|o| o.1).or_else(|| self.me())
    }

    /// Scroll offset of report `p` (0 before its state exists).
    fn scroll_of(&self, p: &Popup) -> i32 {
        if self.scroll.key == Self::report_key(p) { self.scroll.s } else { 0 }
    }

    /// A new report at the front starts at its first view.
    fn scroll_sync(&mut self, assets: &Assets) {
        let key = self.popups.front().map_or(0, Self::report_key);
        // the key is the line buffer's address: forget it while no report is in front, so a report allocated where a
        // closed one was is still new (the siege window after its question came up unscrolled)
        if self.report_geom(assets).is_none() {
            self.scroll.key = 0;
        }
        if let Some(([.., h], _)) = self.report_geom(assets)
            && self.scroll.key != key
        {
            self.scroll = ReportScroll { s: 0, target: 0, bottom: 12 + 24 * ((h - 12) / 24), key };
            // a window that goes on from an earlier one of the same turn end opens where that one ended and lets the
            // next window of lines in from there
            if let Some((k, n)) = self.turn_end.continued
                && k == key
                && let Some(Popup::Report(lines)) = self.popups.front()
            {
                let total = self.report_geom(assets).map_or(0, |g| g.1);
                let shown = report_window(assets, &lines[..n.min(lines.len())]).laid.height;
                let max_s = (total - h).max(0);
                // where the question window before it scrolled to (`Popup::window`), so the switch does not jump
                let s = (shown - h).clamp(0, max_s);
                // the answer is a click wait: the lines after it come in until the next would pass shown + h − 24
                // (rules-42 §1 wait test; live A/B 2026-11-22, siege: the menu's last line stays at the top)
                let bottom = shown + 24 * ((h - 24) / 24);
                self.scroll = ReportScroll { s, target: (bottom - h).clamp(s, max_s), bottom, key };
            }
        }
    }

    /// A click on a report: ignored while it scrolls, lets the next window of lines in, or `false` at the end.
    fn scroll_on(&mut self, assets: &Assets) -> bool {
        self.scroll_sync(assets);
        let Some(([.., h], total)) = self.report_geom(assets) else { return false };
        if self.scroll.s < self.scroll.target {
            return true;
        }
        if self.scroll.bottom >= total {
            return false;
        }
        // the line just finished ends at the window bottom, no margin (rules-42 §1; live 1600 chronicle A/B)
        let max_s = (total - h).max(0);
        self.scroll.bottom += 24 * (h / 24);
        self.scroll.target = (self.scroll.bottom - h).clamp(0, max_s);
        true
    }

    /// `%f`: "Gegenspieler", "Gegenspielerin" for a woman (rules-12 §1.6).
    fn gegenspieler(&self, p: u8) -> String {
        format!("Gegenspieler{}", if self.st.persons[p as usize].gender() & 1 == 1 { "in" } else { "" })
    }

    /// `%kF` for (a, b), b = 0xFF none (rules-12 §1.6).
    fn fpair(&self, a: u8, b: u8, k: u8) -> String {
        if b == 0xFF {
            return match k { 0 => self.pref(a, 4, 5), 1 => self.pref(a, 1, 1), 2 => self.pref(a, 4, 0), _ => self.pref(a, 1, 4) };
        }
        let (rb, f) = (self.pref(b, 2, 0), self.gegenspieler(a));
        match k {
            0 => format!("{}, {rb} {f}", self.pref(a, 4, 3)),
            1 => format!("{}, {rb} {f},", self.pref(a, 1, 0)),
            2 => format!("{}, {rb} {f}", self.pref(a, 4, 0)),
            _ => format!("{rb} {f}"),
        }
    }

    /// A person as the screen shows it now (`held`), else as the state has it.
    fn shown(&self, p: usize) -> &Person {
        self.held.iter().find(|h| h.0 == p).map(|h| &h.1).or_else(|| self.gone.iter().find(|g| g.0 == p).map(|g| &g.1)).unwrap_or(&self.st.persons[p])
    }

    fn rank(&self, p: usize) -> String {
        let pr = self.shown(p);
        let office = self.office(pr.loc(), pr.idx());
        if office.is_empty() { "ohne Amt".into() } else { format!("{office} in {}", self.loc(pr.loc())) }
    }

    fn loc(&self, l: u8) -> &str {
        self.tables.locations.get(l as usize).map_or("?", String::as_str)
    }

    fn good(&self, g: u8) -> &str {
        self.tables.goods.get(g as usize).map_or("?", String::as_str)
    }

    /// Office name for (location, index within level), via the global index (rules-00 §offices).
    fn office(&self, loc: u8, idx: u8) -> String {
        if idx == 15 {
            return String::new();
        }
        let base = match loc {
            0..=9 => 0,
            10..=12 => 10,
            _ => 23,
        };
        self.tables.offices.get(base + idx as usize).cloned().unwrap_or_default()
    }

    /// Office title for a holder: the table holds the male form.
    fn office_of(&self, p: usize) -> String {
        let pr = &self.st.persons[p];
        let m = self.office(pr.loc(), pr.idx());
        if pr.gender() == 0 {
            m
        } else if m == "Ratsherr" {
            "Ratsfrau".into()
        } else if m == "Kämmerer" {
            "Kämmerin".into()
        } else {
            format!("{m}in")
        }
    }

    fn me(&self) -> Option<usize> {
        (self.st.current < NOBODY).then_some(self.st.current as usize)
    }

    /// §9.1: `$t$|$H$3<$R%s, A.D. %l$|$C$(%1N1, %1N4$)$g$d` with values filled in.
    /// Fills an EXE format's `%` codes in order from `args` (`%kNn` person, `%o` place, `%s` text/place/good,
    /// `%d` dotted number, `%w`/`%l` plain number, `%v` swallowed).
    fn exe_fmt(&self, assets: &Assets, src: &[u8], args: &[mad_sim::WArg]) -> Vec<u8> {
        use mad_sim::WArg;
        let (mut out, mut it, mut i) = (vec![], args.iter(), 0);
        while i < src.len() {
            if src[i] != b'%' || src.get(i + 1) == Some(&b'%') {
                let n = if src[i] == b'%' { 2 } else { 1 };
                out.extend_from_slice(&src[i..i + n]);
                i += n;
                continue;
            }
            let rest = &src[i + 1..];
            let (code, len) = match rest {
                [k @ b'0'..=b'9', b'N', n @ b'0'..=b'9', ..] => ((*k - b'0', *n - b'0'), 4),
                [c, ..] => ((*c, 0xFF), 2),
                [] => ((0, 0), 1),
            };
            if matches!(code.0, b'a' | b'm' | b'M') && code.1 == 0xFF {
                // items stay for the form (`%a` bullet, `%m` item); their arguments are the form's own
                out.extend_from_slice(&src[i..i + len]);
                i += len;
                continue;
            }
            let a = if code.0 == b'v' { None } else { it.next() };
            out.extend(match (code, a) {
                ((k, n), Some(WArg::P(p))) if n != 0xFF => t(&self.pref(*p, k, n)),
                // `%q`: sein / ihr of the person (rules-12 §2)
                ((b'q', _), Some(WArg::P(p))) => t(if self.st.persons.get(*p as usize).is_some_and(|q| q.gender() & 1 == 1) { "ihr" } else { "sein" }),
                (_, Some(WArg::Loc(l))) => t(self.loc(*l)),
                (_, Some(WArg::Id(id))) => assets.text_id(*id),
                (_, Some(WArg::Good(g))) => t(self.good(*g)),
                (_, Some(WArg::Word(addr, k))) => t(assets.name_table((*addr, *k as usize + 1)).get(*k as usize).map_or("", String::as_str)),
                ((b'd', _), Some(WArg::Num(v))) => t(&dotted(v)),
                (_, Some(WArg::Num(v))) => t(&v.to_string()),
                _ => vec![],
            });
            i += len;
        }
        out
    }

    /// The year the banners show: while the turn-end and year-end windows of a year change are open
    /// they still belong to the old year (live A/B: the bill reads "Ereignisse, A.D. 1600").
    fn shown_year(&self) -> u16 {
        match self.report_year {
            Some(y) if self.popups.front().is_some_and(|p| matches!(p, Popup::Bill(..) | Popup::Report(_) | Popup::YearReport(_) | Popup::Chronicle(_) | Popup::Award(_))) => y,
            _ => self.st.year,
        }
    }

    /// Per-frame delay of the bank animations: `delay_ticks(n)` waits whole 54.9 ms BIOS ticks of the DOS clock
    /// (rules-25 §3, rules-01 §5): duel/auction n 5 → 1 tick, verdict n 10 → 2, witness n 12 and plea n 15 → 3.
    fn frame_ms(pic: u16, anim: Option<(usize, usize)>) -> u32 {
        const TICK: u32 = 55;
        match (pic, anim) {
            (0xC6, Some((100, 133))) => 2 * TICK,
            (0xC6, _) => 3 * TICK,
            _ => TICK,
        }
    }

    /// Whether the item under `pos` is a number field (auto-repeat target).
    /// Ours (`prefs.skip_trial`, "Szenen überspringen"): whether the front popup is a court presentation or part of the
    /// funeral, an election or a dismissal that can be skipped. Court: the charge on the
    /// stairs, the court room up to (not including) the verdict animation, the creditors' jury before its outcome.
    fn skippable(&self, p: &Popup) -> bool {
        match p {
            // elections and dismissals (rules-15 §3): the result is in the sim already; only the human's open vote
            // prompt stays (Space runs up to it, `skip_scenes`)
            Popup::Election(el) => !self.live_vote(el) || el.pos + 1 < el.steps.len(),
            // the finished election and dismissal scenes are the ones holding a person (`held`)
            Popup::Scene { boxes, .. } if self.held.iter().any(|h| h.2 == Held::Scene(boxes.as_ptr() as usize)) => true,
            Popup::Scene { pic: 0xC1, .. } => true,
            Popup::Court { pic: 0xC6, anim, figures, .. } => *anim != Some((100, 133)) && !figures.is_empty(),
            Popup::Court { pic: 0x193..=0x19F, .. } => true,
            // the funeral (rules-17 §4, §5): candle film (song 9), gravestone, mourners, testament, notary
            Popup::Film(f) => f.song == Some(9),
            Popup::Scene { pic: 0xC7 | 0xC8, .. } | Popup::Will(_) => true,
            _ => false,
        }
    }

    /// Ours (`prefs.skip_trial`): drop the court popups in front up to the verdict. Only popups go; the sim's state,
    /// draws and the questions (asked before the scene is queued) are untouched. Returns whether anything was dropped.
    fn skip_scenes(&mut self) -> bool {
        let mut any = false;
        while self.popups.front().is_some_and(|p| self.skippable(p)) {
            if let Some(Popup::Election(el)) = self.popups.front()
                && self.live_vote(el)
            {
                let Some(Popup::Election(el)) = self.popups.front_mut() else { unreachable!() };
                (el.pos, el.ms) = (el.steps.len() - 1, 0);
                return true;
            }
            self.popups.pop_front();
            any = true;
        }
        any
    }

    /// The contest discipline's superlative (0xB5D58, 10 entries; rules-13 §3.1: goods 10..14 get none in the
    /// original). Ours (`prefs.contest_names`): names for those five.
    fn superlative(assets: &Assets, good: u8) -> String {
        const OURS: [&str; 5] = ["Das reinste", "Das feinste", "Das edelste", "Der schärfste", "Die besten"];
        match assets.name_table((0xB5D58, 10)).get(good as usize) {
            Some(s) => s.clone(),
            None if assets.prefs.borrow().contest_names => OURS.get((good as usize).wrapping_sub(10)).map_or("", |s| s).to_string(),
            None => String::new(),
        }
    }

    fn spot_label(&self, assets: &Assets, spot: Spot, label: u32) -> Vec<u8> {
        let kirche_eintritt = spot == Spot::Kirche && self.me().is_some_and(|h| self.st.persons[h].religion() == 2);
        assets.text(if kirche_eintritt { KIRCHENEINTRITT } else { label })
    }

    /// Origin of the small map `ICON25` (480x360), measured against the original.
    const MAP_AT: (i32, i32) = (80, 60);

    /// Place under the pointer on the Hinterzimmer map: a city (its 50x40 click box scaled by 3/4),
    /// else a county by its outline mask (`ICONH0..H2`), else the principality (13).
    /// rules-29 §2: 25 map-local rects, first match wins (cities, castles/camps, counties, Mittelland).
    fn map_hit(&self, _assets: &Assets, (mx, my): (i32, i32)) -> Option<u8> {
        let (x, y) = (mx - Self::MAP_AT.0, my - Self::MAP_AT.1);
        MAP_RECTS.iter().find(|&&(x1, y1, x2, y2, _)| x >= x1 && x < x2 && y >= y1 && y < y2).map(|r| r.4)
    }

    /// `%4u` of docs/re/rules-12 §1.4: "einen Karren" / "5 Karren" for noun id `id`.
    fn u_form(assets: &Assets, count: i32, id: u32) -> Vec<u8> {
        let w = |n: u32| assets.text_id(n).iter().filter_map(|&c| crate::input::from_cp437(c)).collect::<String>();
        // grammatical gender of the noun (0 m, 1 f, 2 n); the residence names 58..67 by their German genders [UNVERIFIED table]
        let g = match id { 20 | 23 | 60 | 61 | 62 | 67 => 2, 24 | 58 | 59 | 63 | 65 | 66 => 1, _ => 0 };
        t(&if count == 1 { format!("{} {}", w(3 * 107 + 3 + g), w(3 * 107 + id)) } else { format!("{count} {}", w(7 * 107 + id)) })
    }

    /// The line told when a lot is sold (text ids 3037..3040, rules-12 §3.5).
    #[allow(clippy::too_many_arguments)]
    fn sold_line(&self, assets: &Assets, winner: u8, kind: u8, loc: u8, count: u8, typ: u8, word: u16) -> String {
        let w = winner;
        let src = match kind {
            12 if loc != 0xFF => subst(&subst(&subst(&assets.text_id(3037), b"%4N5", &t(&self.pref(w, 4, 5))), b"%4E", &t(&self.transporters(assets, 4, count, typ))), b"%o", &t(self.loc(loc))),
            12 => subst(&assets.text_id(3040), b"%4N5", &t(&self.pref(w, 4, 5))),
            14 => subst(&subst(&subst(&assets.text_id(3038), b"%1N1", &t(&self.pref(w, 1, 1))), b"%8W", &t(&self.wform(assets, 8, word))), b"%s", &t(self.loc(loc))),
            _ => subst(&subst(&assets.text_id(3039), b"%s", &t(self.loc(loc))), b"%4N5", &t(&self.pref(w, 4, 5))),
        };
        plain(&src)
    }
}

#[cfg(test)]
pub(crate) mod tests;
