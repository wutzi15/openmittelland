//! Year end (rules-01 §3.2): `year_end_world` and the computer persons' record pass.

use super::*;

impl State {
    /// `year_end_world` (0x66220), the documented parts in documented order.
    /// Year-end record pass (rules-04b §3.6): over the computer persons in slot order (`person_find_first(…,
    /// controller 0)`), each person's live records in heap order. Year-end parity run 1619 (docs/FIDELITY.md): the
    /// original's mistress ticks run keeper by keeper in slot order, not in heap order.
    /// rules-75 §1.2: the outer loop's `person_next` uses the iterator the handlers share, so a handler that finished a
    /// scan ends the pass after the current owner, and one that left a hit continues with its own filter.
    pub fn computer_record_pass(&mut self, ch: &mut dyn Choices, ev: &mut Vec<Event>) {
        let mut next = self.person_first(PFilter { human: Some(false), ..PFilter::default() });
        while let Some(o) = next {
            let mut i = 0;
            while i < self.heap.recs.len() {
                if self.heap.live(i) && self.heap.recs[i][1] as usize == o && self.persons[o].used() {
                    let r = &mut self.heap.recs[i];
                    r[3] = r[3].wrapping_sub(1);
                    match r[0] {
                        29 => self.mistress_tick(i, ev),
                        18 => self.trial(i, ch, ev),
                        50 => self.revenge_tick(i, ch, ev),
                        // rules-07 §3b: computer troop records 51..54 have no handler; they are deleted when the
                        // counter reaches 0 and their troops never return (they were never taken)
                        25 => self.siege_tick(i, ch, ev),
                        26 => self.relief_tick(i, ev),
                        27 => self.tribute_tick(i, ev),
                        22 => self.duel(i, ev),
                        28 => {
                            if self.heap.recs[i][3] == 0 {
                                self.hold_feast(i, ev);
                            }
                        }
                        _ => {
                            if self.heap.recs[i][3] == 0 {
                                self.heap.delete(i);
                            }
                        }
                    }
                }
                i += 1;
            }
            next = self.person_next();
        }
    }

    pub fn year_end(&mut self, ch: &mut dyn Choices) -> Vec<Event> {
        let mut ev = vec![Event::YearEnd { year: self.year }];
        ev.extend(self.year_end_offices(ch));
        if self.r(100) < 12 {
            self.disaster(&mut ev);
        }
        // rules-37 §3: disaster, settlement_pre for every computer person, auction settlement, window,
        // herald, sabotage, castle step, world fate, world records, contest start, auction announcement
        for p in (0..PERSONS).filter(|&p| self.persons[p].used() && !self.persons[p].human()).collect::<Vec<_>>() {
            self.settlement_pre(p, ch, &mut ev);
        }
        self.auction_settle(ch, &mut ev);
        // rules-12: at the start of the Ereignisse window, one year before the auction
        if self.heap.find(3, NOBODY, ANY).is_some_and(|i| self.heap.recs[i][3] == 1) {
            let song = [7, 0x0E][self.r(2) as usize];
            ev.push(Event::Herald { song });
        }
        self.sabotage(&mut ev);
        self.computer_castles(ch, &mut ev);
        if self.opt(OPT_FATE) && self.r(100) < 15 {
            self.world_fate(&mut ev);
        }
        // world record loop (owner 0xC0): disaster aftermath, contest resolution, auction counter;
        // then the contest announcement (rules-06 §1).
        self.disaster_aftermath();
        self.contest_resolve(&mut ev);
        if let Some(i) = self.heap.find(3, NOBODY, ANY) {
            self.heap.recs[i][3] = self.heap.recs[i][3].saturating_sub(1);
        }
        self.contest_start(ch, &mut ev);
        self.auction_announce(&mut ev);
        // rules-09 §2.1 / rules-05 §5: ten mistress events for computer persons drawn with
        // `person_pick_random(any, computer)` (year-end parity run 1619: the original's picks index the 160 computers,
        // not the 161 used persons, docs/FIDELITY.md).
        for _ in 0..10 {
            if let Some(p) = self.pick_computer(None) {
                self.take_mistress(p, &mut ev);
            }
        }
        self.npc_turns(&mut ev);
        // divine event (rules-06 §3.1 trigger a)
        let prayers = self.globals.b(ga::MIRACLE_CHANCE) as u32;
        if self.r(50) < prayers && self.holder(13, 10).is_some_and(|e| !self.persons[e].human()) {
            self.globals.set_b(ga::MIRACLE_CHANCE, 0);
            self.divine(&mut ev);
        }
        self.computer_record_pass(ch, &mut ev);
        // privilege office income for humans, then treasury reset (rules-04b §4.2)
        for h in self.humans().collect::<Vec<_>>() {
            // turnover, tithe, indulgences: each positive part its own line and credit (rules-40 §27)
            for (kind, x) in self.privilege_income(h).into_iter().enumerate() {
                if x > 0 {
                    self.add_cash(h, x as i32);
                    ev.push(Event::PrivilegeIncome { person: h as u8, kind: kind as u8, amount: x as i32 });
                }
            }
        }
        // "Im nächsten Jahr werden neu gewählt" (rules-44 §3): every year end, offices or seat groups a human could
        // be promoted to; places 13..0, offices high to low, grouped seats under their base index
        let mut next = vec![];
        for l in (0..14usize).rev() {
            let mut i = 9 + 3 * (l >= 10) as i32 - 2 * (l == 13) as i32;
            while i >= 0 {
                if self.humans().any(|h| self.eligibility(h, l, i as usize) == 2) {
                    while i == 1 || i == 2 || (l < 10 && i == 8) {
                        i -= 1;
                    }
                    next.push((l as u8, i as u8));
                }
                i -= 1;
            }
        }
        if !next.is_empty() {
            ev.push(Event::NextElections(next));
        }
        let mut a = 0u32;
        for c in 0..CITIES {
            let pop = self.cities[c].population();
            self.globals.set_d(ga::TAX_TREASURY + 4 * c, pop);
            self.globals.set_d(ga::TITHE_TREASURY + 4 * c, pop);
            // the indulgence pool sums the halves per city (1619 parity run 2026-11-22: sum/2 was 2 too high)
            a = a.wrapping_add(pop / 2);
        }
        self.globals.set_d(ga::INDULGENCES, a);
        // emperor record (rules-06 §7)
        if let Some(i) = self.heap.find(1, NOBODY, ANY) {
            let r = &mut self.heap.recs[i];
            r[3] = 1;
            if matches!(self.year, 1612 | 1619 | 1637 | 1657) {
                r[4] += 1;
            }
        }
        self.rivals_produce();
        // evidence pass, last step (rules-04b §2.3)
        for i in self.heap.all(6, ANY, ANY) {
            let t = self.heap.recs[i][4] as usize;
            self.globals.set_d(ga::TURN_FLAGS, 0);
            if self.persons[t].used() {
                let w = laws::offences(self, t);
                laws::add_evidence(self, t, w);
            }
        }
        ev
    }

    /// rules-04b §4.2 year-end privilege income of a human.
    fn privilege_income(&self, h: usize) -> [i64; 3] {
        let p = &self.persons[h];
        let loc = p.loc() as usize;
        let t = |c: usize| self.globals.d(ga::TAX_TREASURY + 4 * c) as i64;
        let k = |c: usize| self.globals.d(ga::TITHE_TREASURY + 4 * c) as i64;
        let county = |f: &dyn Fn(usize) -> i64, pct: i64| -> i64 {
            (0..CITIES).filter(|&c| COUNTY[c] as usize == loc).map(|c| f(c) * pct / 100).sum()
        };
        let all = |f: &dyn Fn(usize) -> i64, pct: i64| -> i64 { (0..CITIES).map(|c| f(c) * pct / 100).sum() };
        let city = |f: &dyn Fn(usize) -> i64| if loc < CITIES { f(loc) / 10 } else { 0 };
        let hs = |c| has(self, h, c);
        let turnover = if hs(21) {
            city(&t)
        } else if hs(39) {
            county(&t, 15)
        } else if hs(41) {
            county(&t, 20)
        } else if hs(30) {
            county(&t, 10)
        } else if hs(68) {
            all(&t, 20)
        } else if hs(70) {
            all(&t, 40)
        } else {
            0
        };
        let tithe = if hs(24) {
            city(&k)
        } else if hs(45) {
            county(&k, 10)
        } else if hs(52) {
            county(&k, 20)
        } else if hs(83) {
            all(&k, 20)
        } else {
            0
        };
        let a = self.globals.d(ga::INDULGENCES) as i64;
        let ind = if hs(49) { a / 30 } else if hs(75) { a / 5 } else { 0 };
        [turnover, tithe, ind]
    }
}
