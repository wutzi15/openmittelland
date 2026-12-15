use super::*;
use crate::Auto;
use crate::world::HumanSetup;

/// rules-36 §4.4, §6: changing a confirmed production order's workers keeps it confirmed (playtest 2026-11-18).
#[test]
fn rules36_edit_keeps_confirmed() {
    let mut st = State::new_game(3, 3, &[HumanSetup::test(3)]).unwrap();
    st.run(&mut Auto);
    let h = st.current as usize;
    let b = st.props_of(h, KIND_BRANCH).next().unwrap();
    let k = (0..4).find(|&k| st.props[b].order(k)[0] == 1).expect("a production order");
    if st.props[b].order(k)[7] != ST_CONFIRMED {
        st.apply(Command::ConfirmOrder { branch: b as u8, slot: k as u8, on: true }, &mut Auto);
    }
    assert_eq!(st.props[b].order(k)[7], ST_CONFIRMED);
    let mut o = st.props[b].order(k);
    o[4] = o[4].saturating_add(1);
    st.apply(Command::SetOrder { branch: b as u8, slot: k as u8, order: o }, &mut Auto);
    assert_eq!((st.props[b].order(k)[4], st.props[b].order(k)[7]), (o[4], ST_CONFIRMED));
}

/// rules-02 §7.13: a hint is given only when its condition holds.
/// rules-38 §8: 14 produced goods, 13 listed: 13 draws of 1 + rand(3), then the tail from the 14th produced
/// index to 14 shifted by one, the last onto the director pay byte.
#[test]
fn production_skill_overflow() {
    let mut st = State::new_game(3, 3, &[HumanSetup::test(3)]).unwrap();
    let h = st.humans().next().unwrap();
    let mut total = [5u32; GOODS];
    total[2] = 0; // goods 0..14 without 2: the 14th produced is index 14
    for g in 0..GOODS {
        st.persons[h].set_skill(g, 50);
    }
    st.persons[h].set_pay_directors(7);
    let mut probe = st.clone();
    let mut ev = vec![];
    st.production_skill(h, &total, false, &mut ev);
    assert_eq!(ev.iter().filter(|e| matches!(e, Event::SkillGain { .. })).count(), 13);
    assert_eq!(st.persons[h].skill(2), 50, "unproduced inside the list: no gain");
    assert_eq!(st.persons[h].skill(14), 50, "the 14th produced good is not listed");
    // 14 draws in all: 13 listed + one tail draw for index 14 (onto byte 0xEF)
    let draws: Vec<u32> = (0..14).map(|_| probe.r(3)).collect();
    assert_eq!(st.persons[h].pay_directors() as u32, 7 + draws[13]);
    assert_eq!(st.r(1000), probe.r(1000), "same number of draws");
}

#[test]
fn rules02_s7_13_tips() {
    let mut st = State::new_game(3, 3, &[HumanSetup::test(3)]).unwrap();
    let h = st.humans().next().unwrap();
    st.year = 1612;
    assert!(matches!(st.tip(h, 1), Some(Event::Tip { kind: 1, .. })), "no residence after 1610");
    st.year = 1605;
    assert!(st.tip(h, 1).is_none(), "too early");
    let b = st.props_of(h, KIND_BRANCH).next().unwrap();
    st.props[b].set_trans(0, 2);
    st.props[b].set_cond(0, 40);
    assert!(matches!(st.tip(h, 0), Some(Event::Tip { kind: 0, a: 0, .. })), "worn transporter");
    st.props[b].set_cond(0, 90);
    assert!(st.tip(h, 0).is_none());
    // good 0 has R = 50: 50 workers with 10 means are balanced but crowded; 60 with 60 are too few
    st.props[b].set_order(0, production_order(0, 50, 10, ST_CONFIRMED));
    assert!(matches!(st.tip(h, 4), Some(Event::Tip { kind: 4, a: 2, .. })));
    st.props[b].set_order(0, production_order(0, 60, 60, ST_CONFIRMED));
    assert!(matches!(st.tip(h, 4), Some(Event::Tip { kind: 4, a: 1, .. })));
    st.props[b].set_order(0, production_order(0, 10, 10, ST_CONFIRMED));
    assert!(st.tip(h, 4).is_none() || matches!(st.tip(h, 4), Some(Event::Tip { kind: 4, a: 0 | 1, .. })));
}

fn game(seed: u32) -> State {
    let mut st = State::new_game(seed, 3, &[HumanSetup::test(6), HumanSetup::test(3)]).unwrap();
    st.run(&mut Auto);
    st
}

/// rules-01 §3: humans play in slot order; the year advances after the last human.
#[test]
fn rules01_s3_turn_order_and_year() {
    let mut st = game(1);
    let (a, b) = (st.humans().next().unwrap(), st.humans().nth(1).unwrap());
    assert_eq!((st.current as usize, st.phase, st.year), (a, 4, 1600));
    st.apply(Command::EndTurn, &mut Auto);
    assert_eq!((st.current as usize, st.year), (b, 1600));
    st.apply(Command::EndTurn, &mut Auto);
    assert_eq!((st.current as usize, st.year), (a, 1601));
}

/// The whole loop is a pure function of the seed (no wall clock).
#[test]
fn deterministic_for_seed() {
    let play = |seed| {
        let mut st = game(seed);
        for _ in 0..20 {
            st.apply(Command::EndTurn, &mut Auto);
        }
        st.to_snapshot()
    };
    assert_eq!(play(5), play(5));
    assert_ne!(play(5), play(6));
}

/// rules-02 §3: the uncle's Bier order runs each year; goods arrive at the next turn start and
/// wages are billed at turn end.
#[test]
fn rules02_s3_uncle_order_produces() {
    let mut st = game(2);
    let h = st.current as usize;
    let b = st.branch_at(h, 6).unwrap();
    let cash = st.persons[h].cash();
    st.apply(Command::EndTurn, &mut Auto);
    assert!(st.persons[h].cash() < cash, "wages paid");
    st.apply(Command::EndTurn, &mut Auto);
    assert_eq!(st.current as usize, h);
    assert!(st.props[b].stock(2) > 0, "Bier produced");
}

/// rules-04b §3.6: a prison record with counter 1 costs the next turn.
#[test]
fn rules04b_s3_6_prison_skips_turn() {
    let mut st = game(3);
    let h = st.current as usize;
    // counter 2: the own turn-end countdown takes it to 1, as for a sentence given in the tail
    st.heap.alloc(20, h as u8, NONE, 2);
    let other = st.humans().nth(1).unwrap();
    st.apply(Command::EndTurn, &mut Auto);
    st.apply(Command::EndTurn, &mut Auto);
    assert_eq!(st.current as usize, other, "h skipped in 1601");
    st.apply(Command::EndTurn, &mut Auto);
    assert_eq!(st.current as usize, h, "h plays again in 1602");
}

/// rules-00 §4: a pending certificate flag (+0x06) raises +0x05 at the next turn start.
#[test]
fn rules00_s4_certificate_award() {
    let mut st = game(4);
    let h = st.current as usize;
    st.persons[h].set_certificate_due(1);
    st.turn_start(h);
    assert_eq!((st.persons[h].certificate(), st.persons[h].certificate_due()), (1, 0));
}

/// rules-55 §10: the certificate award follows the type-10/11 deliveries and precedes the offers; it also
/// runs in 1600.
#[test]
fn rules55_s10_certificate_after_deliveries() {
    let mut st = game(4);
    let h = st.current as usize;
    let b = st.props_of(h, KIND_BRANCH).next().unwrap();
    st.year = 1601;
    let i = st.heap.alloc(10, h as u8, b as u8, 0).unwrap();
    st.heap.recs[i][4] = 0;
    st.heap.recs[i][5] = 1;
    st.persons[h].set_certificate_due(1);
    let ev = st.turn_start(h);
    let at = |f: &dyn Fn(&Event) -> bool| ev.iter().position(f).unwrap();
    let (built, cert) = (at(&|e| matches!(e, Event::TransportersBuilt { .. })), at(&|e| matches!(e, Event::Certificate { .. })));
    assert!(built < cert && cert < at(&|e| matches!(e, Event::StorageOffer { .. })));
    st.year = 1600;
    st.persons[h].set_certificate_due(1);
    assert!(st.turn_start(h).iter().any(|e| matches!(e, Event::Certificate { .. })));
}

/// rules-55 §12: the refresh pass runs first, then every status-3 slot (transports too) is reserved, set to 2
/// and refreshed again, so an earlier unconfirmed slot sees the reserved goods; infeasible ones drop to 0.
#[test]
fn rules55_s12_executed_orders_repeat() {
    let mut st = State::new_world(3);
    let h = st.setup_human(&HumanSetup::test(2)).unwrap();
    let b = st.props_of(h, KIND_BRANCH).next().unwrap();
    let dest = (st.props[b].loc() + 1) % CITIES as u8;
    st.props[b].set_stock(0, 10);
    st.props[b].set_trans(0, 2);
    st.props[b].set_order(0, transport_order(2, 6, 0, 1, 0, dest, ST_POSSIBLE));
    st.props[b].set_order(1, transport_order(2, 8, 0, 1, 0, dest, ST_DONE));
    st.props[b].set_order(2, transport_order(2, 20, 0, 1, 0, dest, ST_DONE));
    st.props[b].set_order(3, [0; 8]);
    st.year = 1600;
    st.turn_start(h);
    let s = |st: &State, k| st.props[b].order(k)[7];
    assert_eq!((s(&st, 0), s(&st, 1), s(&st, 2)), (ST_IMPOSSIBLE, ST_CONFIRMED, ST_IMPOSSIBLE));
    assert_eq!((st.props[b].stock(0), st.props[b].trans(0)), (2, 1), "slot 1 reserved again");
}

/// A sale to a location that is no city is infeasible; a shipment record that names one anyway (old save) brings
/// its goods and transporters home instead of dropping them.
#[test]
fn sale_to_non_city() {
    let mut st = game(5);
    let h = st.current as usize;
    let b = st.props_of(h, KIND_BRANCH).next().unwrap();
    st.props[b].set_stock(0, 50);
    st.props[b].set_trans(0, 2);
    st.apply(Command::SetOrder { branch: b as u8, slot: 1, order: transport_order(2, 50, 0, 1, 0, 12, 0) }, &mut Auto);
    assert_eq!(st.props[b].order(1)[7], ST_IMPOSSIBLE);
    st.year = 1601;
    let i = st.heap.alloc(9, h as u8, b as u8, 0).unwrap();
    let r = &mut st.heap.recs[i];
    r[4] = 2;
    heap::w16(r, 5, 30);
    r[7] = 0;
    r[8] = 1;
    r[9] = 0;
    r[10] = 12;
    r[11] = 90;
    let ev = st.arrivals(h);
    assert!(ev.iter().any(|e| matches!(e, Event::Returned { .. })));
    assert_eq!((st.props[b].stock(0), st.props[b].trans(0)), (80, 3));
}

/// `validate`: branch actions on a castle, person targets out of range or unused, an unborn child's name slot are
/// refused without any state change (each used to panic or write somewhere else).
#[test]
fn invalid_commands_refused_unchanged() {
    let base = game(5);
    let h = base.current as usize;
    let c = (0..PROPS).find(|&p| base.props[p].kind() == KIND_CASTLE).unwrap() as u8;
    let unused = (0..PERSONS).find(|&p| !base.persons[p].used()).map_or(NOBODY, |p| p as u8);
    let mut cmds = vec![
        Command::BuyStorage { branch: c, k: 0 },
        Command::SellStorage { branch: c, m2: 1, stone: false },
        Command::BuildTransporters { branch: c, t: 0, n: 1 },
        Command::SellTransporters { branch: c, t: 0, n: 1 },
        Command::RepairTransporters { branch: c, t: 0, n: 1 },
        Command::SetBudget { branch: c, budget: 5 },
        Command::SetPay { which: 4, pct: 100 },
    ];
    for t in [200u8, unused] {
        cmds.extend([
            Command::Bribe { target: t, amount: 10 },
            Command::Blackmail { target: t },
            Command::Denounce { victim: 3, listener: t },
            Command::FileTrial { target: t },
            Command::Insult { target: t },
            Command::Spies { target: t, price: 300 },
            Command::Saboteur { target: t, price: 300 },
            Command::CancelSpies { target: t },
        ]);
    }
    for cmd in cmds {
        let mut st = base.clone();
        st.props[c as usize].set_owner(h as u8);
        let before = st.to_snapshot();
        let ev = st.apply(cmd.clone(), &mut Auto);
        assert_eq!(ev, vec![Event::Refused("not allowed")], "{cmd:?}");
        assert!(st.to_snapshot() == before, "{cmd:?} changed the state");
    }
    // a castle branch action on the player's own castle used to index city 14
    let mut st = base.clone();
    let b = st.props_of(h, KIND_BRANCH).next().unwrap() as u8;
    st.apply(Command::BuyStorage { branch: b, k: 0 }, &mut Auto);
    // the child scheduled but not born has no name slot yet: slot byte 0 would rename slot 0
    let mut st = base.clone();
    st.schedule_child(h);
    let slot = st.persons[h].name();
    let name = st.name_str(slot as usize);
    st.apply(Command::NameChild { slot, name: "Hacked".into() }, &mut Auto);
    assert_eq!(st.name_str(slot as usize), name);
}

/// rules-54: wages stay within 50..150 % in even steps.
#[test]
fn rules54_set_pay_clamped() {
    let mut st = game(5);
    let h = st.current as usize;
    st.apply(Command::SetPay { which: 0, pct: 255 }, &mut Auto);
    st.apply(Command::SetPay { which: 1, pct: 0 }, &mut Auto);
    st.apply(Command::SetPay { which: 2, pct: 101 }, &mut Auto);
    assert_eq!((st.persons[h].pay_directors(), st.persons[h].pay_workers(), st.persons[h].pay_mercs()), (150, 50, 100));
}

/// rules-01 §3.3 city growth 0.0 .. 4.9 %.
#[test]
fn rules01_s3_3_city_growth() {
    let mut st = State::new_world(8);
    let before: Vec<u32> = st.cities.iter().map(|c| c.population()).collect();
    st.city_growth();
    for c in 0..CITIES {
        let p = st.cities[c].population();
        assert!(p >= before[c] && p <= before[c] * 1049 / 1000);
    }
}

/// Long run: 60 years with two players without panics.
#[test]
fn sixty_years() {
    let mut st = game(11);
    while st.year < 1660 && st.humans().count() > 0 {
        st.apply(Command::EndTurn, &mut Auto);
    }
}

/// rules-05 §5: the ten year-end mistress events draw from the computer persons only (year-end parity run 1619,
/// docs/FIDELITY.md); a human never gets a lover from the lottery.
#[test]
fn rules05_s5_mistress_lottery_skips_humans() {
    for seed in 1..=30 {
        let mut st = State::new_game(seed, 3, &[HumanSetup::test(6)]).unwrap();
        st.run(&mut Auto);
        let h = st.humans().next().unwrap();
        for _ in 0..5 {
            st.apply(Command::EndTurn, &mut Auto);
            assert!(!st.heap.has(29, h as u8), "seed {seed}: the human got a mistress from the year-end lottery");
        }
    }
}

/// rules-75 §1.3: a siege tick's full scan ends the record pass after its owner: a later computer's record keeps its
/// counter.
#[test]
fn rules75_s1_3_siege_ends_record_pass() {
    for siege in [false, true] {
        let mut st = State::blank(7);
        st.person_init(5, 0, 0, 0);
        st.person_init(9, 0, 1, 0);
        if siege {
            st.heap.alloc(25, 5, NONE, 5);
        }
        let r = st.heap.alloc(7, 9, NONE, 5).unwrap();
        st.computer_record_pass(&mut Auto, &mut vec![]);
        assert_eq!(st.heap.recs[r][3], if siege { 5 } else { 4 });
    }
}

/// rules-75 §1.3: a trial's last judge lookup leaves a hit; the pass continues with the lookup's filter (place, church
/// 0, office 4, any controller), so a human seated there has his records aged, and the next computer does not.
#[test]
fn rules75_s1_3_trial_lookup_continues_pass() {
    let mut st = State::blank(7);
    for (i, c) in [(5, 0), (6, 0), (20, 0), (30, 1), (40, 0)] {
        st.person_init(i, 0, 0, c);
    }
    // the defendant at place 0: seats at 0, 1, 2; the last lookup is place 2
    for i in [20, 30] {
        st.persons[i].set_loc(2);
        st.persons[i].set_idx(4);
    }
    let t = st.heap.alloc(18, 5, NONE, 1).unwrap();
    st.heap.recs[t][4] = 6;
    let h = st.heap.alloc(7, 30, NONE, 5).unwrap();
    let c = st.heap.alloc(7, 40, NONE, 5).unwrap();
    st.computer_record_pass(&mut Auto, &mut vec![]);
    assert_eq!((st.heap.recs[h][3], st.heap.recs[c][3]), (4, 5));
}

/// rules-04b §3.6: the year-end record pass visits the computer persons in slot order (a person's records in
/// heap order), not the heap in heap order (year-end parity run 1619: the mistress ticks run keeper by keeper).
#[test]
fn rules04b_s3_6_record_pass_in_person_order() {
    let mut st = State::blank(7);
    st.person_init(5, 0, 0, 0);
    st.person_init(9, 0, 1, 0);
    // heap order: 9's record first
    st.heap.alloc(29, 9, NONE, 2);
    st.heap.alloc(29, 5, NONE, 2);
    let (f95, f59) = (st.persons[9].favour(5) as u32, st.persons[5].favour(9) as u32);
    // person 5 ticks first: standing, then x for every record in heap order (9's, then 5's own); then person 9
    let mut r = st.rng;
    r.n(60);
    let a = 10 + r.n(10);
    r.n(10);
    r.n(60);
    r.n(10);
    let b = 10 + r.n(10);
    st.computer_record_pass(&mut Auto, &mut vec![]);
    assert_eq!((st.persons[9].favour(5) as u32, st.persons[5].favour(9) as u32), (f95 + a, f59 + b));
}

/// rules-76 §2.2: the year-end record pass gives types 27 (tribute) and 28 (feast) only the default arm: ticked,
/// deleted at 0, no payment and no feast (no RNG).
#[test]
fn rules76_s2_2_year_end_tribute_feast_default() {
    let mut st = State::blank(7);
    st.person_init(5, 0, 0, 0);
    let t = st.heap.alloc(27, 5, NONE, 1).unwrap();
    st.heap.recs[t][5..9].copy_from_slice(&500u32.to_le_bytes());
    let f = st.heap.alloc(28, 5, NONE, 1).unwrap();
    let keep = st.heap.alloc(27, 5, NONE, 3).unwrap();
    let (cash, r) = (st.persons[5].cash(), st.rng);
    st.computer_record_pass(&mut Auto, &mut vec![]);
    assert!(!st.heap.live(t) && !st.heap.live(f));
    assert_eq!(st.heap.recs[keep][3], 2);
    assert_eq!(st.persons[5].cash(), cash);
    assert!(st.rng == r);
}


/// House rule `reactivate`: a confirmed (here executed) order that the turn-start refresh drops for want of goods
/// is confirmed again, goods reserved, once it is feasible; off, it stays merely possible (rules-36 §6).
#[test]
fn house_reactivate_confirms_lapsed_order() {
    for on in [false, true] {
        let mut st = State::new_world(3);
        st.house.reactivate = on;
        let h = st.setup_human(&HumanSetup::test(2)).unwrap();
        let b = st.props_of(h, KIND_BRANCH).next().unwrap();
        let dest = (st.props[b].loc() + 1) % CITIES as u8;
        st.props[b].set_stock(0, 10);
        st.props[b].set_trans(0, 2);
        st.props[b].set_order(0, transport_order(2, 20, 0, 1, 0, dest, ST_DONE));
        st.year = 1600;
        st.turn_start(h);
        assert_eq!(st.props[b].order(0)[7], ST_IMPOSSIBLE);
        st.props[b].set_stock(0, 30);
        st.turn_start(h);
        let want = if on { (ST_CONFIRMED, 10) } else { (ST_POSSIBLE, 30) };
        assert_eq!((st.props[b].order(0)[7], st.props[b].stock(0)), want, "rule {on}");
    }
}

/// House rule `reactivate`: a paused order (possible, never confirmed) that turns infeasible and feasible again
/// stays paused; so does a lapsed order the player edited.
#[test]
fn house_reactivate_keeps_paused_order() {
    let mut st = State::new_world(3);
    st.house.reactivate = true;
    let h = st.setup_human(&HumanSetup::test(2)).unwrap();
    st.current = h as u8;
    let b = st.props_of(h, KIND_BRANCH).next().unwrap();
    let dest = (st.props[b].loc() + 1) % CITIES as u8;
    st.props[b].set_stock(0, 10);
    st.props[b].set_trans(0, 2);
    st.props[b].set_order(0, transport_order(2, 20, 0, 1, 0, dest, ST_POSSIBLE));
    st.props[b].set_order(1, transport_order(2, 20, 0, 1, 0, dest, ST_DONE));
    st.year = 1600;
    st.turn_start(h);
    let s = |st: &State, k| st.props[b].order(k)[7];
    assert_eq!((s(&st, 0), s(&st, 1)), (ST_IMPOSSIBLE, ST_IMPOSSIBLE));
    st.phase = 1;
    st.apply(Command::SetOrder { branch: b as u8, slot: 1, order: transport_order(2, 21, 0, 1, 0, dest, 0) }, &mut Auto);
    st.props[b].set_stock(0, 50);
    st.turn_start(h);
    assert_eq!((s(&st, 0), s(&st, 1), st.props[b].stock(0)), (ST_POSSIBLE, ST_POSSIBLE, 50));
}

/// House rule `auto_repair`: at the turn end, damaged transporters (condition below 80) of a branch without a
/// director go to repair at the manual price; off, nothing is repaired. With little cash only what it pays goes.
#[test]
fn house_auto_repair_at_turn_end() {
    let setup = |on: bool| {
        let mut st = game(5);
        st.house.auto_repair = on;
        let h = st.current as usize;
        let b = st.props_of(h, KIND_BRANCH).next().unwrap();
        for k in 0..4 {
            st.props[b].set_order(k, [0; 8]);
        }
        st.props[b].set_trans(0, 5);
        st.props[b].set_cond(0, 50);
        st.props[b].set_trans(1, 2);
        st.props[b].set_cond(1, 90);
        (st, h, b)
    };
    for on in [false, true] {
        let (mut st, h, b) = setup(on);
        st.persons[h].set_cash_raw(1_000_000);
        st.settlement(h, &mut Auto);
        let want = if on { (0, 2) } else { (5, 2) };
        assert_eq!((st.props[b].trans(0), st.props[b].trans(1)), want, "rule {on}");
        assert_eq!(st.heap.all(11, h as u8, b as u8).len(), on as usize);
    }
    let (mut st, h, b) = setup(true);
    let one = st.repair_cost(b, 0, 1);
    assert!(one > 1);
    st.persons[h].set_cash_raw(3 * one + one / 2);
    st.auto_repair(h);
    assert_eq!((st.props[b].trans(0), st.persons[h].cash()), (2, one / 2 + 3 * one - st.repair_cost(b, 0, 3)));
}

/// House rule `auto_repair` leaves a branch with a director alone (his own repair step runs on his budget).
#[test]
fn house_auto_repair_skips_director() {
    let mut st = game(5);
    st.house.auto_repair = true;
    let h = st.current as usize;
    let b = st.props_of(h, KIND_BRANCH).next().unwrap();
    let d = (0..PERSONS).find(|&p| st.persons[p].used() && !st.persons[p].human()).unwrap();
    st.props[b].set_director(d as u8);
    st.props[b].set_trans(0, 5);
    st.props[b].set_cond(0, 50);
    st.persons[h].set_cash_raw(1_000_000);
    st.auto_repair(h);
    assert_eq!((st.props[b].trans(0), st.persons[h].cash()), (5, 1_000_000));
}
