//! Fate events of a human at the turn end (rules-06 §4).

use super::*;

impl State {
    // ---- §4 fate events ----

    fn director_branch(&mut self, h: usize) -> Option<(usize, usize)> {
        // the drawn branch, if it has a director; no re-draw (rules-40 §15)
        let b = self.pick_property(KIND_BRANCH, h)?;
        let d = self.props[b].director();
        (d != NONE).then_some((b, d as usize))
    }

    fn first_branch(&self, h: usize, f: impl Fn(&Property) -> bool) -> Option<usize> {
        self.props_of(h, KIND_BRANCH).find(|&b| f(&self.props[b]))
    }

    fn cut_goods(&mut self, b: usize, lo: u32, span: u32) {
        for g in 0..GOODS {
            let x = lo + self.r(span);
            let s = self.props[b].stock(g) as u32;
            self.props[b].set_stock(g, (s - s * x / 100) as u16);
        }
    }

    fn located_computers(&self, loc: usize, clergy: Option<bool>) -> Vec<usize> {
        self.computers().filter(|&p| self.persons[p].loc() as usize == loc && clergy.is_none_or(|c| self.persons[p].church() == c)).collect()
    }

    fn first_shipment(&self, h: usize, f: impl Fn(&[u8]) -> bool) -> Option<usize> {
        self.heap.all(9, h as u8, ANY).into_iter().find(|&i| f(&self.heap.recs[i]))
    }

    fn total(p: &Property) -> u32 {
        (0..4).map(|k| p.troops(k) as u32).sum()
    }

    fn recruit(&mut self, p: usize) {
        let mut z = 1 + self.r(6);
        let t = Self::total(&self.props[p]);
        let cap = self.props[p].b4() as u32;
        if t + z > cap {
            z = cap.saturating_sub(t);
        }
        if z > 0 {
            let mut y = self.r(4) as usize;
            for _ in 0..z {
                let pr = &mut self.props[p];
                let c = pr.troops(y) as u32;
                pr.set_training(y, ((c * pr.training(y) as u32 + 30) / (c + 1)) as u8);
                pr.set_troops(y, (c + 1) as u8);
                y = (y + 1) % 4;
            }
        }
    }

    fn transfer(&mut self, from: usize, to: usize) {
        let mut z = (1 + self.r(6)).min(Self::total(&self.props[from]));
        let (tq, cap) = (Self::total(&self.props[to]), self.props[to].b4() as u32);
        if tq + z > cap {
            z = cap.saturating_sub(tq);
        }
        if z > 0 {
            let mut y = self.r(4) as usize;
            for _ in 0..z {
                while self.props[from].troops(y) == 0 {
                    y = (y + 1) % 4;
                }
                let a = self.props[from].troops(y) - 1;
                self.props[from].set_troops(y, a);
                let b = self.props[to].troops(y) + 1;
                self.props[to].set_troops(y, b);
            }
        }
    }

    fn defect(&mut self, h: usize, kind: u8, out: bool) -> bool {
        let Some(p) = self.pick_property(kind, h) else { return false };
        let humans: Vec<usize> = self.humans().collect();
        for _ in 0..20 {
            let x = humans[self.r(humans.len() as u32) as usize];
            if x == h {
                continue;
            }
            if let Some(q) = self.pick_property(kind, x) {
                self.last_person = x as u8;
                self.last_pick = self.props[if out { p } else { q }].loc();
                if out { self.transfer(p, q) } else { self.transfer(q, p) }
                return true;
            }
        }
        false
    }

    fn troop_event(&mut self, h: usize, kind: u8, e: u32) -> bool {
        let Some(p) = self.pick_property(kind, h) else { return false };
        match e {
            0 => {
                for k in 0..4 {
                    let v = (self.props[p].troops(k) as i32 - self.ri(3)).max(0);
                    self.props[p].set_troops(k, v as u8);
                }
            }
            1 => {
                for k in 0..4 {
                    let v = (self.props[p].training(k) as i32 - self.ri(5)).max(0);
                    self.props[p].set_training(k, v as u8);
                }
            }
            2 => {
                self.last_aux = [self.r(18) as u8, self.r(10) as u8];
                for k in 0..4 {
                    let v = (self.props[p].training(k) as u32 + self.r(5)).min(100);
                    self.props[p].set_training(k, v as u8);
                }
            }
            3 => {
                let x = Self::total(&self.props[p]) as i32 * (10 + self.ri(10));
                self.pay(h, x);
            }
            _ => self.cut_goods(p, 10, 30),
        }
        true
    }

    /// One fate event for human h (0x226F0). Returns false when nothing happened.
    pub fn fate(&mut self, h: usize, ev: &mut Vec<Event>) {
        let mut k = self.r(100) as u8;
        if k == self.last_fate {
            k = 100;
        }
        self.last_fate = k;
        let hb = h as u8;
        let cash0 = self.persons[h].cash();
        self.last_pick = 0xFF;
        self.last_aux = [0xFF; 2];
        self.last_person = 0xFF;
        self.last_amount = -1;
        // residence word of the branch the text names, before the effect changes it
        let res0 = match k {
            29 | 53 => self.first_branch(h, |p| p.has_residence()),
            78 => self.first_branch(h, |p| p.has_residence() && p.b3() & 0x60 != 0),
            _ => None,
        }
        .map(|b| (self.props[b].residence(), self.props[b].loc(), self.props[b].b3() & 0x40 == 0));
        // the shipment a transport kind names (same selection as its arm), before the effect
        let ship0 = match k {
            56 | 61 | 67 | 68 => self.first_shipment(h, |_| true),
            62 => self.first_shipment(h, |r| r[9] as usize == BALLON),
            63 | 64 => self.first_shipment(h, |r| r[9] % 3 != 1 && r[8] >= 2),
            66 => self.first_shipment(h, |r| r[4] == 3 || r[4] == 5),
            _ => None,
        }
        .map(|i| (i, self.heap.recs[i][7], self.heap.recs[i][8], self.heap.recs[i][9], self.heap.recs[i][10]));
        let happened = match self.fate_kinds_a(h, k).or_else(|| self.fate_kinds_b(h, k)) {
            Some(x) => x,
            None => self.fate_kinds_c(h, k),
        };
        if happened {
            let amount = (self.persons[h].cash() - cash0).abs();
            let (mut aux, mut city, mut with) = (self.last_aux, self.last_pick, self.last_person);
            if let Some((word, loc, fire)) = res0 {
                // residence kinds: aux = the residence word (little endian), with = 1 for the fire variant of kind 78
                aux = word.to_le_bytes();
                city = loc;
                with = fire as u8;
            }
            let mut amount = if self.last_amount >= 0 { self.last_amount } else { amount };
            if let Some((i, good, count, typ, dest)) = ship0 {
                // transport kinds: with = good, aux = (count, type), city = old destination, amount = new destination
                (with, aux, city) = (good, [count, typ], dest);
                amount = if k == 64 { self.last_person as i32 } else { self.heap.recs[i][10] as i32 };
            }
            ev.push(Event::Fate { person: hb, kind: k, amount, city, aux, with });
        }
    }

    /// The effect of fate kind `k` (first part of the kinds): whether it happened, `None` for a kind of the other parts.
    fn fate_kinds_a(&mut self, h: usize, k: u8) -> Option<bool> {
        let loc = self.persons[h].loc() as usize;
        Some(match k {
            0 | 2 | 7 | 10 | 22 | 26 => {
                let gate = self.year_gate();
                let ok = gate
                    && match k {
                        0 => self.pick_property(KIND_BRANCH, h).is_some(),
                        7 => self.persons[h].religion() != 2,
                        _ => true,
                    };
                if ok {
                    let kk = [(0, 25), (2, 30), (7, 30), (10, 20), (22, 15), (26, 15)].iter().find(|x| x.0 == k).unwrap().1;
                    let s = self.standing(h, kk);
                    self.pay(h, s);
                }
                ok
            }
            1 | 3 | 8 => {
                let ok = match k {
                    1 => self.pick_property(KIND_BRANCH, h).is_some(),
                    8 => self.persons[h].religion() != 2,
                    _ => true,
                };
                if ok {
                    let s = self.standing(h, if k == 1 { 25 } else { 30 });
                    self.add_cash(h, s);
                }
                ok
            }
            4 | 24 | 51 => match self.pick_computer(Some(loc as u8)) {
                Some(x) => {
                    let v = match k {
                        4 => 2 + self.ri(5),
                        24 => {
                            self.r(10);
                            1 + self.ri(10)
                        }
                        _ => 3 + self.ri(10),
                    };
                    self.favour_increase(h, x, v);
                    true
                }
                None => false,
            },
            5 => match self.pick_property(KIND_BRANCH, h) {
                Some(b) => {
                    let c = self.props[b].loc() as usize;
                    let v = self.r(2);
                    self.last_aux[0] = v as u8;
                    for p in self.located_computers(c, Some(false)) {
                        let x = 1 + self.ri(6);
                        if v == 0 { self.favour_increase(h, p, x) } else { self.favour_decrease(h, p, x) }
                    }
                    true
                }
                None => false,
            },
            6 | 39 => match self.pick_property(KIND_BRANCH, h) {
                Some(b) => {
                    if k == 6 { self.cut_goods(b, 5, 35) } else { self.cut_goods(b, 10, 35) }
                    true
                }
                None => false,
            },
            9 | 38 => {
                let x = self.fy(200);
                self.add_cash(h, x);
                true
            }
            11 | 12 => {
                let ok = self.year_gate();
                if ok {
                    let s = self.standing(h, if k == 11 { 25 } else { 30 });
                    self.last_aux[0] = self.r(30) as u8;
                    self.pay(h, s);
                }
                ok
            }
            13 => {
                let s = self.standing(h, 20);
                self.last_aux[0] = self.r(30) as u8;
                self.add_cash(h, s);
                true
            }
            15..=18 => match self.director_branch(h) {
                Some((_, d)) => {
                    if k >= 17 {
                        self.last_aux[0] = self.r(49) as u8;
                    }
                    for g in 0..GOODS {
                        if k % 2 == 1 {
                            let x = 1 + self.r(5);
                            self.skill_down(d, g, x);
                        } else {
                            let x = 3 + self.r(6);
                            self.skill_up(d, g, x);
                        }
                    }
                    true
                }
                None => false,
            },
            19 => {
                let ok = self.year > 1620;
                if ok {
                    self.last_aux = [self.r(12) as u8, 0xFF];
                    let l = (self.persons[h].life() as i32 - 1 - self.ri(4)).max(0);
                    self.persons[h].set_life(l as u8);
                }
                ok
            }
            20 => {
                let ok = self.year_gate();
                if ok {
                    let s = self.standing(h, 35);
                    self.pay(h, s);
                    let x = 1 + self.r(3) as u8;
                    self.life_gain(h, x);
                }
                ok
            }
            21 => {
                let ok = self.year_gate();
                if ok {
                    let s = self.standing(h, 30);
                    let city = 1 + self.r(9) as usize;
                    let county = (city - 1) / 3 + 10;
                    self.last_pick = city as u8;
                    self.pay(h, s);
                    for p in self.located_computers(county, Some(true)) {
                        let x = 1 + self.ri(8);
                        self.favour_increase(h, p, x);
                    }
                }
                ok
            }
            25 => {
                let ok = self.r(100) < 33;
                if ok {
                    self.last_aux = [self.r(16) as u8 + 2, self.r(2) as u8];
                }
                ok
            }
            27 => {
                let ok = self.year_gate();
                if ok {
                    let x = self.fy(150);
                    self.pay(h, x);
                }
                ok
            }
            28 => {
                let x = self.fy(150);
                self.add_cash(h, x);
                true
            }
            29 => match self.pick_property(KIND_BRANCH, h) {
                Some(b) if self.props[b].has_residence() => {
                    let x = 1 + self.r(4) as u8;
                    self.life_gain(h, x);
                    true
                }
                _ => false,
            },
            30 => {
                let ok = self.year > 1610;
                match self.pick_property(KIND_BRANCH, h).filter(|_| ok) {
                    Some(b) => {
                        let x = self.r(40);
                        let p = &mut self.props[b];
                        p.set_wood((p.wood() as u32 * (100 - x) / 100) as u16);
                        p.set_stone((p.stone() as u32 * (100 - x / 2) / 100) as u16);
                        true
                    }
                    None => false,
                }
            }
            31 => match self.pick_property(KIND_BRANCH, h) {
                Some(b) => {
                    for g in PERISHABLE {
                        let x = self.r(30);
                        let s = self.props[b].stock(g) as u32;
                        self.props[b].set_stock(g, (s - s * x / 100) as u16);
                    }
                    true
                }
                None => false,
            },
            32 => {
                let county = 10 + self.r(3) as usize;
                let ok = (0..PERSONS).any(|p| p != h && self.persons[p].used() && self.persons[p].loc() as usize == county);
                if ok {
                    self.last_pick = county as u8;
                    self.last_person = (0..PERSONS).find(|&p| p != h && self.persons[p].used() && self.persons[p].loc() as usize == county).map_or(0xFF, |p| p as u8);
                    for p in self.located_computers(county, None) {
                        let x = self.ri(10);
                        self.favour_increase(h, p, x);
                    }
                }
                ok
            }
            33 => {
                let ok = self.year_gate() && self.pick_property(KIND_BRANCH, h).is_some();
                if ok {
                    let s = self.standing(h, 20);
                    self.pay(h, s);
                }
                ok
            }
            34 => match self.pick_property(KIND_BRANCH, h) {
                Some(b) => {
                    self.add_transporters(b, KARREN, 1, 100);
                    true
                }
                None => false,
            },
            _ => return None,
        })
    }

    /// The effect of fate kind `k` (second part of the kinds), as `fate_kinds_a`.
    fn fate_kinds_b(&mut self, h: usize, k: u8) -> Option<bool> {
        let hb = h as u8;
        Some(match k {
            35 => match self.first_branch(h, |p| p.director() != NONE) {
                Some(_) => {
                    let s = self.standing(h, 20);
                    self.pay(h, s);
                    let v = self.r(2);
                    self.last_aux = [self.r(30) as u8, v as u8];
                    if v == 0 {
                        for b in self.props_of(h, KIND_BRANCH).collect::<Vec<_>>() {
                            let d = self.props[b].director();
                            if d != NONE {
                                for g in 0..GOODS {
                                    let x = 5 + self.r(5);
                                    self.skill_up(d as usize, g, x);
                                }
                            }
                        }
                    }
                    true
                }
                None => false,
            },
            36 | 77 => {
                let x = self.fy(250);
                if k == 77 {
                    self.last_aux = [self.r(10) as u8 + 2, 0];
                }
                self.add_cash(h, x);
                true
            }
            37 => {
                let ok = self.year_gate();
                if ok {
                    let x = self.fy(350);
                    self.last_pick = self.r(10) as u8;
                    self.pay(h, x);
                    for p in self.computers().filter(|&p| self.persons[p].has_office() && self.persons[p].loc() < 10 && self.persons[p].idx() == 6).collect::<Vec<_>>() {
                        let v = 1 + self.ri(10);
                        self.favour_increase(h, p, v);
                    }
                }
                ok
            }
            40 => match self.director_branch(h) {
                Some((b, _)) => {
                    self.props[b].set_director(NONE);
                    true
                }
                None => false,
            },
            42 => match self.pick_property(KIND_BRANCH, h) {
                Some(_) => {
                    let x = self.fy(200);
                    self.add_cash(h, x);
                    true
                }
                None => false,
            },
            43 => {
                let ok = self.year_gate();
                match self.pick_property(KIND_BRANCH, h).filter(|_| ok) {
                    Some(b) => {
                        let x = self.fy(200);
                        self.pay(h, x);
                        let c = self.props[b].loc() as usize;
                        let (a, bb) = (self.cities[c].level_a().max(1) as i32, self.cities[c].level_b().max(1) as i32);
                        let p = &mut self.props[b];
                        p.set_wood((p.wood() as i32 + x * 5 / (a * 4)).min(4999) as u16);
                        p.set_stone((p.stone() as i32 + x * 5 / (bb * 4)).min(4999) as u16);
                        true
                    }
                    None => false,
                }
            }
            44 => match self.pick_property(KIND_BRANCH, h) {
                Some(b) if self.props[b].trans(KARREN) >= 1 => {
                    let n = self.props[b].trans(KARREN) - 1;
                    self.props[b].set_trans(KARREN, n);
                    true
                }
                _ => false,
            },
            45 | 46 => {
                let g = self.r(15) as usize;
                self.last_aux = [self.r(49) as u8, g as u8];
                let x = 1 + self.r(10);
                if k == 45 { self.skill_up(h, g, x) } else { self.skill_down(h, g, x) }
                true
            }
            47 => {
                let ok = self.year_gate();
                let others: Vec<usize> = (0..PERSONS).filter(|&p| p != h && self.persons[p].used()).collect();
                if ok && !others.is_empty() {
                    let x = others[self.r(others.len() as u32) as usize];
                    self.last_person = x as u8;
                    let m = self.fy(200);
                    self.pay(h, m);
                    self.add_cash(x, m);
                }
                ok
            }
            48 => {
                let c = self.r(10) as usize;
                self.last_pick = c as u8;
                let x = 3 + self.r(5);
                self.wealth_up(c, x);
                for p in self.located_computers(c, Some(false)) {
                    let v = 1 + self.ri(8);
                    self.favour_increase(h, p, v);
                }
                true
            }
            49 | 50 => match self.first_branch(h, |p| p.has_residence()) {
                Some(b) => {
                    if k == 50 {
                        // helpers' payment (shown, never paid) and the colour of the salon
                        self.last_amount = 1 + self.r(1000) as i32;
                        self.last_aux = [self.r(3) as u8, 0];
                        self.last_pick = self.props[b].loc();
                    }
                    let v = (self.props[b].b4() as i32 - 1 - self.ri(30)).max(0);
                    self.props[b].set_b4(v as u8);
                    true
                }
                None => false,
            },
            52 => {
                let runs = self.heap.all(8, hb, ANY);
                let ok = self.year >= 1608 && self.persons[h].pay_workers() <= 99 && !runs.is_empty();
                if ok {
                    let j = self.r(runs.len() as u32) as usize;
                    let b = self.heap.recs[runs[j]][2];
                    for i in runs {
                        if self.heap.recs[i][2] == b {
                            let w = self.heap.recs[i][5] as u32 * (70 + self.r(20)) / 100;
                            self.heap.recs[i][5] = w as u8;
                        }
                    }
                }
                ok
            }
            53 => {
                let ok = self.year_gate();
                match self.first_branch(h, |p| p.has_residence()).filter(|_| ok) {
                    Some(b) => {
                        let v = self.residence_value_of(b);
                        let x = v * (3 + self.r(6)) as i64 / 100;
                        self.pay(h, x as i32);
                        true
                    }
                    None => false,
                }
            }
            54 => {
                let ok = self.heap.has(13, hb);
                if ok {
                    let i = self.heap.find(13, hb, ANY).unwrap();
                    let (b, word) = (self.heap.recs[i][2] as usize, heap::r16(&self.heap.recs[i], 4));
                    let (city, v) = (self.props[b].loc(), self.residence_value_word(self.props[b].loc() as usize, word));
                    self.last_pick = city;
                    self.last_aux = word.to_le_bytes();
                    self.last_amount = (v * (3 + self.r(6)) as i64 / 100) as i32; // bug [C]: never paid
                }
                ok
            }
            55 => match self.heap.all(8, hb, ANY).into_iter().find(|&i| self.heap.recs[i][4] == 0) {
                Some(i) => {
                    self.heap.recs[i][5] /= 2;
                    true
                }
                None => false,
            },
            56 | 61 | 67 | 68 => match self.first_shipment(h, |_| true) {
                Some(i) => {
                    match k {
                        56 => {
                            let q = heap::r16(&self.heap.recs[i], 5) / 2;
                            heap::w16(&mut self.heap.recs[i], 5, q);
                        }
                        61 => {
                            let c = self.heap.recs[i][11] as u32 * (30 + self.r(40)) / 100;
                            self.heap.recs[i][11] = c as u8;
                        }
                        67 => {
                            let q = heap::r16(&self.heap.recs[i], 5) as u32 * (70 + self.r(20)) / 100;
                            heap::w16(&mut self.heap.recs[i], 5, q as u16);
                        }
                        _ => self.blow_off_course(i),
                    }
                    true
                }
                None => false,
            },
            57 => match self.pick_computer(None) {
                Some(x) => {
                    let v = 1 + self.ri(10);
                    self.favour_increase(h, x, v);
                    true
                }
                None => false,
            },
            _ => return None,
        })
    }

    /// The effect of fate kind `k` (the remaining kinds): whether it happened.
    fn fate_kinds_c(&mut self, h: usize, k: u8) -> bool {
        let hb = h as u8;
        match k {
            59 | 60 => {
                let p = self.props_of(h, if k == 59 { KIND_CASTLE } else { KIND_CAMP }).next();
                if let Some(p) = p {
                    self.last_pick = self.props[p].loc();
                }
                p.is_some()
            }
            62 => match self.first_shipment(h, |r| r[9] as usize == BALLON) {
                Some(i) => {
                    self.blow_off_course(i);
                    let r = &mut self.heap.recs[i];
                    if r[4] == 4 || r[4] == 5 {
                        r[4] -= 2;
                    }
                    true
                }
                None => false,
            },
            63 | 64 => match self.first_shipment(h, |r| r[9] % 3 != 1 && r[8] >= 2) {
                Some(i) => {
                    self.heap.recs[i][8] -= 1;
                    if k == 64 {
                        let others: Vec<usize> = (0..PROPS).filter(|&b| self.props[b].kind() == KIND_BRANCH && self.props[b].owner() != hb).collect();
                        if !others.is_empty() {
                            let b = others[self.r(others.len() as u32) as usize];
                            self.last_person = self.props[b].owner();
                            let (t, c) = (self.heap.recs[i][9] as usize, self.heap.recs[i][11]);
                            self.add_transporters(b, t, 1, c);
                        }
                    }
                    true
                }
                None => false,
            },
            65 => match self.first_branch(h, |_| true) {
                Some(b) => {
                    let n = 1 + self.r(2) as u8;
                    let t = 2 * self.r(2) as usize;
                    self.last_aux = [n, t as u8];
                    self.last_pick = self.props[b].loc();
                    self.add_transporters(b, t, n, 100);
                    true
                }
                None => false,
            },
            66 => match self.first_shipment(h, |r| r[4] == 3 || r[4] == 5) {
                Some(i) => {
                    self.heap.recs[i][4] -= 1;
                    true
                }
                None => false,
            },
            69 => {
                let runs = self.heap.all(8, hb, ANY);
                // year >= 1610 (rules-40 §16, correcting rules-06 §4); the branch of the first run in heap order
                let ok = self.year >= 1610 && !runs.is_empty();
                if ok {
                    let b = self.heap.recs[runs[0]][2] as usize;
                    self.last_pick = self.props[b].loc();
                    for s in 0..4 {
                        self.props[b].set_order(s, [0; 8]);
                    }
                    let n = 5 * self.persons[h].certificate() as u32 + 5;
                    for i in runs {
                        if self.heap.recs[i][2] as usize != b {
                            continue;
                        }
                        let (g, w, m) = (self.heap.recs[i][4] as usize, self.heap.recs[i][5] as i32, self.heap.recs[i][6] as i32);
                        let z = ((g as u32 + 1 + self.r(n - 1)) % n) as usize;
                        let r = &mut self.heap.recs[i];
                        r[4] = z as u8;
                        r[5] = (w * wage_base(g) / wage_base(z)).clamp(1, 60) as u8;
                        r[6] = (m * MEANS_COST[g] / MEANS_COST[z]).clamp(1, 60) as u8;
                    }
                }
                ok
            }
            70 => match self.pick_property(KIND_BRANCH, h) {
                Some(b) => {
                    let p = &mut self.props[b];
                    p.set_wood((p.wood() as u32 * 106 / 100).min(4999) as u16);
                    p.set_stone((p.stone() as u32 * 106 / 100).min(4999) as u16);
                    true
                }
                None => false,
            },
            71 => match self.pick_property(KIND_BRANCH, h) {
                Some(b) if self.props[b].wood() > 0 => {
                    let p = &mut self.props[b];
                    let s = p.stone() as u32 + p.wood() as u32;
                    if s < 5000 {
                        p.set_stone(s as u16);
                        p.set_wood(0);
                    } else {
                        p.set_wood((s - 4999) as u16);
                        p.set_stone(4999);
                    }
                    true
                }
                _ => false,
            },
            72 | 73 => {
                let ok = k == 73 || self.year_gate();
                let w: i32 = self.heap.all(8, hb, ANY).into_iter().map(|i| self.heap.recs[i][5] as i32).sum();
                let ok = ok && w > 0;
                if ok {
                    let per = 2 + self.ri(5);
                    let x = per * w;
                    self.last_aux = [per as u8, 0];
                    if k == 72 { self.pay(h, x) } else { self.add_cash(h, x) }
                }
                ok
            }
            74 => match self.director_branch(h) {
                Some(_) => {
                    let x = self.fy(1000);
                    self.pay(h, x);
                    true
                }
                None => false,
            },
            75 => {
                let ok = self.year_gate();
                let others: Vec<usize> = self.humans().filter(|&x| x != h).collect();
                if ok && !others.is_empty() {
                    let x = others[self.r(others.len() as u32) as usize];
                    self.last_person = x as u8;
                    let s = self.standing(h, 40);
                    self.pay(h, s);
                    self.add_cash(x, s);
                }
                ok && !others.is_empty()
            }
            76 => {
                let ok = self.year > 1604;
                match self.pick_property(KIND_BRANCH, h).filter(|_| ok) {
                    Some(b) => {
                        let c = 10 + self.r(80) as u8;
                        self.add_transporters(b, DAMPFKARREN, 1, c);
                        true
                    }
                    None => false,
                }
            }
            78 => match self.first_branch(h, |p| p.has_residence() && p.b3() & 0x60 != 0) {
                Some(b) => {
                    let r = self.props[b].b3();
                    self.props[b].set_b3(if r & 0x40 == 0 { r & !0x20 } else { r & !0x40 });
                    true
                }
                None => false,
            },
            79 | 88 => match self.pick_property(if k == 79 { KIND_CAMP } else { KIND_CASTLE }, h) {
                Some(p) => {
                    self.recruit(p);
                    true
                }
                None => false,
            },
            80..=84 => self.troop_event(h, KIND_CAMP, (k - 80) as u32),
            89..=93 => self.troop_event(h, KIND_CASTLE, (k - 89) as u32),
            85 | 86 => self.defect(h, KIND_CAMP, k == 85),
            94 | 95 => self.defect(h, KIND_CASTLE, k == 94),
            87 => match self.pick_property(KIND_CAMP, h) {
                Some(_) => {
                    self.last_aux = [self.r(18) as u8, self.r(10) as u8];
                    let x = self.fy(1500) / 2;
                    self.add_cash(h, x);
                    true
                }
                None => false,
            },
            96..=98 => match self.pick_property(KIND_CASTLE, h) {
                Some(p) => {
                    match k {
                        96 | 97 => {
                            self.r(18);
                            self.r(10);
                            let x = self.r(10);
                            if k == 96 {
                                let v = (self.props[p].b3() as u32 + x).min(100);
                                self.props[p].set_b3(v as u8);
                            } else {
                                let v = (self.props[p].b4() as u32 + x).min(150);
                                self.props[p].set_b4(v as u8);
                            }
                        }
                        _ => {
                            self.last_aux = [self.r(9) as u8, 0];
                            let x = 1 + self.r(5) as u8;
                            self.life_gain(h, x);
                        }
                    }
                    true
                }
                None => false,
            },
            99 => {
                let p = self.pick_property(KIND_CASTLE, h);
                let p = match p {
                    Some(p) => Some(p),
                    None => self.pick_property(KIND_CAMP, h),
                };
                match p {
                    Some(p) => {
                        // bug [C]: unsigned floor test, wraps
                        let v = self.props[p].b3().wrapping_sub(self.r(10) as u8);
                        self.props[p].set_b3(v);
                        true
                    }
                    None => false,
                }
            }
            23 | 58 => true,
            _ => false,
        }
    }

    fn blow_off_course(&mut self, i: usize) {
        let d = ((self.heap.recs[i][10] as u32 + 1 + self.r(9)) % 10) as u8;
        self.heap.recs[i][10] = d;
    }
}
