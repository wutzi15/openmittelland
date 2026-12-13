//! Sub-plot starters (rules-06 §5.1).

use super::*;

impl State {
    /// Starters of the sub-plots 32..39 (`subplot_start`); true when the plot started.
    pub(super) fn start_32_39(&mut self, h: usize, t: u8, ch: &mut dyn Choices, ev: &mut Vec<Event>) -> bool {
        match t {
            32 => {
                let tavern = self.r(30) as i32;
                // EXE flow (rules-13 §2.1): dialog 1 has three lines, line 1 skips dialog 2, line 2 leaves
                let a0 = ask_arg(ch, t, 0, tavern);
                // the refusals: 0xA468F (1), 0xA46FC (2), 0xA5332 (3)
                let end = if a0 == 2 {
                    1
                } else if a0 != 1 && !yes(ch, t, 1) {
                    2
                } else if !yes(ch, t, 2) {
                    1
                } else if !yes(ch, t, 3) {
                    3
                } else {
                    0
                };
                if end != 0 {
                    note(ev, 32, end, 0, 0, 0);
                    return false;
                }
                self.pay(h, 1000);
                self.rec(32, h, NONE, 4).is_some()
            }
            33 => {
                let mut v = [0i32; 4]; // name, profession, dress, season
                for (k, m) in [117, 32, 2, 4].into_iter().enumerate() {
                    v[k] = self.r(m) as i32;
                }
                if ask_arg(ch, t, 0, v[0] | v[1] << 7 | v[2] << 12 | v[3] << 13) != 0 {
                    note(ev, 33, 3, 0, 0, 0);
                    return false;
                }
                let b = self.r(49) as u8;
                let price = self.fy(500);
                let a = self.r(11) as u8;
                let place = self.r(2) as i32;
                if ask_args(ch, t, 1, price, b as i32 | (a as i32) << 6 | place << 10 | v[0] << 11) != 0 {
                    note(ev, 33, 4, 0, 0, 0);
                    return false;
                }
                // the shown price is paid, no second roll (rules-40 §17); 0x9CEBF names the profession
                self.pay(h, price);
                note(ev, 33, 5, v[1], 0, 0);
                let c = 5 + self.r(3) as u8;
                match self.rec(33, h, NONE, c) {
                    Some(i) => {
                        self.heap.recs[i][4] = b;
                        self.heap.recs[i][5] = a;
                        heap::w16(&mut self.heap.recs[i], 7, 0xFFFF);
                        true
                    }
                    None => false,
                }
            }
            34 => {
                if self.persons[h].certificate() <= 1 {
                    return false;
                }
                let l = 10 + self.r(3) as u8;
                // quirk [C]: the code tests != 0, so "none" passes and person 0 fails
                let x = self.pick_cp(Some(l), Some(false));
                if x == Some(0) {
                    return false;
                }
                let dest = self.r(7) as u8;
                let city = self.r(10) as i32;
                match self.rec(34, h, NONE, 5) {
                    Some(i) => {
                        self.heap.recs[i][4] = dest;
                        // the notice 0xA619E: city, the person (0xFF none), destination
                        note(ev, 34, 4, city, x.map_or(NONE as i32, |x| x as i32), dest as i32);
                        true
                    }
                    None => false,
                }
            }
            36 => {
                let l = 10 + self.r(4) as u8;
                let Some(x) = self.pick_cp(Some(l), None) else { return false };
                // the raw office byte +0x11, 15 without office (rules-40 §18)
                let r = self.persons[x].idx() as i32 + self.ri(3) + 2 + self.persons[x].title() as i32;
                let q = 5 - self.ri(6) * r / 30;
                let place = self.r(10) as i32;
                // host | R << 8 | (quality + 16) << 16 | place << 22
                if ask_arg(ch, t, 0, x as i32 | (r & 255) << 8 | (q + 16) << 16 | place << 22) != 0 {
                    note(ev, 36, 4, 0, 0, 0);
                    return false;
                }
                note(ev, 36, 3, 0, 0, 0);
                match self.rec(36, h, NONE, 2) {
                    Some(i) => {
                        let rr = &mut self.heap.recs[i];
                        rr[4] = x as u8;
                        rr[5] = r as u8;
                        rr[6] = q as i8 as u8;
                        true
                    }
                    None => false,
                }
            }
            37 => {
                let tav = self.r(30) as u8;
                let mut look = [0i32; 3]; // shoes, hair, drink
                for (k, m) in [8, 7, 5].into_iter().enumerate() {
                    look[k] = self.r(m) as i32;
                }
                let Some(i) = self.rec(37, h, NONE, 1) else { return false };
                let w = self.r(3) as u8;
                self.heap.recs[i][4] = w;
                match w {
                    0 => {
                        let c = self.r(10) as u8;
                        let g = self.r(15) as u8;
                        let p = self.cities[c as usize].price(g as usize);
                        self.heap.recs[i][5..8].copy_from_slice(&[c, g, p]);
                    }
                    1 => self.heap.recs[i][6] = tav,
                    _ => {
                        self.heap.recs[i][5] = self.r(10) as u8;
                        self.heap.recs[i][6] = self.r(8) as u8;
                    }
                }
                let stake = self.standing(h, 50) as u16;
                heap::w16(&mut self.heap.recs[i], 8, stake);
                let greeting = self.r(4) as i32;
                let rc = &self.heap.recs[i];
                // tavern | drink | hair | shoes | greeting | kind | byte +5 | byte +6
                let packed = tav as i32 | look[2] << 5 | look[1] << 8 | look[0] << 11 | greeting << 14 | (w as i32) << 16 | (rc[5] as i32 & 15) << 18 | (rc[6] as i32 & 31) << 22;
                if ask_args(ch, t, 0, stake as i32, packed) != 0 {
                    self.heap.delete(i);
                    note(ev, 37, 4, 0, 0, 0);
                    return false;
                }
                note(ev, 37, 3, 0, 0, 0);
                true
            }
            38 => {
                let pool: Vec<usize> = self.computers().filter(|&x| self.persons[x].gender() == 0).collect();
                if pool.is_empty() {
                    return false;
                }
                let x = pool[self.r(pool.len() as u32) as usize];
                let Some(camp) = self.pick_property(KIND_CAMP, h) else { return false };
                let Some(i) = self.rec(38, h, camp as u8, 2) else { return false };
                let look = self.r(3) as i32;
                let law = self.globals.forbidden(1, 8);
                // 0xA1341: count name, confession, city
                let invite = |st: &mut State, i: usize, ev: &mut Vec<Event>| {
                    let count = st.r(117) as u8;
                    st.heap.recs[i][4] = count;
                    let city = st.r(10) as i32;
                    let conf = st.r(2) as i32;
                    st.heap.recs[i][5] = 1;
                    note(ev, 38, 11, count as i32, conf, city);
                };
                if ask_args(ch, t, 0, x as i32 | look << 8, camp as i32) != 0 {
                    // deny: 0xA106D (law off), 0xA0FAC (law on)
                    if !law {
                        note(ev, 38, 7, 0, 0, 0);
                        let v = self.ri(10);
                        self.favour_decrease(h, x, v);
                        self.heap.delete(i);
                    } else {
                        note(ev, 38, 6, x as i32, 0, 0);
                        self.heap.recs[i][5] = 0;
                    }
                } else if !law {
                    invite(self, i, ev);
                } else {
                    let b = ask(ch, t, 1).min(99_999) as i32; // spinner 0..99999 (rules-13 §2.6)
                    if ask(ch, t, 2) == 1 {
                        note(ev, 38, 8, 0, 0, 0);
                        self.heap.recs[i][5] = 0; // threat
                    } else if b < self.standing(h, 40) {
                        note(ev, 38, 9, b, 0, 0);
                        let v = self.ri(10);
                        self.favour_decrease(h, x, v);
                        self.heap.delete(i);
                    } else {
                        note(ev, 38, 10, 0, 0, 0);
                        self.pay(h, b);
                        self.add_cash(x, b);
                        invite(self, i, ev);
                    }
                }
                true
            }
            39 => {
                let c = self.r(10) as u8;
                let figure = self.r(3) as i32;
                let time = self.r(3) as i32;
                if ask_arg(ch, t, 0, c as i32 | figure << 4 | time << 6) == 0 {
                    note(ev, 39, 1, 0, 0, 0); // the first answer declines
                    return false;
                }
                let p = self.standing(h, 20) as u16;
                let y = ask_arg(ch, t, 1, p as i32).min(10) as u8;
                if y == 0 {
                    note(ev, 39, 2, 0, 0, 0);
                    return false;
                }
                let Some(i) = self.rec(39, h, NONE, y) else { return false };
                self.heap.recs[i][4] = c;
                let yr = self.year;
                heap::w16(&mut self.heap.recs[i], 5, yr);
                heap::w16(&mut self.heap.recs[i], 7, p);
                self.pay(h, p as i32 / 2);
                note(ev, 39, 3, p as i32 / 2, 0, 0);
                true
            }
            _ => unreachable!(),
        }
    }

    /// Starters of the sub-plots 40..49 (`subplot_start`); true when the plot started.
    pub(super) fn start_40_49(&mut self, h: usize, t: u8, ch: &mut dyn Choices, ev: &mut Vec<Event>) -> bool {
        match t {
            40 => {
                let Some(i) = self.rec(40, h, NONE, 2) else { return false };
                for o in [4, 5, 6, 8] {
                    let m = [9, 2, 10, 0, 10][o - 4];
                    self.heap.recs[i][o] = self.r(m) as u8;
                }
                let name = self.r(117) as i32;
                let rep = self.r(7) as i32;
                let rc = &self.heap.recs[i];
                let packed = rc[4] as i32 | (rc[5] as i32) << 4 | (rc[6] as i32) << 5 | (rc[8] as i32) << 9 | rep << 13 | name << 16;
                if ask_arg(ch, t, 0, packed) != 0 {
                    self.heap.delete(i);
                    note(ev, 40, 1, 0, 0, 0);
                    return false;
                }
                true
            }
            41 => {
                let Some(b) = self.pick_property(KIND_BRANCH, h) else { return false };
                if !self.props[b].has_residence() {
                    return false;
                }
                let cost = self.fy(1000);
                if ask_args(ch, t, 0, cost, b as i32) != 0 {
                    return false;
                }
                self.pay(h, cost);
                let c = 2 + self.r(5) as u8;
                self.rec(41, h, b as u8, c).is_some()
            }
            42 => {
                let Some(i) = self.rec(42, h, NONE, 8) else { return false };
                self.heap.recs[i][4] = self.r(4) as u8;
                self.heap.recs[i][5] = self.r(10) as u8;
                let fee = self.standing(h, 10);
                let season = self.r(4) as i32;
                let packed = self.heap.recs[i][4] as i32 | (self.heap.recs[i][5] as i32) << 4 | season << 8;
                if ask_args(ch, t, 0, fee, packed) != 0 {
                    let tav = self.r(30) as i32;
                    self.heap.delete(i);
                    note(ev, 42, 0, tav, 0, 0);
                    return false;
                }
                self.pay(h, fee);
                true
            }
            43 => {
                let Some(x) = self.pick_cp(None, None) else { return false };
                let Some(i) = self.rec(43, h, NONE, 1) else { return false };
                self.heap.recs[i][4] = x as u8;
                self.heap.recs[i][5] = self.r(30) as u8;
                self.card_game(i, ch, ev);
                true
            }
            44 => {
                let idx = self.r(13) as u8;
                let l = 10 + self.r(3) as u8;
                let pool: Vec<usize> = self.computers().filter(|&x| self.persons[x].loc() == l && self.persons[x].idx() == idx).collect();
                if pool.is_empty() {
                    return false;
                }
                let x = pool[self.r(pool.len() as u32) as usize];
                // draw order of the original (rules-13 §4): deadline, reward, figure
                let c = 3 + self.r(6) as u8;
                let reward = self.fy(5000);
                let figure = self.r(3) as i32;
                if ask_args(ch, t, 0, reward, x as i32 | figure << 8 | (c as i32) << 12) != 0 {
                    note(ev, 44, 4, 0, 0, 0);
                    return false;
                }
                note(ev, 44, 5, x as i32, 0, 0);
                let Some(i) = self.rec(44, h, NONE, c) else { return false };
                let (pl, pi) = (self.persons[x].loc(), self.persons[x].idx());
                let r = &mut self.heap.recs[i];
                r[4] = x as u8;
                r[5] = pl;
                r[6] = pi;
                heap::w32(r, 7, reward as u32);
                true
            }
            45 => {
                let county = 10 + self.r(3) as u8;
                // quirk: no check for "none"
                let x = self.pick_cp(Some(county), Some(false)).map_or(NONE, |x| x as u8);
                if ask_args(ch, t, 0, x as i32 | (county as i32) << 8, 0) != 0 {
                    note(ev, 45, 3, x as i32, 0, 0);
                    return false;
                }
                note(ev, 45, 4, x as i32, 0, 0);
                let Some(i) = self.rec(45, h, NONE, 2) else { return false };
                self.heap.recs[i][4] = county;
                self.heap.recs[i][5] = x;
                true
            }
            46 => {
                if self.props_of(h, KIND_CASTLE).next().is_none() {
                    return false;
                }
                let Some(x) = self.pick_cp(Some(13), Some(false)) else { return false };
                let k = self.r(3) as u8;
                if ask_args(ch, t, 0, x as i32 | (k as i32) << 8, 0) != 0 {
                    note(ev, 46, 7, x as i32, 0, 0);
                    return false;
                }
                let Some(i) = self.rec(46, h, NONE, 4) else { return false };
                self.heap.recs[i][4] = x as u8;
                self.heap.recs[i][5] = k;
                true
            }
            47 => {
                let c = 2 + self.r(3) as u8;
                let city = self.r(10) as u8;
                let bc = self.pick_property(KIND_BRANCH, h).map(|b| self.props[b].loc() as usize);
                // quirk: 15 if none (out of range)
                let g = bc.and_then(|bc| (0..GOODS).find(|&g| self.cities[bc].yield_(g) >= 140)).unwrap_or(15) as u8;
                let q = 200 + self.r(800);
                let price = if (g as usize) < GOODS { self.cities[city as usize].price(g as usize) as u32 } else { 0 };
                let y = q * price / 2;
                let pen = (c as u32 * y / 100) * 100 + 100;
                let name = self.r(117) as i32;
                let adj = self.r(4) as i32;
                let packed = c as i32 | (city as i32) << 3 | (g as i32) << 7 | name << 11 | adj << 18 | (q as i32) << 20;
                if ask_args(ch, t, 0, pen as i32, packed) != 0 {
                    note(ev, 47, 2, 0, 0, 0);
                    return false;
                }
                note(ev, 47, 3, c as i32, q as i32, g as i32 | (city as i32) << 8);
                let Some(i) = self.rec(47, h, NONE, c) else { return false };
                let r = &mut self.heap.recs[i];
                r[4] = city;
                r[5] = g;
                heap::w16(r, 6, q as u16);
                heap::w32(r, 8, y);
                heap::w32(r, 12, pen);
                true
            }
            48 => {
                let Some(b) = self.pick_property(KIND_BRANCH, h) else { return false };
                let n = 2 + self.r(10) as u8;
                let c = self.props[b].loc() as usize;
                let p = self.cities[c].tprice(KARREN) as u32 * n as u32 / 2;
                let place = self.r(3) as i32;
                if ask_args(ch, t, 0, p as i32, n as i32 | place << 8 | (b as i32) << 16) == 0 {
                    note(ev, 48, 4, 0, 0, 0); // answer 0 declines
                    return false;
                }
                let Some(i) = self.rec(48, h, b as u8, 5) else { return false };
                self.heap.recs[i][4] = n;
                heap::w32(&mut self.heap.recs[i], 5, p);
                true
            }
            49 => {
                let tavern = self.r(30) as i32;
                // 0xA7AA1 / 0xA7AE4 (ids 4, 5), 0xA7C17 / 0xA7C58 (ids 6, 7)
                let v = if ask_arg(ch, t, 0, tavern) == 0 {
                    if ask(ch, t, 1) == 1 {
                        note(ev, 49, 4, 0, 0, 0);
                        return false;
                    }
                    note(ev, 49, 5, 0, 0, 0);
                    0
                } else {
                    if ask(ch, t, 2) == 0 {
                        note(ev, 49, 6, 0, 0, 0);
                        return false;
                    }
                    note(ev, 49, 7, 0, 0, 0);
                    1
                };
                let Some(i) = self.rec(49, h, NONE, 1) else { return false };
                self.heap.recs[i][4] = v;
                true
            }
            _ => false,
        }
    }
}
