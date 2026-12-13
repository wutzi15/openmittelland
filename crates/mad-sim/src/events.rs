//! Events (docs/re/rules-06-events.md §2-§4): city disasters, divine events, world fate, the
//! 100 fate events. Sub-plots (§5) and contests (§6) live in `subplots.rs`.

use crate::economy::*;
use crate::heap::{self, ANY};
use crate::state::*;
use crate::Event;

/// Disaster table `0x84B34` (§2): pop % max, wealth factor, goods kept %, wood %, stone %.
const DISASTER: [(u32, u32, u32, u32, u32); 4] = [(25, 4, 70, 60, 80), (20, 3, 75, 75, 85), (40, 2, 85, 90, 90), (20, 3, 90, 75, 80)];
/// Perishable goods (`0x84BDD`, fate event 31).
const PERISHABLE: [usize; 9] = [0, 1, 3, 4, 5, 8, 10, 11, 13];
/// Residence base values `0x86698` (§4 helpers).
const RB: [i64; 10] = [500, 1200, 2500, 4000, 6000, 8000, 11000, 15000, 19000, 25000];

impl State {
    /// A life gain (rules-72 §2): byte add (a wrapped life 252..255 can pass 255 and land on 0..4), then above 100
    /// unsigned → 100.
    pub fn life_gain(&mut self, p: usize, x: u8) {
        let l = self.persons[p].life().wrapping_add(x);
        self.persons[p].set_life(if l > 100 { 100 } else { l });
    }

    pub fn skill_up(&mut self, p: usize, g: usize, x: u32) {
        let v = (self.persons[p].skill(g) as u32 + x).min(150);
        self.persons[p].set_skill(g, v as u8);
    }
    pub fn skill_down(&mut self, p: usize, g: usize, x: u32) {
        let v = (self.persons[p].skill(g) as i32 - x as i32).max(50);
        self.persons[p].set_skill(g, v as u8);
    }
    pub fn wealth_up(&mut self, c: usize, x: u32) {
        let v = (self.cities[c].wealth() as u32 + x).min(99);
        self.cities[c].set_wealth(v as u8);
    }
    pub fn wealth_down(&mut self, c: usize, x: u32) {
        let v = (self.cities[c].wealth() as i32 - x as i32).max(0);
        self.cities[c].set_wealth(v as u8);
    }
    /// `pick_property(kind, owner)` (0x42B90): one RNG call, none (and no call) without property.
    pub fn pick_property(&mut self, kind: u8, owner: usize) -> Option<usize> {
        let v: Vec<usize> = self.props_of(owner, kind).collect();
        if v.is_empty() {
            return None;
        }
        let p = v[self.r(v.len() as u32) as usize];
        self.last_pick = self.props[p].loc();
        Some(p)
    }
    fn year_gate(&mut self) -> bool {
        self.r(6) + 1605 <= self.year as u32
    }
    /// `Fy(k)` (§0).
    pub fn fy(&mut self, k: u32) -> i32 {
        (((70 + self.r(60)) * (self.year as u32 - 1570) * k) / 3000 + 1) as i32
    }

    /// Residence value V (0x44230).
    pub fn residence_value_of(&self, branch: usize) -> i64 {
        let p = &self.props[branch];
        self.residence_value_word(p.loc() as usize, p.residence())
    }

    /// V of residence word `r` in city `city` (0 for none).
    pub fn residence_value_word(&self, city: usize, r: u16) -> i64 {
        if r == 0xFFFF || city >= CITIES {
            return 0;
        }
        let c = &self.cities[city];
        // a level index >= 10 is outside RB (unreachable in play, rules-40 §13); clamped.
        let rb = RB[((r & 0x1F) as usize).min(9)];
        let v0 = (((r >> 8) as i64) + 150) * ((c.building_level() as i64 + 550) * rb / 600) / 250;
        let mut v = v0;
        if r & 0x40 != 0 {
            v += v0 / 10;
        }
        if r & 0x20 != 0 {
            v += v / 5;
        }
        if r & 0x80 != 0 {
            v += v / 3;
        }
        (c.wealth() as i64 + 150) * v / 200
    }

    // ---- §2 disasters ----

    pub fn disaster(&mut self, ev: &mut Vec<Event>) {
        let c = self.r(10) as usize;
        let mask = self.cities[c].fire();
        if self.cities[c].population() <= 1499 || mask & 0x80 != 0 || mask & 0x0F == 0 {
            return;
        }
        let d = loop {
            let d = self.r(4);
            if mask & (1 << d) != 0 {
                break d as usize;
            }
        };
        self.cities[c].set_fire(mask | 0x80);
        if let Some(i) = self.heap.alloc(2, NOBODY, c as u8, 0x83) {
            let y = self.year;
            let r = &mut self.heap.recs[i];
            r[4] = d as u8;
            r[5] = (d != 2) as u8;
            heap::w16(r, 6, y);
        }
        let variant = self.r(2) as u8;
        let (tp, tw, keep, wood, stone) = DISASTER[d];
        let pop = self.cities[c].population();
        let mut l = (self.r(tp) as u64 * pop as u64 / 100) as u32 + 10;
        if l + 1010 > pop {
            l = pop - 1000;
        }
        self.cities[c].set_population(pop - l);
        let adj = self.r(tw);
        let x = (adj * (3 + self.r(7))) as u8;
        self.wealth_down(c, x as u32);
        ev.push(Event::Disaster { city: c as u8, kind: d as u8, variant, lost: l, adj: adj as u8 });
        for p in 0..PERSONS {
            if !self.persons[p].used() {
                continue;
            }
            let mut loss = 0i64;
            let mut goods = false;
            let mut hit = false;
            for b in self.props_of(p, KIND_BRANCH).filter(|&b| self.props[b].loc() as usize == c).collect::<Vec<_>>() {
                hit = true;
                for g in 0..GOODS {
                    let old = self.props[b].stock(g) as u32;
                    goods |= old > 0;
                    let new = old * keep / 100;
                    self.props[b].set_stock(g, new as u16);
                    loss += (old - new) as i64 * self.cities[c].price(g) as i64;
                }
                let ow = self.props[b].wood() as u32;
                let nw = ow * (wood + self.r(10)) / 100;
                let os = self.props[b].stone() as u32;
                let ns = os * (stone + self.r(10)) / 100;
                self.props[b].set_wood(nw as u16);
                self.props[b].set_stone(ns as u16);
                loss += (ow - nw) as i64 * self.cities[c].level_a() as i64 + (os - ns) as i64 * self.cities[c].level_b() as i64;
                if self.persons[p].human() && (d == 1 || d == 2) {
                    self.history(p, if d == 2 { 6 } else { 7 }, c as u8, 0);
                }
            }
            if hit && self.persons[p].human() {
                ev.push(Event::DisasterBranches { person: p as u8, goods });
            }
            if loss > 0 && self.persons[p].insurance() & 1 != 0 {
                if self.persons[p].human() {
                    ev.push(Event::DisasterInsured { person: p as u8, loss: loss as i32 });
                }
                self.add_cash(p, loss as i32);
            }
        }
    }

    /// §2 aftermath, type-2 records at year end (world record loop).
    pub fn disaster_aftermath(&mut self) {
        for i in self.heap.all(2, NOBODY, ANY) {
            let c = self.heap.recs[i][2] as usize;
            let d = self.heap.recs[i][4];
            let r = &mut self.heap.recs[i];
            r[3] = r[3].wrapping_sub(1);
            if r[3] & 0x80 != 0 {
                r[3] &= 0x7F;
                continue;
            }
            // rules-74 §2.3: `rand(10)` always, also when the counter just reached 0; a hit at 0 extends it
            if self.r(10) < 2 {
                if d == 2 {
                    // `IMUL r32` then unsigned `DIV`: wraps above 45 210 182 (rules-74 §2.3)
                    let p = self.cities[c].population().wrapping_mul(95) / 100;
                    self.cities[c].set_population(p);
                }
                if self.cities[c].population() < 1000 {
                    self.cities[c].set_population(1000);
                } else {
                    self.heap.recs[i][3] = self.heap.recs[i][3].wrapping_add(1);
                }
            }
            if self.heap.recs[i][3] == 0 {
                let f = self.cities[c].fire() & 0x7F;
                self.cities[c].set_fire(f);
                self.heap.delete(i);
            }
        }
    }

    // ---- §3 ----

    /// §3.1 divine event (0x59940).
    pub fn divine(&mut self, ev: &mut Vec<Event>) {
        let f = self.globals.d(ga::TURN_FLAGS) | 0x08;
        self.globals.set_d(ga::TURN_FLAGS, f);
        let mut k = self.r(11);
        let mut mad = None;
        let (mut city, mut illness) = (0xFFu8, 0u8);
        if k == 3 {
            let c = self.r(10) as u8;
            city = c;
            mad = self.pick_computer(Some(c));
            if mad.is_none() {
                k = 2;
            }
        }
        let located = |st: &State, c: usize| (0..PERSONS).filter(|&p| st.persons[p].used() && st.persons[p].loc() as usize == c).collect::<Vec<_>>();
        match k {
            0 => {
                let c = self.r(10) as usize;
                city = c as u8;
                let x = 5 + self.r(10);
                self.wealth_up(c, x);
            }
            1 | 9 => {
                let c = self.r(10) as usize;
                city = c as u8;
                illness = self.r(12) as u8;
                for p in located(self, c) {
                    let l = self.persons[p].life() as i32;
                    let l = if k == 1 { if l + 5 >= 95 { 100 } else { l + 5 } } else if l - 5 < 5 { 0 } else { l - 5 };
                    self.persons[p].set_life(l as u8);
                }
            }
            2 => {
                let c = self.r(10) as usize;
                city = c as u8;
                let p = self.cities[c].population();
                self.cities[c].set_population(if p < 1100 { 1000 } else { (p as u64 * 10 / 11) as u32 });
            }
            3 => self.office_vacate(mad.unwrap()),
            4 | 5 => {
                let c = self.r(10) as u8;
                city = c;
                for i in self.heap.all(8, ANY, ANY) {
                    let r = &self.heap.recs[i];
                    if (r[4] == 0 || r[4] == 7) && self.props[r[2] as usize].loc() == c {
                        let w = if k == 4 { 0 } else { (r[5] as u32 * 2).min(99) as u8 };
                        self.heap.recs[i][5] = w;
                    }
                }
            }
            6 => {
                let c = self.r(10) as usize;
                city = c as u8;
                illness = self.r(12) as u8;
                for p in located(self, c) {
                    let g = self.r(15) as usize;
                    self.skill_up(p, g, 5);
                }
            }
            8 => {
                let a = self.r(10) as usize;
                let b = ((a as u32 + 1 + self.r(9)) % 10) as usize;
                let n = 50 + self.r(50);
                // six cosmetic draws in the original's order (rules-15 §4.1): hospitals, museums, churches of B, then of A
                let (h2, m2, c2) = (2 + self.r(3), 2 + self.r(4), 2 + self.r(5));
                let (h1, m1, c1) = (4 + self.r(3), 5 + self.r(3), 6 + self.r(3));
                ev.push(Event::Tornado { a: a as u8, b: b as u8, n, churches: [c1, c2], museums: [m1, m2], hospitals: [h1, h2] });
                let x = 5 + self.r(10);
                self.wealth_down(a, x);
                let y = 5 + self.r(10);
                self.wealth_up(b, y);
                let pa = self.cities[a].population();
                self.cities[a].set_population(pa.saturating_sub(n).max(1000));
                let pb = self.cities[b].population();
                self.cities[b].set_population(pb + n / 2 + 1);
            }
            10 => {
                for c in 0..CITIES {
                    let p = self.cities[c].price(12) / 2 + 1;
                    self.cities[c].set_price(12, p);
                }
            }
            _ => {}
        }
        ev.push(Event::Divine { kind: k as u8, city, with: mad.map_or(0xFF, |m| m as u8), illness });
    }

    /// §3.2 world fate (0x26640).
    pub fn world_fate(&mut self, ev: &mut Vec<Event>) {
        let k = self.r(5);
        let mut aux = [0u8; 2];
        match k {
            0 | 1 => {
                let g = self.r(15) as usize;
                aux[0] = g as u8;
                for c in 0..CITIES {
                    let p = self.cities[c].price(g) as u32;
                    let p = if k == 0 { (p * 3 / 2).min(99) } else { (p / 2).max(1) };
                    self.cities[c].set_price(g, p as u8);
                }
            }
            2 | 3 => {
                let c = self.r(10) as usize;
                aux[0] = c as u8;
                let x = 5 + self.r(5);
                if k == 2 { self.wealth_up(c, x) } else { self.wealth_down(c, x) }
            }
            _ => {
                aux = [self.r(10) as u8, self.r(12) as u8];
                if self.r(2) != 0 {
                    // shipments to or from c turn back: destination := byte +2, sells become deliveries.
                    // +2 is a property index (quirk, rules-40 §14: outcome-equivalent); used literally when it is a valid
                    // city, else the source branch's city (the original then reads past the city table).
                    let c = aux[0] as usize;
                    for i in self.heap.all(9, crate::heap::ANY, crate::heap::ANY) {
                        let (src, dest) = (self.heap.recs[i][2] as usize, self.heap.recs[i][10] as usize);
                        let from = (src < PROPS).then(|| self.props[src].loc() as usize);
                        if dest == c || from == Some(c) {
                            let r = &mut self.heap.recs[i];
                            r[10] = if src < CITIES { src as u8 } else { from.unwrap_or(c) as u8 };
                            if r[4] == 2 || r[4] == 3 {
                                r[4] += 2;
                            }
                        }
                    }
                    aux[1] |= 0x80;
                }
            }
        }
        ev.push(Event::WorldFate { kind: k as u8, aux });
    }
}

mod fate;

#[cfg(test)]
mod tests;
