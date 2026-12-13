//! Side-by-side check of one turn end + year end against the original (docs/FIDELITY.md "Year-end parity").
//!
//!   yearend_parity cg BEFORE AFTER                 brute-force the RNG state before the original's city_growth
//!                                                  from the city deltas (30 draws, rules-01 §3.3) over all 2^32 states
//!   yearend_parity scan BEFORE AFTER S_CG K0 K1    for k in K0..K1: load BEFORE with S_CG stepped back k draws, run
//!                                                  the path, score against AFTER; prints the best candidates
//!   yearend_parity diff BEFORE AFTER S0            run the path from RNG state S0 and print every difference
//!   yearend_parity batch KMAX BEFORE AFTER         `cg`, then every k in 0..KMAX draws before it; keeps the runs that
//!                                                  end at the original's state; prints `RESULT` with the best three
//!   yearend_parity list FILES...                   year, phase, current and the humans' cash / prison counters
//!   yearend_parity find M:V,...                    every state whose next draws give rand(M) = V (`M:*` any)
//!   yearend_parity anchor BEFORE AFTER N [J]       year-end start states from the first N persons' skill gains
//!                                                  (rules-66 §1), each tried up to J draws earlier; best scores
//!   yearend_parity who FILE P... / heap FILE       person facts / the record heap of a save
//!
//! Path = what the app does after loading a phase-4 save: `KontorView`, then `EndTurn` (settlement, year end,
//! compaction, year + 1, city_growth), stopped where the original autosaves. `MAD_NO_KONTOR=1` skips the KontorView
//! draws. Answers: Gift = `MAD_GIFT` (default 2), JuryBribe = 0, everything else 0; `MAD_LAST=1` answers like the
//! long-run harness `longrun.sh` (a bullet menu gets its last line). `MAD_DUMP=1` prints every differing byte.
use mad_sim::heap;
use mad_sim::state::*;
use mad_sim::{Ask, Choices, Event};

const A: u32 = 1103515245;
const C: u32 = 12345;

fn inv(a: u32) -> u32 {
    let mut x = a; // Newton: a*a == 1 mod 8, so x = a is correct to 3 bits
    for _ in 0..5 {
        x = x.wrapping_mul(2u32.wrapping_sub(a.wrapping_mul(x)));
    }
    x
}

fn back(mut s: u32, k: u64) -> u32 {
    let ai = inv(A);
    for _ in 0..k {
        s = s.wrapping_sub(C).wrapping_mul(ai);
    }
    s
}

struct Log {
    asks: Vec<String>,
    gift: u32,
}
impl Choices for Log {
    fn ask(&mut self, q: &Ask) -> u32 {
        let last = std::env::var("MAD_LAST").is_ok();
        let a = match q {
            Ask::Gift { .. } if last => 3,
            Ask::Gift { .. } => self.gift,
            _ if !last => 0,
            Ask::Match { .. } | Ask::GiveUpCourtship { .. } | Ask::AttendAuction { .. } | Ask::BuyCastle { .. } => 1,
            Ask::FencingLesson { .. } | Ask::LoanOffer { .. } | Ask::OccupyCastle { .. } | Ask::AcceptDuel { .. } => 1,
            Ask::CanonVeto { .. } | Ask::BlackmailCanon { .. } | Ask::JudgeVote { .. } | Ask::BlackmailVerdict { .. } => 1,
            Ask::Plea => 8,
            Ask::WeddingFeast { .. } => 4,
            Ask::Building { .. } => 5,
            Ask::Sentence { .. } => 6,
            Ask::SiegeWon { .. } => 2,
            Ask::ContinueSiege { .. } => 1,
            Ask::Vote { candidates, .. } => candidates.len().saturating_sub(1) as u32,
            Ask::PickDirector { candidates, .. } => candidates.len() as u32,
            _ => 0,
        };
        let s = format!("{q:?}");
        self.asks.push(format!("{} -> {a}", &s[..s.len().min(200)]));
        a
    }
}

struct Run {
    st: State,
    asks: Vec<String>,
    events: Vec<Event>,
    /// RNG state right before city_growth
    s_cg: u32,
}

thread_local! {
    /// year-end start state set by `anchor` (overrides `MAD_RESEED`)
    static RESEED: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
}

/// The `find` sequence of the year-end person loop (rules-66 §1) read off BEFORE/AFTER for the first `n` used persons:
/// per person a `rand(2)` per favour entry below 10, then for a computer `rand(5)` = skill gain - 2 and `rand(15)` =
/// the good (`*` when no single good rose by 2..6, e.g. at the cap or after a dismissal re-roll).
fn anchor_seq(before: &[u8], after: &[u8], n: usize) -> Vec<(u32, Option<u32>)> {
    let (b, a) = (State::from_game_dat(before, 1).expect("parse"), State::from_game_dat(after, 1).expect("parse"));
    let mut seq = vec![];
    for p in (0..PERSONS).filter(|&p| b.persons[p].used()).take(n) {
        for o in 0..PERSONS {
            if b.persons[p].favour(o) < 10 {
                seq.push((2, None));
            }
        }
        if !b.persons[p].human() {
            let up: Vec<(usize, u8)> = (0..GOODS)
                .filter_map(|g| Some((g, a.persons[p].skill(g).checked_sub(b.persons[p].skill(g))?)))
                .filter(|&(_, d)| d > 0)
                .collect();
            match up[..] {
                [(g, d)] if (2..7).contains(&d) => seq.extend([(5, Some(d as u32 - 2)), (15, Some(g as u32))]),
                _ => seq.extend([(5, None), (15, None)]),
            }
        }
    }
    seq
}

fn run_path(before: &[u8], s0: u32, gift: u32, kontor: bool) -> Run {
    let mut st = State::from_game_dat(before, s0).expect("parse");
    let mut ch = Log { asks: vec![], gift };
    let mut ev = vec![];
    let h = st.current as usize;
    // a year-start autosave (phase 0): the turn start comes first; a prisoner's turn is skipped (no Kontor, no
    // settlement), as `State::run` does it
    let skipped = st.phase == 0 && st.prison_check(h);
    st.prison_last = skipped;
    if st.phase == 0 && !skipped {
        ev.extend(st.turn_start(h));
    }
    if !skipped {
        if kontor {
            ev.extend(st.apply(mad_sim::Command::KontorView, &mut ch));
        }
        // State::run from phase 5, stopped after city_growth (the original's autosave point)
        st.phase = 5;
        ev.extend(st.settlement(h, &mut ch));
    }
    st.phase = 6;
    st.heap.compact();
    st.current = st.next_human(h);
    assert!(st.current >= NOBODY, "other humans move after this one");
    let first = st.humans().next().expect("a human") as u8;
    st.current = first;
    st.phase = 0;
    ch.show(&ev);
    // `MAD_RESEED=hex`: the original's RNG state at the start of the year end (after the debtors' tower wait loop,
    // rules-02 §10.3 parity hazard), measured from the stream
    let env = || std::env::var("MAD_RESEED").ok().and_then(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok());
    if let Some(x) = RESEED.get().or_else(env) {
        st.rng.s = x;
    }
    ev.extend(st.year_end(&mut ch));
    st.heap.compact();
    st.year += 1;
    let s_cg = st.rng.s;
    st.city_growth();
    Run { st, asks: ch.asks, events: ev, s_cg }
}

fn blk(d: &[u8], i: usize) -> &[u8] {
    use mad_assets::save::BLOCKS;
    let o: usize = BLOCKS[..i].iter().map(|b| b.1).sum();
    &d[o..o + BLOCKS[i].1]
}

/// (differing bytes, total compared) over persons, properties, cities, goods, globals, year/current/phase and the
/// used part of the heap.
fn score(ours: &[u8], theirs: &[u8]) -> (usize, usize) {
    let mut diff = 0;
    let mut total = 0;
    let dump = std::env::var("MAD_DUMP").is_ok();
    for i in [1, 2, 4, 5, 6, 9, 10, 11] {
        let (a, b) = (blk(ours, i), blk(theirs, i));
        // person bytes 0x09..0x0B hold a runtime pointer the original writes (not game state)
        for (k, (x, y)) in a.iter().zip(b).enumerate() {
            if x != y && !(i == 1 && (9..12).contains(&(k % 0xF8))) {
                diff += 1;
                if dump {
                    println!("DUMP block {i} off {k:#x} ours {x} theirs {y}");
                }
            }
        }
        total += a.len();
    }
    let used = rd32(blk(theirs, 8), 0) as usize;
    let (a, b) = (&blk(ours, 3)[..used.min(0x2710)], &blk(theirs, 3)[..used.min(0x2710)]);
    for (k, (x, y)) in a.iter().zip(b).enumerate() {
        if x != y {
            diff += 1;
            if dump {
                println!("DUMP heap off {k:#x} (rec {} byte {}) ours {x} theirs {y}", k / 8, k % 8);
            }
        }
    }
    total += used;
    (diff, total)
}

fn cities(d: &[u8]) -> Vec<City> {
    blk(d, 9).chunks(0x8C).map(|c| City(c.try_into().unwrap())).collect()
}

fn find_cg(before: &[u8], after: &[u8]) -> Vec<u32> {
    let (cb, ca) = (cities(before), cities(after));
    let want: Vec<(u32, u32, u32, bool)> = (0..CITIES)
        .map(|c| {
            let dr = ca[c].rights().wrapping_sub(cb[c].rights());
            assert!(dr < 200, "city {c}: rights delta {dr} is not a rand(200)");
            (cb[c].population(), ca[c].population(), dr, ca[c].extra88() == cb[c].extra88() + 1)
        })
        .collect();
    eprintln!("city deltas (pop before, pop after, rights +, extra88 +1): {want:?}");
    let threads = std::thread::available_parallelism().map_or(8, |n| n.get()) as u64;
    let want = std::sync::Arc::new(want);
    let mut hs = vec![];
    for t in 0..threads {
        let want = want.clone();
        hs.push(std::thread::spawn(move || {
            let mut found = vec![];
            let lo = (t << 32) / threads;
            let hi = ((t + 1) << 32) / threads;
            for s0 in lo..hi {
                let mut s = s0 as u32;
                let mut ok = true;
                for &(p0, p1, dr, e) in want.iter() {
                    s = s.wrapping_mul(A).wrapping_add(C);
                    let g = 1000 + ((s >> 16) & 0x7FFF) % 50;
                    // a city that lost people during the year end (disaster, siege) grew from a smaller base: accept
                    // growth from any x <= p0 (rules-74 §5, 1777)
                    let from = |x: u32| (x as u64 * g as u64 / 1000) as u32;
                    let x = ((p1 as u64 * 1000).div_ceil(g as u64)) as u32;
                    if from(p0) != p1 && !(x <= p0 && from(x) == p1) {
                        ok = false;
                        break;
                    }
                    s = s.wrapping_mul(A).wrapping_add(C);
                    if ((s >> 16) & 0x7FFF) % 200 != dr {
                        ok = false;
                        break;
                    }
                    s = s.wrapping_mul(A).wrapping_add(C);
                    if (((s >> 16) & 0x7FFF) % 100 < 7) != e {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    found.push(s0 as u32);
                }
            }
            found
        }));
    }
    hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
}

/// `find M:V,M:V,...` (`M:*` = any value): every state s0 whose next draws give rand(M) = V in that order.
fn find_seq(seq: &[(u32, Option<u32>)]) -> Vec<u32> {
    let threads = std::thread::available_parallelism().map_or(8, |n| n.get()) as u64;
    let seq = std::sync::Arc::new(seq.to_vec());
    let mut hs = vec![];
    for t in 0..threads {
        let seq = seq.clone();
        hs.push(std::thread::spawn(move || {
            let mut found = vec![];
            for s0 in (t << 32) / threads..((t + 1) << 32) / threads {
                let mut s = s0 as u32;
                if seq.iter().all(|&(m, v)| {
                    s = s.wrapping_mul(A).wrapping_add(C);
                    v.is_none_or(|v| ((s >> 16) & 0x7FFF) % m == v)
                }) {
                    found.push(s0 as u32);
                }
            }
            found
        }));
    }
    hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
}

fn pname(st: &State, i: usize) -> String {
    let p = &st.persons[i];
    format!("{i}{}", if p.human() { "H" } else { "" })
}

fn diff_full(before: &[u8], after: &[u8], s0: u32, gift: u32, kontor: bool) {
    let r = run_path(before, s0, gift, kontor);
    for a in &r.asks {
        println!("ask: {a}");
    }
    for e in &r.events {
        let s = format!("{e:?}");
        println!("event: {}", &s[..s.len().min(300)]);
    }
    let ours = r.st.to_game_dat();
    if let Ok(p) = std::env::var("MAD_OUT") {
        std::fs::write(p, &ours).expect("write MAD_OUT");
    }
    let theirs = State::from_game_dat(after, 1).expect("parse after");
    let st = &r.st;
    // draw count: steps from s0 to s_cg
    let mut n = 0u64;
    let mut s = s0;
    while s != r.s_cg && n < 50_000_000 {
        s = s.wrapping_mul(A).wrapping_add(C);
        n += 1;
    }
    println!("\nrng before city_growth: ours {:#010x} after {n} draws", r.s_cg);
    println!("year/current/phase: ours {}/{}/{} theirs {}/{}/{}", st.year, st.current, st.phase, theirs.year, theirs.current, theirs.phase);
    let (d, t) = score(&ours, after);
    println!("score: {d} differing bytes of {t}");
    // persons
    for i in 0..PERSONS {
        let (a, b) = (&st.persons[i], &theirs.persons[i]);
        if a.0 == b.0 {
            continue;
        }
        let mut parts = vec![];
        let mut fav = vec![];
        for o in 0..0xF8 {
            if a.0[o] == b.0[o] || (9..12).contains(&o) {
                continue;
            }
            if (0x20..0x20 + PERSONS).contains(&o) {
                fav.push(format!("→{}:{}/{}", pname(st, o - 0x20), a.0[o], b.0[o]));
            } else if o == 0x18 {
                parts.push(format!("cash {}/{}", a.cash(), b.cash()));
            } else if o == 0x1C {
                parts.push(format!("nw_cache {}/{}", a.nw_cache(), b.nw_cache()));
            } else if (0x19..0x1C).contains(&o) || (0x1D..0x20).contains(&o) {
            } else {
                let name = match o {
                    0x00 => "gender",
                    0x02 => "life",
                    0x03 => "religion",
                    0x04 => "spouse",
                    0x05 => "certificate",
                    0x06 => "cert_due",
                    0x07 => "insurance",
                    0x08 => "name",
                    0x0D => "title",
                    0x0F => "loc",
                    0x10 => "flags10",
                    0x11 => "idx",
                    0x12 => "lvl_sec",
                    0x13 => "lvl_church",
                    0xEF => "pay_dir",
                    0xF0 => "pay_work",
                    0xF1 => "pay_merc",
                    0xF2 => "pay_rob",
                    0xF3 => "deeds",
                    0xF6 => "fencing",
                    0xF7 => "denounced",
                    _ => "",
                };
                parts.push(format!("{name}@{o:#04x} {}/{}", a.0[o], b.0[o]));
            }
        }
        println!("person {:>4}: {} | favour ours/theirs: {}", pname(st, i), parts.join(", "), fav.join(" "));
    }
    for i in 0..PROPS {
        let (a, b) = (&st.props[i], &theirs.props[i]);
        if a.0 != b.0 {
            let d: Vec<String> = (0..0x60).filter(|&o| a.0[o] != b.0[o]).map(|o| format!("@{o:#04x} {}/{}", a.0[o], b.0[o])).collect();
            println!("prop {i} (kind {} loc {} owner {}): {}", b.kind(), b.loc(), b.owner(), d.join(" "));
        }
    }
    for c in 0..CITIES {
        let (a, b) = (&st.cities[c], &theirs.cities[c]);
        if a.0 != b.0 {
            let d: Vec<String> = (0..0x8C).filter(|&o| a.0[o] != b.0[o]).map(|o| format!("@{o:#04x} {}/{}", a.0[o], b.0[o])).collect();
            println!("city {c}: {}", d.join(" "));
        }
    }
    let d: Vec<String> = (0..0xE1).filter(|&o| st.goods[o] != theirs.goods[o]).map(|o| format!("@{o:#04x} {}/{}", st.goods[o], theirs.goods[o])).collect();
    if !d.is_empty() {
        println!("goods: {}", d.join(" "));
    }
    let d: Vec<String> = (0..0x4E2).filter(|&o| st.globals.0[o] != theirs.globals.0[o]).map(|o| format!("{:#07x} {}/{}", 0x85A20 + o, st.globals.0[o], theirs.globals.0[o])).collect();
    if !d.is_empty() {
        println!("globals: {}", d.join(" "));
    }
    let (ha, hb) = (&st.heap.recs, &theirs.heap.recs);
    println!("heap: ours {} records, theirs {}", ha.len(), hb.len());
    for i in 0..ha.len().max(hb.len()) {
        let (a, b) = (ha.get(i), hb.get(i));
        if a != b {
            println!("  rec {i}: ours {:?} theirs {:?}", a.map(fmt_rec), b.map(fmt_rec));
        }
    }
}

fn fmt_rec(r: &heap::Rec) -> String {
    format!("t{} o{} k{} c{} {:02x?}", r[0], r[1], r[2], r[3], &r[4..])
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let rd = |p: &String| std::fs::read(p).expect("read");
    let gift: u32 = std::env::var("MAD_GIFT").ok().and_then(|v| v.parse().ok()).unwrap_or(2);
    let kontor = std::env::var("MAD_NO_KONTOR").is_err();
    let hex = |s: &String| u32::from_str_radix(s.trim_start_matches("0x"), 16).expect("hex state");
    match args.get(1).map(String::as_str) {
        Some("cg") => {
            let f = find_cg(&rd(&args[2]), &rd(&args[3]));
            for s in &f {
                println!("s_cg {s:#010x}");
            }
            if f.is_empty() {
                println!("no state reproduces the city growth of AFTER from BEFORE");
            }
        }
        Some("scan") => {
            let (before, after) = (rd(&args[2]), rd(&args[3]));
            let s_cg = hex(&args[4]);
            let (k0, k1): (u64, u64) = (args[5].parse().unwrap(), args[6].parse().unwrap());
            let mut best: Vec<(usize, u64, u32, bool, String)> = vec![];
            let mut s = back(s_cg, k0);
            let ai = inv(A);
            for k in k0..k1 {
                let r = run_path(&before, s, gift, kontor);
                let (d, _) = score(&r.st.to_game_dat(), &after);
                let gifts = r.asks.iter().find(|a| a.starts_with("Gift")).cloned().unwrap_or_default();
                let means = r.events.iter().find_map(|e| if let Event::Bill { means, .. } = e { Some(*means) } else { None }).unwrap_or(-1);
                // `MAD_ANCHOR="prices: [234, 252, 184]"`: print every k whose gift question shows these prices
                if let Ok(a) = std::env::var("MAD_ANCHOR")
                    && gifts.contains(&a)
                {
                    println!("anchor k {k} s0 {s:#010x} diff {d} rng_at_cg_matches {} means {means} {gifts}", r.s_cg == s_cg);
                }
                best.push((d, k, s, r.s_cg == s_cg, format!("means {means} {gifts}")));
                s = s.wrapping_sub(C).wrapping_mul(ai);
            }
            best.sort();
            for (d, k, s, same, info) in best.iter().take(15) {
                println!("k {k:6} s0 {s:#010x} diff {d:6} rng_at_cg_matches {same} {info}");
            }
        }
        // anchor BEFORE AFTER N [J]: states that reproduce the first N persons' year-end draws, each run from up to J
        // draws before it (the rival draws ahead of the person loop); prints the best year-end start states
        Some("anchor") => {
            let (before, after) = (rd(&args[2]), rd(&args[3]));
            let n: usize = args[4].parse().unwrap();
            let j: u64 = args.get(5).map_or(40, |v| v.parse().unwrap());
            let seq = anchor_seq(&before, &after, n);
            eprintln!("seq {}", seq.iter().map(|(m, v)| format!("{m}:{}", v.map_or("*".into(), |v| v.to_string()))).collect::<Vec<_>>().join(","));
            let mut best = vec![];
            for s in find_seq(&seq) {
                for k in 0..j {
                    let x = back(s, k);
                    RESEED.set(Some(x));
                    if let Ok(r) = std::panic::catch_unwind(|| run_path(&before, 1, gift, kontor)) {
                        best.push((score(&r.st.to_game_dat(), &after).0, k, x));
                    }
                }
            }
            best.sort();
            for (d, k, x) in best.iter().take(8) {
                println!("reseed {x:08x} ({k} before the loop match) diff {d}");
            }
        }
        Some("diff") => diff_full(&rd(&args[2]), &rd(&args[3]), hex(&args[4]), gift, kontor),
        Some("find") => {
            let seq: Vec<(u32, Option<u32>)> = args[2]
                .split(',')
                .map(|p| {
                    let (m, v) = p.split_once(':').expect("M:V");
                    (m.parse().unwrap(), (v != "*").then(|| v.parse().unwrap()))
                })
                .collect();
            for s in find_seq(&seq) {
                let mut e = s;
                for _ in 0..seq.len() {
                    e = e.wrapping_mul(A).wrapping_add(C);
                }
                println!("state before {s:#010x} after {e:#010x}");
            }
        }
        // who FILE P...: office, title, religion, cash, net worth of persons
        Some("who") => {
            let st = State::from_game_dat(&rd(&args[2]), 1).expect("parse");
            for p in args[3..].iter().map(|p| p.parse::<usize>().unwrap()) {
                let pr = &st.persons[p];
                println!("{p}: loc {} idx {} title {} religion {} spouse {} cash {} nw {}", pr.loc(), pr.idx(), pr.title(), pr.religion(), pr.spouse(), pr.cash(), st.net_worth(p));
            }
        }
        // heap FILE: the live records in heap order
        Some("heap") => {
            let st = State::from_game_dat(&rd(&args[2]), 1).expect("parse");
            for (i, r) in st.heap.recs.iter().enumerate() {
                println!("{i} {}", fmt_rec(r));
            }
        }
        Some("list") => {
            for p in &args[2..] {
                let st = State::from_game_dat(&rd(p), 1).expect("parse");
                let hs: Vec<String> = st
                    .humans()
                    .map(|h| {
                        let pr: Vec<u8> = [20u8, 21].iter().filter_map(|&t| st.heap.find(t, h as u8, heap::ANY).map(|i| st.heap.recs[i][3] + 1)).collect();
                        format!("{h}:cash{}:nw{}:prison{:?}", st.persons[h].cash(), st.net_worth(h), pr)
                    })
                    .collect();
                println!("{p} {} {} {} {}", st.year, st.phase, st.current, hs.join(" "));
            }
        }
        Some("batch") => {
            let kmax: u64 = args[2].parse().unwrap();
            let (before, after) = (rd(&args[3]), rd(&args[4]));
            let f = find_cg(&before, &after);
            if f.is_empty() {
                println!("RESULT {} no-cg", args[3]);
                return;
            }
            let threads = std::thread::available_parallelism().map_or(8, |n| n.get()) as u64;
            let before = std::sync::Arc::new(before);
            let after = std::sync::Arc::new(after);
            for &s_cg in &f {
                let mut hs = vec![];
                for t in 0..threads {
                    let (b, a) = (before.clone(), after.clone());
                    hs.push(std::thread::spawn(move || {
                        let mut out = vec![];
                        let mut k = t;
                        while k < kmax {
                            let s = back(s_cg, k);
                            if let Ok(r) = std::panic::catch_unwind(|| run_path(&b, s, gift, kontor))
                                && r.s_cg == s_cg
                            {
                                out.push((score(&r.st.to_game_dat(), &a).0, k, s));
                            }
                            k += threads;
                        }
                        out
                    }));
                }
                let mut all: Vec<(usize, u64, u32)> = hs.into_iter().flat_map(|h| h.join().unwrap()).collect();
                all.sort();
                println!("RESULT {} s_cg {s_cg:#010x} hits {} best {:?}", args[3], all.len(), all.iter().take(3).collect::<Vec<_>>());
            }
        }
        _ => eprintln!("usage: see source"),
    }
}
