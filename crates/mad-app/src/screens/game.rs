//! In-game screens driven by `mad-sim`, per `docs/re/formats.md` §9: "Nächster Spieler", the
//! Erträge report, the Kontor with its banner. The Kontor menus (`menus.rs`) and the branch screen
//! (`branch.rs`) have no RE layout yet and are our own framed windows. Gaps: `docs/IMPL-GAPS.md`.

mod battle;
mod branch;
mod menus;
mod report;
mod rooms;
mod tips;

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
fn speech_gain(mut wav: Vec<u8>, v: u32) -> Vec<u8> {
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
    /// the hotkey) and kept here with their answer index, except the one at `stop`, where the hotkey asked for it
    auto: Vec<(usize, Ask)>,
    stop: Option<usize>,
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
        if matches!(q, Ask::Tactics { .. }) && self.pos >= self.answers.len() && self.stop != Some(self.pos) {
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

/// Menus reachable from the Kontor (`menus.rs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Menu {
    /// Privilege dialogs (rules-38 §2): city pick for 9 / 28 / 29, army size for 28 / 29, insurance, the cost
    /// confirmation of a code, law book edit mode of a book, Projekte unterstützen.
    PrivCity(u8),
    PrivArmy(u8),
    Insurance,
    PrivAsk(u8),
    LawEdit(u8),
    Project,
    Spielstand,
    Save,
    Load,
    City(u8),
    Storage(usize),
    Transport(usize, u8),
    Apply,
    /// The applicants for one office (rules-64 §2): (place, idx).
    Applicants(u8, u8),
    Targets(Plot),
    Listener(u8),
    BribeAmount(u8),
    Candles,
    Alms,
    Pray,
    Orders(usize),
    /// Information window of a castle or camp by place index 0..7 (rules-26 §2).
    CastleInfo(u8),
    /// Recruiting, manoeuvre and toll windows of a castle or camp (rules-26 §5.2..§5.4).
    Recruit(usize),
    Manoeuvre(usize),
    Toll(usize),
    /// Condition window of a castle or camp (rules-26 §5.1) and its improvement dialog (`which` 0 security, 1 casemates).
    Expand(usize),
    Improve(usize, u8),
    CastleSell(u8),
    Quit,
    /// The pending sim question (`Game::pending`).
    Question,
    Directors,
    Residence(usize),
    /// Residence sub-lists: buy offers, build levels, extensions.
    ResBuy(usize),
    ResBuild(usize),
    ResExtend(usize),
    ResAuction(usize),
    Director(usize),
    JoinChurch,
    /// Matchmaker intro on `ICONBD` (EXE 0x9D9F9); the offer is the `Ask::Match` question.
    Kupplerin,
    /// Name of a newborn child (EXE 0xBAA4C): the child's name slot.
    Naming(u8),
    /// Konvertieren / Austreten confirmations (EXE 0xA8527, 0xAB732).
    Convert,
    Leave,
    Indulgence,
    /// Fest geben (EXE 0x9DDC4..0x9DF77): size, musicians, branch number among own, years ahead.
    Feast([u8; 4]),
    /// Mein Testament (EXE 0xA9605, rules-05 §7.1).
    Testament,
    /// Law book browser (rules-04b §1.1 mode 3): 0 finance, 1 criminal, 2 church.
    Laws(u8),
    /// Spieloptionen sub-pages (rules-00 option flags, EXE 0xBE845..).
    Options,
    /// Modern options (ours, `prefs.rs`) by page, opened from the bottom of the Optionen window.
    Extras(u8),
    /// Ours: the ledger (page 0 net worth and cash by year, 1 branch results) and the price table (`prefs.ledger`,
    /// `prefs.price_table`).
    Ledger(u8),
    Prices,
    /// Ours (`prefs.shortcuts`): the key list.
    Keys,
    /// Ours (`prefs.event_log`): the session's report lines, newest first, by page (Kontor key L).
    Log(u16),
    /// Ours (`prefs.production_help`): the production help of branch `b` (key H on the branch screen).
    ProdHelp(usize),
    /// The player's privileges (rules-04b §4.1).
    Privileges,
    Music,
    Graphics,
    /// Office tree of one place (rules-04 §2): plot, location, church level.
    Tree(Plot, u8, bool),
}

/// Back-room actions that need a target person (spec 04, rules-04).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Plot {
    Spies,
    Saboteur,
    Blackmail,
    Denounce,
    Bribe,
    /// Privilege 12 / 26 (rules-04b: office tree modes 5 and 6).
    Trial,
    Insult,
    /// Anschwärzen, second step (rules-29 §3 mode 12): the listener for this victim.
    DenounceTo(u8),
    /// A privilege's person pick (rules-29 modes 0, 7, 8, 9): the code; Zwietracht's second victim after the first.
    Priv(u8),
    DiscordTo(u8),
}

impl Plot {
    /// Title verb on the office tree (EXE 0xA2D..: Bestechung, Erpressung, Spionage, Sabotage).
    fn verb(self) -> &'static str {
        match self {
            Plot::Spies => "Spionage",
            Plot::Saboteur => "Sabotage",
            Plot::Blackmail => "Erpressung",
            Plot::Denounce => "Das Opfer", // map mode 11 (rules-29 §3)
            Plot::Bribe => "Bestechung",
            Plot::Trial => "Prozess",
            Plot::Insult => "Beleidigung",
            Plot::DenounceTo(_) => "Anschwärzen",
            Plot::Priv(81) => "Inquisition",
            Plot::Priv(80) => "Das 1. Opfer",
            Plot::Priv(_) => "Wählt",
            Plot::DiscordTo(_) => "Das 2. Opfer",
        }
    }
}

/// Editable numbers and words. Numbers step by the clicked digit's place value, words cycle; the
/// upper half of the item goes up, the lower half down (spec 01).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Field {
    Bribe,
    /// Director budget of a branch (Direktoren window, §10.2).
    Budget(usize),
    /// Amount typed into a sim question (ransom, helper bribe).
    Amount,
    /// Discipline mask of the contest entry (toggle of one bit per click).
    Mask,
    /// Cycling choice of `n` entries in `self.amount`; the flag skips entry 3 (plea, sentence, rules-18 §4, §10).
    Choice(u8, bool),
    Toll(usize),
    Order(usize, u8, OrderField),
    /// A window's own spinner `amts[slot]`, limited to 0..=max.
    Amt(u8, u32),
    /// A privilege setting (rules-38 §2.2): the step goes to the sim as the delta of `code`.
    Priv(u8),
    /// The city of a privilege dialog (9 all, 28 unbesieged, 29 besieged by others), cycling.
    PrivCity(u8),
    /// The number of a privilege dialog (`priv_n`), within lo..=hi.
    PrivN(u32, u32),
    /// Law book edit mode: line i of a book moves by the step (rules-38 §3).
    Law(u8, u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum OrderField {
    Kind,
    Good,
    Workers,
    Means,
    Qty,
    Trans,
    Dest,
    /// Castle/camp order book (rules-07 §3a): type word, target word, troop count of slot j.
    TroopKind,
    TroopTarget,
    Troop(u8),
}

impl Field {
    fn is_word(self) -> bool {
        matches!(self, Field::Choice(..) | Field::Order(_, _, OrderField::Kind | OrderField::Good | OrderField::Trans | OrderField::Dest | OrderField::TroopKind | OrderField::TroopTarget))
    }
}

/// One Spieloptionen setting.
#[derive(Clone, Copy, Debug)]
enum Opt {
    /// Option flag bit (CONFIG.DAT dword 0x17D).
    Flag(u32),
    /// Volume bar (digital, music, speech) by a step.
    Vol(usize, i8),
    Voice,
    Film,
    Scroll,
    /// A modern option (`prefs.rs`), by its key.
    Pref(Pref),
}

/// Keys of the Extras window, in display order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pref {
    Fullscreen,
    IntegerScale,
    Speed,
    Autosave,
    Undo,
    Tooltips,
    Shortcuts,
    Warnings,
    Lang,
    ProductionHelp,
    DebtMercy,
    MoreWorkers,
    SeedChoice,
    SellAll,
    Ledger,
    PriceTable,
    EventLog,
    OrderCopy,
    Confirmations,
    OfficeInfo,
    SkipTrial,
    SkipLot,
    ContestNames,
}

#[derive(Clone, Debug)]
enum Action {
    Close,
    EndTurn,
    /// Ours ("Rückgängig"): back to the state before the last turn end.
    Undo,
    /// "Neuer Spieler" (Spieloptionen): the player creation on the running game.
    NewPlayer,
    Quit,
    GiveUp,
    Open(Menu),
    /// Apply a sim command, then show the menu again (or close).
    Sim(Command, Option<Menu>),
    Step(Field, i32),
    /// Change a Spieloptionen setting, then show its page again.
    Opt(Opt, Menu),
    /// Hire spies on a person: run the command, then the EXE's confirmation (0xBC904).
    Spied(u8, u32),
    /// Evidence overview of a spy contract (EXE 0xBC8BC).
    Evidence(u8),
    /// Blackmail a person (all outcomes are sim message boxes, rules-04 §5.2).
    Blackmail(u8),
    /// Medicus: the doctor's verdict (EXE 0xA1E09, health lines from 0xA1E50).
    Medicus,
    /// The credits without a game save (the mission's quit box, rules-39 §8).
    Credits,
    /// Privileges menu: the other page, or the next holder whose privileges the player may use (rules-38 §1.3, §1.4).
    PrivPage,
    PrivHolder(u8),
    /// Draw the dialog's cost in the sim, then open its confirmation.
    PrivView(u8),
    /// Run privilege `code` with (a, b) for the current holder.
    Priv(u8, i32, i32),
    /// Saboteur offer or, when they already run, the recall dialog (EXE 0xBCA0C / 0xBC994).
    Sabotage(u8, u32),
    ToggleOrder(usize, u8),
    Branch(usize),
    Save(u8),
    Load(u8),
    /// Invest `amount` Taler in recruiting at property `p`, then reopen the window.
    Recruit(usize, u16),
    /// Improve security or casemates of property `p` by `amount`, then reopen the dialog.
    Fortify(usize, u8, u8),
    /// Dismiss men of a slot from the castle screen.
    Dismiss(usize, u8, u8),
    /// Hold a manoeuvre at property `p` and tell which troop type improved.
    Manoeuvre(usize),
    /// Answer to the pending sim question.
    Answer(u32),
    /// Start typing the name of save slot k.
    SaveName(u8),
    /// Select bullet k of the open list (icon 0x74), or clear it when it is selected (rules-34 §3.1, rules-35 §1).
    Select(u32),
    /// An item that does nothing: the gems of menus answered earlier in the same turn-end window.
    Inert,
    /// Confirm with the selected bullet: run the k-th of these actions, nothing without a selection.
    /// (`true`: close when nothing is selected, Wohnsitz bauen; `false`: stay, director and Wohnsitz kaufen)
    WithSel(Vec<Action>, bool),
    /// Two answers at once (the trial investment dialog asks witnesses and court in one window).
    AnswerPair(u32, u32),
    /// Enter a §10 room, or go back to the Kontor (`None`).
    Room(Option<Room>),
    /// Show an EXE string in a window.
    Text(u32),
    /// Show ready EXE text bytes in a window.
    Bytes(Vec<u8>),
    /// A message in a box at the given rect.
    Boxed(Vec<u8>, [i32; 4]),
    /// Ours (pref `sell_all`): sell every branch's stock locally, one `SellStock` per branch as by hand, then a summary.
    SellAll,
    /// An EXE question with `%a` items at the given rect, item k runs action k.
    Inline(Vec<u8>, Vec<Action>, [i32; 4]),
    /// Ja/Nein dialog from an EXE string ending in `%m %m`; Ja runs the action.
    Confirm(u32, Box<Action>),
    /// Same with ready text (substituted) and the box rectangle.
    YesNo(Vec<u8>, [i32; 4], Box<Action>),
    /// Same with ready text (substituted) and the box rectangle.
    ConfirmText(Vec<u8>, [i32; 4], Box<Action>),
    /// Ours (pref `confirmations`): the action after its safety question was answered with Ja.
    Sure(Box<Action>),
    /// Sell stock locally (spec 04 §5.1.2.1): good (0xFF = everything), quantity (0 = all of it).
    Sell(usize, u8, u16),
    Nothing,
    /// Ours (`prefs.skip_lot`): the auction hall's skip item; handled in `auction_input`, never reaches `act`.
    SkipLot,
}

/// One step of the election screen: a strip line at y 421, a coin for candidate `coin`, and whether it ends after
/// 180 ticks (else only on a click).
struct ElectStep {
    strip: Vec<u8>,
    coin: Option<usize>,
    timed: bool,
    /// a human elector picks a candidate line here (the sim's `Ask::Vote`)
    ask: bool,
}

/// rules-15 §3.4: everything is printed straight onto the place picture; the votes come one by one.
/// The scene a held person waits for (`Game::held`).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    Elect((u8, u8)),
    /// a `Popup::Scene` by the address of its boxes (0 until pushed)
    Scene(usize),
}

struct Elect {
    /// (place, seat): the vote question and the finished election share one screen
    key: (u8, u8),
    pic: u16,
    head: Vec<u8>,
    names: Vec<Vec<u8>>,
    /// the privileged candidate's line 0xC183C (`$N$C…`), printed right under the candidate lines (rules-44 §3)
    note: Vec<u8>,
    steps: Vec<ElectStep>,
    pos: usize,
    ms: u32,
}

impl Elect {
    /// The wait of a timed step: 180 ticks of `menu`'s timeout (rules-15 §3.4) read as 1/100 s [UNVERIFIED unit].
    const TIMEOUT_MS: u32 = 1800;

    /// Next step; false when the screen is done.
    fn advance(&mut self) -> bool {
        self.pos += 1;
        self.ms = 0;
        self.pos < self.steps.len()
    }

    /// The candidate line under the pointer (bullet at x 120, name from 150, 24 px per line).
    fn line_at(&self, (x, y): (i32, i32)) -> Option<usize> {
        let k = (y - 150 + 4).div_euclid(24);
        ((100..560).contains(&x) && (0..self.names.len() as i32).contains(&k)).then_some(k as usize)
    }

    /// Takes the steps of the same election once more (the finished one after a human vote): the screen goes on
    /// where it stands, past the vote just made.
    fn continue_with(&mut self, next: Elect) {
        let past_ask = self.steps.get(self.pos).is_some_and(|st| st.ask);
        (self.steps, self.names, self.head, self.note) = (next.steps, next.names, next.head, next.note);
        if past_ask {
            self.pos += 1;
            self.ms = 0;
        }
        self.pos = self.pos.min(self.steps.len().saturating_sub(1));
    }

    fn coins(&self) -> Vec<usize> {
        let mut n = vec![0; self.names.len()];
        for st in &self.steps[..=self.pos.min(self.steps.len() - 1)] {
            if let Some(c) = st.coin.filter(|&c| c < n.len()) {
                n[c] += 1;
            }
        }
        n
    }

    fn draw(&self, frame: &mut Frame, assets: &Assets, ticks: u32, mouse: (i32, i32)) {
        frame.blit(&assets.icon(self.pic)[0], 0, 0);
        caption(assets, [0, 0, 640, 480], &self.head).draw_text(frame, assets);
        let coin = assets.icon(0x19C);
        for (i, (name, n)) in self.names.iter().zip(self.coins()).enumerate() {
            let y = 150 + 24 * i as i32;
            // bullet item (style 0x90, glyph 0x73) at x 120, the name at x 150 (rules-15 §3.4 step 2)
            // the gems show only while a human elector picks (live A/B 2026-11-22: not before, not after his vote, not
            // when he only applies); the line under the pointer lights its gem (0x74), as every gem does
            if self.steps.get(self.pos).is_some_and(|st| st.ask) {
                let lit = self.line_at(mouse) == Some(i);
                frame.blit(&assets.icon(if lit { 0x74 } else { 0x73 })[0], 120, y + 3);
            }
            // the caption box prints 12 px in: the name starts at x 150 (live A/B 2026-11-22: ours was at 162)
            caption(assets, [138, y - 2, 502, 24], name).draw_text(frame, assets);
            // coins stack right to left in front of the bullet, at most six (step 4)
            for k in 0..n.min(6) as i32 {
                if let Some(img) = coin.get((ticks as usize / 7 + k as usize) % coin.len().max(1)) {
                    frame.blit(img, 96 - 18 * k, 153 + 24 * i as i32);
                }
            }
        }
        if !self.note.is_empty() {
            // the cursor stands under the last candidate line; the text's own `$N` moves it one line down
            let y = 150 + 24 * self.names.len() as i32;
            caption(assets, [0, y - 2, 640, 72], &self.note).draw_text(frame, assets);
        }
        if let Some(st) = self.steps.get(self.pos).filter(|st| !st.strip.is_empty()) {
            caption(assets, [0, 419, 640, 60], &st.strip).draw_text(frame, assets);
        }
    }
}

/// Markup with clickable items, built up piece by piece.
#[derive(Default)]
struct Form {
    /// Choices of an EXE dialog get the blue gem bullet (`ICON73`).
    gems: bool,
    src: Vec<u8>,
    items: Vec<Vec<u8>>,
    acts: Vec<Action>,
}

impl Form {
    fn new(src: &[u8]) -> Self {
        Self { src: src.to_vec(), ..Self::default() }
    }
    fn raw(&mut self, s: &[u8]) -> &mut Self {
        self.src.extend_from_slice(s);
        self
    }
    fn txt(&mut self, s: &str) -> &mut Self {
        self.src.extend(t(s));
        self
    }
    fn item(&mut self, label: Vec<u8>, a: Action) -> &mut Self {
        self.src.extend_from_slice(b"%m");
        self.items.push(label);
        self.acts.push(a);
        self
    }
    /// An item whose `%m` is already in the EXE text.
    fn bind(&mut self, label: Vec<u8>, a: Action) -> &mut Self {
        self.items.push(label);
        self.acts.push(a);
        self
    }
    /// `n` digit items for `v`, the most significant first.
    fn digits(&mut self, v: u32, n: u32, f: Field) -> &mut Self {
        for k in (0..n).rev() {
            let d = v / 10u32.pow(k) % 10;
            // thousands dot, as in the original's number items (live: recruiting shows "0.000"); a click on a
            // dot steps the digit after it (A/B: the order quantity), so the dot belongs to that digit's item
            let dot = k + 1 < n && (k + 1) % 3 == 0;
            let mut text = if dot { vec![b'.'] } else { vec![] };
            text.push(b'0' + d as u8);
            self.item(text, Action::Step(f, 10i32.pow(k)));
        }
        // the item reserves ((n−1)·adv['.'])/3 + n·adv['0'] (formats §8.6); digits are 15 px, the dot 6:
        // the part not drawn as dots stays empty after the number
        let pad = (2 * (n as i32 - 1) - 6 * ((n as i32 - 1) / 3)).max(0);
        if pad > 0 {
            self.src.extend(format!("${pad}}}").bytes());
        }
        self
    }
    /// `%a Label` with label bytes already in EXE text form.
    fn item_bullet_raw(&mut self, label: &[u8], a: Action) -> &mut Self {
        self.gems = true;
        self.src.extend_from_slice(b"$L$2>");
        self.item(b"   ".to_vec(), a);
        // `$B`: a wrapped label is justified (rules-47 §1; live A/B, the ship raid's "Gnade vor Recht")
        self.src.extend_from_slice(b"$E$B$6>");
        self.src.extend_from_slice(label);
        self
    }
    /// `%a Label`: a bullet item and the label as plain text.
    fn bullet(&mut self, label: &[u8], a: Action) -> &mut Self {
        let esc: Vec<u8> = label.iter().flat_map(|&b| if b == b'$' || b == b'%' { vec![b, b] } else { vec![b] }).collect();
        self.item_bullet_raw(&esc, a)
    }
    /// `%j Label`: the icon is the item (drawn by the popup code at the item's start), the label plain text.
    fn icon_item(&mut self, label: &str, a: Action) -> &mut Self {
        // the icon item reserves its 32 px (formats §8.6 class 0x90); `%j Label` has a space before the label
        self.item(vec![text::PAD_MARK, 32], a).txt(&format!(" {label}"))
    }
    /// EXE dialog text whose `%a` choices carry their labels inline (`%aJa.%aNein.$|`): each
    /// becomes an item with the given action.
    fn inline(&mut self, src: &[u8], acts: Vec<Action>) -> &mut Self {
        let mut parts = src.split(|&b| b == b'%');
        self.src.extend(parts.next().unwrap_or_default());
        let mut acts = acts.into_iter();
        self.gems = true;
        for p in parts {
            match p.first() {
                Some(b'a') => {
                    // `%a` = `$L$2>%m$E$B$6>` (rules-28 §4): only the bullet is the item, the text is plain
                    // (live A/B: hovering or clicking the text does nothing in the original)
                    let start = if p[1..].starts_with(b"$L") { 3 } else { 1 };
                    let end = p[start..].iter().position(|&b| b == b'$').map_or(p.len(), |k| k + start);
                    self.item_bullet_raw(&p[start..end], acts.next().unwrap_or(Action::Close));
                    if !p[end..].starts_with(b"$N") {
                        self.src.extend_from_slice(b"$N");
                    }
                    self.src.extend_from_slice(&p[end..]);
                }
                _ => {
                    self.src.push(b'%');
                    self.src.extend_from_slice(p);
                }
            }
        }
        self
    }
    fn popup(self, assets: &Assets, x: i32, w: i32, menu: Option<Menu>) -> Popup {
        let refs: Vec<&[u8]> = self.items.iter().map(Vec::as_slice).collect();
        let h = (text::layout(&assets.font, &self.src, &refs, &[], w, &[]).height + if self.gems { 11 } else { 12 }).clamp(80, 400);
        // the EXE sizes text windows in 40 px steps (Spielstand formula, rules-28 §5; save and lender boxes measured)
        let h = (h + 39) / 40 * 40;
        Popup::Choice { rect: [x, 240 - h / 2, w, h], src: self.src, items: self.items, acts: self.acts, menu, gems: self.gems }
    }
    fn layout_height(&self, assets: &Assets, w: i32) -> i32 {
        let refs: Vec<&[u8]> = self.items.iter().map(Vec::as_slice).collect();
        text::layout(&assets.font, &self.src, &refs, &[], w, &[]).height
    }
    /// A popup at a fixed rectangle (documented dialogs).
    fn popup_at(self, rect: [i32; 4]) -> Popup {
        Popup::Choice { rect, src: self.src, items: self.items, acts: self.acts, menu: None, gems: self.gems }
    }
}

enum Popup {
    /// Region map for choosing where to run a plot (Hinterzimmer, original: map with outlines).
    Map(Plot),
    /// Playback of a fight, then the report behind it.
    Battle(Box<battle::BattleView>),
    /// Full-screen `ICONBB` with the announce text (§9.3).
    NextPlayer(Vec<u8>),
    /// Book spread: produced (good, amount), export revenue (None = nothing sold), given away.
    Ertraege { prod: Vec<(u8, u32)>, exports: Option<i64>, given: u32 },
    /// Our event list for everything §9 has no screen for; paged by measured height.
    Report(Vec<String>),
    /// The year-end report (ICONB8, window (100, 126, 440, 300), banner "Ereignisse in Mittelland").
    YearReport(Vec<String>),
    /// Chronicle of the year (rules-06 §7) on the year-end scroll; scrolls like a report (rules-42 §1).
    Chronicle(Vec<u8>),
    /// The charter of a new title (rules-19 §3): desk picture, parchment window with the text, seal at the bottom.
    Award(Vec<u8>),
    /// The testament read at the funeral (rules-17 §5): parchment window (40, 100, 560, 280) over the notary picture.
    Will(Vec<u8>),
    /// The bill page that opens a turn-end report (EXE 0xC06B0..0xC0850), markup ready for the window.
    /// The second field is the cash the banner shows on it (right after paying).
    Bill(Vec<u8>, i32),
    /// The election screen (rules-15 §3.4): place picture, candidates, votes with coins, result.
    Election(Box<Elect>),
    /// A full-screen picture with caption boxes shown one after another, each closed by a click (rules-15 §0.1).
    Scene { pic: u16, boxes: Vec<([i32; 4], Vec<u8>)> },
    /// The court room (ICONC6) with its figures (icon, x, y) and caption boxes (rules-15 §6.3).
    /// A film (FLCFILME) playing over the screen until it ends or is skipped.
    Film(Box<super::film::Film>),
    /// `anim`: frame range all figures step through, one frame per 100 ms (rules-18 §2)
    Court { pic: u16, figures: Vec<(u16, i32, i32)>, boxes: Vec<([i32; 4], Vec<u8>)>, anim: Option<(usize, usize)> },
    Choice { rect: [i32; 4], src: Vec<u8>, items: Vec<Vec<u8>>, acts: Vec<Action>, menu: Option<Menu>, gems: bool },
}

impl Popup {
    fn with_menu(mut self, m: Menu) -> Self {
        if let Popup::Choice { menu, .. } = &mut self {
            *menu = Some(m);
        }
        self
    }

    fn window(&self, assets: &Assets, lit: &[usize]) -> Option<Window> {
        Some(match self {
            Popup::Report(lines) => report_window(assets, lines),
            Popup::Bill(src, _) => Window::new(assets, REPORT_BOX, src, &[], &[], &[]).with_scroll(),
            Popup::Scene { boxes, .. } | Popup::Court { boxes, .. } => caption(assets, boxes[0].0, &boxes[0].1),
            Popup::Election(_) => return None,
            Popup::Award(src) => Window::new(assets, [80, 20, 400, 440], src, &[], &[], &[]),
            Popup::Will(src) => Window::new(assets, [40, 100, 560, 280], src, &[], &[], &[]),
            Popup::Chronicle(src) => Window::new(assets, YEAR_BOX, src, &[], &[], &[]).with_scroll(),
            Popup::YearReport(lines) => Window::new(assets, YEAR_BOX, &report_src(lines), &[], &[], &[]).with_scroll(),
            Popup::Choice { rect, src, items, gems, menu, .. } => {
                let refs: Vec<&[u8]> = items.iter().map(Vec::as_slice).collect();
                let w = Window::new(assets, *rect, src, &refs, &[], lit).with_text_dy(if *gems { GEM_DY } else { 0 });
                // a menu printed into the turn-end report window keeps its scroll frame and is scrolled up until its
                // last line ends at the window bottom, to the pixel (rules-63 §2.3; live A/B 2026-11-22: 94 px); the
                // donation and army dialogs are scrolling text windows too (rules-38 §2.3, §2.6, §2.7: style 0xA810)
                if *rect == REPORT_BOX || *rect == YEAR_BOX || matches!(menu, Some(Menu::PrivCity(_) | Menu::PrivArmy(_) | Menu::PrivAsk(9))) {
                    let over = (w.laid.height - rect[3]).max(0);
                    w.with_scroll().with_text_dy(GEM_DY - over)
                } else {
                    w
                }
            }
            _ => return None,
        })
    }
}

pub struct Game {
    st: State,
    /// Ours: the state before the human's last turn end, kept with the Rückgängig option for one undo.
    undo: Option<Box<State>>,
    /// Ours: the game number this game was started with (not in the save, so unknown after a load).
    pub(super) seed: Option<u32>,
    tables: Tables,
    branch: Option<usize>,
    room: Option<Room>,
    popups: VecDeque<Popup>,
    /// Kontor entered this turn (for the entry music roll).
    entered: bool,
    /// sample effects waiting to be played (docs/re/rules-14), drained in `update`
    sounds: Vec<u8>,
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
    /// The answer index whose tactic question opens the menu on the next run (a hotkey rewound the fight).
    tactic_stop: Option<usize>,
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
    /// typed name of the child being named (CP437)
    child_name: Vec<u8>,
    /// Births waiting for a name: slot, announcement (with its speech), cradle sound rolls (rules-19 §2.1).
    cradles: Vec<Cradle>,
    /// Church wedding progress inside one sim command (rules-15 §7.1): 1 = portal and priest shown, 2 = the
    /// vows were asked, 3 = a human canon said he has no objection. Back to 0 when the command commits.
    church: u8,
    /// (human, rival) drawn when the Bewerbung window opened (rules-64 §2)
    apply_rivals: Vec<(u8, u8)>,
    /// Persons as they were before the committed command (set while its events are reported).
    before: Option<Vec<Person>>,
    /// A person shown as before an election or dismissal until its scene has left the screen: (person, as before,
    /// the scene). Without it the banner and the candidate lines would show the result before the vote.
    held: Vec<(usize, Person, Held)>,
    scroll: ReportScroll,
    /// Save slot whose name is being typed (the text goes to `child_name`).
    save_edit: Option<u8>,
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
            tables,
            branch: None,
            room: None,
            popups: VecDeque::new(),
            entered: false,
            sounds: vec![],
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
            tactic_stop: None,
            kontor_left: false,
            room_song: None,
            reveal: None,
            revealed: None,
            disaster: 0,
            court_len: 0,
            skip_lot: None,
            prices: vec![],
            bribe: 0,
            child_name: vec![],
            cradles: vec![],
            church: 0,
            apply_rivals: vec![],
            before: None,
            held: vec![],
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
        let mut ch = Scripted { answers: &answers, pos: 0, log: vec![], auto: vec![], stop: self.tactic_stop.take(), early: vec![] };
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
                self.turn_end.pending_cash = None;
                let n = std::mem::take(&mut self.turn_end.early_shown).min(ev.len());
                self.turn_end.early_title = None;
                ev.drain(..n);
                self.before = Some(old.persons);
                self.report(assets, ev, ch.log);
                self.before = None;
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
            if last {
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

    /// The election screen's content (rules-15 §3.4, texts rules-12 §3.7 steps 1..5) from the finished election.
    fn election_view(&self, assets: &Assets, e: &SimEvent, pic: u16) -> Elect {
        let SimEvent::Election { loc, seat, candidates, votes, winner, kind, rivals, privileged, .. } = e else { unreachable!() };
        self.election_screen(assets, (*loc, *seat), pic, candidates, rivals, *privileged, votes, Some((*winner, *kind)), None)
    }

    /// Builds the screen: header, candidate lines, the privileged line, every vote (a computer's "X stimmt für..."
    /// and "Y!", a human's prompt and "Y!"), then the result, or the prompt of the human who votes now.
    #[allow(clippy::too_many_arguments)]
    fn election_screen(&self, assets: &Assets, (loc, seat): (u8, u8), pic: u16, candidates: &[u8], rivals: &[u8], privileged: bool, votes: &[(u8, u8)], result: Option<(u8, u8)>, now: Option<(u8, u8)>) -> Elect {
        let o = match loc { 0..=9 => seat as u32, 10..=12 => seat as u32 + 10, _ => seat as u32 + 23 };
        let office_name = t(assets.name_table((0xB4378, 34)).get(o as usize).map_or("", String::as_str));
        let head = subst(&subst_seq(&assets.text(0xC17C8), b"%s", &[office_name]), b"%o", &t(self.loc(loc)));
        let names = candidates
            .iter()
            .enumerate()
            .map(|(k, &c)| {
                let s = match rivals.get(k).copied().filter(|&r| r != 0xFF) {
                    Some(r) => format!("{}, {} {}", self.pref(c, 1, 0), self.pref(r, 2, 0), self.gegenspieler(c)),
                    None => format!("{}, {}", self.pref(c, 1, 0), self.rank(c as usize)),
                };
                [b"$L".to_vec(), t(&s)].concat()
            })
            .collect();
        let prompt = |el: u8, for_: u8| {
            // 0xC18A0, or 0xC18C4 when the human votes in place of the appointer he blackmails (step 4)
            let p = if for_ == 0xFF {
                subst(&assets.text(0xC18A0), b"%1N3", &t(&self.pref(el, 1, 3)))
            } else {
                subst(&subst(&assets.text(0xC18C4), b"%1N3", &t(&self.pref(el, 1, 3))), b"%4N3", &t(&self.pref(for_, 4, 3)))
            };
            p.strip_suffix(b"$H").map(<[u8]>::to_vec).unwrap_or(p)
        };
        // the candidate lines alone first, until a click (live A/B 2026-11-22: 23 s without a click stay); the
        // privileged candidate's line 0xC183C stands under them from the start, the one click covers both (rules-44 §3:
        // every candidate bullet is set to the 1 px glyph 0xCD right after its line, so no gem shows before a prompt)
        let mut steps = vec![ElectStep { strip: vec![], coin: None, timed: false, ask: false }];
        let mut note = vec![];
        if privileged && let Some(&x) = candidates.first() {
            let q = if self.st.persons[x as usize].gender() & 1 == 1 { "ihr" } else { "sein" };
            let s = subst(&subst(&assets.text(0xC183C), b"%1N4", &t(&self.rank(x as usize))), b"%1N1", &t(&self.pref(x, 1, 1)));
            note = subst(&s, b"%q", q.as_bytes());
        }
        for &(el, c) in votes {
            let coin = candidates.iter().position(|&x| x == c);
            if self.st.persons[el as usize].human() {
                // the human's question, already answered by now (the blackmail variant is not told apart here)
                steps.push(ElectStep { strip: prompt(el, 0xFF), coin: None, timed: false, ask: true });
            } else {
                steps.push(ElectStep { strip: subst(&assets.text(0xC190C), b"%1N3", &t(&self.pref(el, 1, 3))), coin: None, timed: true, ask: false });
            }
            steps.push(ElectStep { strip: subst(&assets.text(0xC1928), b"%4N0", &t(&self.pref(c, 4, 0))), coin, timed: true, ask: false });
        }
        if let Some((el, for_)) = now {
            steps.push(ElectStep { strip: prompt(el, for_), coin: None, timed: false, ask: true });
        }
        if let Some((winner, kind)) = result {
            let wr = candidates.iter().position(|&c| c == winner).and_then(|k| rivals.get(k)).copied().unwrap_or(0xFF);
            let g = (self.st.persons[winner as usize].gender() & 1) as usize;
            let noun = t(&self.assets_text_id(if g == 1 { 1407 + o } else { 72 + o }));
            let text = match kind {
                0 => subst_seq(&subst(&assets.text(0xC1934), b"%1F", &t(&self.fpair(winner, wr, 1))), b"%s", std::slice::from_ref(&noun)),
                _ => subst(&assets.text(0xC1954), b"%2F", &t(&self.fpair(winner, wr, 2))),
            };
            steps.push(ElectStep { strip: subst(&text, b"%o", &t(self.loc(loc))), coin: None, timed: false, ask: false });
        }
        Elect { key: (loc, seat), pic, head, names, note, steps, pos: 0, ms: 0 }
    }

    /// Shows `p` as before the reported command until `scene` has left the screen (`held`).
    fn hold(&mut self, p: usize, scene: Held) {
        if p < self.st.persons.len() {
            let pr = self.before.as_ref().map_or(&self.st.persons[p], |b| &b[p]).clone();
            self.held.push((p, pr, scene));
        }
    }

    /// The scene just pushed is the one the last `Held::Scene(0)` waits for.
    fn held_scene(&mut self) {
        if let Some(Popup::Scene { boxes, .. }) = self.popups.back() {
            let at = boxes.as_ptr() as usize;
            self.held.iter_mut().filter(|h| h.2 == Held::Scene(0)).for_each(|h| h.2 = Held::Scene(at));
        }
    }

    /// Drops the held persons whose scene is gone.
    fn release_held(&mut self) {
        let popups = &self.popups;
        self.held.retain(|h| {
            popups.iter().any(|p| match (p, h.2) {
                (Popup::Election(el), Held::Elect(k)) => el.key == k,
                (Popup::Scene { boxes, .. }, Held::Scene(at)) => boxes.as_ptr() as usize == at,
                _ => false,
            })
        });
    }

    /// Election, dismissal and concert scenes (rules-15 §2, §3), divine event boxes (rules-12 §3.10).
    fn scene_extra(&mut self, assets: &Assets, e: &SimEvent) {
        if matches!(e, SimEvent::Divine { .. } | SimEvent::Tornado { .. } | SimEvent::Insulted { .. })
            && let Some(text) = self.describe(assets, e)
        {
            let rect = match e {
                SimEvent::Tornado { .. } => [80, 80, 480, 320],
                SimEvent::Insulted { .. } => [140, 120, 360, 240],
                _ => [160, 100, 320, 280],
            };
            self.popups.push_back(Form::new(&[b"$Z$L".to_vec(), t(&text)].concat()).popup_at(rect));
        }
        if let SimEvent::Election { loc, seat, religion, kind, winner, .. } = e
            && let Some(text) = self.describe(assets, e)
        {
            self.hold(*winner as usize, if *kind <= 1 { Held::Elect((*loc, *seat)) } else { Held::Scene(0) });
            // election screen (rules-15 §3.4): place picture, candidates, votes, result in caption boxes
            let o = match *loc { 0..=9 => *seat as usize, 10..=12 => *seat as usize + 10, _ => *seat as usize + 23 };
            let pic = Self::place_picture(*loc, mad_sim::career::is_church_office(o), *religion);
            if *kind <= 1 {
                let view = self.election_view(assets, e, pic);
                match self.popups.iter_mut().find_map(|p| if let Popup::Election(el) = p { (el.key == view.key).then_some(el) } else { None }) {
                    Some(el) => el.continue_with(view),
                    None => self.popups.push_back(Popup::Election(Box::new(view))),
                }
                return;
            }
            // no election (rules-15 §3.4 step 6): 0xC1978 / 0xC1998 `$8H$C$g…` on line 8 of the place picture
            let boxes = vec![(FULL, [b"$8H$C$g".to_vec(), t(text.split('\n').next_back().unwrap_or_default())].concat())];
            self.popups.push_back(Popup::Scene { pic, boxes });
            self.held_scene();
        }
        if let SimEvent::Dismissed { person, loc, idx, .. } = e
            && let Some(src) = self.dismissal_src(assets, e)
        {
            self.hold(*person as usize, Held::Scene(0));
            let o = match *loc { 0..=9 => *idx as usize, 10..=12 => *idx as usize + 10, _ => *idx as usize + 23 };
            // rules-71 §2: the picture's church argument is the whole byte +0x10, controller nibble included: a
            // dismissed human always gets the church variant, a computer only for a church office
            let church = self.st.persons[*person as usize].human() || mad_sim::career::is_church_office(o);
            let pic = Self::place_picture(*loc, church, self.st.persons[*person as usize].religion());
            // rules-15 §3.2/§3.3: the text (`$8H$C$g…`, `$7H` for two or three dismissers) is printed into the
            // full-screen window on the place picture, line by line with its own `$Z` breaks
            self.popups.push_back(Popup::Scene { pic, boxes: vec![(FULL, src)] });
            self.held_scene();
        }
        if let SimEvent::PlotNote { kind: 36, id: id @ 0..=2, a, b, c } = e {
            self.lute_song = Some(*c as u8);
            // concert day (rules-15 §2): the lute picture and three caption boxes
            let x = *a as u8;
            let res = [0xAA968, 0xAAA9C, 0xAAC0C][(*id as usize).min(2)];
            let boxes = vec![
                ([0, 380, 640, 100], subst(&assets.text(0xAA8DE), b"%3N2", &t(&self.pref(x, 3, 2)))),
                ([0, 420, 640, 60], assets.text(0xAAD2F)),
                ([0, 160, 640, 240], subst(&subst(&assets.text(res), b"%1N1", &t(&self.pref(x, 1, 1))), b"%d", &t(&dotted(b)))),
            ];
            self.popups.push_back(Popup::Scene { pic: 0xBB, boxes });
        }
    }

    /// A side's tactics hotkey (rules-44 §2): the menu opens when the activation on screen ends. That question is
    /// either the one the game holds at, or an earlier one: then the fight is computed again up to it.
    fn battle_hotkey(&mut self, assets: &Assets, part: u8) {
        let Some(Popup::Battle(v)) = self.popups.iter_mut().find(|p| matches!(p, Popup::Battle(v) if v.live)) else { return };
        let Some(Pending { cmd, answers, ask }) = self.pending.take() else { return };
        match v.rewind(part) {
            None => {
                let Ask::Tactics { person, .. } = &ask else { unreachable!() };
                let name = self.person_name(*person);
                if let Some(Popup::Battle(v)) = self.popups.iter_mut().find(|p| matches!(p, Popup::Battle(v) if v.live)) {
                    v.open_menu(&ask, name);
                }
                self.pending = Some(Pending { cmd, answers, ask });
            }
            Some(at) => {
                self.tactic_stop = Some(at);
                self.run_cmd(assets, cmd, answers[..at].to_vec());
            }
        }
    }

    /// Writes the options back into CONFIG.DAT (`0x421A0`, rules-44 §1): option dword, text speed, volumes, film size.
    fn store_config(&self, assets: &Assets) {
        let (opts, speed, vol, film) = (self.cfg.opts, self.cfg.text_speed, self.cfg.vol, self.cfg.black_box as u8);
        if let Err(e) = assets.write_config(|raw| {
            raw[0x17D..0x181].copy_from_slice(&opts.to_le_bytes());
            raw[0xF3] = speed;
            (raw[0x194], raw[0x195], raw[0x278], raw[0x273]) = (vol[0], vol[1], vol[2], film);
        }) {
            eprintln!("config: {e}");
        }
    }

    /// The next-year election list (EXE 0xC1FD4, lines 0xC2004 "%s in %o" for seat groups, 0xC2010 "Der %s von %o").
    fn next_elections(&self, assets: &Assets, list: &[(u8, u8)]) -> Vec<u8> {
        let mut src = assets.text(0xC1FD4).strip_prefix(b"$V$P").map(<[u8]>::to_vec).unwrap_or_default();
        let (plural, single) = (assets.name_table((0xB4A28, 34)), assets.name_table((0xB4378, 34)));
        for &(l, i) in list {
            let g = match l { 0..=9 => i as usize, 10..=12 => i as usize + 10, _ => i as usize + 23 };
            let (addr, table) = if i == 0 || (l < 10 && i == 7) { (0xC2004, &plural) } else { (0xC2010, &single) };
            let line = subst_seq(&assets.text(addr), b"%s", &[t(table.get(g).map_or("", String::as_str))]);
            src.extend(subst(&line, b"%o", &t(self.loc(l))));
        }
        src
    }

    /// The dismissal text (EXE 0xC170C, 0xC1734, 0xC1790; rules-12 §3.7) with its layout codes (`$8H`/`$7H`, `$Z`
    /// breaks); shown for humans, principality offices and a human's rival only.
    fn dismissal_src(&self, assets: &Assets, e: &SimEvent) -> Option<Vec<u8>> {
        let SimEvent::Dismissed { person, by, loc, idx, rival } = e else { return None };
        if by.is_empty() || by.len() > 3 || !(self.st.persons[*person as usize].human() || *loc >= 13 || *rival != 0xFF) {
            return None;
        }
        let a: Vec<String> = by.iter().map(|&x| self.pref(x, 1, 3)).collect();
        // the office is already vacated: name the one that was lost
        let g = (self.st.persons[*person as usize].gender() & 1) as usize;
        let o = match *loc { 0..=9 => *idx as u32, 10..=12 => *idx as u32 + 10, _ => *idx as u32 + 23 };
        let noun = self.assets_text_id(if g == 1 { 1407 + o } else { 72 + o });
        // %0F: the office holder (accusative), or with a rival "%4N3, %2N0 %f" (rules-12 §1.6)
        let who = match *rival {
            0xFF => t(&format!("{}, {noun} in {}", self.pref(*person, 4, 1), self.loc(*loc))),
            r => t(&format!("{}, {} {}", self.pref(*person, 4, 1), self.pref(r, 2, 0), self.gegenspieler(*person))),
        };
        let src = match by.len() {
            1 => subst(&subst(&assets.text(0xC170C), b"%1N3", &t(&a[0])), b"%0F", &who),
            2 => {
                let mut s = subst(&subst_seq(&assets.text(0xC1734), b"%1N3", &[t(&a[0]), t(&a[1])]), b"%0F", &who);
                // the third appointer objected in vain (0xC1768), unless it is the rival's human
                let apps = self.st.appointers(*loc as usize, *idx as usize);
                if let (3, Some(&o)) = (apps.len(), apps.iter().find(|&&x| !by.contains(&(x as u8))))
                    && o as u8 != *rival
                {
                    s.extend(subst(&assets.text(0xC1768), b"%3N3", &t(&self.pref(o as u8, 3, 3))));
                }
                s
            }
            _ => subst(&subst_seq(&assets.text(0xC1790), b"%1N3", &[t(&a[0]), t(&a[1]), t(&a[2])]), b"%0F", &who),
        };
        Some(src)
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
        let pr = &self.st.persons[p];
        if pr.human() {
            self.st.name_str(pr.name() as usize)
        } else {
            self.tables.first[(pr.gender() & 1) as usize].get(pr.name() as usize).cloned().unwrap_or_else(|| format!("Nr. {p}"))
        }
    }

    /// A film popup (FLCFILME/<name>), or nothing when the file is missing.
    /// A film whose scene plays a song (rules-14 §4.1).
    fn film_song(assets: &Assets, name: &str, song: u8, cs: u32) -> Option<Popup> {
        let mut p = Self::film(assets, name, cs)?;
        if let Popup::Film(f) = &mut p {
            f.song = Some(song);
        }
        Some(p)
    }

    /// A film with the caller's frame delay in 1/100 s (rules-56 §10 table; 0 keeps the header speed).
    fn film(assets: &Assets, name: &str, cs: u32) -> Option<Popup> {
        super::film::Film::new(assets, name, |_| Next::Stay).map(|f| Popup::Film(Box::new(if cs > 0 { f.delay_cs(cs) } else { f })))
    }

    /// The credits screen; its picture and first line are drawn from the game RNG (rules-38 §6).
    fn credits(&mut self, ctx: &mut Ctx) -> Next {
        let (pic, idea) = (self.st.r(3), self.st.r(2));
        Next::Go(Box::new(super::credits::Credits::new(ctx.assets, pic, idea)))
    }

    /// The mourners' lines after notary step `step` (rules-17 §4.3): left/right at y 421, centred at 451, in the
    /// drawn voice; step 5 uses the testament lines 0xB5ECC (files 014..018).
    fn heckles(assets: &Assets, drawn: &[[u8; 5]], step: u8) -> Vec<([i32; 4], Vec<u8>)> {
        let (table, base) = if step < 5 { (assets.text_table((0xB5E94, 14)), 0) } else { (assets.text_table((0xB5ECC, 5)), 14) };
        drawn
            .iter()
            .filter(|h| h[0] == step)
            .map(|&[_, a, line, v, g]| {
                let (head, y) = [(&b"$L"[..], 421), (&b"$R"[..], 421), (&b"$C"[..], 451)][a as usize];
                // each heckle: flip, delay(2000), then until the speech ends (rules-17 §4.3 step 4)
                ([0, y, 640, 60], [voice([u32::from(v), u32::from(g), 2, 3], u32::from(base + line)), b"$2000U$0T".to_vec(), head.to_vec(), table[line as usize].clone()].concat())
            })
            .collect()
    }

    /// The song the current scene asks for (rules-14 §4.1), if any: matchmaker 0x11, auction 0x12, trial and
    /// back room 0x10, church and lender 0x0F, battle and trade map from their random groups (fixed pick here).
    fn scene_song(&self) -> Option<u8> {
        match self.popups.front() {
            // the lute picture: the concert's drawn song (group 0x1D, rules-39 §6), else a fixed pick of the group
            Some(Popup::Scene { pic: 0xBB, .. }) => return Some(self.lute_song.unwrap_or([1, 4, 0x12, 0x18][self.st.year as usize % 4])),
            // the wedding banquet: its drawn song of the same group (rules-15 §7.1 step 8)
            Some(Popup::Scene { pic: 0xFF, .. }) if self.lute_song.is_some() => return self.lute_song,
            // disaster pictures (rules-19 §1: music 0x0D fire/avalanche, 0x0C flood, 0x0B plague), the cradle (0x16)
            // and the court room (0x10)
            Some(Popup::Scene { pic: 0x86, .. }) => return Some(0x0D),
            Some(Popup::Scene { pic: 0xC9, .. }) => return Some(0x0C),
            Some(Popup::Scene { pic: 0xCA, .. }) => return Some(0x0B),
            Some(Popup::Scene { pic: 0xCE, .. } | Popup::Choice { menu: Some(Menu::Naming(_)), .. }) => return Some(0x16),
            Some(Popup::Court { pic: 0xC6, .. }) => return Some(0x10),
            // death (rules-14: song 9, the funeral march from the candle film on): gravestone, notary, testament
            Some(Popup::Scene { pic: 0xC7 | 0xC8, .. } | Popup::Will(_)) => return Some(9),
            // the debt tower and the bankrupt's dungeon (rules-15 §6.1 step 7, §6.2: sound 0x0B); the mission
            // replay's tower caption sits in its own box (80, 200, ...) and keeps the replay's song
            Some(Popup::Scene { pic: 0xB9 | 0xBA, boxes }) if boxes[0].0[0] != 80 => return Some(0x0B),
            // acquitted by the jury: the night landscape with its drawn fanfare
            Some(Popup::Scene { pic: 0xB8, .. }) => return Some(self.jury_song),
            // the duel (rules-22 §2 step 4): song 0x17 from the fight bank to the result
            Some(Popup::Court { pic: 0xD9..=0xE4, .. } | Popup::Scene { pic: 0xD1, .. }) => return Some(0x17),
            Some(Popup::Film(f)) if f.song.is_some() => return f.song,
            // title charter (unspoken, unlike the certificates): the fanfare group {7, 0x0E} (rules-19 §3)
            Some(Popup::Award(src)) if speech_of(src).is_none() => return Some(self.award_song),
            Some(Popup::Chronicle(_) | Popup::YearReport(_)) if self.herald_song.is_some() => return self.herald_song,
            Some(p) if self.is_scene(p) => return Some(0x11),
            Some(Popup::Battle(v)) => return Some(v.song),
            Some(Popup::Choice { menu: Some(Menu::Question), .. }) => {
                return match self.pending.as_ref().map(|p| &p.ask) {
                    Some(Ask::AttendAuction { .. } | Ask::AuctionTick { .. }) => Some(0x12),
                    Some(Ask::JudgeVote { .. } | Ask::Sentence { .. } | Ask::TrialWitnesses { .. }) => Some(0x10),
                    Some(Ask::WeddingFeast { song, .. }) => Some(*song),
                    _ => None,
                };
            }
            _ => {}
        }
        match self.room {
            Some(Room::Kirche | Room::Kirchgang) => Some(0x0F),
            _ => None,
        }
    }

    /// The place picture of the office cycle (rules-15 §3.1): city 0xC1 / 0xC0, county 0x193 + place / 0xC2 or 0xC3,
    /// principality 0xBF / 0xBE.
    fn place_picture(place: u8, church: bool, religion: u8) -> u16 {
        match (place, church) {
            (0..=9, false) => 0xC1,
            (0..=9, true) => 0xC0,
            (10..=12, false) => 0x193 + place as u16,
            (10..=12, true) => 0xC2 + (religion & 1) as u16,
            (_, false) => 0xBF,
            (_, true) => 0xBE,
        }
    }

    /// Matchmaker screens are drawn straight onto `ICONBD` (no window frame).
    fn is_scene(&self, p: &Popup) -> bool {
        match p {
            Popup::Choice { menu: Some(Menu::Kupplerin), .. } => true,
            Popup::Choice { menu: Some(Menu::Question), .. } => matches!(self.pending.as_ref().map(|p| &p.ask), Some(Ask::Match { .. })),
            _ => false,
        }
    }

    /// Intro line of the matchmaker (EXE 0x9D9F9). The adjective follows rules-05 §2.5; the
    /// ending of the article and adjective for a male candidate is [UNVERIFIED].
    fn kupplerin_intro(&self, assets: &Assets, c: usize) -> Vec<u8> {
        const ADJ: [&str; 5] = ["unbeliebte", "unbedeutende", "geachtete", "angesehene", "sehr angesehene"];
        let l = self.st.persons[c].loc();
        let w = match l {
            13 => 0,
            10..=12 => (l - 10) * 3 + 1,
            _ => l,
        };
        let fav: Vec<i32> = (0..self.st.persons.len()).filter(|&i| i != c && self.st.persons[i].used() && self.st.persons[i].loc() == w).map(|i| self.st.persons[i].favour(c) as i32).collect();
        let k = if fav.is_empty() { 2 } else { ((fav.iter().sum::<i32>() / fav.len() as i32 - 25) / 10).clamp(0, 4) as usize };
        let (art, ending) = if self.st.persons[c].gender() == 1 { ("eine", "") } else { ("ein", "r") };
        let src = subst(&assets.text(addr::KUPPLERIN), b"ein%s%s%s", &t(&format!("{art} {}{ending}", ADJ[k])));
        [b"$g".as_slice(), &subst(&src, b"%1N4", &t(&self.rank(c)))].concat()
    }

    /// The click wait the front popup is in (rules-41 §3: pages and captions closed by a click), keyed so that
    /// the next page or caption starts a new wait; `None` for menus, films, battles and self-closing captions.
    fn wait_key(&self) -> Option<(usize, usize)> {
        let inner = match self.popups.front()? {
            Popup::Report(_) | Popup::YearReport(_) | Popup::Chronicle(_) if self.scroll.s < self.scroll.target => return None,
            Popup::Report(_) | Popup::YearReport(_) | Popup::Chronicle(_) => self.scroll.bottom as usize,
            Popup::Award(_) | Popup::Bill(..) | Popup::Will(_) | Popup::Ertraege { .. } => 0,
            Popup::Scene { boxes, .. } | Popup::Court { boxes, .. } if hold_of(&boxes[0].1).is_none() => boxes.len(),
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

    /// The named child's cradle closes; the next birth of the same report opens its own.
    fn cradle_done(&mut self, assets: &Assets) {
        self.popups.pop_front();
        if let Some(Popup::Choice { menu: Some(Menu::Naming(next)), .. }) = self.popups.front() {
            let next = *next;
            self.reopen(assets, Menu::Naming(next));
        }
    }

    /// Church wedding (rules-15 §7.1) step 1-4: the portal with the announcement, then the priest at the altar.
    fn church_intro(&mut self, assets: &Assets, suitor: u8, target: u8) {
        if self.church > 0 {
            return;
        }
        self.church = 1;
        let c = |addr: u32| [b"$C".to_vec(), assets.text(addr)].concat();
        let pair = [t(&self.pref(suitor, 3, 1)), t(&self.pref(target, 3, 1))];
        let door = subst(&[speech(225_900 + self.st.persons[target as usize].gender() as u32), c(0x9D075)].concat(), b"%1N5", &t(&self.pref(target, 1, 5)));
        self.popups.push_back(Popup::Scene { pic: 0xC0, boxes: vec![([20, 180, 600, 120], door), ([20, 180, 600, 120], subst_seq(&c(0x9D0F6), b"%3N1", &pair))] });
        self.popups.push_back(Popup::Scene { pic: 0xBE, boxes: vec![([20, 180, 600, 200], c(0x9D11E))] });
    }

    /// The church scenes due before a wedding question: portal and priest before the first one, "keine Einwände"
    /// and the priest's question before the vows, rings, film and the title before the feast.
    fn church_before(&mut self, assets: &Assets, q: &Ask) {
        let c = |addr: u32| [b"$C".to_vec(), assets.text(addr)].concat();
        match *q {
            Ask::BlackmailCanon { suitor, target, .. } | Ask::CanonVeto { suitor, target, .. } => self.church_intro(assets, suitor, target),
            Ask::Vows { suitor, target, .. } if self.church != 2 => {
                // rules-57 §3: a human canon's "keine Einwände" (0x9D288) came with his answer and goes straight to
                // the priest; a computer, blackmailed or absent canon gives "Niemand scheint Einwände zu haben..."
                let declined = self.church == 3;
                self.church_intro(assets, suitor, target);
                self.church = 2;
                let mut boxes = vec![];
                if !declined {
                    boxes.push(([20, 180, 600, 120], c(0x9D1E8)));
                }
                boxes.push(([20, 180, 600, 140], c(0x9D3A6)));
                self.popups.push_back(Popup::Scene { pic: 0xBE, boxes });
            }
            Ask::WeddingFeast { suitor, spouse, title, song, .. } => {
                self.lute_song = Some(song);
                self.popups.push_back(Popup::Scene { pic: 0xBE, boxes: vec![([20, 180, 600, 160], subst(&c(0x9D4B4), b"%1N1", &t(&self.pref(spouse, 1, 1))))] });
                self.popups.extend(Self::film(assets, "HOCHZEIT.FLC", 0));
                if let Some(tt) = title {
                    let name = &self.tables.titles[self.st.persons[suitor as usize].gender() as usize][(tt as usize).min(9)];
                    self.popups.push_back(Popup::Scene { pic: 0xFF, boxes: vec![([20, 340, 600, 80], subst(&c(0x9D5BE), b"%s", &t(name)))] });
                }
            }
            _ => {}
        }
    }

    /// The church texts an answer brings (rules-15 §7.1 steps 5, 7), shown before the sim goes on.
    fn church_after(&mut self, assets: &Assets, q: &Ask, v: u32) {
        let c = |addr: u32| [b"$C".to_vec(), assets.text(addr)].concat();
        let boxes = match (q, v) {
            (Ask::CanonVeto { .. }, 0) => vec![c(0x9D2A7), c(0x9D32A)],
            (&Ask::CanonVeto { canon, .. }, _) => {
                self.church = 3;
                vec![subst(&c(0x9D288), b"%1N3", &t(&self.pref(canon, 1, 3)))]
            }
            (&Ask::Vows { target, .. }, 1) => {
                let his = if self.st.persons[target as usize].gender() == 0 { "seinen" } else { "ihren" };
                vec![subst(&subst(&c(0x9D53E), b"%1N1", &t(&self.pref(target, 1, 1))), b"%s", &t(his))]
            }
            (&Ask::Vows { target, .. }, 2) => vec![subst(&c(0x9D591), b"%1N1", &t(&self.pref(target, 1, 1)))],
            // step 9: the feast verdict follows the answer at once, on the banquet picture, spoken (playtest report:
            // it came after the year report)
            (Ask::WeddingFeast { .. }, v) => {
                let (slot, a) = if v < 4 { (225_902, 0x9D752) } else { (225_903, 0x9D777) };
                self.popups.push_back(Popup::Scene { pic: 0xFF, boxes: vec![([20, 340, 600, 80], [speech(slot), b"$C".to_vec(), assets.text(a)].concat())] });
                return;
            }
            _ => return,
        };
        self.popups.push_back(Popup::Scene { pic: 0xBE, boxes: boxes.into_iter().map(|b| ([20, 180, 600, 120], b)).collect() });
    }

    /// Screens after the offer: on accepting, the candidate and the gift advice; always the
    /// farewell. Order, the decline case and the pronoun words are [UNVERIFIED] (not captured);
    /// the candidate's portrait is not drawn.
    fn kupplerin_after(&mut self, assets: &Assets, c: usize, accepted: bool) {
        let l = self.st.persons[c].loc();
        let w = match l {
            13 => 0,
            10..=12 => (l - 10) * 3 + 1,
            _ => l,
        };
        let male = self.st.persons[c].gender() == 0;
        let (dat, poss) = if male { (assets.text(0x9DAFD), assets.text(0x873DC)) } else { (assets.text(0x873E2), assets.text(0x873E6)) };
        // rules-61: decline → only the farewell (0, 420, 640, 60); accept → the candidate's portrait at (20, 390)
        // (gender byte 0: 0x18B + c mod 3, else 0x186 + c mod 5; no draw), then two click captions over it
        if !accepted {
            self.popups.push_front(Popup::Scene { pic: 0xBD, boxes: vec![([0, 420, 640, 60], assets.text(addr::KUPPLERIN_LEAVE))] });
            return;
        }
        let this = subst(&assets.text(addr::KUPPLERIN_THIS_IS), b"%1N5", &t(&self.person_name(c as u8)));
        // two `%s` in one string: dative pronoun, then possessive
        let adv = assets.text(addr::KUPPLERIN_ADVICE);
        let at = adv.windows(2).position(|x| x == b"%s").unwrap_or(0);
        let adv = [&adv[..at], &dat, &adv[at + 2..]].concat();
        let adv = subst(&subst(&adv, b"%s", &poss), b"%o", &t(self.loc(w)));
        let portrait = if male { 0x18B + c as u16 % 3 } else { 0x186 + c as u16 % 5 };
        self.popups.push_front(Popup::Court { pic: 0xBD, figures: vec![(portrait, 20, 390)], boxes: vec![([100, 390, 540, 90], this), ([100, 360, 540, 120], adv)], anim: None });
    }

    /// Mission success (rules-10 §5): "Erinnert Ihr Euch noch?" with the first history entry of
    /// each code, then the congratulation. Codes 2, 3, 5, 8, 9 need word tables that are not
    /// mapped yet and are left out.
    fn mission_success_scenes(&self, assets: &Assets, h: usize) -> Vec<Popup> {
        const RECT: [i32; 4] = [80, 200, 480, 160];
        let me = t(&self.person_name(h as u8));
        let cap = |addr: u32| [b"$C".to_vec(), assets.text(addr)].concat();
        let said = |n: u32, src: Vec<u8>| [speech(n), src].concat();
        let mut scenes = vec![Popup::Scene { pic: 0xBB, boxes: vec![(RECT, said(229904, subst(&cap(0xBA56C), b"%1N1", &me))), (RECT, said(229905, cap(0xBA5A8)))] }];
        let recs = self.st.heap.all(57, h as u8, mad_sim::heap::ANY);
        for code in 0..10u8 {
            let Some(&i) = recs.iter().find(|&&i| self.st.heap.recs[i][4] == code) else { continue };
            let r = &self.st.heap.recs[i];
            let year = mad_sim::heap::r16(r, 5).to_string();
            let said_n = match code { 0 => 906, 1 => 907, 2 => 908, 3 => 909, 4 => 911 + (r[7] != 0) as u32, 5 => 910, 6 => 913, 7 => 914, 8 => 915, _ => 916 };
            let (pic, src) = match code {
                0 => (0xB9, assets.text(0xBA5C4)),
                1 if self.st.persons[h].spouse() != 0xFF => (0xC0, subst(&assets.text(0xBA5F4), b"%3N0", &t(&self.person_name(self.st.persons[h].spouse())))),
                // feast quality 0..5 at +7, table 0xB63AC (rules-42 §4, rules-56 §3)
                2 => {
                    let words = ["furchtbares", "ziemlich mäßiges", "durchschnittliches", "nettes", "wirklich gelungenes", "grandioses"];
                    (0xFF, subst(&assets.text(0xBA620), b"%s", &t(words[(r[7] as usize).min(5)])))
                }
                // concert: musicians and their grade word (0xB646C, as in the concert offer)
                3 => {
                    let grade = assets.name_table((0xB646C, 11)).get((r[8] as i8).clamp(0, 10) as usize).cloned().unwrap_or_default();
                    (0xBB, subst(&subst(&assets.text(0xBA644), b"%d", &t(&dotted(r[7]))), b"%s", &t(&grade)))
                }
                // rules-56 §2: sex at +7 picks the text (and speech 0x38F + sex), %l = year
                4 => (0xCE, assets.text(if r[7] != 0 { 0xBA700 } else { 0xBA6DC })),
                // promotion (rules-41 §2): +7 global office, +8 place; office noun by gender, the place picture
                5 => {
                    let female = self.st.persons[h].gender() & 1 == 1;
                    let noun = assets.name_table((if female { 0xB5854 } else { 0xB4378 }, 34)).get(r[7] as usize).cloned().unwrap_or_default();
                    let pic = Self::place_picture(r[8], mad_sim::career::is_church_office(r[7] as usize), self.st.persons[h].religion());
                    (pic, subst(&subst(&assets.text(if female { 0xBA6AC } else { 0xBA67C }), b"%s", &t(&noun)), b"%o", &t(self.loc(r[8]))))
                }
                6 => (0xCA, subst(&assets.text(0xBA724), b"%o", &t(self.loc(r[7])))),
                7 => (0xC9, subst(&assets.text(0xBA748), b"%o", &t(self.loc(r[7])))),
                // 8: a ransom taken instead of a raid, +7 = battle field, its landscape (rules-41 §2)
                8 => (battle::BACKGROUND[(r[7] as usize).min(4)], assets.text(0xBA770)),
                9 => (0xA3, subst(&assets.text(0xBA7AC), b"%o", &t(self.loc(r[7])))),
                _ => continue,
            };
            scenes.push(Popup::Scene { pic, boxes: vec![(RECT, said(229000 + said_n, subst(&[b"$C".to_vec(), src].concat(), b"%l", year.as_bytes())))] });
        }
        scenes.push(Popup::Scene { pic: 0xBB, boxes: vec![(RECT, subst(&cap(0xBA7E0), b"%1N0", &me))] });
        // one outro film by CONFIG 0x273 (rules-56 §4), with speech 13 (sound card, large-memory build: no music draw)
        let name = if assets.config.borrow().as_ref().is_some_and(|c| c.raw[0x273] != 0) { "OUTROB.FLC" } else { "OUTRO.FLC" };
        if let Some(mut p) = Self::film(assets, name, 10) {
            if let Popup::Film(f) = &mut p {
                f.voice = Some("0000013".into());
            }
            scenes.push(p);
        }
        scenes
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
        self.held.iter().find(|h| h.0 == p).map_or(&self.st.persons[p], |h| &h.1)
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

    /// Battle result window: "^ Nach einer langen Schlacht... _" and the outcome text.
    /// The live battle view of a first tactic question, with the intro captions of a castle/camp attack.
    fn battle_view(&self, assets: &Assets, q: &Ask, at: usize) -> battle::BattleView {
        let mut v = battle::BattleView::from_ask(assets, q, at, self.cfg.end & 0x10 != 0);
        if let Ask::BattleIntro { code, intro, .. } = q {
            v.set_captions(self.battle_captions(assets, *code, *intro));
        }
        v
    }

    /// rules-52 §0: the pre-fight lines as click pages of the window `PREFIGHT_WIN`: `$P` clears the page, each `$W`
    /// shows it until a click. A raid's caption (0xBBA04/0xBBA48) is gold text at (40, 180, 560, 160) before the
    /// window. Returns the pages and the text left on the page for the question.
    fn prefight_pages(&self, assets: &Assets, lines: &[mad_sim::Line]) -> (Vec<battle::Page>, Vec<u8>) {
        let (mut caps, mut page) = (vec![], vec![]);
        for (addr, args) in lines {
            let src = self.exe_fmt(assets, &assets.text(*addr), args);
            if matches!(addr, 0xBBA04 | 0xBBA48) {
                caps.push(([40, 180, 560, 160], src, false));
                continue;
            }
            let mut rest = match src.strip_prefix(b"$P") {
                Some(r) => {
                    page.clear();
                    r
                }
                None => &src[..],
            };
            while let Some(k) = rest.windows(2).position(|w| w == b"$W") {
                page.extend_from_slice(&rest[..k]);
                caps.push((PREFIGHT_WIN, page.clone(), true));
                rest = &rest[k + 2..];
            }
            page.extend_from_slice(rest);
        }
        (caps, page)
    }

    /// Intro captions of a battle (rules-50 §1.1, four ids per code from 1881): lines 1..3 at (40, 180, 560, 160),
    /// then line 4 (`%s` = troop word `0xB601C[k]`) or the call-off text (§2) at (40, 160, 560, 160).
    /// A raid's line 1 names the shipment's two places.
    fn battle_captions(&self, assets: &Assets, code: u8, i: mad_sim::fight::Intro) -> Vec<([i32; 4], Vec<u8>)> {
        use mad_sim::WArg::{Loc, P};
        let id = 1881 + 4 * code as u32;
        let mut out: Vec<_> = [vec![Loc(i.loc), Loc(i.to)], vec![P(i.defender)], vec![]].iter().zip(id..).map(|(args, n)| ([40, 180, 560, 160], self.exe_fmt(assets, &assets.text_id(n), args))).collect();
        let last = if i.called_off {
            self.exe_fmt(assets, &assets.text(if code == 4 { 0xBB8AC } else { 0xBB950 }), &[P(i.attacker)])
        } else {
            let troop = t(&assets.name_table((0xB601C, 2))[i.troop as usize & 1]);
            self.exe_fmt(assets, &subst(&assets.text_id(id + 3), b"%s", &troop), &[P(i.attacker), Loc(i.loc)])
        };
        out.push(([40, 160, 560, 160], last));
        out
    }

    /// Page 1 of the after-battle report: the title and the verdict (rules-59 §1).
    fn battle_report_head(&self, assets: &Assets, att: u8, def: u8, verdict: u8) -> Vec<u8> {
        use mad_sim::WArg::P;
        let mut src = assets.text(0xBBB20);
        src.extend(match verdict {
            0 => self.exe_fmt(assets, &assets.text(0xBBB4C), &[P(att), P(def)]),
            1 => self.exe_fmt(assets, &assets.text(0xBBBC4), &[P(att), P(def)]),
            2 => assets.text(0xBBD0C),
            _ => assets.text(0xBBC64),
        });
        src
    }

    /// The after-battle report (rules-59) as click pages: one `print` stream of EXE texts, paged at `$P`. Page 1
    /// is left out when it came with the human attacker's occupy question (§2).
    fn battle_report(&self, assets: &Assets, code: u8, att: u8, def: u8, r: &mad_sim::fight::Report) -> Vec<battle::ReportPage> {
        use battle::Inline;
        use mad_sim::WArg::{Good, Loc, Num, Word, P};
        // `%I` takes no text argument: it becomes a width-reserving `%m` item before the arguments are filled in
        let fmt = |addr: u32, args: &[mad_sim::WArg]| self.exe_fmt(assets, &subst(&assets.text(addr), b"%I", b"%m"), args);
        // `%I` sprites in stream order (rules-59 §3, §5, §8): (sprite, raise)
        let mut sprites: Vec<(Inline, i32)> = vec![];
        let asked = r.conquest && code >= 4 && self.st.persons[att as usize].human();
        let mut s = if asked { vec![] } else { self.battle_report_head(assets, att, def, r.verdict) };
        // §2 conquest
        if r.conquest {
            match (code, r.occupied) {
                (3, _) => s.extend(fmt(0xBBD50, &[P(def), P(att)])),
                (4, Some([pigs, mus, adj, wine])) => {
                    s.extend(b"$W");
                    s.extend(fmt(0xBBE58, &[Loc(r.loc), P(att), Num(pigs as i32), Num(mus as i32), Word(0xB646C, adj), Num(wine as i32)]));
                }
                (5, Some(_)) => {
                    s.extend(b"$W");
                    s.extend(fmt(0xBBF90, &[Loc(r.loc), P(att)]));
                }
                _ => {}
            }
        }
        // §3 Gewinne
        s.extend(assets.text(0xBC07C));
        for row in &r.rows {
            s.extend(fmt(0xBC09C, &[P(row.person), Num(row.prisoners as i32), Num(row.markers as i32)]));
            sprites.extend([(Inline::Bank(691, row.colour), 18), (Inline::Bank(1444, row.colour), 18), (Inline::Icon(0x2C), 6)]);
        }
        for row in r.rows.iter().filter(|row| row.gain > 0) {
            s.extend(fmt(0xBC0C0, &[P(row.person), Good(r.good), Num(row.gain as i32)]));
        }
        // §4 Beschädigungen
        s.extend(assets.text(0xBC0F8));
        let (units, carts) = r.destroyed;
        if units > 0 || carts > 0 {
            s.extend(assets.text(0xBC100));
            if (units > 0) != (carts > 0) {
                s.extend(assets.text(0xBC11C));
            }
            if units > 0 {
                s.extend(fmt(0xBC124, &[Num(units as i32), Good(r.good)]));
            }
            if carts > 0 {
                s.extend(fmt(0xBC15C, &[Num(carts as i32)]));
            }
            s.extend(assets.text(0xBC0F8));
        }
        // §5 Verluste: the carter/sailor line, then the rows
        if r.class5 == 0 {
            s.extend(assets.text(0xBB86C));
        }
        s.extend(assets.text(0xBC1AC));
        s.extend(match (r.class5, code < 3) {
            (0, _) => assets.text(0xBC11C),
            (1, true) => assets.text(0xBC1C4),
            (1, false) => assets.text(0xBC204),
            (k, true) => fmt(0xBC23C, &[Num(k as i32)]),
            (k, false) => fmt(0xBC278, &[Num(k as i32)]),
        });
        for row in &r.rows {
            let l = row.losses;
            s.extend(fmt(0xBC2B8, &[P(row.person), Num(l[0] as i32), Num(l[1] as i32), Num(l[2] as i32), Num(l[3] as i32)]));
            sprites.extend((0..4).map(|c| (Inline::Unit(row.base + c, row.colour), 18)));
        }
        // §6 Bezahlung, castle damage, insurance
        s.extend(assets.text(0xBC2EC));
        s.extend(if r.premium > 0 { fmt(0xBC30C, &[P(att), Num(r.premium as i32)]) } else { fmt(0xBC34C, &[P(att)]) });
        if let Some((a, sec)) = r.damage {
            s.extend(fmt(if code == 4 { 0xBC378 } else { 0xBC3AC }, &[Num(a as i32)]));
            s.extend(fmt(0xBC3E0, &[Loc(r.loc), Word(0xB6814, (sec / 11).min(9))]));
        }
        match r.insurance {
            Some(Some(amount)) => s.extend(fmt(0xBC400, &[P(def), Num(amount)])),
            Some(None) => s.extend(fmt(0xBC43C, &[P(def)])),
            None => {}
        }
        // `$W` waits for the click on the current page, `$P` starts the next one
        let s: Vec<u8> = subst(&s, b"$W", b"");
        let mut it = sprites.into_iter();
        split_pages(&s).into_iter().map(|p| {
            let n = p.windows(2).filter(|w| w == b"%m").count();
            let mine = it.by_ref().take(n).collect();
            (p, mine)
        }).collect()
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

    fn banner_text(&self, title: &[u8]) -> Vec<u8> {
        let Some(h) = self.me() else { return vec![] };
        let mut src = [b"$t$|$H$3<$R".as_slice(), title, b", A.D. ", &t(&self.shown_year().to_string()), b"$|$C$("].concat();
        src.extend(t(&format!("{}, {}", self.person_name(h as u8), self.rank(h))));
        src.extend(b"$)$g$d");
        src
    }

    /// Gold display text (§9.1), highlighted when cash is negative.
    fn gold_text(&self) -> Vec<u8> {
        let Some(h) = self.me() else { return vec![] };
        // the bill page shows the cash right after paying; later pages the cash after the turn end
        let cash = match self.popups.front() {
            Some(Popup::Bill(_, c)) => *c,
            // a turn-end question is open: the cash after the bill, not the cash before the turn end (playtest report)
            _ if self.pending.is_some() && self.turn_end.pending_cash.is_some() => self.turn_end.pending_cash.unwrap(),
            Some(p @ Popup::Report(_)) if self.turn_end.turn_cash.is_some_and(|(k, _)| k == Self::report_key(p)) => self.turn_end.turn_cash.unwrap().1,
            _ => self.st.persons[h].cash(),
        };
        // thousands dotted like every %d (live A/B: "50.000.000 Taler")
        let n = t(&dotted(cash));
        if cash < 0 || self.gold_hot { [b"$t$L$h".as_slice(), &n, b" Taler$h$N"].concat() } else { [b"$t$L".as_slice(), &n, b" Taler$N"].concat() }
    }

    fn draw_banner(&self, frame: &mut Frame, assets: &Assets, title: &[u8], icon: bool) {
        if icon {
            frame.blit(&assets.icon(BANNER)[0], 1, 0);
        }
        text::draw(frame, &assets.font, &text::layout(&assets.font, &self.banner_text(title), &[], &[], 640, &[]), 0, 0);
        // Item text starts at the item's own origin; the window inset does not apply ([UNVERIFIED]).
        let gold = text::layout(&assets.font, &self.gold_text(), &[], &[], GOLD_RECT[2] + 24, &[]);
        text::draw(frame, &assets.font, &gold, GOLD_RECT[0] - 12, GOLD_RECT[1] - 12);
    }

    /// A yes/no dialog from an EXE string at a documented rectangle.
    /// Ours (pref `sell_all`): the Ja/Nein question before `Action::SellAll`.
    fn sell_all_ask(assets: &Assets) -> Action {
        let p = assets.prefs.borrow();
        let s = [&b"$C"[..], &t(p.tr("Die Vorräte aller Niederlassungen vor Ort verkaufen?", "Sell the stock of every branch locally?")), b"$N$N%m  %m"].concat();
        Action::YesNo(s, [140, 160, 360, 160], Box::new(Action::SellAll))
    }

    /// Ours (pref `sell_all`): one `SellStock` (all goods) per branch, in slot order, exactly what the empty-warehouse
    /// icon does by hand; then a summary per city.
    fn sell_all(&mut self, assets: &Assets) {
        let Some(h) = self.me() else { return };
        let mut rows = vec![];
        for b in self.st.props_of(h, mad_sim::state::KIND_BRANCH).collect::<Vec<_>>() {
            let (cash0, units) = (self.st.persons[h].cash(), (0..mad_sim::state::GOODS).map(|g| self.st.props[b].stock(g) as u32).sum::<u32>());
            self.sim(assets, Command::SellStock { branch: b as u8, good: 0xFF, qty: 0 });
            rows.push((self.st.props[b].loc(), units, self.st.persons[h].cash() - cash0));
        }
        let p = assets.prefs.borrow();
        let mut f = Form::new(b"$C^ ");
        f.txt(p.tr("Alles verkauft", "Sold everything")).raw(b" _$Z$N");
        // one row per city: "City: n Waren" left, the revenue right (the Optionen rows' `$E$R` layout)
        let total: i32 = rows.iter().map(|r| r.2).sum();
        let last = (p.tr("Zusammen", "Total").to_string(), String::new(), total);
        for (name, units, rev) in rows.iter().map(|&(c, u, r)| (self.loc(c).to_string(), format!(" {u} {}", p.tr("Waren", "goods")), r)).chain([last]) {
            if units.is_empty() {
                f.raw(b"$N");
            }
            f.raw(b"$|$L").txt(&format!("{name}:{units}")).raw(b"$E$R").txt(&format!("{} Taler", dotted(rev))).raw(b"$N");
        }
        let popup = f.popup(assets, 100, 440, None);
        self.popups.push_front(popup);
    }

    fn yes_no(assets: &Assets, src: Vec<u8>, rect: [i32; 4], yes: Action) -> Popup {
        // These strings end in `%m  %m`: Ja, Nein.
        let mut f = Form::new(&src);
        f.bind(assets.text(addr::JA), yes).bind(assets.text(addr::NEIN), Action::Close);
        f.popup_at(rect)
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

    fn end_turn_dialog(&self, assets: &Assets) -> Option<Popup> {
        // ours (`prefs.warnings`): the turn-start warnings again, since buying or ordering during the turn can cause them
        if let Some(h) = self.me()
            && assets.prefs.borrow().warnings
            && let lines = self.warning_lines(assets, h)
            && !lines.is_empty()
        {
            let pr = assets.prefs.borrow();
            let mut f = Form::new(b"$C^ ");
            f.txt(pr.tr("Warnung", "Warning")).raw(b" _$Z$L");
            for l in lines {
                f.txt(&l).raw(b"$N$Z");
            }
            f.raw(b"$C").txt(pr.tr("Runde trotzdem beenden?", "End the turn anyway?")).raw(b"$N$N%m  %m");
            f.bind(assets.text(addr::JA), Action::EndTurn).bind(assets.text(addr::NEIN), Action::Close);
            return Some(f.popup(assets, 100, 440, None));
        }
        if self.cfg.end & 0x20 != 0 {
            Some(Self::yes_no(assets, assets.text(addr::END_TURN), [160, 160, 320, 160], Action::EndTurn))
        } else if self.cfg.end & 0x10 != 0 && self.unvisited {
            Some(Self::yes_no(assets, assets.text(addr::NOT_VISITED), [140, 160, 360, 160], Action::EndTurn))
        } else {
            None
        }
    }

    /// Runs an action that was not triggered from the front popup (room hotspots).
    fn act_keep(&mut self, a: Action, ctx: &mut Ctx) -> Next {
        self.popups.push_front(Popup::Report(vec![]));
        self.act(a, ctx)
    }

    /// Ours (pref `confirmations`): the Ja/Nein question before an action the original runs at once. Selling a
    /// branch or residence and hiring a saboteur already ask in the original; a human castle buyer is asked by the sim.
    fn safety(&self, assets: &Assets, a: &Action) -> Option<Vec<u8>> {
        let p = assets.prefs.borrow();
        if !p.confirmations {
            return None;
        }
        let (de, en) = match a {
            Action::Sim(Command::Bribe { .. }, _) => ("Wirklich bestechen?", "Really bribe?"),
            Action::Sim(Command::Denounce { .. }, _) => ("Wirklich anschwärzen?", "Really denounce?"),
            Action::Sim(Command::SellCastle { .. }, _) => ("Wirklich verkaufen?", "Really sell?"),
            Action::Blackmail(_) => ("Wirklich erpressen?", "Really blackmail?"),
            Action::Dismiss(..) => ("Söldner wirklich entlassen?", "Really dismiss the troops?"),
            Action::Spied(target, _) if self.me().is_some_and(|me| self.st.spy_contract(me, *target as usize).is_none()) => ("Wirklich Spione anheuern?", "Really hire spies?"),
            _ => return None,
        };
        Some([&b"$C"[..], &t(p.tr(de, en)), b"$N$N%m  %m"].concat())
    }

    fn act(&mut self, a: Action, ctx: &mut Ctx) -> Next {
        // ours (pref `confirmations`): the question sits over the window the action came from; Ja runs the action
        // as if clicked there, Nein closes the question only
        if let Action::Sure(a) = a {
            self.popups.pop_front();
            return self.act_now(*a, ctx);
        }
        if let Some(q) = self.safety(ctx.assets, &a) {
            self.popups.push_front(Self::yes_no(ctx.assets, q, [140, 160, 360, 160], Action::Sure(Box::new(a))));
            return Next::Stay;
        }
        self.act_now(a, ctx)
    }

    fn act_now(&mut self, a: Action, ctx: &mut Ctx) -> Next {
        if let Action::Select(k) = a {
            // the list stays open; the bullets show the selection
            self.sel = if self.sel == Some(k) { None } else { Some(k) };
            self.sel_menu = match self.popups.front() { Some(Popup::Choice { menu, .. }) => *menu, _ => None };
            return Next::Stay;
        }
        if matches!(a, Action::WithSel(_, false)) && self.sel.is_none() {
            // the confirm icon without a selection: nothing happens, the list stays (live A/B)
            return Next::Stay;
        }
        // an office-list entry's action keeps the list open underneath (rules-31 §6)
        // (also Spielstand: its row boxes appear over the list)
        // (and the privileges menu: its info boxes open over it, live A/B 2026-11-15)
        let tree = matches!(self.popups.front(), Some(Popup::Choice { menu: Some(Menu::Tree(..) | Menu::Spielstand | Menu::Privileges | Menu::City(_)), .. }))
            // (and Bewerbung: the applicants window opens over its list, live A/B 2026-11-22)
            || matches!((self.popups.front(), &a), (Some(Popup::Choice { menu: Some(Menu::Apply), .. }), Action::Open(Menu::Applicants(..))));
        // a running battle view stays while its tactic answers go out; the fight's end finishes it
        let live = matches!(self.popups.front(), Some(Popup::Battle(v)) if v.live) && matches!(a, Action::Answer(_));
        if live {
        } else if !tree || matches!(a, Action::Close | Action::Nothing) {
            self.popups.pop_front();
        } else if let Action::Open(m) = a {
            // a window opened from the list goes on top of it
            let n = self.popups.len();
            self.open(ctx.assets, m);
            if self.popups.len() > n
                && let Some(p) = self.popups.pop_back()
            {
                self.popups.push_front(p);
            }
            return Next::Stay;
        }
        match a {
            Action::Close | Action::Nothing | Action::SkipLot => {}
            Action::EndTurn => {
                (self.branch, self.room) = (None, None);
                self.undo = ctx.assets.prefs.borrow().undo.then(|| Box::new(self.st.clone()));
                self.sim(ctx.assets, Command::EndTurn);
            }
            Action::Undo => {
                if let Some(g) = self.undo_game(ctx.assets) {
                    return Next::Go(Box::new(g));
                }
            }
            // Spiel beenden (0x4D880, rules-38 §6): the game goes to slot 5 [UNVERIFIED: whether the options screen asks
            // for the save], then the credits, then the program ends
            Action::Credits => return self.credits(ctx),
            Action::Quit => {
                if let Err(e) = ctx.assets.write_save(5, &self.st.to_game_dat()) {
                    eprintln!("autosave: {e}");
                }
                self.store_config(ctx.assets);
                return self.credits(ctx);
            }
            Action::Branch(b) => {
                self.branch = Some(b);
                self.unvisited = false;
            }
            Action::GiveUp => {
                (self.branch, self.room) = (None, None);
                self.sim(ctx.assets, Command::GiveUp);
                // `GiveUp` leaves the turn at phase 6; run on to the next player.
                self.run_cmd(ctx.assets, None, vec![]);
            }
            Action::Room(r) => {
                // leaving the Kontor for one of these rooms re-rolls its music on the way back (rules-39 §4)
                if matches!(r, Some(Room::Schreibstube | Room::Bezahlung | Room::Hinterzimmer | Room::Handel | Room::Kirche)) {
                    self.kontor_left = true;
                }
                (self.branch, self.room) = (None, r);
                // entry music (rules-14 §4.2): trade map and Löhne (0x57E70) group 0x19, castle screen group 0x1A, back room 0x10
                let music = match r {
                    Some(Room::Handel | Room::Bezahlung) => Some((0x19, 2, false)),
                    Some(Room::Burg(_)) => Some((0x1A, 2, false)),
                    Some(Room::Hinterzimmer) => Some((0x10, 2, true)),
                    _ => None,
                };
                if let Some((song, mode, coin)) = music {
                    self.sim(ctx.assets, Command::Music { song, mode, coin });
                }
                if let Some(Room::Burg(p)) = r
                    && self.book_shown.get(self.st.props[p].loc().wrapping_sub(14) as usize) == Some(&true)
                {
                    self.open(ctx.assets, Menu::Orders(p));
                }
            }
            // the EXE's message box is 320 wide at x 160 (live A/B: Bewerbung, Direktoren)
            Action::Text(a) => self.popups.push_front(Form::new(&ctx.assets.text(a)).popup(ctx.assets, 160, 320, None)),
            Action::Bytes(src) => self.popups.push_front(Form::new(&src).popup(ctx.assets, 140, 360, None)),
            Action::Boxed(src, rect) => self.popups.push_front(Form::new(&src).popup_at(rect)),
            Action::SellAll => self.sell_all(ctx.assets),
            Action::Inline(src, acts, rect) => {
                let mut f = Form::new(b"");
                f.inline(&src, acts);
                self.popups.push_front(f.popup_at(rect));
            }
            Action::NewPlayer => {
                // rules-11 §1: before 1671, fewer than six humans, a free start city; one EXE text each
                let free = self.st.clone().pick_start_city().is_some();
                if self.st.year >= 1671 || self.st.humans().count() >= 6 || !free {
                    let refusal = if self.st.humans().count() >= 6 { 0xBDCD0 } else if self.st.year >= 1671 { 0xBDD54 } else { 0xBDDC4 };
                    let mut f = Form::new(&ctx.assets.text(refusal));
                    f.bind(ctx.assets.text(addr::JA), Action::Close);
                    self.popups.push_front(f.popup_at([140, 160, 360, 160]));
                } else {
                    return Next::Go(Box::new(super::setup::PlayerSetup::join(self.st.clone())));
                }
            }
            Action::ConfirmText(s, rect, yes) => {
                // the EXE's `%j Ja$Z%j Nein` lines are menu items, like `%a`
                let mut f = Form::new(b"");
                let mut src = s.clone();
                while let Some(k) = src.windows(2).position(|w| w == b"%j") {
                    src[k + 1] = b'a';
                }
                f.inline(&src, vec![*yes, Action::Close]);
                self.popups.push_front(f.popup_at(rect));
            }
            Action::Confirm(a, yes) => self.popups.push_front(Self::yes_no(ctx.assets, ctx.assets.text(a), [160, 160, 320, 160], *yes)),
            Action::Sure(a) => return self.act_now(*a, ctx),
            Action::YesNo(s, rect, yes) => self.popups.push_front(Self::yes_no(ctx.assets, s, rect, *yes)),
            Action::Sell(b, good, qty) => {
                let qty = if qty == 0 && good != 0xFF { self.st.props[b].stock(good as usize) } else { qty };
                self.sim(ctx.assets, Command::SellStock { branch: b as u8, good, qty });
            }
            // a privilege dialog starts fresh: first allowed city, number 0 (the army dialog raises it to its minimum)
            Action::Open(m @ (Menu::PrivCity(_) | Menu::Project)) => {
                if let Menu::PrivCity(code) = m {
                    self.priv_city = self.priv_cities(code).first().copied().unwrap_or(0);
                }
                self.priv_n = 0;
                self.open(ctx.assets, m);
            }
            // castle info (0x549C0) rolls the castle music group on opening (rules-14 §4.2, place kinds < 3)
            Action::Open(m @ Menu::CastleInfo(_)) => {
                self.sim(ctx.assets, Command::Music { song: 0x1A, mode: 2, coin: false });
                self.open(ctx.assets, m);
            }
            Action::Open(m) => self.open(ctx.assets, m),
            Action::Recruit(p, amount) => {
                self.sim(ctx.assets, Command::Recruit { prop: p as u8, money: amount });
                self.amount = 0;
                self.open(ctx.assets, Menu::Recruit(p));
            }
            Action::Dismiss(p, slot, n) => self.sim(ctx.assets, Command::Dismiss { prop: p as u8, slot, amount: n }),
            Action::Fortify(p, which, amount) => {
                self.sim(ctx.assets, Command::Fortify { prop: p as u8, which, amount });
                self.amount = 0;
                self.open(ctx.assets, Menu::Improve(p, which));
            }
            Action::Manoeuvre(p) => {
                let before: Vec<u8> = (0..4).map(|k| self.st.props[p].training(k)).collect();
                self.sim(ctx.assets, Command::Manoeuvre { prop: p as u8 });
                let camp = self.st.props[p].kind() != mad_sim::state::KIND_CASTLE;
                let names = ctx.assets.name_table((if camp { 0xB6BF0 } else { 0xB6BE0 }, 4));
                let k = (0..4).find(|&k| self.st.props[p].training(k) != before[k]).unwrap_or(0);
                let msg = if camp { 0xBFB34 } else { 0xBFB04 };
                self.popups.push_front(Form::new(&subst(&ctx.assets.text(msg), b"%s", &t(&names[k]))).popup(ctx.assets, 140, 360, None));
                self.open(ctx.assets, Menu::Manoeuvre(p));
            }
            Action::Sim(cmd, then) => {
                // church bells after a donation or candle (0x49), the organ for an indulgence (0x4A)
                match cmd {
                    Command::Candles | Command::Alms => self.sounds.push(0x49),
                    // formats §10.6: leaving the church closes the church screen
                    Command::LeaveChurch => self.room = None,
                    Command::Indulgence => {
                        self.sounds.push(0x4A);
                        // rules-04b Ablass: the human then gets 0xACF03 in a box (160, 160, 320, 160)
                        self.popups.push_back(Form::new(&ctx.assets.text(0xACF03)).popup_at([160, 160, 320, 160]));
                    }
                    // rules-12 §3.8: the human's success box 2407 (the second-mistress box 2404 is the menu's)
                    Command::TakeMistress => self.popups.push_back(Form::new(&ctx.assets.text_id(2407)).popup_at([160, 140, 320, 200])),
                    _ => {}
                }
                self.sim(ctx.assets, cmd);
                if let Some(m) = then {
                    self.open(ctx.assets, m);
                }
            }
            Action::Spied(target, price) => {
                let Some(me) = self.me() else { return Next::Stay };
                let name = self.person_name(target);
                let first = self.first_name(target as usize);
                let genitive = if first.ends_with(['s', 'z', 'x']) { format!("{first}'") } else { format!("{first}s") };
                let Some(i) = self.st.spy_contract(me, target as usize) else {
                    self.sim(ctx.assets, Command::Spies { target, price });
                    // the yearly cost is a third of the tree price (rules-04 §3.2; live A/B)
                    let src = subst(&subst(&ctx.assets.text(0xBC904), b"%3N1", &t(&self.pref(target, 3, 1))), b"%d", dotted(price / 3).as_bytes());
                    self.popups.push_front(Form::new(&src).popup(ctx.assets, 120, 400, None));
                    return Next::Stay;
                };
                // A contract exists: the EXE's menus for a running (0xBC7E8) or paused (0xBC840) one.
                let toggle = Action::Sim(Command::Spies { target, price: 0 }, None);
                let (src, acts) = if self.st.heap.recs[i][9] != 0 {
                    (ctx.assets.text(0xBC7E8), vec![Action::Evidence(target), toggle, Action::Close])
                } else {
                    (ctx.assets.text(0xBC840), vec![toggle, Action::Evidence(target), Action::Sim(Command::CancelSpies { target }, None), Action::Close])
                };
                let src = subst(&subst(&src, b"%4N3", &t(&name)), b"%2N1", &t(&genitive));
                let mut f = Form::new(b"");
                f.inline(&src, acts);
                self.popups.push_front(f.popup(ctx.assets, 120, 400, None));
            }
            Action::PrivView(code) => {
                let holder = self.priv_holder_of();
                self.sim(ctx.assets, Command::PrivilegeView { holder: holder as u8, code });
                self.open(ctx.assets, Menu::PrivAsk(code));
            }
            Action::Priv(code, a, b) => {
                let holder = self.priv_holder_of();
                self.popups.retain(|p| !matches!(p, Popup::Choice { menu: Some(Menu::PrivCity(_) | Menu::PrivArmy(_) | Menu::PrivAsk(_) | Menu::Project | Menu::Tree(..)), .. } | Popup::Map(_)));
                let loc = self.st.persons[holder].loc() as usize;
                self.sim(ctx.assets, Command::Privilege { holder: holder as u8, code, a, b });
                let tid = |n: u32| ctx.assets.text_id(n);
                let name_id = u32::from_le_bytes(ctx.assets.exe_bytes(0x86778 + 4 * code as u32, 4).try_into().unwrap());
                // the army dialog prints "Euer Heer wird mit Waffen ausgerüstet..." under its text and waits for a click
                // (rules-38 §2.6 step 6, §2.7)
                if matches!(code, 28 | 29) {
                    self.open(ctx.assets, Menu::PrivArmy(code));
                    if let Some(p) = self.popups.pop_back() {
                        self.close_in_dialog(p, &tid(2147));
                    }
                }
                // the info boxes after a dialog (rules-38 §2.10, 2.11)
                let after = match code {
                    53 => Some((subst(&tid(3056), b"%s", &t(self.loc(loc as u8))), [160, 180, 320, 120])),
                    54 | 84 if a < 2 => Some((subst_seq(&tid(name_id + 5), b"%s", &[t(self.loc(loc as u8)), tid(name_id + 2 + a as u32)]), [160, 140, 320, 200])),
                    _ => None,
                };
                if let Some((src, rect)) = after {
                    self.popups.push_front(Form::new(&src).popup_at(rect));
                }
                if code == 25 {
                    self.reopen(ctx.assets, Menu::Insurance);
                }
            }
            Action::PrivPage => {
                self.priv_page ^= 1;
                self.reopen(ctx.assets, Menu::Privileges);
            }
            Action::PrivHolder(x) => {
                (self.priv_holder, self.priv_page) = (x, 0);
                self.reopen(ctx.assets, Menu::Privileges);
            }
            Action::Medicus => {
                let Some(me) = self.me() else { return Next::Stay };
                let level = 11 - (self.st.persons[me].life() as usize / 2).min(11);
                // the twelve verdicts follow each other in the EXE, one NUL apart
                let mut a = 0xA1E50;
                let mut line = vec![];
                for _ in 0..=level {
                    line = ctx.assets.text(a);
                    a += line.len() as u32 + 1;
                    while ctx.assets.exe_bytes(a, 1) == [0] {
                        a += 1;
                    }
                }
                let src = subst(&ctx.assets.text(0xA1E09), b"%s", &line);
                self.popups.push_front(Form::new(&src).popup(ctx.assets, 120, 400, None));
            }
            Action::Blackmail(target) => self.sim(ctx.assets, Command::Blackmail { target }),
            Action::Evidence(target) => {
                let Some(me) = self.me() else { return Next::Stay };
                let n = self.st.spy_contract(me, target as usize).map_or(0, |i| mad_sim::heap::r32(&self.st.heap.recs[i], 0x0B).count_ones());
                let src = subst(&subst(&ctx.assets.text(0xBC8BC), b"%3N5", &t(&self.person_name(target))), b"%d", &t(&dotted(n)));
                // What can be done with evidence is ours: blackmail or denounce (rules-04 §3.4, §3.5).
                let mut f = Form::new(&src);
                f.raw(b"$Z$C").item(t("Erpressen"), Action::Blackmail(target)).raw(b"   ").item(t("Anzeigen"), Action::Open(Menu::Listener(target))).raw(b"   ").item(t("Zurück"), Action::Close);
                self.popups.push_front(f.popup(ctx.assets, 120, 400, None));
            }
            Action::Sabotage(target, price) => {
                let name = self.first_name(target as usize);
                let genitive = if name.ends_with(['s', 'z', 'x']) { format!("{name}'") } else { format!("{name}s") };
                let (src, acts) = if self.st.saboteur_on(self.me().unwrap_or(0), target as usize).is_some() {
                    (ctx.assets.text(0xBC994), vec![Action::Sim(Command::CancelSaboteur { target }, None), Action::Close])
                } else {
                    (ctx.assets.text(0xBCA0C), vec![Action::Sim(Command::Saboteur { target, price }, None), Action::Close])
                };
                let _ = genitive;
                let src = subst(&subst(&src, b"%2N1", &t(&self.pref(target, 2, 1))), b"%d", dotted(price).as_bytes());
                let mut f = Form::new(b"");
                f.inline(&src, acts);
                self.popups.push_front(f.popup(ctx.assets, 120, 400, None));
            }
            Action::Opt(o, m) => {
                match o {
                    Opt::Flag(bit) => {
                        self.cfg.opts ^= bit;
                        (self.cfg.end, self.cfg.announce) = (self.cfg.opts as u8, self.cfg.opts & 0x100 != 0);
                    }
                    // steps of 8, clamped at 0 and the top (rules-44 §1.2)
                    Opt::Vol(i, d) => {
                        let (v, top) = (self.cfg.vol[i], if i == 2 { 255 } else { 127 });
                        self.cfg.vol[i] = if d < 0 { v.saturating_sub(8) } else if v >= top - 8 { top } else { v + 8 };
                    }
                    // Sprachausgabe is bit 0x80 of the option dword (rules-44 §1.2)
                    Opt::Voice => self.cfg.opts ^= 0x80,
                    Opt::Film => self.cfg.black_box = !self.cfg.black_box,
                    Opt::Scroll => self.cfg.text_speed = (self.cfg.text_speed + 1) % 6,
                    Opt::Pref(k) => {
                        let mut p = ctx.assets.prefs.borrow_mut();
                        match k {
                            Pref::Fullscreen => p.fullscreen ^= true,
                            Pref::IntegerScale => p.integer_scale ^= true,
                            Pref::Speed => p.speed = p.speed % 4 + 1,
                            Pref::Autosave => p.autosave_years = match p.autosave_years { 0 => 1, 1 => 5, 5 => 10, _ => 0 },
                            Pref::Undo => p.undo ^= true,
                            // Aus, Ein (box at the pointer), Zeile (line at the bottom)
                            Pref::Tooltips => (p.tooltips, p.tip_line) = match (p.tooltips, p.tip_line) {
                                (false, _) => (true, false),
                                (true, false) => (true, true),
                                (true, true) => (false, false),
                            },
                            Pref::Shortcuts => p.shortcuts ^= true,
                            Pref::Warnings => p.warnings ^= true,
                            Pref::Lang => p.lang = if p.lang == crate::prefs::Lang::De { crate::prefs::Lang::En } else { crate::prefs::Lang::De },
                            Pref::ProductionHelp => p.production_help ^= true,
                            Pref::DebtMercy => p.debt_mercy ^= true,
                            Pref::MoreWorkers => p.more_workers ^= true,
                            Pref::SeedChoice => p.seed_choice ^= true,
                            Pref::SellAll => p.sell_all ^= true,
                            Pref::Ledger => p.ledger ^= true,
                            Pref::PriceTable => p.price_table ^= true,
                            Pref::EventLog => p.event_log ^= true,
                            Pref::OrderCopy => p.order_copy ^= true,
                            Pref::Confirmations => p.confirmations ^= true,
                            Pref::OfficeInfo => p.office_info ^= true,
                            Pref::SkipTrial => p.skip_trial ^= true,
                Pref::ContestNames => p.contest_names ^= true,
                            Pref::SkipLot => p.skip_lot ^= true,
                        }
                        self.st.house = p.house();
                        if let Err(e) = p.save(&ctx.assets.user_saves) {
                            eprintln!("prefs: {e}");
                        }
                    }
                }
                // the Musik screen saves the config when it is left; the others wait for the next save point (rules-44 §1.1)
                if m == Menu::Music {
                    self.store_config(ctx.assets);
                }
                self.open(ctx.assets, m);
            }
            Action::Step(..) | Action::ToggleOrder(..) => unreachable!("handled by click_form"),
            Action::SaveName(k) => {
                (self.save_edit, self.child_name) = (Some(k), vec![]);
                self.open(ctx.assets, Menu::Save);
            }
            Action::Save(k) => match ctx.assets.write_save(k, &self.st.to_game_dat()) {
                Ok(p) => {
                    eprintln!("saved {}", p.display());
                    self.store_config(ctx.assets);
                    // "Spielstand gespeichert..." (EXE 0xBDC78)
                    self.popups.push_front(Form::new(&ctx.assets.text(0xBDC78)).popup(ctx.assets, 100, 440, None));
                }
                Err(e) => self.info(ctx.assets, &format!("Fehler beim Speichern: {e}")),
            },
            Action::Load(k) => return Next::Go(menu::load_game(ctx.assets, k, Some(self.st.rng))),
            Action::AnswerPair(a, b) => {
                if let Some(Pending { cmd, mut answers, .. }) = self.pending.take() {
                    answers.extend([a, b]);
                    self.run_cmd(ctx.assets, cmd, answers);
                }
            }
            Action::Select(_) | Action::Inert => {}
            Action::WithSel(acts, _) => {
                let Some(k) = self.sel.take() else { return Next::Stay };
                if let Some(a) = acts.get(k as usize).cloned() {
                    return self.act(a, ctx);
                }
            }
            Action::Answer(v) => {
                if let Some(Pending { cmd, mut answers, ask }) = self.pending.take() {
                    answers.push(v);
                    self.church_after(ctx.assets, &ask, v);
                    // a menu printed into the report window (gifts, sub-plots) stays there, the reaction prints right
                    // under it (rules-63 §2, rules-13)
                    if let Some((src, items)) = self.turn_end.report_menu.take() {
                        // the chosen gem stays lit (live A/B 2026-11-22); inline menus answer bullet k with Answer(k)
                        self.turn_end.window.push(raw_line(&answered(&src, &items), Some(v as usize)));
                        // the siege goes on (0x9F69D) or is dissolved (0x9F673), printed under the answer (rules-21 §2.2)
                        if let Ask::ContinueSiege { .. } = ask {
                            self.turn_end.window.push(raw_line(&ctx.assets.text(if v == 0 { 0x9F69D } else { 0x9F673 }), None));
                        }
                    }
                    self.run_cmd(ctx.assets, cmd, answers);
                    if let Ask::Match { target, .. } = ask {
                        self.kupplerin_after(ctx.assets, target as usize, v == 0);
                    }
                    // the donation prints "Ihr stiftet ein..." under the building menu and waits for a click (rules-38
                    // §2.3 step 4)
                    if let Ask::Building { city, .. } = ask
                        && v < 5
                        && self.pending.is_none()
                    {
                        let tid = |n: u32| ctx.assets.text_id(n);
                        let mut f = Form::default();
                        self.question(ctx.assets, &mut f, &ask);
                        let msg = subst_seq(&tid(2528), b"%s", &[tid(2520 + v), t(self.loc(city))]);
                        self.close_in_dialog(f.popup_at([120, 120, 400, 240]).with_menu(Menu::PrivAsk(9)), &msg);
                    }
                }
            }
        }
        Next::Stay
    }

    /// Ours: the game as it was before the last turn end (like a load of that moment), once.
    fn undo_game(&mut self, assets: &Assets) -> Option<Game> {
        let mut st = *self.undo.take()?;
        // a fresh seed, so the same decisions can turn out differently
        st.rng = mad_sim::rng::Rng::new(super::setup::clock_seed());
        let mut g = Game::start(assets, st);
        g.seed = self.seed;
        Some(g)
    }

    fn info(&mut self, assets: &Assets, s: &str) {
        let mut f = Form::new(b"$C");
        f.txt(s);
        self.popups.push_front(f.popup(assets, 100, 440, None));
    }

    /// Click on a form item: words and digits step by the clicked half and the open menu is
    /// rebuilt; everything else acts.
    /// A dialog that prints its closing line under its own text and waits for a click (rules-38 §2.3 step 4, §2.6
    /// step 6): `p` as it was answered, its items inert, `msg` below; any click closes it (`click_form`).
    fn close_in_dialog(&mut self, p: Popup, msg: &[u8]) {
        let Popup::Choice { rect, mut src, items, acts, menu, gems } = p else { return };
        src.extend_from_slice(msg);
        let acts = vec![Action::Inert; acts.len()];
        self.popups.push_front(Popup::Choice { rect, src, items, acts, menu, gems });
    }

    fn click_form(&mut self, ctx: &mut Ctx, w: &Window, acts: &[Action], pos: (i32, i32)) -> Next {
        // A window without choices (information, or an answered dialog with its closing line, `close_in_dialog`)
        // closes on any click; the Bewerbung applicants window only on a right click (live A/B 2026-11-22: left
        // clicks on its text and its corner do nothing)
        if acts.iter().all(|a| matches!(a, Action::Inert)) {
            if !matches!(self.popups.front(), Some(Popup::Choice { menu: Some(Menu::Applicants(..)), .. })) {
                self.popups.pop_front();
            }
            return Next::Stay;
        }
        let Some(k) = w.item_at(pos) else { return Next::Stay };
        let r = w.item_rect(k);
        let up = pos.1 < r.y + r.h / 2;
        match acts[k].clone() {
            Action::Step(f, step) => self.step(ctx.assets, f, if up { step } else { -step }),
            Action::ToggleOrder(b, k) => {
                let on = self.st.props[b].order(k as usize)[7] != mad_sim::economy::ST_CONFIRMED;
                self.sim(ctx.assets, Command::ConfirmOrder { branch: b as u8, slot: k, on });
            }
            a => return self.act(a, ctx),
        }
        if let Some(Popup::Choice { menu: Some(m), .. }) = self.popups.front() {
            let m = *m;
            self.reopen(ctx.assets, m);
        }
        Next::Stay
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

    /// The election screen ends on the human's vote prompt the sim waits for (an answered vote is followed by its coin).
    fn live_vote(&self, el: &Elect) -> bool {
        matches!(self.pending.as_ref().map(|p| &p.ask), Some(Ask::Vote { .. })) && el.steps.last().is_some_and(|s| s.ask)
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

    /// Ours: a one-line gold hint at the bottom of a full-screen scene.
    fn draw_hint(frame: &mut Frame, assets: &Assets, text: &str) {
        Window::new(assets, [20, 436, 600, 40], &[b"$g$C".to_vec(), t(text)].concat(), &[], &[], &[]).draw_text(frame, assets);
    }

    /// The auction hall runs by itself (rules-08 §1.4, rules-25 §1): a human bids by pressing his hotkey, otherwise the
    /// tick ends when its frames (50 ms each) and its speech are done; a click cuts a hammer tick's wait short
    /// (rules-25 §1.3 step 6). Ours: every tick stays at least 100 ms so a bid line can be read [UNVERIFIED].
    fn auction_input(&mut self, ctx: &mut Ctx, input: &crate::input::Input) -> Option<Next> {
        let Some(Ask::AuctionTick { strip, fresh, blow, hammer, lot, .. }) = self.pending.as_ref().map(|q| &q.ask) else { return None };
        if !matches!(self.popups.front(), Some(Popup::Choice { menu: Some(Menu::Question), .. })) {
            return None;
        }
        let frames: u32 = strip.iter().skip(*fresh as usize).map(|&(_, a, b)| u32::from(b.saturating_sub(a))).sum();
        let (blow, hammer, lot) = (*blow, *hammer, *lot);
        // ours (`prefs.skip_lot`): a skipped lot's ticks are answered "nobody presses" at once, the same answers a
        // silent human gives by waiting, so the sim's draws and the result are those of watching it
        let skip = ctx.assets.prefs.borrow().skip_lot;
        match self.skip_lot {
            Some(l) if skip && (l == lot || l == 0xFF) => {
                self.skip_lot = Some(lot);
                return Some(self.act(Action::Answer(0), ctx));
            }
            Some(_) => self.skip_lot = None,
            None => {}
        }
        for e in &input.events {
            match *e {
                Event::Key(Key::Tab) if skip => {
                    self.skip_lot = Some(lot);
                    return Some(self.act(Action::Answer(0), ctx));
                }
                Event::Left(x, y)
                    if skip
                        && let Some(Popup::Choice { acts, .. }) = self.popups.front()
                        && let Some(w) = self.popups.front().and_then(|p| p.window(ctx.assets, &[]))
                        && w.item_at((x, y)).is_some_and(|k| matches!(acts.get(k), Some(Action::SkipLot))) =>
                {
                    self.skip_lot = Some(lot);
                    return Some(self.act(Action::Answer(0), ctx));
                }
                Event::Key(Key::Char(c)) => {
                    let k = self.st.humans().take(6).position(|h| self.st.persons[h].hotkey().eq_ignore_ascii_case(&c));
                    if let Some(k) = k {
                        return Some(self.act(Action::Answer(k as u32 + 1), ctx));
                    }
                }
                Event::Left(..) if blow => return Some(self.act(Action::Answer(0), ctx)),
                Event::Key(Key::Escape) => return Some(self.act(Action::Answer(mad_sim::AUCTION_ESC), ctx)),
                // any other key ends the tick's wait (rules-42 §8)
                Event::Key(_) => return Some(self.act(Action::Answer(0), ctx)),
                _ => {}
            }
        }
        // rules-42 §8: the auctioneer's frames (one BIOS tick each), 200 ms after the second blow, the blow's speech,
        // then the menu wait: 1.5 s after a tick with frames, else 2.0 s
        let anim = frames * 55 + if blow { u32::from(hammer == 2) * 200 + self.timers.speech } else { 0 };
        if self.timers.ask >= anim + if frames > 0 { 1500 } else { 2000 } {
            return Some(self.act(Action::Answer(0), ctx));
        }
        Some(Next::Stay)
    }

    fn repeatable(&self, assets: &Assets, pos: (i32, i32)) -> bool {
        // the castle order word waits for the release (rules-26 §7.3), the status glyph is not a Step
        let step = |w: &crate::screens::Window, acts: &[Action]| {
            w.item_at(pos).and_then(|k| acts.get(k)).is_some_and(|a| matches!(a, Action::Step(f, _) if !matches!(f, Field::Order(_, _, OrderField::TroopKind))))
        };
        // castle screen: the troop counts and the order book toggle repeat as well
        let room = |r| matches!(r, Some(Room::Burg(_))) && matches!(self.room_action(assets, r.unwrap(), pos), Some(Action::Dismiss(..) | Action::Open(Menu::Orders(_))));
        match self.popups.front() {
            Some(p @ Popup::Choice { acts, menu: Some(Menu::Orders(_)), rect, .. }) if self.popups.len() == 1 => {
                if hit(*rect, pos) { p.window(assets, &[]).is_some_and(|w| step(&w, acts)) } else { room(self.room) }
            }
            Some(p @ Popup::Choice { acts, .. }) => p.window(assets, &[]).is_some_and(|w| step(&w, acts)),
            Some(_) => false,
            None if matches!(self.room, Some(Room::Burg(_))) => room(self.room),
            // the wage percentages repeat too: the screen only redraws its coin pictures (rules-54 §4)
            None if self.room == Some(Room::Bezahlung) => true,
            None => self.branch.is_some_and(|b| {
                let (w, acts) = self.branch_window(assets, b, &[]);
                step(&w, &acts)
            }),
        }
    }

    /// A click or key on the room or Kontor (no window in front).
    fn handle_room_event(&mut self, ctx: &mut Ctx, e: Event) -> Next {
        match (e, self.branch) {
            (Event::Right(..) | Event::Key(Key::Escape), Some(_)) => self.branch = None,
            // leaving a room: a castle goes back to Söldner & Räuber, the Kreditbuch to the Schreibstube (live A/B)
            (Event::Right(..) | Event::Key(Key::Escape), None) if self.room.is_some() => {
                self.room = match self.room {
                    Some(Room::Burg(_)) => Some(Room::Truppen),
                    Some(Room::Kreditbuch) => Some(Room::Schreibstube),
                    _ => None,
                }
            }
            // the gold display opens the bribery map (0x4F370 = 0x45C30 mode 1) on every screen with a banner that
            // calls it: Kontor, map, branch, Schreibstube, Kirche, wages, Söldner, Hinterzimmer, Kirchgang (rules-64 §1)
            (Event::Left(x, y), _)
                if hit(GOLD_RECT, (x, y))
                    && self.me().is_some()
                    && (self.branch.is_some() || matches!(self.room, Some(Room::Handel | Room::Schreibstube | Room::Kirche | Room::Bezahlung | Room::Truppen | Room::Hinterzimmer | Room::Kirchgang))) =>
            {
                self.open(ctx.assets, Menu::Targets(Plot::Bribe));
            }
            // ours: Tab opens the Extras window (all our options and windows) wherever no window is in front
            (Event::Key(Key::Tab), _) if self.me().is_some() => self.open(ctx.assets, Menu::Extras(0)),
            // ours (pref `sell_all`): V at the Kontor or on the Handel map
            (Event::Key(Key::Char(b'v' | b'V')), None) if self.me().is_some() && matches!(self.room, None | Some(Room::Handel)) && ctx.assets.prefs.borrow().sell_all => {
                return self.act(Self::sell_all_ask(ctx.assets), ctx);
            }
            (Event::Left(x, y), None) if self.room == Some(Room::Bezahlung) => self.wage_click(ctx.assets, (x, y)),
            (Event::Left(x, y), None) if let Some(r) = self.room => {
                if let Some(a) = self.room_action(ctx.assets, r, (x, y)) {
                    self.spot_click = Some((x, y));
                    let n = self.act_keep(a, ctx);
                    if !matches!(n, Next::Stay) {
                        return n;
                    }
                }
            }
            (Event::Left(x, y), Some(b)) => {
                let n = self.click_branch(ctx, b, (x, y));
                if !matches!(n, Next::Stay) {
                    return n;
                }
            }
            // ours: `u` in the Kontor takes the last turn end back (Rückgängig option)
            (Event::Key(Key::Char(b'u' | b'U')), None) if self.room.is_none() && self.undo.is_some() => return self.act(Action::Undo, ctx),
            // Right click in the Kontor ends the round (spec 01), confirmed per config (§9.2).
            (Event::Right(..), None) if self.me().is_some() => match self.end_turn_dialog(ctx.assets) {
                Some(p) => self.popups.push_back(p),
                None => drop(self.act(Action::EndTurn, ctx)),
            },
            (Event::Left(x, y), None) => self.click_kontor(ctx.assets, (x, y)),
            // ours (`prefs.shortcuts`): Kontor keys, Space / Enter end the turn, ? the key list
            (Event::Key(k), _) if self.me().is_some() && ctx.assets.prefs.borrow().shortcuts && self.shortcut(ctx, k) => {}
            // ours: the production help of the branch screen (key H) and the Kontor keys of the ledger and the
            // price table, each behind its option
            (Event::Key(Key::Char(c)), Some(b)) if c.eq_ignore_ascii_case(&b'h') && ctx.assets.prefs.borrow().production_help => self.open(ctx.assets, Menu::ProdHelp(b)),
            // ours (pref `order_copy`): C copies the branch's four order slots, E writes them into this branch through
            // the sim, which sets each slot's status
            (Event::Key(Key::Char(c)), Some(b)) if matches!(c.to_ascii_lowercase(), b'c' | b'e') && ctx.assets.prefs.borrow().order_copy => {
                let msg = if c.eq_ignore_ascii_case(&b'c') {
                    self.clip = Some(std::array::from_fn(|k| self.st.props[b].order(k)));
                    ctx.assets.prefs.borrow().tr("Aufträge kopiert.", "Orders copied.")
                } else if let Some(clip) = self.clip {
                    for (k, order) in clip.into_iter().enumerate() {
                        self.sim(ctx.assets, Command::SetOrder { branch: b as u8, slot: k as u8, order });
                    }
                    return Next::Stay;
                } else {
                    ctx.assets.prefs.borrow().tr("Noch nichts kopiert.", "Nothing copied yet.")
                };
                self.popups.push_front(Form::new(&[&b"$C"[..], &t(msg)].concat()).popup(ctx.assets, 160, 320, None));
            }
            (Event::Key(Key::Char(c)), None) if self.room.is_none() && self.me().is_some() => {
                let (ledger, prices, log) = { let p = ctx.assets.prefs.borrow(); (p.ledger, p.price_table, p.event_log) };
                match c.to_ascii_lowercase() {
                    b'b' if ledger => self.open(ctx.assets, Menu::Ledger(0)),
                    b'p' if prices => self.open(ctx.assets, Menu::Prices),
                    b'l' if log => self.open(ctx.assets, Menu::Log(0)),
                    _ => {}
                }
            }
            _ => {}
        }
        Next::Stay
    }

    fn click_kontor(&mut self, assets: &Assets, pos: (i32, i32)) {
        self.spot_click = None;
        if self.me().is_none() {
            return;
        }
        if hit(GOLD_RECT, pos) {
            // Gold display (0x4F370): bribery (spec 03 §4.1).
            return self.open(assets, Menu::Targets(Plot::Bribe));
        }
        if hit(BANNER_RECT, pos) {
            // Banner (0x4D1E0): Spieloptionen (§10.8).
            self.room = Some(Room::Optionen);
            return;
        }
        // First match wins where rectangles overlap (Bezahlung over Handel), see `spot_table`.
        let Some(&(spot, ..)) = SPOTS.iter().find(|s| hit(s.3, pos)) else { return };
        self.spot_click = Some(pos);
        let confessionless = self.me().is_some_and(|h| self.st.persons[h].religion() == 2);
        match spot {
            Spot::Handel => self.room = Some(Room::Handel),
            Spot::Spielstand => self.open(assets, Menu::Spielstand),
            Spot::Schreibstube => self.room = Some(Room::Schreibstube),
            Spot::Bezahlung => self.room = Some(Room::Bezahlung),
            Spot::Hinterzimmer => self.room = Some(Room::Hinterzimmer),
            // §9.2: confessionless players get the confession choice instead of the church.
            Spot::Kirche if confessionless => self.open(assets, Menu::JoinChurch),
            Spot::Kirche => self.room = Some(Room::Kirche),
            Spot::Truppen => self.room = Some(Room::Truppen),
            Spot::GiveUp => self.popups.push_back(Self::yes_no(assets, assets.text(addr::GIVE_UP), [100, 140, 440, 200], Action::GiveUp)),
        }
    }

    fn spot_label(&self, assets: &Assets, spot: Spot, label: u32) -> Vec<u8> {
        let kirche_eintritt = spot == Spot::Kirche && self.me().is_some_and(|h| self.st.persons[h].religion() == 2);
        assets.text(if kirche_eintritt { KIRCHENEINTRITT } else { label })
    }

    /// §9.3 report spread: book + banner "Erträge"; left page production rows with goods sprites,
    /// right page exports. The "^ Produktion _" heading is not an EXE string we located; ours.
    /// City info (rules-11 §11.2): wealth rings, goods sprites and the warehouse icon next to the
    /// text rows. Which goods count as "Hauptproduktion" / "Begehrte Güter" is [UNVERIFIED]:
    /// the three best and three worst yields.
    fn draw_city_extras(&self, frame: &mut Frame, assets: &Assets, c: u8, w: &Window) {
        let mut rows: Vec<(i32, i32)> = vec![]; // (y, right edge) per text row
        for &(x, y, g) in w.laid.glyphs.iter().filter(|g| g.2 != text::SPACE) {
            let r = x + assets.font.glyphs[g as usize].width as i32 + 1;
            match rows.last_mut() {
                Some(last) if last.0 == y => last.1 = last.1.max(r),
                _ => rows.push((y, r)),
            }
        }
        // Begehrte Güter is the row before the blank gap above the Lager line (which may wrap to two rows)
        let Some(n) = rows.windows(2).rposition(|w| w[1].0 - w[0].0 > 30).map(|i| i + 2) else { return };
        if n < 6 {
            return;
        }
        let city = &self.st.cities[c as usize];
        let (ox, oy) = (80, 20);
        // rules-48 §1: one good per group of five, the best by yield (Hauptproduktion) and by price · 100 / (7 + g)
        // (Begehrte Güter), strict `>` from 0 so ties and all-zero groups keep the lower good
        let best = |v: &dyn Fn(usize) -> i32| -> Vec<usize> {
            (0..3).map(|k| (5 * k..5 * k + 5).fold((5 * k, 0), |(bg, bv), g| if v(g) > bv { (g, v(g)) } else { (bg, bv) }).0).collect()
        };
        let haupt = best(&|g| city.yield_(g) as i32);
        let begehrt = best(&|g| city.price(g) as i32 * 100 / (7 + g as i32));
        // %j sprites 36 px wide, 42 apart, top 6 px above the line; x from the centred lines (rules-48 §1.3)
        for (row, goods, x0) in [(n - 3, haupt, 278), (n - 2, begehrt, 273)] {
            let y = rows[row].0;
            for (k, g) in goods.into_iter().enumerate() {
                frame.blit(&assets.icon(GOOD_SPRITE + g as u16)[0], ox + x0 + 42 * k as i32, oy + y - 6);
            }
        }
        // the Lager item's icon ICON2F at the item's start (live A/B capture)
        if !w.laid.items.is_empty() {
            let it = w.item_rect(0);
            let own = self.me().is_some_and(|h| self.st.branch_at(h, c as usize).is_some());
            frame.blit(&assets.icon(if own { 0x30 } else { 0x2F })[0], it.x, it.y - ICON_DY); // open / close (formats §11.2)
        }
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

    fn draw_map(&self, frame: &mut Frame, assets: &Assets, plot: Plot, mouse: (i32, i32)) {
        // over the room it was opened from (bribery comes from the Kontor's gold display, live capture)
        match self.room {
            Some(r) => self.draw_room(frame, assets, r, mouse, false),
            None => {
                frame.blit(&assets.icon(KONTOR_BG)[0], 0, 0);
                self.draw_banner(frame, assets, &assets.text(addr::KONTOR), true);
            }
        }
        let (ox, oy) = Self::MAP_AT;
        frame.blit(&assets.icon(0x25)[0], ox, oy);
        let hit = self.map_hit(assets, mouse);
        let title = match hit {
            Some(l) => format!("{} in {}", plot.verb(), self.loc(l)),
            None => format!("{}...", plot.verb()),
        };
        let src = [b"$C^ ".as_slice(), &t(&title), b" _"].concat();
        text::draw(frame, &assets.font, &text::layout(&assets.font, &src, &[], &[], 480, &[]), ox, oy);
        // rules-29 §4: the place's sprite 0x106 + place at its highlight origin
        if let Some(l) = hit {
            let (hx, hy) = MAP_HL[l as usize];
            frame.blit(&assets.icon(0x106 + l as u16)[0], ox + hx, oy + hy);
        }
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

    /// A catalogue page of the auction (rules-15 §1.2): the open book, "Position n" and the lot picture on the
    /// left, the Exposé text on the right.
    #[allow(clippy::too_many_arguments)]
    fn draw_catalogue(&self, frame: &mut Frame, assets: &Assets, n: u8, kind: u8, pic: u16, seller: u8, v: [i32; 4], price: i32) {
        frame.blit(&assets.icon(BOOK)[0], 0, 40);
        frame.blit(&assets.icon(BANNER)[0], 1, 0);
        text::draw(frame, &assets.font, &text::layout(&assets.font, &assets.text(0xBAE24), &[], &[], 640, &[]), 0, 0);
        let left = [b"$t$|$4H$10>$56<$Z$C^ Position ".to_vec(), t(&(n as u32 + 1).to_string()), b" _$N$N".to_vec()].concat();
        text::draw(frame, &assets.font, &text::layout(&assets.font, &left, &[], &[], 640, &[]), 0, 0);
        frame.blit(&assets.icon(pic)[0], 118, 150);
        let u_form = |count: i32, id: u32| -> Vec<u8> {
            let w = |n: u32| assets.text_id(n).iter().filter_map(|&c| crate::input::from_cp437(c)).collect::<String>();
            // grammatical gender of the noun (0 m, 1 f, 2 n); the residence names 58..67 by their German genders [UNVERIFIED table]
        let g = match id { 20 | 23 | 60 | 61 | 62 | 67 => 2, 24 | 58 | 59 | 63 | 65 | 66 => 1, _ => 0 };
            t(&if count == 1 { format!("{} {}", w(3 * 107 + 3 + g), w(3 * 107 + id)) } else { format!("{count} {}", w(7 * 107 + id)) })
        };
        let me = t(&self.pref(seller, 3, 5));
        let right = match kind {
            12 => subst_seq(&subst_seq(&subst(&assets.text(0xBAE64), b"%4u", &u_form(v[0], 19 + v[1] as u32)), b"%3N5", std::slice::from_ref(&me)), b"%d", &[t(&v[2].to_string()), t(&price.to_string())]),
            14 => subst(&subst(&subst(&subst(&assets.text(0xBAF20), b"%5W", &t(&self.wform(assets, 5, v[0] as u16))), b"%o", &t(self.loc(v[1] as u8))), b"%3N1", &t(&self.pref(seller, 3, 1))), b"%d", &t(&dotted(price))),
            _ => {
                let adj = assets.name_table((0xB6F8C, 5)).get(v[0].clamp(0, 4) as usize).cloned().unwrap_or_default();
                let s = subst(&subst(&assets.text(0xBAFD0), b"%1N1", &t(&self.pref(seller, 1, 1))), b"%se", &t(&format!("{adj}e")));
                let s = subst(&subst(&s, b"%o", &t(self.loc(v[1] as u8))), b"%4u", &u_form(v[2], 33));
                subst_seq(&s, b"%d", &[t(&v[3].to_string()), t(&price.to_string())])
            }
        };
        text::draw(frame, &assets.font, &text::layout(&assets.font, &right, &[], &[], 640, &[]), 0, 0);
    }

    fn draw_ertraege(&self, frame: &mut Frame, assets: &Assets, prod: &[(u8, u32)], exports: Option<i64>, given: u32) {
        frame.blit(&assets.icon(BOOK)[0], 0, 40);
        self.draw_banner(frame, assets, &assets.text(addr::ERTRAEGE), true);
        // EXE 0xBD9E0 `$t$|$4H$10>$56<$Z$C^ Produktion _$Z` (rules-23 §1; live A/B: the half line before the heading)
        let mut left = assets.text(0xBD9E0);
        let mut items = vec![];
        let mut amounts = vec![];
        let mut sprites = vec![];
        if prod.is_empty() {
            left.extend(assets.text(addr::NONE_PRODUCED));
        }
        // rules-38 §8: rows in good order, at most 13 (11 with the given-away line); after the 8th row the second
        // column (the right page) starts; goods past the list are summed in "Weiteres" (0xBDA68, icon 0x150)
        let mut goods: Vec<(u8, u32)> = prod.iter().copied().filter(|p| p.1 > 0).collect();
        goods.sort_by_key(|p| p.0);
        let cap = if given > 0 { 11 } else { 13 };
        // rules-50 §3: each good's row is preceded by its harvest line for up to 1.5 s, the row then replaces it;
        // "Weiteres" and the exports follow the last row
        let (shown, n_goods) = (self.ert_reveal.0, goods.len().min(cap));
        let more: u32 = goods.iter().skip(cap).map(|p| p.1).sum();
        let rows: Vec<(u16, Vec<u8>, u32)> = goods
            .iter()
            .take(cap)
            .map(|&(g, n)| (GOOD_SPRITE + g as u16, [t(self.good(g)), b":".to_vec()].concat(), n))
            .chain((goods.len() > cap).then(|| (0x150, b"Weiteres:".to_vec(), more)))
            .collect();
        for (k, (icon, name, n)) in rows.into_iter().enumerate() {
            if k == 8 {
                left.extend(b"$|$4H$56>$10<");
            }
            if k == shown && k < n_goods {
                let g = goods[k].0 as usize;
                let q = ((129 - self.st.weather[g] as i32) / 12).clamp(0, 4) as usize;
                let word = assets.name_table((0xB62C8, 5)).get(q).cloned().unwrap_or_default();
                left.extend(subst(&assets.text_id(2061 + g as u32), b"%s", &t(&word)));
                break;
            }
            // `$L       %s:$E$R%d$Z`, the good name as an item so its line position is known
            left.extend(b"$L       %m$E$R%d$Z");
            items.push(name);
            amounts.push(t(&dotted(n)));
            sprites.push((icon, if k < 8 { 60 } else { 336 }));
        }
        let refs: Vec<&[u8]> = items.iter().map(Vec::as_slice).collect();
        let args: Vec<&[u8]> = amounts.iter().map(Vec::as_slice).collect();
        let laid = text::layout(&assets.font, &left, &refs, &args, 640, &[]);
        text::draw(frame, &assets.font, &laid, 0, 0);
        for (&(icon, x), it) in sprites.iter().zip(&laid.items) {
            frame.blit(&assets.icon(icon)[0], x, it.y - 9);
        }
        if shown < n_goods {
            return;
        }
        // the exports follow the production rows on the right page when those reach it [UNVERIFIED], else at its top
        let mut right = if sprites.len() > 8 {
            let used = laid.items.last().map_or(0, |it| it.y + 24);
            [format!("$|$56>$10<${}{{", used).into_bytes(), assets.text(addr::EXPORTS)].concat()
        } else {
            [b"$|$4H$56>$10<".as_slice(), &assets.text(addr::EXPORTS)].concat()
        };
        let rev = exports.map(|r| t(&dotted(r)));
        right.extend(assets.text(if rev.is_some() { addr::EXPORTS_BROUGHT } else { addr::NO_EXPORTS }));
        let mut args: Vec<&[u8]> = rev.iter().map(Vec::as_slice).collect();
        // rules-23 §1 quirk: a counter of exactly 1 prints as 2
        let given_s = t(&given.max(if given == 1 { 2 } else { 0 }).to_string());
        if given > 0 {
            right.extend(assets.text(addr::GIVEN_AWAY));
            args.push(&given_s);
        }
        text::draw(frame, &assets.font, &text::layout(&assets.font, &right, &[], &args, 640, &[]), 0, 0);
    }

    /// Pointer over a form item: +/- for digits, up/down for words (spec 01).
    fn form_cursor(w: &Window, acts: &[Action], mouse: (i32, i32)) -> Cursor {
        let Some(k) = w.item_at(mouse) else { return Cursor::Arrow };
        let r = w.item_rect(k);
        match acts[k] {
            Action::Step(f, _) => Cursor::for_half(mouse.1 < r.y + r.h / 2, !f.is_word()),
            _ => Cursor::Arrow,
        }
    }
}

impl Screen for Game {
    fn update(&mut self, ctx: &mut Ctx, input: &Input, dt_ms: u32) -> Next {
        self.release_held();
        ctx.audio.set_volumes(self.cfg.vol[1], self.cfg.vol[0]);
        self.scroll_sync(ctx.assets);
        let click = input.events.iter().find_map(|e| if let Event::Left(x, y) = e { Some((*x, *y)) } else { None });
        // ours (`prefs.tooltips`): the rest time of the pointer, restarted by a move or any input
        self.tip = Rest { at: input.mouse, ms: if self.tip.at == input.mouse && input.events.is_empty() { self.tip.ms.saturating_add(dt_ms) } else { 0 } };
        match self.popups.front() {
            None => self.gold_hot = self.me().is_some() && hit(GOLD_RECT, click.unwrap_or(input.mouse)),
            Some(Popup::Map(Plot::Bribe)) => {}
            Some(_) => self.gold_hot = false,
        }
        let idx = self.popups.front().and_then(|p| p.window(ctx.assets, &[])).and_then(|w| w.item_at(click.unwrap_or(input.mouse)));
        if idx != self.hover.item {
            self.hover = Hover { item: idx, off: false };
        }
        if idx.is_some() && click.is_some() {
            self.hover.off = true;
        }
        if self.scroll.s < self.scroll.target {
            self.timers.scroll += dt_ms;
            while self.timers.scroll >= SCROLL_MS && self.scroll.s < self.scroll.target {
                self.timers.scroll -= SCROLL_MS;
                self.scroll.s = (self.scroll.s + SCROLL_STEPS[self.cfg.text_speed as usize]).min(self.scroll.target);
            }
        } else {
            self.timers.scroll = 0;
        }
        // Erträge: one harvest line per produced good, 1.5 s each, a key or right click skips it (rules-50 §3)
        if let Some(Popup::Ertraege { prod, given, .. }) = self.popups.front() {
            let n_goods = prod.iter().filter(|p| p.1 > 0).count().min(if *given > 0 { 11 } else { 13 });
            if self.ert_reveal.0 < n_goods {
                self.ert_reveal.1 += dt_ms;
                let skip = input.events.iter().any(|e| matches!(e, Event::Right(..) | Event::Key(_)));
                if skip || self.ert_reveal.1 >= 1500 {
                    self.ert_reveal = (self.ert_reveal.0 + 1, 0);
                }
                return Next::Stay;
            }
        }
        let key = self.wait_key();
        self.timers.wait = Clock { ms: if key == self.timers.wait.key { self.timers.wait.ms + dt_ms } else { 0 }, key };
        if self.timers.cry > 0 {
            self.timers.cry = self.timers.cry.saturating_sub(dt_ms);
            if self.timers.cry == 0 {
                self.cradle_done(ctx.assets);
            }
        }
        // ours (`prefs.skip_trial`): Space on the funeral's candle film skips the whole funeral
        if matches!(self.popups.front(), Some(Popup::Film(_)))
            && input.events.contains(&Event::Key(Key::Char(b' ')))
            && ctx.assets.prefs.borrow().skip_trial
            && self.skip_scenes()
        {
            return Next::Stay;
        }
        if let Some(Popup::Film(f)) = self.popups.front_mut() {
            if let Some(n) = f.cue.take()
                && let Some(w) = ctx.assets.sample_wav(n)
            {
                ctx.audio.play_wav(w);
            }
            if let Some(v) = f.voice.take()
                && let Some(w) = ctx.assets.speech_wav(&v)
            {
                f.hold_ms = wav_ms(&w);
                ctx.audio.play_wav(w);
            }
            f.update(ctx, input, dt_ms);
            if f.done() {
                self.popups.pop_front();
            }
            return Next::Stay;
        }
        self.timers.ask += dt_ms;
        self.timers.clock = self.timers.clock.wrapping_add(dt_ms);
        for d in &mut self.fx_due {
            d.0 = d.0.saturating_sub(dt_ms);
        }
        self.sounds.extend(self.fx_due.iter().filter(|d| d.0 == 0).map(|d| d.1));
        self.fx_due.retain(|d| d.0 > 0);
        if matches!(self.popups.front(), Some(Popup::Court { .. })) {
            if self.court_len != self.popups.len() {
                (self.court_len, self.timers.court) = (self.popups.len(), 0);
            }
            self.timers.court += dt_ms;
        }
        if let Some(Popup::Election(el)) = self.popups.front_mut() {
            el.ms += dt_ms;
            self.timers.scene.ms += dt_ms;
            if el.steps.get(el.pos).is_some_and(|st| st.timed) && el.ms >= Elect::TIMEOUT_MS && !el.advance() {
                self.popups.pop_front();
            }
        }
        if let Some(Popup::Scene { boxes, .. } | Popup::Court { boxes, .. }) = self.popups.front() {
            let key = (self.popups.len(), boxes.len());
            if self.timers.scene.key != key {
                self.timers.scene = Clock { ms: 0, key };
            }
            self.timers.scene.ms += dt_ms;
            if hold_of(&boxes[0].1).is_some_and(|h| self.timers.scene.ms >= h.ms(self.timers.speech))
                && let Some(Popup::Scene { boxes, .. } | Popup::Court { boxes, .. }) = self.popups.front_mut()
            {
                boxes.remove(0);
                if boxes.is_empty() {
                    self.popups.pop_front();
                }
            }
        }
        // the duel ground and the jury court's closing pictures open with the scanline reveal (rules-16b §8)
        // (the fog picture opens from both edges, 0x2C140; the others and the duel's result bank from the centre, 0x2C460)
        match self.popups.front() {
            Some(Popup::Scene { pic, .. } | Popup::Court { pic: pic @ 0xDD..=0xE4, .. }) if matches!(*pic, 0xD1 | 0xB8 | 0xB9 | 0xDD..=0xE4) => {
                if self.revealed != Some(*pic) && self.reveal.is_none() {
                    self.revealed = Some(*pic);
                    self.reveal = Some((*pic, super::reveal::Reveal::new((*pic as u32).wrapping_mul(2_654_435_761) ^ self.st.year as u32, 0..480, *pic == 0xD1)));
                }
            }
            _ => self.revealed = None,
        }
        if let Some((_, r)) = &mut self.reveal {
            let skip = input.events.iter().any(|e| matches!(e, Event::Left(..)));
            for _ in 0..2 {
                r.step();
            }
            if skip || r.finished() {
                self.reveal = None;
            }
            return Next::Stay;
        }
        // clicks: left 0x42, other buttons 0x4C; queued effects; scene music
        for e in &input.events {
            match e {
                Event::Left(..) => self.sounds.push(0x42),
                Event::Right(..) => self.sounds.push(0x4C),
                _ => {}
            }
        }
        for n in std::mem::take(&mut self.sounds) {
            if let Some(w) = ctx.assets.sample_wav(n) {
                ctx.audio.play_wav(w);
            }
        }
        let want = match self.popups.front() {
            _ if self.cfg.opts & 0x80 == 0 => None,
            Some(Popup::Scene { boxes, .. } | Popup::Court { boxes, .. }) => speech_of(&boxes[0].1).map(|n| (boxes.len(), n)),
            Some(Popup::Choice { src, .. } | Popup::Award(src)) => speech_of(src).map(|n| (src.len(), n)),
            _ => None,
        };
        if want != self.spoken {
            if let Some((_, name)) = &want
                && let Some(w) = join_wavs(name.split('+').filter_map(|n| ctx.assets.speech_wav(n)).collect())
            {
                // the duel raises the speech gain by a tenth (rules-25 §2)
                let duel = self.popups.iter().any(|p| matches!(p, Popup::Scene { pic: 0xD1, .. } | Popup::Court { pic: 0xD9..=0xE4, .. }));
                // the default speech level 175 is the EXE's 160 %, one bar step (16) is 8 (rules-25 §2, rules-44 §1.2)
                let v = (SPEECH_GAIN as i32 + (self.cfg.vol[2] as i32 - 175) / 2).clamp(0, 255) as u32;
                self.timers.speech = wav_ms(&w);
                ctx.audio.play_wav(speech_gain(w, if duel { (v * 11 / 10).min(255) } else { v }));
            } else {
                self.timers.speech = 0;
            }
            // the cradle starts the first baby sound together with the narration (rules-19 §2.1 step 6)
            if let Some(Popup::Choice { menu: Some(Menu::Naming(slot)), .. }) = self.popups.front()
                && let Some(&Cradle { cry: [x, _], .. }) = self.cradles.iter().find(|c| c.slot == *slot)
                && let Some(w) = ctx.assets.speech_wav(&format!("{:07}", 14 + x))
            {
                ctx.audio.play_wav(w);
            }
            self.spoken = want;
        }
        if let Some(song) = self.scene_song() {
            ctx.audio.play_song(ctx.music_dir.as_deref(), song);
        }
        match self.room_song.take() {
            Some((song, 2)) => ctx.audio.play_song_if_idle(ctx.music_dir.as_deref(), song),
            Some((song, _)) => ctx.audio.play_song(ctx.music_dir.as_deref(), song),
            None => {}
        }
        if let Some(Popup::Battle(v)) = self.popups.front_mut() {
            v.tick();
            for n in v.take_sounds() {
                if let Some(w) = ctx.assets.sample_wav(n) {
                    ctx.audio.play_wav(w);
                }
            }
            // every human side asked in this battle polls its own hotkey (two humans: rules-71 §5)
            let hotkeys: Vec<(u8, u8)> = if matches!(self.pending.as_ref().map(|q| &q.ask), Some(Ask::Tactics { .. })) {
                v.askers().into_iter().filter(|&(_, p)| self.st.persons[p as usize].human()).map(|(part, p)| (part, self.st.persons[p as usize].hotkey())).collect()
            } else {
                vec![]
            };
            let side_of = |c: u8| hotkeys.iter().find(|h| h.1.eq_ignore_ascii_case(&c)).map(|h| h.0);
            for e in &input.events {
                match *e {
                    // intro captions wait for a click (rules-50 §1.2)
                    Event::Left(..) | Event::Right(..) if v.caption_open() => {
                        if v.next_caption() {
                            match self.pending.as_ref().map(|q| &q.ask) {
                                Some(Ask::BattleIntro { .. } | Ask::PreFight { q: mad_sim::fight::Parley::None, .. }) => return self.act(Action::Answer(0), ctx),
                                // the last page is read: the question comes up in the window (rules-52)
                                Some(Ask::PreFight { .. } | Ask::OccupyCastle { .. }) => {
                                    if let Some(k) = self.popups.iter().position(|p| matches!(p, Popup::Choice { menu: Some(Menu::Question), .. }))
                                        && let Some(p) = self.popups.remove(k)
                                    {
                                        self.popups.push_front(p);
                                    }
                                    return Next::Stay;
                                }
                                _ => {}
                            }
                        }
                    }
                    Event::Key(Key::Char(c)) if v.live && !v.menu_open() && !v.caption_open() && side_of(c).is_some() => {
                        self.battle_hotkey(ctx.assets, side_of(c).unwrap_or(0));
                        return Next::Stay;
                    }
                    Event::Left(..) | Event::Right(..) if v.report_open() => v.next_report(),
                    // a message over the field ("Wohlan", rules-52 §5) takes the click first: the fight starts
                    // after it (live A/B 2026-11-17: one click, no skip to the fight's end under the caption)
                    Event::Left(x, y) if v.overlay_open() => {
                        if let battle::Overlaid::Submit = v.click_overlay(ctx.assets, (x, y)) {
                            let a = v.answer();
                            v.close_menu();
                            return self.act(Action::Answer(a), ctx);
                        }
                    }
                    Event::Right(..) if v.overlay_open() => v.dismiss_overlay(),
                    _ if !v.done() => v.skip(),
                    Event::Left(x, y) if v.menu_open() => v.click((x, y)),
                    Event::Right(..) if v.menu_open() => {
                        if let battle::Overlaid::Submit = v.finish_menu() {
                            let a = v.answer();
                            v.close_menu();
                            return self.act(Action::Answer(a), ctx);
                        }
                    }
                    Event::Key(Key::Escape) if v.menu_open() => {
                        v.close_menu();
                        return self.act(Action::Answer(u32::MAX), ctx);
                    }
                    Event::Left(..) | Event::Right(..) | Event::Key(Key::Escape) if !v.live => {
                        self.popups.pop_front();
                        break;
                    }
                    _ => {}
                }
            }
            // the finished fight goes straight on to its report, no click (live A/B 2026-11-17, ship raid)
            if let Some(Popup::Battle(v)) = self.popups.front()
                && v.finished()
            {
                self.popups.pop_front();
                return Next::Stay;
            }
            if let Some(Popup::Battle(v)) = self.popups.front()
                && v.live && !v.menu_open() && !v.overlay_open() && v.done() && !hotkeys.is_empty()
            {
                return self.act(Action::Answer(0), ctx);
            }
            return Next::Stay;
        }
        // ours: an auto-repeat only steps number fields; whether other items repeat depends on handlers
        // that wait for release, documented only for the castle order editor (rules-26 §7)
        if let Some(n) = self.auction_input(ctx, input) {
            return n;
        }
        let rep = (input.repeat && self.repeatable(ctx.assets, input.mouse)).then_some(Event::Left(input.mouse.0, input.mouse.1));
        for e in input.events.iter().chain(rep.iter()) {
            if matches!(self.popups.front(), Some(Popup::Choice { menu: Some(Menu::Question), .. })) && matches!(self.pending.as_ref().map(|q| &q.ask), Some(Ask::AuctionCatalog { .. } | Ask::AuctionLine { .. } | Ask::AuctionRefused { .. })) {
                // a catalogue page, hall line or refusal box is turned by a click
                if matches!(e, Event::Left(..) | Event::Key(Key::Enter)) {
                    self.skip_lot = None;
                    return self.act(Action::Answer(0), ctx);
                }
                // ours (`prefs.skip_lot`): Tab on the lot's intro line skips the lot that follows
                if matches!(e, Event::Key(Key::Tab)) && ctx.assets.prefs.borrow().skip_lot && matches!(self.pending.as_ref().map(|q| &q.ask), Some(Ask::AuctionLine { step: 1, .. })) {
                    self.skip_lot = Some(0xFF);
                    return self.act(Action::Answer(0), ctx);
                }
                continue;
            }
            if let (Some(k), Some(Popup::Choice { menu: Some(Menu::Save), .. })) = (self.save_edit, self.popups.front()) {
                match *e {
                    Event::Key(Key::Char(c)) if self.child_name.len() < 30 && mad_assets::font::glyph_for_cp437(c).is_some() => self.child_name.push(c),
                    Event::Key(Key::Backspace) => _ = self.child_name.pop(),
                    Event::Key(Key::Enter) => {
                        let name = std::mem::take(&mut self.child_name);
                        self.save_edit = None;
                        self.popups.pop_front();
                        let _ = std::fs::create_dir_all(&ctx.assets.user_saves);
                        let _ = std::fs::write(ctx.assets.user_saves.join(format!("GAME{k}.NAM")), &name);
                        return self.act(Action::Save(k), ctx);
                    }
                    Event::Key(Key::Escape) | Event::Right(..) => {
                        (self.save_edit, self.child_name) = (None, vec![]);
                        self.popups.pop_front();
                        continue;
                    }
                    _ => continue,
                }
                self.reopen(ctx.assets, Menu::Save);
                continue;
            }
            if let Some(Popup::Choice { menu: Some(Menu::Naming(slot)), .. }) = self.popups.front() {
                let slot = *slot;
                if self.timers.cry > 0 {
                    continue;
                }
                match *e {
                    Event::Key(Key::Char(c)) if self.child_name.len() < 20 && mad_assets::font::glyph_for_cp437(c).is_some() => self.child_name.push(c),
                    Event::Key(Key::Backspace) => _ = self.child_name.pop(),
                    Event::Key(Key::Enter) if !self.child_name.is_empty() => {
                        let name: String = self.child_name.iter().filter_map(|&b| crate::input::from_cp437(b)).collect();
                        self.st.set_name_str(slot as usize, &name);
                        self.child_name.clear();
                        // step 10: the second baby sound after the name
                        if let Some(k) = self.cradles.iter().position(|c| c.slot == slot) {
                            let [x, r] = self.cradles.remove(k).cry;
                            if let Some(w) = ctx.assets.speech_wav(&format!("{:07}", 14 + (x + 1 + r) % 5)) {
                                self.timers.cry = wav_ms(&w).max(1);
                                ctx.audio.play_wav(w);
                                continue;
                            }
                        }
                        self.cradle_done(ctx.assets);
                        continue;
                    }
                    _ => continue,
                }
                self.reopen(ctx.assets, Menu::Naming(slot));
                continue;
            }
            // the castle order strip is part of the castle screen, not a modal window: clicks outside it,
            // and a right click, go to the screen (A/B: Info, expansion, recruiting)
            if let (Some(Popup::Choice { rect, menu: Some(Menu::Orders(_)), .. }), true) = (self.popups.front(), self.popups.len() == 1) {
                let outside = match *e {
                    Event::Left(x, y) => !hit(*rect, (x, y)),
                    Event::Right(..) | Event::Key(Key::Escape) => true,
                    _ => false,
                };
                if outside {
                    // windows opened from the screen go in front of the strip; the seal ring toggles it
                    let n = self.handle_room_event(ctx, *e);
                    if !matches!(self.room, Some(Room::Burg(_))) {
                        self.popups.retain(|p| !matches!(p, Popup::Choice { menu: Some(Menu::Orders(_)), .. }));
                    } else if self.popups.len() > 1 && matches!(self.popups.front(), Some(Popup::Choice { menu: Some(Menu::Orders(_)), .. })) {
                        // a window queued behind the strip goes in front of it
                        let s = self.popups.pop_front().unwrap();
                        self.popups.insert(1, s);
                    }
                    if !matches!(n, Next::Stay) {
                        return n;
                    }
                    continue;
                }
            }
            // ours (`prefs.skip_trial`): Space drops the court's presentation up to the verdict
            if matches!(*e, Event::Key(Key::Char(b' '))) && ctx.assets.prefs.borrow().skip_trial && self.skip_scenes() {
                continue;
            }
            if let Some(Popup::Scene { boxes, .. } | Popup::Court { boxes, .. }) = self.popups.front()
                && hold_of(&boxes[0].1).is_some()
            {
                continue;
            }
            // ours (`prefs.shortcuts`): 1-9 click the n-th bullet of the open menu (number fields do not count)
            if let Event::Key(Key::Char(c @ b'1'..=b'9')) = *e
                && ctx.assets.prefs.borrow().shortcuts
                && let Some(Popup::Choice { acts, .. }) = self.popups.front()
            {
                let acts = acts.clone();
                let k = tips::nth_bullet(&acts, (c - b'1') as usize);
                if let Some(k) = k
                    && let Some(w) = self.popups.front().and_then(|p| p.window(ctx.assets, &[]))
                {
                    let r = w.item_rect(k);
                    let n = self.click_form(ctx, &w, &acts, (r.x + r.w / 2, r.y + r.h / 2));
                    if !matches!(n, Next::Stay) {
                        return n;
                    }
                }
                continue;
            }
            if !self.popups.is_empty() {
                let pos = match *e {
                    Event::Left(x, y) => (x, y),
                    // A sim question must be answered; it cannot be closed.
                    // a right click declines the lender's offer and the director candidates (live A/B 2026-11-14/15);
                    // other questions need an answer
                    Event::Right(..) if matches!(self.pending.as_ref().map(|p| &p.ask), Some(Ask::LoanOffer { .. })) => return self.act(Action::Answer(1), ctx),
                    Event::Right(..) if matches!(self.pending.as_ref().map(|p| &p.ask), Some(Ask::PickDirector { .. })) => return self.act(Action::Answer(u8::MAX as u32), ctx),
                    // the donation menu: a right click is "Nichts" (rules-38 §2.3 step 3, `choose` returns last + 1)
                    Event::Right(..) if matches!(self.pending.as_ref().map(|p| &p.ask), Some(Ask::Building { .. })) => return self.act(Action::Answer(5), ctx),
                    Event::Right(..) if matches!(self.popups.front(), Some(Popup::Choice { menu: Some(Menu::Question), .. })) && let Some(Ask::PreFight { q, .. }) = self.pending.as_ref().map(|p| &p.ask) => {
                        use mad_sim::fight::Parley;
                        // rules-52: a right click is "Niemals" (0), withdraw (1), "Genug" (0), stay out (2)
                        let a = match q { Parley::Attack { .. } => 1, Parley::Side { .. } => 2, _ => 0 };
                        return self.act(Action::Answer(a), ctx);
                    }
                    Event::Right(..) | Event::Key(Key::Escape) if matches!(self.popups.front(), Some(Popup::Choice { menu: Some(Menu::Question), .. })) => continue,
                    // the vote must be made: no way out of the election screen at a prompt (playtest report)
                    Event::Right(..) | Event::Key(Key::Escape) if matches!(self.popups.front(), Some(Popup::Election(el)) if el.steps.get(el.pos).is_some_and(|st| st.ask)) => continue,
                    // elsewhere on the election screen a right click turns the step like a left click
                    Event::Right(x, y) if matches!(self.popups.front(), Some(Popup::Election(_))) => (x, y),
                    Event::Right(..) | Event::Key(Key::Escape) => {
                        self.popups.pop_front();
                        continue;
                    }
                    _ => continue,
                };
                if let Some(&Popup::Map(plot)) = self.popups.front() {
                    if let Some(l) = self.map_hit(ctx.assets, pos).filter(|&l| l <= 13) {
                        self.reopen(ctx.assets, Menu::Tree(plot, l, false));
                    }
                    continue;
                }
                // ours (`prefs.skip_trial`): a click on a candidate line before the human's open prompt runs up to it
                // and votes at once (the original ends the candidate list or a vote with that click)
                if let Some(Popup::Election(el)) = self.popups.front()
                    && ctx.assets.prefs.borrow().skip_trial
                    && self.live_vote(el)
                    && let Some(k) = el.line_at(pos)
                {
                    // on the prompt, so the finished election goes on after it (`continue_with`)
                    if let Some(Popup::Election(el)) = self.popups.front_mut() {
                        el.pos = el.steps.len() - 1;
                    }
                    return self.act(Action::Answer(k as u32), ctx);
                }
                let win = self.popups.front().and_then(|p| p.window(ctx.assets, &[]));
                let scrolled = matches!(self.popups.front(), Some(Popup::Report(_) | Popup::YearReport(_) | Popup::Chronicle(_))) && self.scroll_on(ctx.assets);
                match self.popups.front_mut() {
                    Some(Popup::Election(el)) => {
                        if el.steps.get(el.pos).is_some_and(|st| st.ask) {
                            // the human elector clicks a candidate line (step 4); the vote goes to the sim
                            let k = el.line_at(pos);
                            if let Some(k) = k.filter(|_| matches!(self.pending.as_ref().map(|p| &p.ask), Some(Ask::Vote { .. }))) {
                                return self.act(Action::Answer(k as u32), ctx);
                            }
                            if self.pending.is_none() && !el.advance() {
                                self.popups.pop_front();
                            }
                        } else if !el.advance() {
                            self.popups.pop_front();
                        }
                    }
                    Some(Popup::Scene { pic, boxes } | Popup::Court { pic, boxes, .. }) => {
                        if *pic == 0xD1
                            && let Some(fx) = self.duel_fx.pop_front()
                        {
                            self.fx_due.extend(fx.into_iter().map(|(ms, id)| (ms as u32, id)));
                        }
                        boxes.remove(0);
                        if boxes.is_empty() {
                            self.popups.pop_front();
                        }
                    }
                    Some(Popup::Report(_) | Popup::YearReport(_) | Popup::Chronicle(_)) if scrolled => {}
                    Some(Popup::Choice { acts, .. }) => {
                        let acts = acts.clone();
                        let n = self.click_form(ctx, win.as_ref().unwrap(), &acts, pos);
                        if !matches!(n, Next::Stay) {
                            return n;
                        }
                    }
                    _ => drop(self.popups.pop_front()),
                }
                continue;
            }
            let n = self.handle_room_event(ctx, *e);
            if !matches!(n, Next::Stay) {
                return n;
            }
        }
        // nobody left: the credits without the box and the save (0x4DA50, rules-38 §6)
        if self.me().is_none() && self.popups.is_empty() {
            return self.credits(ctx);
        }
        if self.kontor_left && self.room.is_none() && self.popups.is_empty() {
            (self.kontor_left, self.entered) = (false, false);
        }
        if self.popups.is_empty() && !self.entered {
            // §9.2: entering the Kontor rolls its song from the game RNG, at turn start and after every return from
            // the rooms of rules-39 §4
            self.entered = true;
            self.sim(ctx.assets, Command::KontorView);
        }
        Next::Stay
    }

    fn draw(&self, frame: &mut Frame, assets: &Assets, mouse: (i32, i32)) -> Option<Cursor> {
        let c = self.draw_screen(frame, assets, mouse);
        if self.room == Some(Room::Handel) && self.branch.is_none() && self.popups.is_empty() && assets.prefs.borrow().sell_all {
            // gold lettering on the sea, like the game's own hover labels
            let src = [b"$g$L".as_slice(), &t(assets.prefs.borrow().tr("Verkaufen", "Sell all"))].concat();
            let (x, y) = rooms::SELL_ALL_AT;
            text::draw(frame, &assets.font, &text::layout(&assets.font, &src, &[], &[], 640 - x, &[]), x - text::INSET, y - text::INSET);
        }
        if let Some(lines) = self.office_tip(assets, mouse) {
            tips::draw_lines(frame, assets, &lines, (mouse.0 + 14, mouse.1 + 22));
        } else if let Some(tip) = self.tooltip(assets, mouse) {
            if assets.prefs.borrow().tip_line {
                tips::draw_bar(frame, assets, &tip, mouse);
            } else {
                tips::draw_tip(frame, assets, &tip, mouse);
            }
        }
        // the wheel of wait_click: 16 frames, one per BIOS tick (~55 ms), restarted by every wait (rules-41 §3)
        match (c, self.timers.wait.key) {
            (Some(_), Some(_)) => Some(Cursor::Wheel((self.timers.wait.ms / 55 % 16) as u8)),
            _ => c,
        }
    }
}

impl Game {
    fn draw_screen(&self, frame: &mut Frame, assets: &Assets, mouse: (i32, i32)) -> Option<Cursor> {
        frame.begin(assets);
        match self.popups.front() {
            Some(Popup::Battle(v)) => return v.draw(frame, assets, mouse),
            Some(Popup::Film(f)) => return f.draw(frame, assets, mouse),
            Some(Popup::NextPlayer(src)) => {
                frame.blit(&assets.icon(NEXT_PLAYER_BG)[0], 0, 0);
                text::draw(frame, &assets.font, &text::layout(&assets.font, src, &[], &[], 640, &[]), 0, 0);
                return Some(Cursor::Arrow);
            }
            Some(p @ Popup::Choice { menu: Some(Menu::Naming(_)), .. }) => {
                frame.blit(&assets.icon(0xCE)[0], 0, 0);
                // the name being typed is the focused field, drawn highlighted with its caret (rules-42 §3)
                p.window(assets, &[0]).unwrap().draw_text(frame, assets);
                return Some(Cursor::Arrow);
            }
            Some(p @ Popup::Choice { items, acts, .. }) if self.is_scene(p) => {
                frame.blit(&assets.icon(KUPPLERIN_BG)[0], 0, 0);
                let hover: Vec<usize> = p.window(assets, &[]).unwrap().item_at(mouse).filter(|_| !self.hover.off).into_iter().collect();
                let w = p.window(assets, &hover).unwrap();
                w.draw_text(frame, assets);
                for k in 0..items.len() {
                    let it = w.item_rect(k);
                    let x = if it.w < 20 { it.x } else { it.x - 21 };
                    frame.blit(&assets.icon(0x73)[0], x, it.y);
                }
                return Some(Self::form_cursor(&w, acts, mouse));
            }
            Some(Popup::Choice { menu: Some(Menu::Question), .. }) if matches!(self.pending.as_ref().map(|q| &q.ask), Some(Ask::AuctionCatalog { .. })) => {
                if let Some(Ask::AuctionCatalog { n, kind, pic, seller, a, b, c, d, price }) = self.pending.as_ref().map(|q| q.ask.clone()) {
                    self.draw_catalogue(frame, assets, n, kind, pic, seller, [a, b, c, d], price);
                }
                return Some(Cursor::Arrow);
            }
            Some(p @ Popup::Choice { menu: Some(Menu::Question), acts, .. })
                if matches!(self.pending.as_ref().map(|q| &q.ask), Some(Ask::JuryBribe { .. } | Ask::BlackmailCanon { .. } | Ask::CanonVeto { .. } | Ask::Vows { .. } | Ask::WeddingFeast { .. } | Ask::JudgeVote { .. } | Ask::Sentence { .. } | Ask::ContinueAfterMission { .. })) =>
            {
                // caption menus on a picture, frameless gold text, ICON73 bullets: the creditors' jury on the county castle
                // (rules-15 §6.1), the wedding questions on the altar and the banquet (§7.1), the human judge's vote and
                // sentence on the court room (rules-18 §9, §10; its figures are not drawn here), "Wollt Ihr
                // weiterspielen?" on the lute picture with plain text items (rules-39 §8)
                let ask = self.pending.as_ref().map(|q| &q.ask);
                let pic = match ask {
                    Some(Ask::JuryBribe { county, .. }) => 0x193 + *county as u16,
                    Some(Ask::WeddingFeast { .. }) => 0xFF,
                    Some(Ask::ContinueAfterMission { .. }) => 0xBB,
                    Some(Ask::JudgeVote { .. } | Ask::Sentence { .. }) => 0xC6,
                    _ => 0xBE,
                };
                frame.blit(&assets.icon(pic)[0], 0, 0);
                let hover: Vec<usize> = p.window(assets, &[]).unwrap().item_at(mouse).filter(|_| !self.hover.off).into_iter().collect();
                let w = p.window(assets, &hover).unwrap();
                w.draw_text(frame, assets);
                let gems = match ask {
                    Some(Ask::JuryBribe { .. }) => 1,
                    Some(Ask::ContinueAfterMission { .. }) => 0,
                    _ => acts.len(),
                };
                for k in 0..gems {
                    let it = w.item_rect(k);
                    // the sentence's cycling item is a text item, no gem
                    if it.w < 20 {
                        frame.blit(&assets.icon(0x73)[0], it.x, it.y);
                    }
                }
                return Some(Self::form_cursor(&w, acts, mouse));
            }
            Some(p @ Popup::Choice { menu: Some(Menu::Question), .. }) if matches!(self.pending.as_ref().map(|q| &q.ask), Some(Ask::AuctionRefused { .. })) => {
                // a refused bid: the hall with the auctioneer at rest, the message box over it
                frame.blit(&assets.icon(0xD2)[0], 0, 0);
                frame.blit_clip(&assets.icon(0xD5)[0], 0, 0, false, false, [196, 28, 413, 192]);
                p.window(assets, &[]).unwrap().draw_over(frame, assets, |_| {});
                return Some(Cursor::Arrow);
            }
            Some(p @ Popup::Choice { menu: Some(Menu::Question), .. }) if matches!(self.pending.as_ref().map(|q| &q.ask), Some(Ask::AuctionTick { .. } | Ask::AttendAuction { .. } | Ask::AuctionLine { .. })) => {
                // auction hall (rules-15 §1): the room with the auctioneer, the lot picture, the text area at the bottom
                let (bank, lot) = match self.pending.as_ref().map(|q| &q.ask) {
                    Some(Ask::AuctionTick { high, pic, .. }) => (Some(0xD5 + high.map_or(0, |h| h as u16 % 4)), Some(*pic)),
                    Some(Ask::AuctionLine { step: 1..=3, pic, winner, .. }) => (Some(0xD5 + *winner as u16 % 4), Some(*pic)),
                    _ => (None, None),
                };
                frame.blit(&assets.icon(if bank.is_some() { 0xD2 } else { 0xC1 })[0], 0, 0);
                if let Some(bank) = bank {
                    // the auctioneer: frame 0 of his bank is a patch at (196, 28); the sim's strip (rules-25 §1) is composited
                    // cumulatively over it, the segments new since the last tick at 55 ms (one BIOS tick) a frame
                    let clip = [196, 28, 413, 192];
                    frame.blit_clip(&assets.icon(bank)[0], 0, 0, false, false, clip);
                    if let Some(Ask::AuctionTick { strip, fresh, .. }) = self.pending.as_ref().map(|q| &q.ask) {
                        let mut budget = self.timers.ask as usize / 55;
                        for (n, &(sb, a, b)) in strip.iter().enumerate() {
                            let bank = assets.icon(sb);
                            for k in a..b {
                                if n >= *fresh as usize {
                                    if budget == 0 {
                                        break;
                                    }
                                    budget -= 1;
                                }
                                frame.blit_clip(bank.get(k as usize).unwrap_or(&bank[0]), 0, 0, false, false, clip);
                            }
                        }
                    }
                }
                if let Some(pic) = lot {
                    let (x, y) = if (0x160..=0x169).contains(&pic) || (0x16A..=0x16C).contains(&pic) { (437, 56) } else { (445, 44) };
                    frame.blit(&assets.icon(pic)[0], x, y);
                }
                let hover: Vec<usize> = p.window(assets, &[]).unwrap().item_at(mouse).filter(|_| !self.hover.off).into_iter().collect();
                let w = p.window(assets, &hover).unwrap();
                if matches!(self.pending.as_ref().map(|q| &q.ask), Some(Ask::AttendAuction { .. })) {
                    // the attendance question is a parchment window (120, 240 − h/2, 400, h, 0x8810), rules-12 §3.5
                    // (playtest report: dark text straight on the picture)
                    w.draw(frame, assets);
                } else {
                    w.draw_text(frame, assets); // gold text straight on the hall, no parchment (live run 2026-11-10)
                }
                if let Popup::Choice { acts, .. } = p {
                    return Some(Self::form_cursor(&w, acts, mouse));
                }
                return Some(Cursor::Arrow);
            }
            Some(Popup::Court { pic, .. }) if self.reveal.as_ref().is_some_and(|(rp, _)| rp == pic) => {
                let mut full = Frame::new(assets.palette);
                full.blit(&assets.icon(*pic)[0], 0, 0);
                frame.fill_rgb([0, 0, 640, 480], [0, 0, 0]);
                self.reveal.as_ref().unwrap().1.draw(frame, &full);
                return Some(Cursor::Arrow);
            }
            Some(p @ Popup::Court { pic, figures, anim, .. }) => {
                frame.blit(&assets.icon(*pic)[0], 0, 0);
                let per = Self::frame_ms(*pic, *anim);
                let step = anim.map_or(0, |(a, b)| (a + (self.timers.court / per) as usize).min(b));
                for &(icon, x, y) in figures {
                    let bank = assets.icon(icon);
                    // bank frames after 0 are deltas over the figure's full frame 0 (their opaque parts are small), played in
                    // sequence from the segment's first frame; the court figures rest while a head talks (rules-18 §6)
                    frame.blit(&bank[0], x, y);
                    let moving = !((0xE5..=0xF0).contains(&icon) && figures.iter().any(|f| (0x18E..=0x195).contains(&f.0)));
                    if let (true, Some((from, _))) = (moving, *anim) {
                        for k in from.max(1)..=step {
                            if let Some(img) = bank.get(k) {
                                frame.blit(img, x, y);
                            }
                        }
                    }
                }
                p.window(assets, &[]).unwrap().draw_text(frame, assets);
                if assets.prefs.borrow().skip_trial && self.skippable(p) {
                    Self::draw_hint(frame, assets, assets.prefs.borrow().tr("Leertaste: überspringen", "Space: skip"));
                }
                return Some(Cursor::Arrow);
            }
            Some(Popup::Scene { pic, .. }) if self.reveal.as_ref().is_some_and(|(rp, _)| rp == pic) => {
                let mut full = Frame::new(assets.palette);
                full.blit(&assets.icon(*pic)[0], 0, 0);
                frame.fill_rgb([0, 0, 640, 480], [0, 0, 0]);
                self.reveal.as_ref().unwrap().1.draw(frame, &full);
                return Some(Cursor::Arrow);
            }
            Some(p @ Popup::Election(el)) => {
                el.draw(frame, assets, self.timers.scene.ms / 10, mouse);
                if assets.prefs.borrow().skip_trial && self.skippable(p) {
                    Self::draw_hint(frame, assets, assets.prefs.borrow().tr("Leertaste: überspringen", "Space: skip"));
                }
                return Some(Cursor::Arrow);
            }
            Some(p @ Popup::Scene { pic, .. }) => {
                frame.blit(&assets.icon(*pic)[0], 0, 0);
                p.window(assets, &[]).unwrap().draw_text(frame, assets);
                if assets.prefs.borrow().skip_trial && self.skippable(p) {
                    Self::draw_hint(frame, assets, assets.prefs.borrow().tr("Leertaste: überspringen", "Space: skip"));
                }
                return Some(Cursor::Arrow);
            }
            Some(p @ Popup::Bill(..)) => {
                frame.blit(&assets.icon(0xB7)[0], 0, 0);
                self.draw_banner(frame, assets, &assets.text(0xBB3B0), true);
                p.window(assets, &[]).unwrap().draw_over(frame, assets, |_| {});
                return Some(Cursor::Arrow);
            }
            Some(p @ Popup::Will(_)) => {
                frame.blit(&assets.icon(0xC8)[0], 0, 0);
                p.window(assets, &[]).unwrap().draw_over(frame, assets, |_| {});
                return Some(Cursor::Arrow);
            }
            Some(p @ Popup::Award(_)) => {
                frame.blit(&assets.icon(0xB7)[0], 0, 0);
                p.window(assets, &[]).unwrap().draw_over(frame, assets, |f| f.blit(&assets.icon(0xCB)[0], 80 + 26, 20 + 360));
                return Some(Cursor::Arrow);
            }
            Some(p @ (Popup::YearReport(_) | Popup::Chronicle(_))) => {
                frame.blit(&assets.icon(0xB8)[0], 0, 0);
                // banner of player 0xFF (formats §9.1): the title alone, no gold display or name
                frame.blit(&assets.icon(BANNER)[0], 1, 0);
                let title = [b"$t$|$H$Z$CEreignisse in Mittelland, A.D. ".as_slice(), &t(&self.shown_year().to_string())].concat();
                text::draw(frame, &assets.font, &text::layout(&assets.font, &title, &[], &[], 640, &[]), 0, 0);
                p.window(assets, &[]).unwrap().with_text_dy(-self.scroll_of(p)).draw_over(frame, assets, |_| {});
                return Some(Cursor::Arrow);
            }
            Some(p @ Popup::Report(lines)) => {
                // turn-end report (rules-12 §2): wooden desk ICONB7, banner "Ereignisse", text window at (30, 110, 520, 290)
                frame.blit(&assets.icon(0xB7)[0], 0, 0);
                self.draw_banner(frame, assets, &assets.text(0xBB3B0), true);
                let w = p.window(assets, &[]).unwrap().with_text_dy(-self.scroll_of(p));
                w.draw_over(frame, assets, |_| {});
                // the gift menu's choices keep their gems (rules-63 §2; playtest report), the chosen one lit (live A/B)
                let [_, y, _, h] = REPORT_BOX;
                let lit = report_lit(lines);
                for k in 0..w.laid.items.len() {
                    let it = w.item_rect(k);
                    if it.y >= y && it.y + 16 <= y + h {
                        frame.blit(&assets.icon(if lit.contains(&k) { 0x74 } else { 0x73 })[0], it.x, it.y);
                    }
                }
                return Some(Cursor::Arrow);
            }
            Some(Popup::Map(_)) => {}
            Some(Popup::Ertraege { prod, exports, given }) => {
                self.draw_ertraege(frame, assets, prod, *exports, *given);
                return Some(Cursor::Arrow);
            }
            _ => {}
        }
        let mut cursor = Cursor::Arrow;
        let free = self.popups.is_empty();
        // a question asked over a battle (pre-fight window rules-52, leader lost, occupy) shows the field under it
        let field = self.popups.iter().skip(1).find_map(|p| if let Popup::Battle(v) = p { v.live.then_some(v) } else { None });
        if let Some(v) = field {
            v.draw(frame, assets, (-1, -1));
        } else if matches!(self.popups.front(), Some(Popup::Choice { rect, .. }) if *rect == REPORT_BOX) {
            // a menu inside the turn-end report window (the courtship gifts, rules-63 §2): the desk and its banner
            frame.blit(&assets.icon(0xB7)[0], 0, 0);
            self.draw_banner(frame, assets, &assets.text(0xBB3B0), true);
        } else {
        match self.room {
            Some(r) => {
                if r == Room::Optionen {
                    // the options window floats over the Kontor
                    frame.blit(&assets.icon(KONTOR_BG)[0], 0, 0);
                    self.draw_banner(frame, assets, &assets.text(addr::KONTOR), true);
                }
                self.draw_room(frame, assets, r, mouse, free && self.branch.is_none())
            }
            None => {
                frame.blit(&assets.icon(KONTOR_BG)[0], 0, 0);
                self.draw_banner(frame, assets, &assets.text(addr::KONTOR), true);
            }
        }
        match self.branch {
            Some(b) => cursor = self.draw_branch(frame, assets, b, if free { mouse } else { (-1, -1) }),
            None if self.room.is_none() => {
                // The hovered hotspot's label in gold, centred on its §9.2 position; a dialog opened from a
                // hotspot leaves its label on screen underneath (live captures: Spielstand, Geld zum Fenster…)
                let at = if free { Some(mouse) } else { self.spot_click };
                if let Some(&(spot, label, (lx, ly), _)) = at.and_then(|m| SPOTS.iter().find(|s| hit(s.3, m))) {
                    let src = [b"$g$C".as_slice(), &self.spot_label(assets, spot, label)].concat();
                    // one line centred on x, clipped by the screen edge when it does not fit (checked
                    // against the original: "Geld zum Fenster hinauswerfen" runs off the right edge)
                    let w = 1280;
                    text::draw(frame, &assets.font, &text::layout(&assets.font, &src, &[], &[], w, &[]), lx - w / 2, ly - 12);
                }
            }
            None => {}
        }
        }
        if let Some(Popup::Map(plot)) = self.popups.front() {
            self.draw_map(frame, assets, *plot, mouse);
            return Some(Cursor::Arrow);
        }
        // a message over the office list leaves the list visible underneath (live A/B)
        let is_tree = |p: &Popup| matches!(p, Popup::Choice { menu: Some(Menu::Tree(..)), .. });
        let is_score = |p: &Popup| matches!(p, Popup::Choice { menu: Some(Menu::Spielstand), .. });
        let is_strip = |p: &Popup| matches!(p, Popup::Choice { menu: Some(Menu::Orders(_)), .. });
        if let (Some(front), Some(under)) = (self.popups.front(), self.popups.get(1))
            && is_strip(under)
            && !is_strip(front)
            && let Some(w) = under.window(assets, &[])
        {
            w.draw_over(frame, assets, |_| {});
        }
        // a privilege's info box opens over the privileges menu, which stays with its gems (live A/B; Bewerbung too)
        let is_priv = |p: &Popup| matches!(p, Popup::Choice { menu: Some(Menu::Privileges | Menu::City(_) | Menu::Apply), .. });
        if let (Some(front), Some(under)) = (self.popups.front(), self.popups.get(1))
            && is_priv(under)
            && !is_priv(front)
            && let Some(w) = under.window(assets, &[])
        {
            w.draw_over(frame, assets, |_| {});
            if let Popup::Choice { menu: Some(Menu::City(c)), .. } = under {
                // the city info's goods and Lager icons stay under its message box (live A/B)
                self.draw_city_extras(frame, assets, *c, &w);
            } else {
                for k in 0..w.laid.items.len() {
                    let it = w.item_rect(k);
                    if it.w < 20 {
                        frame.blit(&assets.icon(0x73)[0], it.x, it.y);
                    }
                }
            }
        }
        if let (Some(front), Some(under)) = (self.popups.front(), self.popups.get(1))
            && !is_tree(front)
            && !is_score(front)
            && (is_tree(under) || is_score(under))
            && let Some(w0) = under.window(assets, &[])
        {
            // the entry under the pointer stays lit under a message box (live A/B: the spy price over the tree)
            let lit: Vec<usize> = match (is_tree(under), under) {
                (true, Popup::Choice { acts, .. }) => {
                    let key = |k: usize| acts.get(k).map(|a| format!("{a:?}"));
                    let hot = w0.item_at(mouse).and_then(key);
                    (0..acts.len())
                        .filter(|&k| {
                            let a = key(k);
                            (a.is_some() && a == hot) != (a.is_some() && a == self.tree_rival)
                        })
                        .collect()
                }
                _ => vec![],
            };
            let w = under.window(assets, &lit).unwrap_or(w0);
            let tree = is_tree(under);
            w.draw_over(frame, assets, |f| if tree { f.blit(&assets.icon(0x1B9)[0], 20, 40) });
            let bars: Vec<(i32, i32, i32)> = if tree { self.tree_bars.clone() } else { (0..self.score_bars.len()).map(|k| (256, w.item_rect(k).y + 3, self.score_bars[k])).collect() };
            for (x, y, bw) in bars {
                frame.fill_rgb([x, y, bw, if tree { 9 } else { 15 }], [0, 0, 0]);
            }
            if !tree {
                for k in 0..self.score_bars.len() {
                    let it = w.item_rect(k);
                    frame.blit(&assets.icon(0x73)[0], it.x, it.y);
                }
            }
        }
        if let Some(p) = self.popups.front()
            && let Some(w) = p.window(assets, &[])
        {
            let mut hover: Vec<usize> = w.item_at(mouse).filter(|_| !self.hover.off).into_iter().collect();
            let editing = self.save_edit.filter(|_| matches!(p, Popup::Choice { menu: Some(Menu::Save), .. }));
            if let Some(k) = editing {
                // the slot being named is red with a red "<" after the text (live A/B)
                hover = vec![k as usize];
            }
            let tree = matches!(p, Popup::Choice { menu: Some(Menu::Tree(..)), .. });
            if let (true, Popup::Choice { acts, .. }) = (tree, p) {
                // rules-31 §5.2/§3.3: an entry lights up as a whole; the rival's entry is lit at rest and dark under the pointer
                let key = |k: usize| acts.get(k).map(|a| format!("{a:?}"));
                let hot = hover.first().and_then(|&k| key(k));
                hover = (0..acts.len())
                    .filter(|&k| {
                        let a = key(k);
                        let lit = a.is_some() && a == hot;
                        let rival = a.is_some() && a == self.tree_rival;
                        lit != rival
                    })
                    .collect();
            }
            p.window(assets, &hover).unwrap().draw_over(frame, assets, |f| {
                if tree {
                    // rules-31 §4: the parchment ICONR9 with the shields and arms painted in, over the frame
                    f.blit(&assets.icon(0x1B9)[0], 20, 40);
                }
            });
            if let Popup::Choice { gems: true, items, acts, .. } = p {
                // measured: the gem sits 21 px left of the choice text, centred on its row
                let w2 = p.window(assets, &[]).unwrap();
                for (k, item) in items.iter().enumerate() {
                    let it = w2.item_rect(k);
                    // lit (0x74) when selected or under the pointer: the kind-0x90 painter swaps the bullet on hover
                    // (rules-63 §2; playtest report)
                    let selected = self.sel == Some(k as u32) && self.sel_menu.is_some_and(|m| matches!(p, Popup::Choice { menu: Some(x), .. } if *x == m));
                    // the contest entry is a multi-select: every chosen discipline keeps its gem lit
                    let chosen = k < 5 && matches!(self.pending.as_ref().map(|q| &q.ask), Some(Ask::ContestEntry { .. })) && self.amount >> k & 1 == 1;
                    let live = !matches!(acts.get(k), Some(Action::Inert));
                    let id = if selected || chosen || (live && hover.contains(&k)) { 0x74 } else { 0x73 };
                    // the bullet is the item itself (`%a`), its top on the line's top (live A/B: Kerzen, Optionen);
                    // a spinner digit next to it is no bullet
                    // scrolled menus: no gem above or below the window
                    let inside = !matches!(p, Popup::Choice { rect, .. } if w2.scroll && (it.y < rect[1] || it.y + 16 > rect[1] + rect[3]));
                    if it.w < 20 && !item.last().is_some_and(u8::is_ascii_digit) && inside {
                        frame.blit(&assets.icon(id)[0], it.x, it.y);
                    }
                }
            }
            if let Popup::Choice { acts, .. } = p {
                cursor = Self::form_cursor(&w, acts, mouse);
            }
            if let Some(k) = editing {
                let it = w.item_rect(k as usize);
                text::draw_caret(frame, &assets.font, it.x + it.w, it.y);
            }
            if tree {
                for &(x, y, w) in &self.tree_bars {
                    frame.fill_rgb([x, y, w, 9], [0, 0, 0]);
                }
            }
            if let Popup::Choice { menu: Some(m), .. } = p {
                let w2 = p.window(assets, &[]).unwrap();
                for &(_, k, id) in self.form_icons.iter().filter(|i| i.0 == *m) {
                    let it = w2.item_rect(k);
                    // the 18 px bullet's top on the line's top, the 32 px icons ICON_DY above it (live A/B)
                    frame.blit(&assets.icon(id)[0], it.x, it.y + if id == 0x73 { 0 } else { -ICON_DY });
                }
            }
            if let Popup::Choice { menu: Some(m @ Menu::Transport(..)), .. } = p
                && self.trans_pic.0 == *m
            {
                frame.blit(&assets.icon(self.trans_pic.1)[0], 100 + 12, 20 + 48);
            }
            if let Popup::Choice { menu: Some(Menu::Residence(b)), .. } = p {
                // rules-34 §1: the level's picture and the six item icons
                let pr = &self.st.props[*b];
                if pr.has_residence() {
                    frame.blit(&assets.icon(0x60 + (pr.residence() & 0x1F).min(9))[0], 60 + 186, 40 + 144);
                }
                let w2 = p.window(assets, &[]).unwrap();
                for (k, id) in [0x6A, 0x6E, 0x6F, 0x70, 0x71, 0x72].into_iter().enumerate() {
                    let it = w2.item_rect(k);
                    frame.blit(&assets.icon(id)[0], it.x, it.y - ICON_DY);
                }
            }
            if let Popup::Choice { menu: Some(Menu::Spielstand | Menu::Ledger(0)), .. } = p {
                // rules-28 §3: solid black bars from x 256, 15 px high, 3 px below the row's line top
                // (ours: the ledger's net worth bars likewise, from x 420)
                let x0 = if matches!(p, Popup::Choice { menu: Some(Menu::Spielstand), .. }) { 256 } else { 420 };
                let w2 = p.window(assets, &[]).unwrap();
                for (k, &bw) in self.score_bars.iter().enumerate() {
                    let it = w2.item_rect(k);
                    if bw > 0 {
                        frame.fill_rgb([x0, it.y + 3, bw, 15], [0, 0, 0]);
                    }
                    frame.blit(&assets.icon(0x73)[0], it.x, it.y);
                }
            }
            if let Popup::Choice { menu: Some(m @ (Menu::Expand(q) | Menu::Improve(q, _))), .. } = p {
                let pr = &self.st.props[*q];
                let castle = pr.kind() == mad_sim::state::KIND_CASTLE;
                let w2 = p.window(assets, &[]).unwrap();
                match m {
                    Menu::Expand(_) => {
                        frame.blit(&assets.icon(if castle { 0x8B + pr.loc() as u16 - 14 } else { 0x8E })[0], 160, 112);
                        for (k, id) in [if castle { 0x8F } else { 0xA7 }, 0x90].into_iter().enumerate() {
                            let it = w2.item_rect(k);
                            frame.blit(&assets.icon(id)[0], it.x, it.y - ICON_DY);
                        }
                    }
                    Menu::Improve(_, which) => {
                        let it = w2.item_rect(0);
                        frame.blit(&assets.icon(if *which == 1 { 0x90 } else if castle { 0x8F } else { 0xA7 })[0], it.x, it.y - ICON_DY);
                    }
                    _ => {}
                }
            }
            if let Popup::Choice { menu: Some(m @ (Menu::Recruit(q) | Menu::Manoeuvre(q) | Menu::Toll(q))), .. } = p {
                let castle = self.st.props[*q].kind() == mad_sim::state::KIND_CASTLE;
                let (pic, over, icon) = match m {
                    Menu::Recruit(_) => (if castle { 0x91 } else { 0xA8 }, None, 0x6A),
                    Menu::Manoeuvre(_) => (self.mv_pic, None, 0x92),
                    _ => (0x93, Some(0xA2 - self.st.castles[self.st.props[*q].loc() as usize - 14].toll_rate.min(14) as u16), 0),
                };
                frame.blit(&assets.icon(pic)[0], 160, 112);
                if let Some(o) = over {
                    frame.blit(&assets.icon(o)[0], 160, 112);
                }
                if icon != 0 {
                    let w2 = p.window(assets, &[]).unwrap();
                    let it = w2.item_rect(0);
                    frame.blit(&assets.icon(icon)[0], it.x, it.y - ICON_DY);
                }
            }
            if let Popup::Choice { menu: Some(Menu::CastleInfo(k)), .. } = p
                && let Some(q) = self.place_prop(*k)
            {
                let pr = &self.st.props[q];
                frame.blit(&assets.icon(if pr.kind() == mad_sim::state::KIND_CASTLE { 0x8B + *k as u16 } else { 0x8E })[0], 160, 122);
                let me = self.me().unwrap_or(0);
                let mine = pr.owner() as usize == me;
                let castle = pr.kind() == mad_sim::state::KIND_CASTLE;
                let icons: &[(u16, i32)] = match (mine, castle) {
                    (true, true) if !self.st.heap.has_key(16, q as u8) => &[(0x6F, 126), (0x70, 350)],
                    (true, false) => &[(0x30, -1)],
                    (false, _) if self.st.heap.find(17, me as u8, q as u8).is_some() => &[(0x6A, -1)],
                    (false, _) if self.st.heap.all(17, mad_sim::heap::ANY, q as u8).len() < 6 => &[(0x6A, -1)],
                    _ => &[],
                };
                // x -1: the centred single item, icon at the item's start
                for &(i, x) in icons {
                    let x = if x < 0 { p.window(assets, &[]).unwrap().item_rect(0).x } else { x };
                    frame.blit(&assets.icon(i)[0], x, 410);
                }
            }
            if let Popup::Choice { menu: Some(Menu::City(c)), .. } = p {
                self.draw_city_extras(frame, assets, *c, &w);
            }
            if let Popup::Choice { menu: Some(Menu::Laws(_)), items, .. } = p {
                let w2 = p.window(assets, &[]).unwrap();
                for k in 0..3 {
                    let it = w2.item_rect(items.len() - 3 + k);
                    frame.blit(&assets.icon(0xB2 + k as u16)[0], it.x, it.y - ICON_DY);
                }
            }
            if let Popup::Choice { menu: Some(Menu::Music), .. } = p {
                // Volume bars (live A/B 2026-11-14): a black 128 x 15 box every 24 px, the red fill 9 px high from its
                // left edge, one pixel per level 0..127; the speech bar shows its level halved (rules-44 §1.2)
                for (i, &v) in self.cfg.vol.iter().enumerate() {
                    let y = 183 + 24 * i as i32;
                    frame.fill_rgb([300, y, 128, 15], [0, 0, 0]);
                    let v = if i == 2 { v as i32 / 2 } else { v as i32 };
                    frame.fill_rgb([300, y + 3, v, 9], [198, 41, 41]);
                }
            }
        }
        Some(cursor)
    }
}

#[cfg(test)]
pub(crate) mod tests;
