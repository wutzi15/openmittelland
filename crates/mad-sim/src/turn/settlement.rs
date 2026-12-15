//! Turn-end settlement (phase 5, rules-02 §7) and the record countdown of the human's records.

use super::*;

impl State {
    /// `turn_end_settlement` (0x61A70), rules-02 §7 order.
    pub fn settlement(&mut self, h: usize, ch: &mut dyn Choices) -> Vec<Event> {
        let mut ev = vec![];
        let hb = h as u8;
        // rules-37 §2: directors, prices, title award
        self.run_directors(h, 1);
        // house rules: confirmed orders back first (they reserve their transporters), then the repairs
        if self.house.reactivate {
            self.reactivate_orders(h);
        }
        if self.house.auto_repair {
            self.auto_repair(h);
        }
        self.prices_update();
        ev.extend(self.title_award(h));
        // rules-07 §3a: troop pay and training come first, the cost joins the bill below
        let [troops, robbers] = self.troop_pay(h);
        // 2 orders
        let (mut wages, mut means, mut transport, mut toll) = (0i32, 0i32, 0i32, 0i32);
        for b in self.props_of(h, KIND_BRANCH).collect::<Vec<_>>() {
            let c = self.props[b].loc() as usize;
            let before = (wages, means, transport);
            for k in 0..4 {
                let mut o = self.props[b].order(k);
                if o[7] != ST_CONFIRMED {
                    continue;
                }
                if o[0] == ORDER_PRODUCE {
                    let (g, w, m) = (o[3] as usize, o[4], o[5]);
                    if let Some(i) = self.heap.alloc(8, hb, b as u8, 1) {
                        self.heap.recs[i][4..7].copy_from_slice(&[g as u8, w, m]);
                        wages += self.wage_cost(h, c, g, w as i32);
                        means += m as i32 * MEANS_COST[g] + self.ri(20);
                        o[7] = ST_DONE;
                    }
                } else if (2..=7).contains(&o[0]) {
                    let (mut kind, mut qty, mut g, cnt, t, dest) = (o[0], u16::from_le_bytes([o[1], o[2]]), o[3] as usize, o[4], o[5] as usize, o[6]);
                    if kind >= 6 {
                        // loot run: the good with the largest stock*V at the castle/camp; cap uses TC (quirk)
                        let Some(src) = (0..PROPS).find(|&i| {
                            let p = &self.props[i];
                            (p.kind() == KIND_CASTLE || p.kind() == KIND_CAMP) && p.owner() == hb && p.loc() == dest
                        }) else { continue };
                        g = (0..GOODS).max_by_key(|&g| (self.props[src].stock(g) as i32 * value(g), -(g as i32))).unwrap();
                        qty = (self.props[src].stock(g) as i32).min(TRIP_COST[t] * cnt as i32) as u16;
                        let s = self.props[src].stock(g) - qty;
                        self.props[src].set_stock(g, s);
                        transport += ((if kind == 7 { 3 } else { 2 }) * (TRIP_COST[t] * cnt as i32 + self.ri(10))) / 2;
                        // delivered to the branch city (below)
                        kind -= 2;
                    } else {
                        transport += TRIP_COST[t] * cnt as i32 + self.ri(10);
                        if kind & 1 == 1 {
                            transport += (TRIP_COST[t] * cnt as i32 + self.ri(10)) / 2;
                        }
                    }
                    let dest = if o[0] >= 6 { c as u8 } else { dest };
                    if o[0] < 6 && dest != 0 && !matches!(t, BALLON | TAUCHBOOT | FLUGMASCHINE) && (dest as usize) < CITIES {
                        let county = COUNTY[dest as usize] as usize;
                        let k = county - 10;
                        let tl = self.castles[k].toll_rate as i32 * qty as i32 * value(g) / 100;
                        toll += tl;
                        let share = self.globals.b(ga::TOLL_SHARE + k) as i32;
                        self.castles[k].acc = self.castles[k].acc.wrapping_add(((100 - share) * tl / 100) as u32);
                        if let Some(kz) = self.holder(county, 6) {
                            self.add_cash(kz, share * tl / 100);
                        }
                    }
                    if let Some(i) = self.heap.alloc(9, hb, b as u8, 1) {
                        let r = &mut self.heap.recs[i];
                        r[4] = kind;
                        heap::w16(r, 5, qty);
                        r[7] = g as u8;
                        r[8] = cnt;
                        r[9] = t as u8;
                        r[10] = dest;
                        r[11] = self.props[b].cond(t);
                    }
                    // rules-37 §2 #5: loot runs (6, 7) drop to 1, everything else waits as executed (3)
                    o[7] = if o[0] >= 6 { ST_POSSIBLE } else { ST_DONE };
                }
                self.props[b].set_order(k, o);
            }
            if (wages, means, transport) != before {
                ev.push(Event::BranchCosts { branch: b as u8, wages: wages - before.0, means: means - before.1, transport: transport - before.2 });
            }
        }
        self.troop_execute(h);
        // 3
        self.settlement_pre(h, ch, &mut ev);
        // 4 directors
        let mut directors = 0i32;
        for b in self.props_of(h, KIND_BRANCH).collect::<Vec<_>>() {
            let d = self.props[b].director();
            if d != NONE {
                let pct = self.director_fee_pct(d as usize) as i64;
                let fee = (pct * self.props[b].budget() as i64 / 100) * self.persons[h].pay_directors() as i64 / 100;
                directors += fee as i32;
            }
        }
        // 5 tax and tithe
        let exempt = has(self, h, 57);
        let (tax, tithe) = self.tax_tithe(h);
        // 6 mercenary and robber pay: computed at the start (`troop_pay`)
        // 7 spies and saboteurs
        let mut spies = 0i32;
        for i in self.heap.all(6, hb, ANY) {
            if self.heap.recs[i][9] != 0 {
                spies += heap::r32(&self.heap.recs[i], 5) as i32;
            }
        }
        let mut saboteurs = 0i32;
        for i in self.heap.all(7, hb, ANY) {
            saboteurs += heap::r32(&self.heap.recs[i], 5) as i32;
        }
        // 8 interest
        let mut interest = 0i32;
        if !exempt {
            for i in self.heap.all(56, hb, ANY) {
                let r = &self.heap.recs[i];
                interest += (heap::r32(r, 5) as i64 * r[9] as i64 / 100) as i32;
            }
        }
        // 9 insurance
        let nw = self.net_worth(h);
        let insurance = (self.persons[h].insurance() & 0x0F).count_ones() as i32 * nw / 100;
        // 10 the bill
        let bill = wages + troops + robbers + means + transport + toll + directors + tax + tithe + spies + saboteurs + interest + insurance;
        self.pay(h, bill);
        ev.push(Event::Bill { wages, troops, robbers, means, transport, toll, directors, tax, tithe, spies, saboteurs, interest, insurance, cash: self.persons[h].cash() });
        let maxb = self.globals.b(ga::MAX_BRANCHES) as i32;
        let nb = self.branches(h) as i32;
        if nb > maxb {
            let x = ((nb - maxb) as i64 * 7 * self.net_worth(h) as i64 / 100) as i32;
            self.pay(h, x);
            let emperor = self.heap.find(1, NOBODY, ANY).map_or(0, |i| self.heap.recs[i][4]);
            ev.push(Event::BranchSurcharge { emperor, percent: ((nb - maxb) * 7).min(255) as u8, amount: x });
        }
        // 11 office income
        if self.persons[h].has_office() {
            let x = self.office_income(h);
            if x > 0 {
                self.add_cash(h, x);
                ev.push(Event::OfficeIncome { amount: x });
            }
        }
        // 12 castle toll income
        let inf = self.globals.d(ga::INFLATION) as u64;
        let f1 = self.globals.d(ga::AVG_SHIPMENT) as u64;
        for pi in self.props_of(h, KIND_CASTLE).collect::<Vec<_>>() {
            let k = self.props[pi].loc() as usize - 14;
            let add = ((self.castles[k].toll_rate as u64 * 7 * f1 * inf) / 400000) as u32;
            let acc = self.castles[k].acc.wrapping_add(add);
            let mut vogt = 0;
            let mut vogt_by = 0xFF;
            if let Some(v) = self.holder(10 + k, 7)
                && v != h {
                    vogt = (acc as i64 * 30 / 100) as i32;
                    vogt_by = v as u8;
                    self.add_cash(v, vogt);
                }
            let share = self.globals.b(ga::TOLL_SHARE + k) as i64;
            // [L] the Kanzler share is subtracted again but paid to nobody (rules-02 §7.12)
            let mine = (acc as i64 - acc as i64 * share / 100 - vogt as i64) as i32;
            self.add_cash(h, mine);
            self.castles[k].acc = 0;
            ev.push(Event::CastleIncome { castle: k as u8, amount: mine, gross: acc as i32, share: (acc as i64 * share / 100) as i32, vogt, vogt_by });
        }
        // 13 tips
        if self.opt(OPT_TIPS) {
            let k = self.r(5) as u8;
            ev.extend(self.tip(h, k));
        }
        // 14 fate events (rules-06 §1; rules-02 §7.14 calls this step "sub-plots")
        if self.opt(OPT_FATE) {
            self.fate(h, &mut ev);
            if self.r(100) < 50 {
                self.fate(h, &mut ev);
            }
        }
        // 15 blackmail expiry
        for a in 0..PERSONS {
            if self.persons[a].used() && self.persons[a].favour(h) > 100 && self.r(100) < 33 {
                let v = self.r(30) as u8;
                self.persons[a].set_favour(h, v);
                ev.push(Event::BlackmailEnded { by: a as u8 });
                if self.r(100) < 50 {
                    self.retaliate(a, h, 3);
                }
            }
        }
        // 16 record countdown; rules-21 §4.1: the Informant film is drawn once per turn end (30 %), before the pass
        self.informant_gate = self.r(100) >= 70;
        self.record_pass(hb, ch, &mut ev);
        // phase-6 tail (rules-PROGRESS-b note, rules-04b §2.3)
        if self.opt(OPT_ADVENTURE) {
            let r = self.r(6) as u16;
            if self.year > 1605 + r {
                let k = self.r(100);
                if k < 17 {
                    self.subplot_start(h, k, ch, &mut ev);
                }
            }
        }
        if self.r(100) < 25
            && let Some(r) = self.rival_of(h) {
                self.retaliate(r, h, 3);
            }
        for i in self.heap.all(22, hb, ANY) {
            self.duel(i, &mut ev);
        }
        let w = laws::offences(self, h);
        laws::add_evidence(self, h, w);
        for i in self.heap.all(18, hb, ANY) {
            self.trial(i, ch, &mut ev);
        }
        if self.debt_check(h, ch, &mut ev) {
            return ev; // the court returns directly: no death check this turn [C, quirk]
        }
        // 0x654A9: bankruptcy, mission, life
        if self.branches(h) == 0 {
            let name = self.name_str(self.persons[h].name() as usize);
            ev.push(Event::Bankrupt { person: hb, name });
            crate::family::purge(self, h, 1);
            crate::family::person_clear(self, h);
            return ev;
        }
        if self.heap.has(0, hb) {
            ev.extend(crate::missions::check(self, h, ch));
        }
        self.life_and_death(h, &mut ev);
        ev
    }

    /// rules-09 §5 director fee percent (0x458F0): sum of the director's skills over the goods he
    /// may trade / (9 * count); goods 0 .. 5*certificate + 4.
    pub fn director_fee_pct(&self, d: usize) -> i32 {
        let n = (5 * self.persons[d].certificate() as usize + 5).min(GOODS);
        let s: i32 = (0..n).map(|g| self.persons[d].skill(g) as i32).sum();
        s / (9 * n as i32)
    }

    /// Turn-end countdown of all records owned by `owner` (rules-02 §7.16) with type handlers.
    fn record_pass(&mut self, owner: u8, ch: &mut dyn Choices, ev: &mut Vec<Event>) {
        let mut i = 0;
        while i < self.heap.recs.len() {
            if !self.heap.live(i) || self.heap.recs[i][1] != owner {
                i += 1;
                continue;
            }
            let r = &mut self.heap.recs[i];
            r[3] = r[3].wrapping_sub(1);
            let (t, c) = (r[0], r[3]);
            // dispatch per rules-37 §2.1 (jump table 0x63680)
            match t {
                6 => self.spy_tick(i, ev),
                // shipments in transit meet their mishaps at their heap position, kept for the turn start
                9 => {
                    let e = self.shipment_mishaps(i);
                    ev.extend(e);
                }
                // resolved at a later turn start or by a buyer; never deleted here
                8 | 10 | 11 | 13 | 14 => {}
                15 => self.recruit_tick(i),
                19 => {
                    if c == 0 {
                        self.heap.delete(i);
                    } else {
                        let x = heap::r32(&self.heap.recs[i], 4) as i32;
                        self.pay(owner as usize, x);
                        ev.push(Event::Fine { person: owner, amount: x });
                    }
                }
                28 => {
                    if c == 0 {
                        self.hold_feast(i, ev);
                    }
                }
                29 => self.mistress_tick(i, ev),
                30 => self.courtship_tick(i, ch, ev),
                31 => self.child_tick(i, ev),
                // trials and duels are held in the phase-6 tail, which deletes them
                18 | 22 => {}
                25 => self.siege_tick(i, ch, ev),
                26 => self.relief_tick(i, ev),
                27 => self.tribute_tick(i, ev),
                32..=49 => self.subplot_tick(i, ch, ev),
                // troop orders live until the next turn start (rules-07 §4)
                51 | 53 | 54 => {}
                52 => self.troop_transfer(i),
                55 => self.prisoners(i, ev),
                56 => {
                    if c == 0 {
                        self.loan_expiry(i, ev);
                    }
                }
                // default (0..5, 7, 12, 16, 17, 20, 21, 23, 35, 50, ≥ 57): deleted at 0
                _ => {
                    if c == 0 {
                        self.heap.delete(i);
                    }
                }
            }
            i += 1;
        }
    }

    /// Yearly office income of `h` (0x5E500), also shown by the privilege entry "Einkommen" (rules-38 §1.2).
    pub fn office_income(&self, h: usize) -> i32 {
        let p = &self.persons[h];
        if !p.has_office() {
            return 0;
        }
        let o = laws::global_office(p);
        let l = if p.loc() < 10 { 2 * self.cities[p.loc() as usize].income_level() as i64 + 300 } else { 400 };
        (crate::career::SALARY[o] as i64 * self.year as i64 * l / 300000) as i32
    }

    /// rules-38 §7 type-55 handler: half the prisoners join the home castle or camp with training 30..59.
    fn prisoners(&mut self, i: usize, ev: &mut Vec<Event>) {
        let r = self.heap.recs[i].clone();
        self.heap.delete(i);
        let (n, prop) = (r[4] as u32, r[2] as usize);
        if n == 0 || prop >= PROPS {
            return;
        }
        let t = self.r(30) as u8;
        let joined = self.add_troops(prop, n / 2, 30 + t);
        ev.push(Event::Prisoners { person: r[1], prop: prop as u8, taken: n.min(255) as u8, joined: joined as i16 });
    }

    /// rules-07 §2.2 type-15 handler.
    fn recruit_tick(&mut self, i: usize) {
        let r = self.heap.recs[i].clone();
        let (o, prop) = (r[1] as usize, r[2] as usize);
        let m = heap::r16(&r, 4) as u32;
        let m = if has(self, o, 36) { m * 4 / 3 } else if has(self, o, 65) { m * 2 } else { m };
        let men = m / (150 + self.r(200));
        if men > 0 {
            self.add_troops(prop, men, 30);
        }
        self.heap.delete(i);
    }

    /// §7.13: the one hint checked this turn; `None` when its condition does not hold.
    pub(super) fn tip(&self, h: usize, kind: u8) -> Option<Event> {
        let branches: Vec<usize> = self.props_of(h, KIND_BRANCH).collect();
        let tip = |a, b, loc| Some(Event::Tip { kind, a, b, loc });
        match kind {
            0 => branches.iter().find_map(|&p| (0..TRANSPORTERS).find(|&t| self.props[p].trans(t) > 0 && self.props[p].cond(t) <= 50).map(|t| (t as u8, self.props[p].loc()))).and_then(|(t, l)| tip(t, 0, l)),
            1 => (self.year >= 1610 && !branches.iter().any(|&p| self.props[p].has_residence())).then_some(Event::Tip { kind, a: 0, b: 0, loc: 0 }),
            2 => (self.persons[h].cash() > self.net_worth(h) / 2).then_some(Event::Tip { kind, a: 0, b: 0, loc: 0 }),
            3 => (self.persons[h].life() < 15 && self.persons[h].spouse() == NONE && !self.heap.has(31, h as u8)).then_some(Event::Tip { kind, a: 0, b: 0, loc: 0 }),
            _ => branches.iter().find_map(|&p| {
                (0..4).find_map(|k| {
                    let o = self.props[p].order(k);
                    if o[0] != ORDER_PRODUCE {
                        return None;
                    }
                    let (g, w, m) = (o[3] as usize % GOODS, o[4] as i32, o[5] as i32);
                    let r = MEANS_DIV[g];
                    let a = if r * 14 * m < 100 * w { 0 } else if 140 * w < r * 10 * m { 1 } else if w > 49 { 2 } else { return None };
                    Some((a, g as u8, self.props[p].loc()))
                })
            }).and_then(|(a, g, l)| tip(a, g, l)),
        }
    }
}
