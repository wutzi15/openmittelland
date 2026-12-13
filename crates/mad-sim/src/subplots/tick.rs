//! Yearly ticks of the sub-plot records 32..49 (rules-06 §5).

use super::*;

impl State {
    /// Ticks of the sub-plots 32..34 (`subplot_tick`).
    pub(super) fn tick_32_34(&mut self, i: usize, ch: &mut dyn Choices, ev: &mut Vec<Event>) {
        let r = self.heap.recs[i].clone();
        let (t, h, c) = (r[0], r[1] as usize, r[3]);
        let del = |st: &mut State| st.heap.delete(i);
        match t {
            32 => match c {
                3 => {
                    // 0xAA202 (4), 0xAA580 (5), 0xAA5E4 (6)
                    if !yes(ch, t, 10) {
                        note(ev, 32, 4, 0, 0, 0);
                        return del(self);
                    }
                    let p = self.fy(800) as u16;
                    heap::w16(&mut self.heap.recs[i], 4, p);
                    if ask_arg(ch, t, 11, p as i32) != 0 {
                        note(ev, 32, 5, 0, 0, 0);
                        return del(self);
                    }
                    self.pay(h, p as i32);
                    note(ev, 32, 6, 0, 0, 0);
                }
                1 | 2 => {
                    let p = heap::r16(&r, 4) as i32;
                    self.pay(h, p);
                    ev.push(Event::PlotNote { kind: 32, id: 0, a: p, b: 0, c: 0 });
                }
                0 => {
                    let mut u = self.r(3) as usize;
                    let n = 1 + self.r([8, 2, 6][u]) as u8;
                    if let Some(b) = self.pick_property(KIND_BRANCH, h) {
                        if u == 1 && !navigable(self.props[b].loc() as usize) {
                            u = 0;
                        }
                        self.add_transporters(b, 3 + u, n, 100);
                    }
                    // the letter 0xABD7E: count and kind after the navigability fallback
                    note(ev, 32, 7, n as i32, u as i32, 0);
                    del(self);
                }
                _ => {}
            },
            33 => {
                let n = heap::r16(&r, 7);
                if n == 0xFFFF {
                    // quality bits: the first draw is the most significant (rules-13 §4)
                    let offers: Vec<u8> = (0..3).map(|_| (0..4).fold(0u8, |q, _| (q << 1) | self.r(2) as u8)).collect();
                    let packed = offers[0] as i32 | (offers[1] as i32) << 4 | (offers[2] as i32) << 8;
                    let q = offers[(ask_args(ch, t, 10, packed, r[4] as i32 | (r[5] as i32) << 6) as usize).min(2)];
                    let n = ask_args(ch, t, 11, q as i32, r[4] as i32).min(0xFFFE) as u16;
                    self.heap.recs[i][6] = q;
                    heap::w16(&mut self.heap.recs[i], 7, n);
                    self.pay(h, (q as i32 + 5) * n as i32);
                    note(ev, 33, 6, (q as i32 + 5) * n as i32, r[4] as i32, 0);
                } else if c == 0 {
                    ev.push(Event::PlotNote { kind: 33, id: 0, a: n as i32, b: r[4] as i32, c: 0 });
                    del(self);
                } else {
                    let (q, a) = (r[6] as i32, r[5] as i32);
                    let d = (q + 5) * (11 - a) + self.ri(10);
                    if (n as i32) < d {
                        self.add_cash(h, (q + 8) * n as i32 * 2);
                        ev.push(Event::PlotNote { kind: 33, id: 1, a: r[4] as i32, b: (q + 8) * n as i32 * 2, c: 0 });
                        del(self);
                    } else {
                        self.add_cash(h, (q + 5) * d * 2);
                        ev.push(Event::PlotNote { kind: 33, id: 2, a: r[4] as i32, b: d, c: (q + 5) * d * 2 });
                        heap::w16(&mut self.heap.recs[i], 7, n - d as u16);
                    }
                }
            }
            34 => match c {
                4 => {
                    let w = 10 + self.r(90);
                    let m = w - 9 + self.r(150);
                    let carts: u32 = self.props_of(h, KIND_BRANCH).map(|b| self.props[b].trans(KARREN) as u32).sum();
                    if carts == 0 {
                        note(ev, 34, 5, 0, 0, 0);
                        return del(self);
                    }
                    let n = ask_args(ch, t, 10, carts as i32, r[4] as i32 | (w as i32) << 4 | (m as i32) << 14).min(carts);
                    let mm = ask(ch, t, 11).min(0xFFFF);
                    if n == 0 {
                        note(ev, 34, 6, 0, 0, 0);
                        return del(self);
                    }
                    note(ev, 34, 7, 0, 0, 0);
                    let rr = &mut self.heap.recs[i];
                    rr[5] = n as u8;
                    heap::w16(rr, 7, mm as u16);
                    heap::w16(rr, 9, (w + n) as u16);
                    heap::w16(rr, 11, (m + mm) as u16);
                    self.pay(h, (100 * n + 200 * mm) as i32);
                    let mut left = n as u8;
                    for b in self.props_of(h, KIND_BRANCH).collect::<Vec<_>>() {
                        let x = left.min(self.props[b].trans(KARREN));
                        let v = self.props[b].trans(KARREN) - x;
                        self.props[b].set_trans(KARREN, v);
                        left -= x;
                    }
                }
                1..=3 => ev.push(Event::PlotNote { kind: 34, id: 3, a: r[4] as i32, b: 0, c: 0 }),
                0 => {
                    let (n, w, m) = (r[5] as u32, heap::r16(&r, 9) as u32, heap::r16(&r, 11) as u32);
                    let b = self.pick_property(KIND_BRANCH, h);
                    let (dest, city) = (r[4] as i32, b.map_or(0, |b| self.props[b].loc() as i32));
                    if w * self.r(100) >= 100 * m {
                        ev.push(Event::SubPlot { person: h as u8, kind: t, step: 0xFE });
                        ev.push(Event::PlotNote { kind: 34, id: 2, a: dest, b: city, c: 0 });
                    } else if let Some(b) = b {
                        let rich = m * self.r(100) >= 70 * w;
                        if rich {
                            let x = self.fy(1000);
                            self.pay(h, x);
                            ev.push(Event::PlotNote { kind: 34, id: 1, a: dest, b: city, c: x });
                        } else {
                            ev.push(Event::PlotNote { kind: 34, id: 0, a: dest, b: city, c: 0 });
                        }
                        let cond = 30 + self.r(50) as u8;
                        self.add_transporters(b, KARREN, n as u8, cond);
                        let (goods, base) = if rich { ([12, 13, 14], 4) } else { ([9, 10, 11], 3) };
                        for g in goods {
                            let q = base * n + self.r((3 * n).max(1));
                            self.add_goods(b, g, q as u16);
                        }
                    }
                    del(self);
                }
                _ => {}
            },
            _ => unreachable!(),
        }
    }

    /// Ticks of the sub-plots 36..38 (`subplot_tick`).
    pub(super) fn tick_36_38(&mut self, i: usize, ch: &mut dyn Choices, ev: &mut Vec<Event>) {
        let r = self.heap.recs[i].clone();
        let (t, h, c) = (r[0], r[1] as usize, r[3]);
        let del = |st: &mut State| st.heap.delete(i);
        match t {
            36 => match c {
                1 => {
                    let (rr, q) = (r[5] as i32, r[6] as i8 as i32);
                    let mut opts = vec![];
                    for k in 0..3 {
                        let n = (60 + self.ri(50)) * rr / 100 + 2;
                        let s = if k == 0 { q + self.ri(3) } else { self.ri(11) };
                        opts.push((n, s, (30 - s) * n));
                    }
                    // taverns: the third group is drawn first (rules-13 §2.4)
                    let tav: Vec<i32> = (0..3).map(|_| self.r(10) as i32).collect();
                    let a1 = (opts[0].0 & 127) | (opts[1].0 & 127) << 7 | (opts[2].0 & 127) << 14 | (r[4] as i32) << 21;
                    let a2 = (opts[0].1 + 8) | (opts[1].1 + 8) << 5 | (opts[2].1 + 8) << 10 | tav[2] << 15 | tav[1] << 19 | tav[0] << 23;
                    let (n, s, f) = opts[(ask_args(ch, t, 10, a1, a2) as usize).min(2)];
                    let rec = &mut self.heap.recs[i];
                    rec[7] = n as u8;
                    rec[8] = s as i8 as u8;
                    heap::w16(rec, 9, f as u16);
                    self.pay(h, f);
                    note(ev, 36, 5, 0, 0, 0);
                }
                0 => {
                    let (rr, q, n, s, f) = (r[5] as i32, r[6] as i8 as i32, r[7] as i32, r[8] as i8 as i32, heap::r16(&r, 9) as i32);
                    // rules-39 §6: music(0x1D) draws first; the favour loop runs over places 0..3 (the loop index, the
                    // first four cities)
                    let song = self.song(0x1D);
                    let people: Vec<usize> = (0..4).flat_map(|l| self.at_loc(l)).collect();
                    let pay = if rr < n && s < q {
                        for p in &people {
                            let v = 2 + self.ri(10);
                            self.favour_increase(h, *p, v);
                        }
                        (100 + self.ri(100)) * f / 100
                    } else if n < rr && q < s {
                        for p in &people {
                            let v = 2 + self.ri(10);
                            self.favour_decrease(h, *p, v);
                        }
                        0
                    } else {
                        (80 + self.ri(40)) * f / 100
                    };
                    self.add_cash(h, pay as u16 as i32);
                    let outcome = if rr < n && s < q { 2 } else if n < rr && q < s { 0 } else { 1 };
                    ev.push(Event::PlotNote { kind: 36, id: outcome, a: r[4] as i32, b: pay as u16 as i32, c: song as i32 });
                    self.history(h, 3, n as u8, s as u8);
                    del(self);
                }
                _ => {}
            },
            37 => {
                let mut other = 0;
                let win = match r[4] {
                    0 => r[7] <= self.cities[r[5] as usize].price(r[6] as usize),
                    1 => self.persons[h].life() > 14,
                    _ => {
                        let w = self.r(50) < 100;
                        other = self.r(9) as i32;
                        w
                    }
                };
                let s = heap::r16(&r, 8) as i32;
                if win { self.add_cash(h, s) } else { self.pay(h, s) }
                ev.push(Event::PlotNote { kind: 37, id: r[4], a: win as i32 | other << 1, b: r[5] as i32 | (r[6] as i32) << 8, c: s });
                del(self);
            }
            38 => {
                let camp = r[2] as usize;
                match (c, r[5]) {
                    (1, 0) => {
                        // the arrest (0x885C6): submit or flee, the same fine either way (rules-13 §2.6)
                        let a = ask(ch, t, 11).min(1) as i32;
                        let f = self.standing(h, 50);
                        self.pay(h, f);
                        ev.push(Event::PlotNote { kind: 38, id: 2, a, b: f, c: 0 });
                        del(self);
                    }
                    (1, _) => {
                        let tot: u32 = (0..4).map(|k| self.props[camp].troops(k) as u32).sum();
                        if tot == 0 {
                            note(ev, 38, 3, camp as i32, 0, 0);
                            return del(self);
                        }
                        let n = ask_args(ch, t, 10, tot.min(99) as i32, r[4] as i32).min(tot);
                        if n == 0 {
                            note(ev, 38, 4, 0, 0, 0);
                            return del(self);
                        }
                        note(ev, 38, 5, 0, 0, 0);
                        for k in 0..n as usize {
                            let ty = k % 4;
                            if self.props[camp].troops(ty) > 0 {
                                let v = self.props[camp].troops(ty) - 1;
                                self.props[camp].set_troops(ty, v);
                                self.heap.recs[i][7 + ty] += 1;
                            }
                        }
                        // +6 stores the requested r; +7..+10 are write-only (rules-40 §19)
                        self.heap.recs[i][6] = n as u8;
                    }
                    (0, _) => {
                        let n = r[6] as usize;
                        let mut lost = 0u32;
                        for k in 0..n {
                            let ty = k % 4;
                            if self.r(100) < 65 {
                                let v = (self.props[camp].troops(ty) as u32 + 1).min(150);
                                self.props[camp].set_troops(ty, v as u8);
                            } else {
                                lost += 1;
                            }
                        }
                        let place = self.r(3) as i32;
                        let mut qs = [0i32; 3];
                        for (k, g) in [11, 12, 13].into_iter().enumerate() {
                            let q = lost * (4 + self.r(18)) + self.r(25);
                            self.add_goods(camp, g, q as u16);
                            qs[k] = q as i32;
                        }
                        let epithet = self.r(18) as i32;
                        let nick = self.r(10) as i32;
                        ev.push(Event::PlotNote { kind: 38, id: 0, a: camp as i32, b: r[4] as i32, c: lost as i32 | place << 8 | nick << 12 | epithet << 16 });
                        ev.push(Event::PlotNote { kind: 38, id: 1, a: qs[0], b: qs[1], c: qs[2] });
                        note(ev, 38, 12, nick, epithet, 0); // the signature 0xA8A77
                        del(self);
                    }
                    _ => {}
                }
            }
            _ => unreachable!(),
        }
    }

    /// Ticks of the sub-plots 39..43 (`subplot_tick`).
    pub(super) fn tick_39_43(&mut self, i: usize, ch: &mut dyn Choices, ev: &mut Vec<Event>) {
        let r = self.heap.recs[i].clone();
        let (t, h, c) = (r[0], r[1] as usize, r[3]);
        let del = |st: &mut State| st.heap.delete(i);
        match t {
            39 => {
                let p = heap::r16(&r, 7) as i32;
                self.pay(h, p);
                ev.push(Event::PlotNote { kind: 39, id: 0, a: heap::r16(&r, 5) as i32, b: r[4] as i32 | (p << 8), c: (c == 0) as i32 });
                if c == 0 {
                    del(self);
                }
            }
            40 => match c {
                1 => {
                    // step 10: arg = hours + 2 (0xA63D8 on the first ask, 0xA66AD on a repeat),
                    // arg2 = profession | title << 4 | surname << 5 | city << 9 | repeat << 13
                    let who = r[4] as i32 | (r[5] as i32) << 4 | (r[6] as i32) << 5 | (r[8] as i32) << 9;
                    let mut hours = self.r(10) as i32 + 2;
                    // ponytail: the dialog repeats until the player picks line 2; capped at 50
                    // repeats so an always-0 `Choices` cannot hang the sim.
                    for k in 0..50 {
                        if ask_args(ch, t, 10, hours, who | ((k > 0) as i32) << 13) >= 2 {
                            break;
                        }
                        hours = self.r(10) as i32 + 2;
                    }
                    let g = self.r(15) as u8;
                    self.heap.recs[i][7] = g;
                    if ask_arg(ch, t, 11, g as i32) != 0 {
                        note(ev, 40, 2, r[4] as i32, 0, 0);
                        return del(self);
                    }
                    let a = self.fy(1500);
                    // counter-offer spinner 0..9999 (rules-13 §2.8), stored as a u16
                    let o = if ask_args(ch, t, 12, a, g as i32) == 0 { a } else { ask(ch, t, 13).min(9999) as i32 };
                    heap::w16(&mut self.heap.recs[i], 9, o as u16);
                    // 0xA6AA9 accepted (3), 0xA6A23 refused (4, the title)
                    if (a as i64) * (self.r(100) as i64) >= 100 * o as i64 {
                        note(ev, 40, 4, r[5] as i32, 0, 0);
                        del(self);
                    } else {
                        note(ev, 40, 3, 0, 0, 0);
                    }
                }
                0 => {
                    let o = heap::r16(&r, 9) as i32;
                    self.pay(h, o);
                    ev.push(Event::PlotNote { kind: 40, id: 0, a: r[7] as i32, b: o, c: 0 });
                    let x = 5 + self.r(10);
                    self.skill_up(h, r[7] as usize, x);
                    del(self);
                }
                _ => {}
            },
            41 => {
                let b = r[2] as usize;
                if c == 0 || !self.props[b].has_residence() || self.props[b].owner() as usize != h {
                    return del(self);
                }
                let cost = self.fy(1000);
                // step 11: arg2 = -1 without a find, else find | answer << 4 | branch << 8 (the reaction
                // 0x9E8DF / 0x9E90E opens that dialog)
                let mut find = -1;
                if self.r(100) < 60 {
                    let f = self.r(15) as i32;
                    let a = ask_args(ch, t, 10, f, b as i32) == 1;
                    if a {
                        let x = self.r(8);
                        let city = self.props[b].loc() as usize;
                        self.wealth_up(city, x);
                    }
                    find = f | (a as i32) << 4 | (b as i32) << 8;
                }
                if ask_args(ch, t, 11, cost, find) != 0 {
                    return del(self);
                }
                self.pay(h, cost);
            }
            42 => match c {
                7 => {
                    // 0x97480: seat | greeting << 4 | attendees << 8, title | city << 4; then quote and reaction
                    // pairs, then 0x9844B
                    let greet = self.r(5) as i32;
                    let att = self.r(20) as i32;
                    let seat = self.r(3) as i32;
                    note(ev, 42, 1, seat | greet << 4 | att << 8, r[4] as i32 | (r[5] as i32) << 4, 0);
                    let n = 1 + self.r(3);
                    for _ in 0..n {
                        let q = self.r(10) as i32;
                        let re = self.r(11) as i32;
                        note(ev, 42, 2, q, re, 0);
                    }
                    note(ev, 42, 3, 0, 0, 0);
                }
                6 => {
                    note(ev, 42, 4, r[4] as i32, 0, 0);
                    // rules-46 §3: J among the computer clergy (one rand(n), none without any), then rand(100) always;
                    // the invitation names the next title (title + rand(3)) mod 4, then one rand(4) per person there
                    let clergy: Vec<usize> = self.computers().filter(|&x| self.persons[x].church()).collect();
                    let j = (!clergy.is_empty()).then(|| clergy[self.r(clergy.len() as u32) as usize]);
                    let roll = self.r(100);
                    if let Some(j) = j.filter(|_| roll < 40) {
                        let tt = (r[4] as u32 + self.r(3)) % 4;
                        note(ev, 42, 5, tt as i32, j as i32, 0);
                        for p in self.at_loc(r[5]) {
                            let v = self.ri(4);
                            self.favour_increase(h, p, v);
                        }
                        del(self);
                    } else {
                        note(ev, 42, 6, 0, 0, 0);
                    }
                }
                0 => del(self),
                _ => {}
            },
            43 => self.card_game(i, ch, ev),
            _ => unreachable!(),
        }
    }

    /// Ticks of the sub-plots 44..49 and the default (`subplot_tick`).
    pub(super) fn tick_44_49(&mut self, i: usize, ch: &mut dyn Choices, ev: &mut Vec<Event>) {
        let r = self.heap.recs[i].clone();
        let (t, h, c) = (r[0], r[1] as usize, r[3]);
        let del = |st: &mut State| st.heap.delete(i);
        match t {
            44 => {
                let x = r[4] as usize;
                if c == 0 {
                    if r[6] == 15 {
                        self.add_cash(h, heap::r32(&r, 7) as i32);
                    }
                    ev.push(Event::PlotNote { kind: 44, id: if r[6] == 15 { 2 } else { 3 }, a: x as i32, b: heap::r32(&r, 7) as i32, c: 0 });
                    del(self);
                } else if self.persons[x].loc() != r[5] || self.persons[x].idx() != r[6] {
                    // toppled: the office is named as it was (+5 location, +6 index)
                    ev.push(Event::PlotNote { kind: 44, id: 1, a: x as i32, b: r[5] as i32, c: r[6] as i32 });
                    self.heap.recs[i][6] = 15;
                    self.heap.recs[i][3] = 1;
                } else {
                    ev.push(Event::PlotNote { kind: 44, id: 0, a: x as i32, b: 0, c: 0 });
                }
            }
            45 => match c {
                1 => {
                    let mut opts = vec![];
                    let (mut fees, mut looks) = (0i32, r[5] as i32);
                    for k in 0..3 {
                        let rank = self.r(3) as i32;
                        let g = self.ri(5);
                        let f = self.ri(10) + (4 - g) * 50 + 100;
                        opts.push((g, f));
                        fees |= f << (9 * k);
                        looks |= (rank | g << 2) << (8 + 5 * k);
                    }
                    let (g, f) = opts[(ask_args(ch, t, 10, fees, looks) as usize).min(2)];
                    self.heap.recs[i][6] = g as u8;
                    heap::w16(&mut self.heap.recs[i], 7, f as u16);
                    self.pay(h, f);
                    note(ev, 45, 5, f, 0, 0);
                }
                0 => {
                    let (g, f) = (r[6] as i32, heap::r16(&r, 7) as i32);
                    let people = self.at_loc(r[4]);
                    let pay = match g * 3 / 5 {
                        0 => {
                            let p = (110 + self.ri(190)) * f / 100;
                            for x in &people {
                                let v = 2 + self.ri(10);
                                self.favour_increase(h, *x, v);
                            }
                            p
                        }
                        1 => (100 + self.ri(20)) * f / 100,
                        _ => {
                            let p = (20 + self.ri(100)) * f / 100;
                            for x in &people {
                                let v = 2 + self.ri(10);
                                self.favour_decrease(h, *x, v);
                            }
                            p
                        }
                    };
                    self.add_cash(h, pay);
                    ev.push(Event::PlotNote { kind: 45, id: (g * 3 / 5).min(2) as u8, a: r[5] as i32, b: pay, c: 0 });
                    del(self);
                }
                _ => {}
            },
            46 => self.revolt_tick(i, ch, ev),
            47 => {
                let (city, g, q) = (r[4] as usize, r[5] as usize, heap::r16(&r, 6) as u32);
                let sold = if g < GOODS { self.cities[city].sold(g) } else { 0 };
                if sold < q {
                    self.pay(h, heap::r32(&r, 12) as i32);
                    ev.push(Event::PlotNote { kind: 47, id: 0, a: g as i32, b: city as i32, c: heap::r32(&r, 12) as i32 });
                    del(self);
                } else {
                    self.add_cash(h, heap::r32(&r, 8) as i32);
                    ev.push(Event::PlotNote { kind: 47, id: 1, a: heap::r32(&r, 8) as i32, b: 0, c: (c == 0) as i32 });
                    if c == 0 {
                        del(self);
                    }
                }
            }
            48 => {
                let (b, n) = (r[2] as usize, r[4]);
                let city = self.props[b].loc() as i32;
                if c == 4 {
                    if self.props[b].trans(KARREN) < n {
                        ev.push(Event::PlotNote { kind: 48, id: 0, a: self.props[b].trans(KARREN) as i32, b: city, c: 0 });
                        return del(self);
                    }
                    let v = self.props[b].trans(KARREN) - n;
                    self.props[b].set_trans(KARREN, v);
                    self.add_cash(h, heap::r32(&r, 5) as i32);
                    ev.push(Event::PlotNote { kind: 48, id: 1, a: n as i32, b: city, c: heap::r32(&r, 5) as i32 });
                } else if self.r(100) < 10 {
                    ev.push(Event::PlotNote { kind: 48, id: 2, a: n as i32, b: city, c: 0 });
                    del(self);
                } else {
                    ev.push(Event::PlotNote { kind: 48, id: 3, a: heap::r32(&r, 5) as i32, b: n as i32 | city << 8, c: (c == 0) as i32 });
                    if c == 0 {
                        if self.props[b].kind() == KIND_BRANCH && self.props[b].owner() as usize == h {
                            self.add_transporters(b, KARREN, n, 100);
                        }
                        del(self);
                    }
                }
            }
            49 => {
                if r[4] == 0 {
                    // draw order of the original (rules-13 §2.17): prize, second place, first place
                    let x = self.fy(200);
                    let d1 = self.r(3) as i32;
                    let d2 = self.r(3) as i32;
                    self.add_cash(h, x);
                    ev.push(Event::PlotNote { kind: 49, id: 0, a: 1 + d2, b: 4 + d1, c: x });
                } else if let Some(x) = self.pick_cp(Some(0), Some(false)) {
                    let f = (self.persons[x].favour(h) as i32 / 21).min(4);
                    let b = ask_args(ch, t, 10, x as i32, f).min(9999) as i32;
                    let ok = 2000 * f + b >= 10000;
                    ev.push(Event::PlotNote { kind: 49, id: if ok { 3 } else { 2 }, a: x as i32, b, c: 0 });
                    if ok {
                        self.pay(h, b);
                        self.add_cash(x, b);
                        let v = 5 + self.r(10);
                        self.skill_up(h, 1, v);
                        for idx in 0..5 {
                            if let Some(p) = self.holder(0, idx) {
                                let v = self.ri(10);
                                self.favour_increase(h, p, v);
                            }
                        }
                    }
                } else {
                    ev.push(Event::PlotNote { kind: 49, id: 1, a: 0, b: 0, c: 0 });
                }
                del(self);
            }
            _ => {
                if c == 0 {
                    del(self);
                }
            }
        }
    }

    /// 17+4 (type 43), start and every later year.
    pub(super) fn card_game(&mut self, i: usize, ch: &mut dyn Choices, ev: &mut Vec<Event>) {
        let (h, x, c) = (self.heap.recs[i][1] as usize, self.heap.recs[i][4] as usize, self.heap.recs[i][3]);
        // 0xAF981 no-show (0), 0xA2841 declined (1), the deal (2), 0xA2ACB rematch agreed (3)
        if c == 0 && self.r(100) < 50 {
            note(ev, 43, 0, x as i32, 0, 0);
            return self.heap.delete(i);
        }
        let tavern = self.heap.recs[i][5] as i32;
        // stake spinner 0..9999 (rules-13 §2.11)
        let s = ask_args(ch, 43, 10, tavern, x as i32 | (c as i32) << 8).min(9999) as i32;
        if s == 0 {
            note(ev, 43, 1, x as i32, 0, 0);
            return self.heap.delete(i);
        }
        let mut deck: Vec<i32> = (0..52).map(|i| if i % 13 < 9 { i % 13 + 2 } else { 11 }).collect();
        for _ in 0..200 {
            let (a, b, cc) = (self.r(52) as usize, self.r(52) as usize, self.r(52) as usize);
            let old = deck[a];
            deck[a] = deck[b];
            deck[b] = deck[cc];
            deck[cc] = old;
        }
        let pair = |a: i32, b: i32| if a + b == 22 { 21 } else { a + b };
        let mut xt = pair(deck[0], deck[1]);
        let mut ht = pair(deck[2], deck[3]);
        let mut next = 4;
        while (21 - xt) * 13 > 95 && next < 52 {
            xt += deck[next];
            next += 1;
        }
        note(ev, 43, 2, x as i32, next as i32 - 4, 0);
        while ht < 21 && next < 52 && ask_args(ch, 43, 11, ht, x as i32) == 0 {
            ht += deck[next];
            next += 1;
        }
        let human_won = !((xt > 21 && ht > 21) || xt == ht) && !(xt <= 21 && (ht > 21 || ht < xt));
        if (xt > 21 && ht > 21) || xt == ht {
        } else if xt <= 21 && (ht > 21 || ht < xt) {
            self.add_cash(x, s);
            self.pay(h, s);
        } else {
            self.add_cash(h, s);
            self.pay(x, s);
        }
        ev.push(Event::Cards { mine: ht as u8, theirs: xt as u8, x: x as u8 });
        if ask_args(ch, 43, 12, human_won as i32, x as i32) == 0 {
            note(ev, 43, 3, x as i32, 0, 0);
            self.heap.recs[i][3] = 1;
        } else {
            note(ev, 43, 1, x as i32, 0, 0);
            self.heap.delete(i);
        }
    }

    /// Peasant revolt (type 46).
    fn revolt_tick(&mut self, i: usize, ch: &mut dyn Choices, ev: &mut Vec<Event>) {
        let r = self.heap.recs[i].clone();
        let (h, x, k, c) = (r[1] as usize, r[4] as usize, r[5] as u32, r[3]);
        let castles: Vec<usize> = self.props_of(h, KIND_CASTLE).collect();
        match c {
            3 => {
                let s: u32 = castles.iter().map(|&p| (0..4).map(|t| self.props[p].troops(t) as u32).sum::<u32>()).sum();
                let gather = 3 * k as i32 + 1 + self.r(3) as i32;
                ev.push(Event::PlotNote { kind: 46, id: if s == 0 { 4 } else { 0 }, a: gather, b: 0, c: 0 });
                let n = if s == 0 { 0 } else { ask_args(ch, 46, 10, s as i32, x as i32 | (r[5] as i32) << 8).min(s) };
                // 0xAB16C (5; also after 0xAB0CE, the S = 0 case shares the n = 0 path), 0xAB199 (6)
                if n == 0 {
                    note(ev, 46, 5, x as i32, 0, 0);
                    self.favour_decrease(h, x, 10);
                    return self.heap.delete(i);
                }
                note(ev, 46, 6, k as i32, 0, 0);
                // +6 is a u16; +8..+11 cleared; per castle the shares, then extras from that castle while the
                // signed remainder is positive, one rand(4) each (rules-40 §20)
                heap::w16(&mut self.heap.recs[i], 6, n as u16);
                self.heap.recs[i][8..12].fill(0);
                let mut rem: i64 = 0;
                for &p in &castles {
                    for t in 0..4 {
                        let cnt = self.props[p].troops(t) as u32;
                        let take = cnt * n / s;
                        rem += (cnt * n % s) as i64;
                        self.props[p].set_troops(t, (cnt - take) as u8);
                        // two castles of 150 men in one slot pass the byte: saturate
                        self.heap.recs[i][8 + t] = self.heap.recs[i][8 + t].saturating_add(take.min(255) as u8);
                    }
                    while rem > 0 {
                        let t0 = self.r(4) as usize;
                        let Some(t) = (0..4).map(|q| (t0 + q) % 4).find(|&t| self.props[p].troops(t) > 0) else { break };
                        let v = self.props[p].troops(t) - 1;
                        self.props[p].set_troops(t, v);
                        self.heap.recs[i][8 + t] = self.heap.recs[i][8 + t].saturating_add(1);
                        rem -= s as i64;
                    }
                }
            }
            2 => {
                if self.r(100) < 66 {
                    let place = self.r(7) as i32;
                    ev.push(Event::PlotNote { kind: 46, id: 1, a: place, b: x as i32, c: 0 });
                } else {
                    let city = 3 * k as i32 + 1 + self.r(3) as i32;
                    ev.push(Event::PlotNote { kind: 46, id: 2, a: x as i32, b: city, c: 0 });
                    for t in 0..4 {
                        let v = self.heap.recs[i][8 + t] as u32 * (60 + self.r(30)) / 100;
                        self.heap.recs[i][8 + t] = v as u8;
                    }
                }
                note(ev, 46, 8, 0, 0, 0); // 0xAE2AD
                if self.r(100) < 60 {
                    self.heap.recs[i][3] = 3;
                }
            }
            _ => {
                let n = heap::r16(&r, 6) as u32;
                let back: u32 = (0..4).map(|t| self.heap.recs[i][8 + t] as u32).sum();
                for &p in &castles {
                    for t in 0..4 {
                        while self.heap.recs[i][8 + t] > 0 && (0..4).map(|q| self.props[p].troops(q) as u32).sum::<u32>() < 150 {
                            self.heap.recs[i][8 + t] -= 1;
                            let v = self.props[p].troops(t) + 1;
                            self.props[p].set_troops(t, v);
                        }
                    }
                }
                // bug [C]: the reward 100n + 50R is shown but never paid
                let mut new_city = 0;
                if n > 19 {
                    let city = (3 * k + 1 + self.r(3)) as u8;
                    if !(0..PROPS).any(|p| self.props[p].kind() == KIND_BRANCH && self.props[p].loc() == city) {
                        self.property_create(KIND_BRANCH, city, h as u8);
                        new_city = city as i32 + 1;
                    }
                }
                ev.push(Event::PlotNote { kind: 46, id: 3, a: n as i32, b: back as i32, c: x as i32 | new_city << 8 });
                self.heap.delete(i);
            }
        }
    }
}
