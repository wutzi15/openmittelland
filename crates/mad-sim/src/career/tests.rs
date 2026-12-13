use super::*;
use crate::Auto;

/// rules-74 §1: `init_wealth` uses `clamp0(raw net worth)` (1783/1785: cash −310 273, target 20 000 → +4 000),
/// `IDIV` truncation (1713) and a 32-bit wrapping product (pct 100, NW 25 million: the product wraps negative, so
/// cash is added up to the cap instead of paid).
#[test]
fn rules74_s1_init_wealth_clamp_and_wrap() {
    let mut st = State::blank(1);
    person(&mut st, 0, 0, 15);
    st.globals.set_office_wealth(0, 20_000);
    st.persons[0].set_cash_raw(-310_273);
    st.init_wealth(0, 20, 7000);
    assert_eq!(st.persons[0].cash(), -306_273);
    // 20·(0 − 8 315)/100 = −1 663
    st.globals.set_office_wealth(0, 8_315);
    st.persons[0].set_cash_raw(-4);
    st.init_wealth(0, 20, 7000);
    assert_eq!(st.persons[0].cash(), 1_659);
    st.globals.set_office_wealth(0, 0);
    st.persons[0].set_cash_raw(25_000_000);
    st.init_wealth(0, 100, 10_000_000);
    assert_eq!(st.persons[0].cash(), 9_999_999);
}

/// rules-74 §2.1: a person named by a live type-44 record is never replaced by the turnover.
#[test]
fn rules74_s2_1_turnover_type44_blocks() {
    let mut st = State::new_world(5);
    for x in st.computers().collect::<Vec<_>>() {
        if let Some(i) = st.heap.alloc(44, NONE, NONE, 5) {
            st.heap.recs[i][4] = x as u8;
        }
    }
    let mut ev = vec![];
    for _ in 0..20 {
        st.turnover(&mut ev);
    }
    assert!(!ev.iter().any(|e| matches!(e, Event::PersonReplaced { .. })));
}

fn person(st: &mut State, i: usize, loc: u8, idx: u8) {
    st.person_init(i, 0, 0, 0);
    st.persons[i].set_loc(loc);
    st.persons[i].set_idx(idx);
}

/// rules-03 §1: religion halves increases and doubles decreases; >100 is untouched.
#[test]
fn rules03_s1_favour_primitives() {
    let mut st = State::blank(1);
    person(&mut st, 0, 0, 15);
    person(&mut st, 1, 0, 15);
    st.persons[1].set_favour(0, 50);
    st.favour_increase(0, 1, 10);
    assert_eq!(st.persons[1].favour(0), 60);
    st.persons[1].set_religion(1);
    st.favour_increase(0, 1, 11);
    assert_eq!(st.persons[1].favour(0), 65);
    st.favour_decrease(0, 1, 40);
    assert_eq!(st.persons[1].favour(0), 0);
    st.persons[1].set_favour(0, 101);
    st.favour_increase(0, 1, 10);
    assert_eq!(st.persons[1].favour(0), 101);
}

/// rules-03 §3 table vs Appendix I (docs/spec/08): Bürgermeister by the 3 Ratsherren, Domherr by
/// the county Bischof, Erzbischof by the 3 Bischöfe, Vogt and Regent by lot.
#[test]
fn rules03_s3_appointers_match_appendix_i() {
    let mut st = State::blank(1);
    for (i, (l, x)) in [(5, 0), (5, 1), (5, 2), (11, 12), (10, 12), (12, 12)].into_iter().enumerate() {
        person(&mut st, i, l, x);
    }
    assert_eq!(st.appointers(5, 6), vec![0, 1, 2]);
    assert_eq!(st.appointers(5, 9), vec![3]);
    assert_eq!(st.appointers(13, 10), vec![4, 3, 5]);
    assert!(st.appointers(11, 7).is_empty());
    assert!(st.appointers(13, 7).is_empty());
}

/// rules-03 §2.1: title n needs NW >= THR[n] and residence >= n; Bürger comes in 1601 anyway.
#[test]
fn rules03_s2_1_title_award() {
    let mut st = State::new_world(3);
    let h = st.setup_human(&crate::world::HumanSetup::test(2)).unwrap();
    st.year = 1601;
    st.title_award(h);
    assert_eq!(st.persons[h].title(), 1);
    // without a residence the cap stays at 0: no further titles however rich
    st.add_cash(h, 1_000_000);
    for _ in 0..20 {
        st.title_award(h);
    }
    assert_eq!(st.persons[h].title(), 1);
}

/// rules-55 §5: a computer county holder may move only to his county place itself; Kanzler, Vogt and
/// Bischof (6, 7, 12) also to place 13. His county's cities are refused.
#[test]
fn rules55_s5_county_holder_moves() {
    let mut st = State::new_world(3);
    let x = st.computers().next().unwrap();
    let city = (0..CITIES).find(|&c| crate::economy::COUNTY[c] == 10).unwrap();
    for p in 0..PERSONS {
        if p != x && st.persons[p].used() && (st.persons[p].loc() as usize == city || st.persons[p].loc() == 13) {
            st.vacate_silently(p);
        }
    }
    st.persons[x].set_title(9);
    st.persons[x].set_level_secular(40);
    st.persons[x].set_level_church(40);
    st.persons[x].set_loc(10);
    st.persons[x].set_idx(6);
    assert_eq!(st.eligibility(x, city, 0), 0, "a city of his own county");
    assert_ne!(st.eligibility(x, 13, 0), 0, "Kanzler may take the principality");
    st.persons[x].set_idx(0);
    assert_eq!(st.eligibility(x, 13, 0), 0, "other county offices stay in the county");
}

/// rules-03 §3.2 eligibility basics.
#[test]
fn rules03_s3_2_eligibility() {
    let mut st = State::new_world(3);
    let h = st.setup_human(&crate::world::HumanSetup::test(2)).unwrap();
    st.persons[h].set_title(1);
    for p in 0..PERSONS {
        if st.persons[p].used() && st.persons[p].loc() == 2 && st.persons[p].idx() == 0 {
            st.vacate_silently(p);
        }
    }
    assert_eq!(st.eligibility(h, 2, 0), 2, "Ratsherr in own branch city");
    assert_eq!(st.eligibility(h, 3, 0), 0, "no branch there");
    assert_eq!(st.eligibility(h, 2, 6), 0, "career level 2 < Bürgermeister 6");
    st.persons[h].set_title(0);
    assert_eq!(st.eligibility(h, 2, 0), 0, "title 0");
}

/// rules-03 §4.6: vacancies are filled and the cycle is deterministic for a seed.
#[test]
fn rules03_s4_6_vacancies_filled() {
    let mut a = State::new_world(9);
    a.year = 1601;
    let v = a.holder(4, 6).unwrap();
    a.vacate_silently(v);
    let mut b = a.clone();
    a.year_end_offices(&mut Auto);
    b.year_end_offices(&mut Auto);
    assert!(a == b);
    assert!(a.holder(4, 6).is_some(), "Bürgermeister refilled");
}

/// Ours: the RNG-free forecast names the winner the real election picks when no human and no rival is involved
/// (the only random term then is the lot among tied leaders).
#[test]
fn forecast_matches_election() {
    let mut checked = 0;
    for seed in 1..40u32 {
        let mut st = State::new_world(seed);
        st.year = 1601;
        let (loc, seat) = (4, 6);
        let v = st.holder(loc, seat).unwrap();
        st.vacate_silently(v);
        let cands: Vec<usize> = st.computers().filter(|&x| st.eligibility(x, loc, seat) == 2).take(3).collect();
        for &c in &cands {
            st.apply_for(c, loc, seat, true);
        }
        let f = st.forecast(loc, seat);
        assert_eq!(f.candidates, cands);
        assert_eq!(f.electors.len(), 3);
        if f.leaders.len() != 1 {
            continue;
        }
        let mut ev = vec![];
        st.fill_vacancies(&[], &mut Auto, &mut ev);
        assert_eq!(st.holder(loc, seat), Some(f.candidates[f.leaders[0]]), "seed {seed}: {f:?}");
        checked += 1;
    }
    assert!(checked >= 10, "{checked}");
}

/// rules-65 §1/§2: a seat a human could take stays open for a year, but the drawn computers are registered at
/// once and stand against him when he applies (playtest report: every application won without a vote).
#[test]
fn rules65_registered_computers_contest_the_human() {
    let mut st = State::new_world(3);
    let h = st.setup_human(&crate::world::HumanSetup::test(2)).unwrap();
    st.persons[h].set_title(1);
    st.year = 1601;
    for p in 0..PERSONS {
        if st.persons[p].used() && st.persons[p].loc() == 2 && st.persons[p].idx() <= 2 && st.persons[p].has_office() {
            st.vacate_silently(p);
        }
    }
    assert_eq!(st.eligibility(h, 2, 0), 2);
    st.year_end_offices(&mut Auto);
    assert!(st.holder(2, 0).is_none(), "held open for the human");
    let registered: Vec<usize> = st.applicants(2, &(0..3)).into_iter().filter(|&c| !st.persons[c].human()).collect();
    assert!(!registered.is_empty(), "computers registered at once");
    st.apply_for(h, 2, 0, true);
    let ev = st.year_end_offices(&mut Auto);
    let el = ev.iter().find_map(|e| match e {
        Event::Election { loc: 2, candidates, kind, .. } if candidates.contains(&(h as u8)) => Some((candidates.len(), *kind)),
        _ => None,
    });
    assert!(matches!(el, Some((n, k)) if n >= 2 && k != 2), "a real vote, not 'mangels weiterer Bewerber': {el:?}");
}

/// rules-40 §1: two empty Ratsherr seats run two elections in the same year end.
#[test]
fn rules40_s1_each_seat_filled() {
    let mut st = State::new_world(9);
    st.year = 1601;
    for i in [0, 1] {
        let v = st.holder(4, i).unwrap();
        st.vacate_silently(v);
    }
    st.year_end_offices(&mut Auto);
    assert!(st.holder(4, 0).is_some() && st.holder(4, 1).is_some());
}

/// rules-44 §3: the year end lists, for 1600 too, every office or seat group a human could be promoted to, each
/// group once under its base index, in the documented order.
#[test]
fn rules44_next_elections() {
    let mut st = State::new_game(9, 3, &[crate::world::HumanSetup::test(4)]).unwrap();
    let h = st.humans().next().unwrap();
    st.persons[h].set_title(1);
    let c = st.props_of(h, KIND_BRANCH).next().map(|b| st.props[b].loc() as usize).unwrap();
    for i in [1, 2, 5] {
        if let Some(v) = st.holder(c, i) {
            st.vacate_silently(v);
        }
    }
    let want: Vec<(u8, u8)> = (0..14usize)
        .rev()
        .flat_map(|l| (0..=(9 + 3 * (l >= 10) as usize - 2 * (l == 13) as usize)).rev().map(move |i| (l, i)))
        .filter(|&(l, i)| st.eligibility(h, l, i) == 2)
        .map(|(l, i)| (l as u8, if i <= 2 { 0 } else if l < 10 && i == 8 { 7 } else { i as u8 }))
        .fold(vec![], |mut v: Vec<(u8, u8)>, x| {
            if v.last() != Some(&x) {
                v.push(x);
            }
            v
        });
    assert!(!want.is_empty(), "a new player can be promoted somewhere");
    let ev = st.year_end(&mut Auto);
    assert!(ev.iter().any(|e| matches!(e, Event::NextElections(l) if *l == want)));
}

/// rules-72 §1: the amount is a byte (mod 256), doubled with byte wrap across religions, subtracted with a floor
/// at 0: a negative amount from the dismissal check (denounced officer grown richer) zeroes the favour.
#[test]
fn rules72_s1_favour_decrease_byte() {
    let mut st = State::new_game(1, 3, &[crate::world::HumanSetup::test(1)]).unwrap();
    let (a, b) = (5, 6);
    let same = st.persons[a].religion();
    let cases = [(50, -24, true, 0), (50, 1, true, 49), (50, 0, true, 50), (100, 301, true, 55), (100, 200, false, 0), (200, 200, false, 56), (90, 300, false, 2)];
    for (f, x, same_rel, want) in cases {
        st.persons[b].set_religion(if same_rel { same } else { 1 - same.min(1) });
        st.persons[b].set_favour(a, f);
        st.favour_decrease(a, b, x);
        assert_eq!(st.persons[b].favour(a), want, "favour {f} minus {x} (same religion {same_rel})");
    }
}
