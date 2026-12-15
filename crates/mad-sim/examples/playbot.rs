//! Strategy bot: one human plays a fixed, sensible strategy for many seeds; prints when milestones were reached
//! (net worth, titles, certificate, offices, marriage), mission outcomes, net worth by decade against the computer
//! persons, how the human left the game and event counts. Invariants (`soak::check`) are checked every turn, with a
//! GAMEn.DAT reload every 7 years. A balance and progression probe, not a fidelity test.
//!
//!   playbot [first_seed] [seeds] [years] [threads] [strategy] [house]     defaults 1 50 150 8 63 0
//!
//! house bits (house rules, `State::house`): 1 auto_heir, 2 slippage, 4 rival_traders, 8 late_sinks (the bot then
//! endows the cheapest of its cities whenever it holds four times the price and more than a million), 16 auto_repair,
//! 32 reactivate.
//!
//! strategy bits: 1 trade by ship, 2 offices and bribes, 4 residence and titles, 8 marriage, 16 more branches,
//! 32 storage. `DBG=1` prints each turn's events (minus the noisy ones) to stderr.
#![allow(clippy::needless_range_loop, clippy::collapsible_if, clippy::type_complexity)]
use mad_sim::economy::*;
use mad_sim::state::*;
use mad_sim::world::HumanSetup;
use mad_sim::{Ask, Choices, Command, Event};
use std::collections::BTreeMap;

struct Bot {
    h: u8,
}
impl Choices for Bot {
    fn ask(&mut self, q: &Ask) -> u32 {
        match q {
            Ask::Vote { candidates, .. } => candidates.iter().position(|&c| c == self.h).unwrap_or(0) as u32,
            Ask::Match { .. } => 0,
            Ask::Gift { .. } => 1,
            Ask::GiveUpCourtship { .. } => 1,
            Ask::Vows { .. } => 0,
            Ask::WeddingFeast { .. } => 4,
            Ask::LoanOffer { .. } => 1,
            Ask::PickDirector { candidates, .. } => candidates.len() as u32,
            Ask::AttendAuction { .. } | Ask::BuyCastle { .. } | Ask::AcceptDuel { .. } | Ask::FencingLesson { .. } => 1,
            Ask::ContinueSiege { .. } | Ask::ResidenceSwap { .. } | Ask::Plot { .. } | Ask::CanonVeto { .. } | Ask::BlackmailCanon { .. } => 1,
            Ask::Building { .. } => 5,
            Ask::Plea => 7,
            Ask::Tactics { .. } => u32::MAX,
            Ask::SiegeWon { .. } => 2,
            _ => 0,
        }
    }
}

static BRIBES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
const THR: [i32; 10] = [0, 6000, 10000, 22000, 52000, 102000, 180000, 280000, 420000, 600000];

fn cap_of(st: &State, b: usize) -> i32 {
    (st.props[b].wood() as i32 + st.props[b].stone() as i32) * 17
}
fn stock_total(st: &State, b: usize) -> i32 {
    (0..GOODS).map(|g| st.props[b].stock(g) as i32).sum()
}
/// best (net price per unit, dest) for good g shipped from city c by cart (trip 200 per 100 units => 2/unit, toll ~ ignored)
fn best_dest(st: &State, c: usize, g: usize) -> (i32, usize) {
    let mut best = (st.cities[c].price(g) as i32, c);
    for d in 0..CITIES {
        if d != c {
            let net = st.cities[d].price(g) as i32 - 3;
            if net > best.0 {
                best = (net, d);
            }
        }
    }
    best
}

fn turn(st: &mut State, h: usize, strat: u32, bot: &mut Bot, ev0: &mut Vec<Event>) {
    let ev = ev0.clone();
    let mut doit = |st: &mut State, c: Command, bot: &mut Bot| {
        let dbg = std::env::var("DBG").is_ok();
        let before = st.persons[bot.h as usize].cash();
        let cs = format!("{c:?}");
        let e = st.apply(c, bot);
        if dbg { eprintln!("{} {cs} cash {before} -> {} {:?}", st.year, st.persons[bot.h as usize].cash(), e.iter().map(|x| format!("{x:?}")).collect::<Vec<_>>().join("|").chars().take(300).collect::<String>()); }
        if let Err(x) = mad_sim::soak::check(st) { panic!("INVARIANT {} after {cs}: {x}", st.year); }
        ev0.extend(e);
    };
    if strat & 128 != 0 {
        return;
    }
    if strat & 1024 != 0 && st.year == 1600 {
        let b = st.props_of(h, KIND_BRANCH).next().unwrap();
        doit(st, Command::BuildResidence { branch: b as u8, level: 9 }, bot);
    }
    if strat & 512 != 0 && st.persons[h].cash() < 0 {
        for c in 0..CITIES {
            if st.branch_at(h, c).is_none() && st.rights_holder(c).is_none() {
                doit(st, Command::BuyBranch { city: c as u8 }, bot);
            }
        }
    }
    if strat & 256 != 0 {
        let kids: Vec<usize> = st.heap.all(31, h as u8, mad_sim::heap::ANY).into_iter().filter(|&i| st.heap.recs[i][3] < 45).collect();
        if !kids.is_empty() && !kids.iter().any(|&i| st.heap.recs[i][4] & 0x80 != 0) {
            doit(st, Command::Testament { d: 1 }, bot);
        }
    }
    // offices
    if strat & 2 != 0 {
        doit(st, Command::ApplyView, bot);
        for (loc, idx) in st.applicable_offices(h) {
            doit(st, Command::Apply { loc: loc as u8, idx: idx as u8, on: true }, bot);
            let seat = mad_sim::career::seat_group(loc, idx).start;
            for a in st.appointers(loc, seat) {
                let cash = st.persons[h].cash();
                if !st.persons[a].human() && st.persons[a].favour(h) < 90 && cash > 5000 {
                    let need = (st.net_worth(a).max(100) / 4).min(cash / 10);
                    doit(st, Command::Bribe { target: a as u8, amount: need }, bot);
                    BRIBES.fetch_add(need as u64, std::sync::atomic::Ordering::Relaxed);
                }
            }
        }
    }
    if strat & 8 != 0 && st.persons[h].spouse() == NONE && st.persons[h].cash() > 15000 {
        doit(st, Command::Matchmaker, bot);
    }
    if st.house.late_sinks {
        let best = (0..CITIES).filter_map(|c| st.endow_check(h, c).ok().map(|cost| (cost, c))).min();
        if let Some((cost, c)) = best {
            if st.persons[h].cash() > 1_000_000 && st.persons[h].cash() > 4 * cost {
                doit(st, Command::Endow { city: c as u8 }, bot);
            }
        }
    }
    let nw = st.net_worth(h);
    // residence for titles
    if strat & 4 != 0 {
        let k = THR.iter().filter(|&&t| t <= nw.max(0)).count() as i32;
        let best = st.best_residence(h);
        let want = (k - 1).min(9);
        if best < want {
            let first = st.props_of(h, KIND_BRANCH).next();
            if let Some(b) = first {
                let lvl = want as u8;
                let cost = st.res_value(b, 0x5000 | lvl as u16) as i32;
                if st.persons[h].cash() > cost * 3 / 2 {
                    doit(st, Command::BuildResidence { branch: b as u8, level: lvl }, bot);
                }
            }
        }
    }
    // new branches
    if strat & 16 != 0 {
        let mut cands: Vec<usize> = (0..CITIES).filter(|&c| st.branch_at(h, c).is_none() && st.rights_holder(c).is_none()).collect();
        cands.sort_by_key(|&c| std::cmp::Reverse(st.cities[c].population()));
        if let Some(&c) = cands.first() {
            if st.persons[h].cash() > st.branch_price(c) * 2 {
                doit(st, Command::BuyBranch { city: c as u8 }, bot);
            }
        }
    }
    let branches: Vec<usize> = st.props_of(h, KIND_BRANCH).collect();
    let mut local_rev = 0;
    for b in branches {
        let c = st.props[b].loc() as usize;
        // sales: unconfirm slot 1 first to get the reserved goods back
        doit(st, Command::SetOrder { branch: b as u8, slot: 1, order: [0; 8] }, bot);
        let mut ship: Option<(i32, usize, usize, u16)> = None;
        for g in 0..GOODS {
            let s = st.props[b].stock(g);
            if s == 0 {
                continue;
            }
            let (p, d) = best_dest(st, c, g);
            let local = st.cities[c].price(g) as i32;
            if strat & 1 != 0 && d != c && p > local {
                let gain = (p - local) * s as i32;
                if ship.is_none_or(|x| gain > x.0) {
                    ship = Some((gain, g, d, s));
                }
            }
        }
        if let Some((_, g, d, s)) = ship {
            let have = st.props[b].trans(KARREN) as u16;
            let need = s.div_ceil(100);
            if need > have && st.persons[h].cash() > 2000 {
                let n = (need - have).min(20) as u8;
                doit(st, Command::BuildTransporters { branch: b as u8, t: KARREN as u8, n }, bot);
            }
            let q = s.min(have * 100);
            if q > 0 {
                doit(st, Command::SetOrder { branch: b as u8, slot: 1, order: transport_order(2, q, g as u8, q.div_ceil(100) as u8, KARREN as u8, d as u8, 0) }, bot);
                doit(st, Command::ConfirmOrder { branch: b as u8, slot: 1, on: true }, bot);
            }
        }
        // sell everything else locally
        let c0 = st.persons[h].cash();
        doit(st, Command::SellStock { branch: b as u8, good: 0xFF, qty: 0 }, bot);
        local_rev += st.persons[h].cash() - c0;
        let sold: i32 = ev.iter().map(|e| if let Event::Sold { revenue, .. } = e { *revenue } else { 0 }).sum::<i32>() + local_rev;
        let nb = st.props_of(h, KIND_BRANCH).count().max(1) as i32;
        let pick = |st: &State, free: i32, budget: i32| {
            let mut best: Option<(i32, usize, i32, i32)> = None;
            for g in 0..GOODS {
                if !st.production_feasible(b, g) {
                    continue;
                }
                let p = if strat & 1 != 0 { best_dest(st, c, g).0 } else { st.cities[c].price(g) as i32 };
                for w in 1..=40 {
                  let opt = means_needed(g, w);
                  let ms: Vec<i32> = if strat & 64 != 0 { (opt..=99).step_by(7).collect() } else { vec![opt] };
                  for m in ms {
                    if m > 99 {
                        continue;
                    }
                    let out = st.production_estimate(b, g, w, m).min(free);
                    let cost = st.wage_cost(h, c, g, w) + m * MEANS_COST[g];
                    if cost > budget {
                        continue;
                    }
                    let profit = out * p * 75 / 100 - cost; // tax 15 + tithe 10
                    if best.is_none_or(|x| profit > x.0) {
                        best = Some((profit, g, w, m));
                    }
                  }
                }
            }
            best
        };
        let budget = |st: &State| (st.persons[h].cash() - sold * 3 / 10 - 200) / nb;
        let free = |st: &State| (cap_of(st, b) - stock_total(st, b)).max(0);
        if strat & 32 != 0 {
            if let Some((_, g, w, m)) = pick(st, i32::MAX, budget(st)) {
                let out = st.production_estimate(b, g, w, m);
                for k in [2u8, 1, 0] {
                    if free(st) < out && budget(st) > 1500 && cap_of(st, b) < 9999 * 2 {
                        doit(st, Command::BuyStorage { branch: b as u8, k }, bot);
                    }
                }
            }
        }
        let best = pick(st, free(st), budget(st));
        match best {
            Some((profit, g, w, m)) if profit > 0 => {
                doit(st, Command::SetOrder { branch: b as u8, slot: 0, order: production_order(g as u8, w as u8, m as u8, 0) }, bot);
                doit(st, Command::ConfirmOrder { branch: b as u8, slot: 0, on: true }, bot);
            }
            _ => {
                doit(st, Command::SetOrder { branch: b as u8, slot: 0, order: [0; 8] }, bot);
            }
        }
    }
}

#[derive(Default, Clone)]
struct Res {
    seed: u32,
    first: BTreeMap<&'static str, u16>,
    nw_by_decade: Vec<(i64, i64, i64, usize, i64)>, // human nw, comp max, comp median, comp merchants (with branch), their median nw
    events: BTreeMap<String, u64>,
    end: String,
    mission: u8,
    mission_done: Option<u16>,
}

fn play(seed: u32, years: u16, strat: u32, house: u32) -> Res {
    let diff = (seed % 3) as u8;
    let mission = diff * 10 + ((seed / 3) % 10) as u8;
    let setup = HumanSetup { name: "Bot".into(), gender: 0, religion: 0, colour: 0, hotkey: b'a', city: NONE, mission: Some(mission) };
    let mut st = State::new_game(seed, diff, &[setup]).unwrap();
    st.options = 0x00F; // tips, fate, adventures on
    st.house = House { auto_heir: house & 1 != 0, slippage: house & 2 != 0, rival_traders: house & 4 != 0, late_sinks: house & 8 != 0, auto_repair: house & 16 != 0, reactivate: house & 32 != 0, ..House::default() };
    if std::env::var("LAWS").is_ok() { eprintln!("strictness {:?} laws {:?}", (0..3).map(|b| mad_sim::missions::strictness(&st.globals, b)).collect::<Vec<_>>(), (0..3).map(|b| (0..10).map(|i| st.globals.law(b, i)).collect::<Vec<_>>()).collect::<Vec<_>>()); }
    let mut res = Res { seed, mission, ..Default::default() };
    let mut bot = Bot { h: 0 };
    let start = st.year;
    let mut ev = st.run(&mut bot);
    let mark = |res: &mut Res, k: &'static str, y: u16| {
        res.first.entry(k).or_insert(y);
    };
    while st.year < start + years {
        let Some(h) = st.humans().next() else { break };
        bot.h = h as u8;
        if ev.iter().any(|e| matches!(e, Event::GameOver | Event::AllPlayersOut)) {
            break;
        }
        turn(&mut st, h, strat, &mut bot, &mut ev);
        let nw = st.net_worth(h);
        let p = &st.persons[h];
        let y = st.year;
        if nw > 49_999 { mark(&mut res, "nw50k", y) }
        if nw > 200_000 { mark(&mut res, "nw200k", y) }
        if nw > 750_000 { mark(&mut res, "nw750k", y) }
        if p.title() > 3 { mark(&mut res, "title>3", y) }
        if p.title() > 6 { mark(&mut res, "title>6", y) }
        if p.certificate() == 2 { mark(&mut res, "cert2", y) }
        if p.has_office() {
            mark(&mut res, "anyoffice", y);
            if p.loc() < 10 && p.idx() == 6 { mark(&mut res, "mayor", y) }
            if (10..13).contains(&p.loc()) { mark(&mut res, "countyoffice", y) }
            if (10..13).contains(&p.loc()) && p.idx() == 6 { mark(&mut res, "kanzler", y) }
            if p.loc() == 13 { mark(&mut res, "principality", y) }
        }
        if p.spouse() != NONE { mark(&mut res, "married", y) }
        if (st.year - start).is_multiple_of(10) {
            let mut comp: Vec<i64> = st.computers().map(|x| st.net_worth(x) as i64).collect();
            comp.sort();
            let mut merch: Vec<i64> = st.computers().filter(|&x| st.props_of(x, KIND_BRANCH).next().is_some()).map(|x| st.net_worth(x) as i64).collect();
            merch.sort();
            res.nw_by_decade.push((nw as i64, *comp.last().unwrap_or(&0), comp[comp.len() / 2], merch.len(), merch.get(merch.len() / 2).copied().unwrap_or(0)));
        }
        ev = st.apply(Command::EndTurn, &mut bot);
        if let Err(x) = mad_sim::soak::check(&st) { panic!("INVARIANT seed {seed} {} after EndTurn: {x}", st.year); }
        if st.year.is_multiple_of(7) { let d = st.to_game_dat(); let mut back = State::from_game_dat(&d, seed).unwrap(); back.options = st.options; back.house = st.house; back.szenario = std::mem::take(&mut st.szenario); st = back; }
        if std::env::var("DBG").is_ok() { for e in &ev { let s=format!("{e:?}"); if !s.starts_with("Storage") && !s.starts_with("Appointed") && !s.starts_with("PersonRep") && !s.starts_with("Dismissed") { eprintln!("  {}", &s[..s.len().min(250)]); } } }
        for e in &ev {
            let s = format!("{e:?}");
            let n = s.find([' ', '{', '(']).unwrap_or(s.len());
            *res.events.entry(s[..n].to_string()).or_default() += 1;
            if let Event::MissionDone { .. } = e {
                res.mission_done.get_or_insert(st.year);
            }
            if matches!(e, Event::PlayerOut { .. } | Event::Bankrupt { .. }) && st.humans().next().is_none() {
                res.end = format!("{} {s}", st.year);
            }
        }
    }
    res
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let arg = |i: usize, d: u32| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let (first, seeds, years, threads, strat, house) = (arg(1, 1), arg(2, 50), arg(3, 150) as u16, arg(4, 8), arg(5, 63), arg(6, 0));
    let next = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(first));
    let out = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
    let hs: Vec<_> = (0..threads)
        .map(|_| {
            let (next, out) = (next.clone(), out.clone());
            std::thread::spawn(move || loop {
                let s = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if s >= first + seeds {
                    break;
                }
                let r = play(s, years, strat, house);
                out.lock().unwrap().push(r);
            })
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
    let mut rs = out.lock().unwrap().clone();
    rs.sort_by_key(|r| r.seed);
    let n = rs.len();
    println!("strategy {strat:#x}, house {house:#x}, {n} seeds, {years} years");
    let keys = ["nw50k", "nw200k", "nw750k", "title>3", "title>6", "cert2", "anyoffice", "mayor", "countyoffice", "kanzler", "principality", "married"];
    for k in keys {
        let mut ys: Vec<u16> = rs.iter().filter_map(|r| r.first.get(k).copied()).collect();
        ys.sort();
        let med = ys.get(ys.len() / 2).copied().unwrap_or(0);
        println!("{k:>13}: {:>3}/{n} reached, median year {med}, min {}", ys.len(), ys.first().copied().unwrap_or(0));
    }
    let done: Vec<_> = rs.iter().filter(|r| r.mission_done.is_some()).collect();
    println!("missions done: {}/{n}", done.len());
    let mut by_m: BTreeMap<u8, (u32, u32, Vec<u16>)> = BTreeMap::new();
    for r in &rs {
        let e = by_m.entry(r.mission).or_default();
        e.0 += 1;
        if let Some(y) = r.mission_done {
            e.1 += 1;
            e.2.push(y);
        }
    }
    for (m, (t, d, ys)) in by_m {
        println!("  mission {m:2}: {d}/{t} {ys:?}");
    }
    println!("decade: human_nw (median, p10, p90 over the seeds) comp_max (same) comp_median merchants merchant_median (n alive)");
    for k in 0..16 {
        let mut v: Vec<_> = rs.iter().filter_map(|r| r.nw_by_decade.get(k).copied()).collect();
        if v.is_empty() {
            break;
        }
        let med = |v: &mut Vec<_>, f: &dyn Fn(&(i64, i64, i64, usize, i64)) -> i64| {
            let mut x: Vec<i64> = v.iter().map(f).collect();
            x.sort();
            (x[x.len() / 2], x[x.len() / 10], x[x.len() * 9 / 10])
        };
        let h = med(&mut v, &|x| x.0);
        println!("  {:>4}: human {:?} comp_max {:?} comp_med {:?} merchants {:?} merchant_med {:?} n={}", 1600 + 10 * k, h, med(&mut v, &|x| x.1), med(&mut v, &|x| x.2).0, med(&mut v, &|x| x.3 as i64).0, med(&mut v, &|x| x.4), v.len());
    }
    let ended: Vec<_> = rs.iter().filter(|r| !r.end.is_empty()).map(|r| format!("{}:{}", r.seed, &r.end[..r.end.len().min(60)])).collect();
    println!("human out: {} {:?}", ended.len(), &ended[..ended.len().min(8)]);
    let mut tot: BTreeMap<String, u64> = BTreeMap::new();
    for r in &rs {
        for (k, v) in &r.events {
            *tot.entry(k.clone()).or_default() += v;
        }
    }
    println!("events: {tot:?}");
    println!("bribes total {}", BRIBES.load(std::sync::atomic::Ordering::Relaxed));
    let mut ends: Vec<String> = rs.iter().map(|r| r.end.chars().take(4).collect::<String>() + if r.end.contains("no_kids: false") { "h" } else if r.end.contains("no_kids: true") { "n" } else if r.end.contains("Bankrupt") { "B" } else { "?" }).collect();
    ends.sort();
    println!("ends: {ends:?}");
}
