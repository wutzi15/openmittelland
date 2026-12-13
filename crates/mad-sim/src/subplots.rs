//! Sub-plots ("Abenteuer", record types 32..49) and newspaper contests (record type 4)
//! (docs/re/rules-06-events.md §5, §6).
//!
//! Dialog answers come from `Ask::Plot { kind, step }`: for yes/no dialogs 0 = accept (the first
//! line), 1 = refuse; for spinners the answer is the amount; for menus the line index. Steps per
//! kind are numbered in the order the dialogs appear in the doc. Cosmetic random draws (names,
//! taverns, texts) are kept so the RNG sequence matches.

use crate::economy::*;
use crate::heap::{self, ANY};
use crate::state::*;
use crate::{Ask, Choices, Event};

fn ask(ch: &mut dyn Choices, kind: u8, step: u8) -> u32 {
    ch.ask(&Ask::Plot { kind, step, arg: 0, arg2: 0 })
}
fn ask_arg(ch: &mut dyn Choices, kind: u8, step: u8, arg: i32) -> u32 {
    ch.ask(&Ask::Plot { kind, step, arg, arg2: 0 })
}
fn ask_args(ch: &mut dyn Choices, kind: u8, step: u8, arg: i32, arg2: i32) -> u32 {
    ch.ask(&Ask::Plot { kind, step, arg, arg2 })
}
fn yes(ch: &mut dyn Choices, kind: u8, step: u8) -> bool {
    ask(ch, kind, step) == 0
}
/// A sub-plot text with values (rules-13 §2); the ids per kind are listed in the app's `describe`.
fn note(ev: &mut Vec<Event>, kind: u8, id: u8, a: i32, b: i32, c: i32) {
    ev.push(Event::PlotNote { kind, id, a, b, c });
}

impl State {
    /// `person_pick_random(loc, clergy, any, computer)`: uniform among computer persons at `loc`
    /// (None = anywhere) with the clergy flag `clergy` (None = either). None if nobody qualifies.
    fn pick_cp(&mut self, loc: Option<u8>, clergy: Option<bool>) -> Option<usize> {
        let pool: Vec<usize> = self
            .computers()
            .filter(|&x| loc.is_none_or(|l| self.persons[x].loc() == l) && clergy.is_none_or(|c| self.persons[x].church() == c))
            .collect();
        if pool.is_empty() {
            return None;
        }
        Some(pool[self.r(pool.len() as u32) as usize])
    }

    fn at_loc(&self, l: u8) -> Vec<usize> {
        (0..PERSONS).filter(|&p| self.persons[p].used() && self.persons[p].loc() == l).collect()
    }

    fn rec(&mut self, t: u8, h: usize, key: u8, counter: u8) -> Option<usize> {
        self.heap.alloc(t, h as u8, key, counter)
    }

    /// §5.1 starter k = 0..16 for human h.
    pub fn subplot_start(&mut self, h: usize, k: u32, ch: &mut dyn Choices, ev: &mut Vec<Event>) {
        // the dialogs print into the turn-end window after the lines so far (rules-13)
        ch.show(ev);
        let hb = h as u8;
        let t = 32 + k as u8 + (k >= 3) as u8; // 0..2 → 32..34, 3.. → 36..49 (35 unused)
        if t != 37 && self.heap.has(t, hb) {
            return;
        }
        if t == 46 && self.heap.find(46, ANY, ANY).is_some() {
            return;
        }
        let started = if matches!(t, 32..=34 | 36..=39) {
            self.start_32_39(h, t, ch, ev)
        } else {
            self.start_40_49(h, t, ch, ev)
        };
        if started {
            ev.push(Event::SubPlot { person: hb, kind: t, step: 0xFF });
        }
    }

    /// Handler for sub-plot record `i` (types 32..49) after the turn-end countdown.
    pub fn subplot_tick(&mut self, i: usize, ch: &mut dyn Choices, ev: &mut Vec<Event>) {
        ch.show(ev);
        let r = self.heap.recs[i].clone();
        let (t, h, c) = (r[0], r[1] as usize, r[3]);
        ev.push(Event::SubPlot { person: h as u8, kind: t, step: c });
        match t {
            32..=34 => self.tick_32_34(i, ch, ev),
            36..=38 => self.tick_36_38(i, ch, ev),
            39..=43 => self.tick_39_43(i, ch, ev),
            _ => self.tick_44_49(i, ch, ev),
        }
    }

    // ---- §6 newspaper contests ----

    /// Year-end contest announcement (0x19480).
    pub fn contest_start(&mut self, ch: &mut dyn Choices, ev: &mut Vec<Event>) {
        if !self.opt(OPT_ADVENTURE) || self.r(5) + 1605 >= self.year as u32 || self.r(100) >= 4 || self.heap.find(4, NOBODY, ANY).is_some() {
            return;
        }
        let Some(j) = self.pick_cp(None, None) else { return };
        let Some(i) = self.heap.alloc(4, NOBODY, NONE, 2) else { return };
        self.heap.recs[i][4] = self.r(10) as u8;
        self.heap.recs[i][5] = j as u8;
        for d in 0..5 {
            self.heap.recs[i][6 + d] = (3 * d as u32 + self.r(3)) as u8;
        }
        let fee = self.fy(1000) as u32;
        heap::w32(&mut self.heap.recs[i], 0x47, fee);
        let paper = self.r(6) as u8;
        let goods: [u8; 5] = std::array::from_fn(|d| self.heap.recs[i][6 + d] % 15);
        let mut slot = 0;
        for h in self.humans().take(6).collect::<Vec<_>>() {
            let mask = (ch.ask(&Ask::ContestEntry { person: h as u8, fee: fee as i32, goods, paper }) & 0x1F) as u8;
            // 0x9A3FA (0) / 0x9A437 (1)
            note(ev, 4, (mask != 0) as u8, h as i32, 0, 0);
            if mask == 0 {
                continue;
            }
            self.heap.recs[i][0x0B + slot] = h as u8;
            self.heap.recs[i][0x29 + slot] = mask;
            self.pay(h, (fee * mask.count_ones()) as i32);
            slot += 1;
        }
        if slot == 0 {
            ev.push(Event::ContestStart { city: 0, judge: 0, cancelled: true });
            return self.heap.delete(i);
        }
        ev.push(Event::ContestStart { city: self.heap.recs[i][4], judge: self.heap.recs[i][5], cancelled: false });
        // every remaining slot: the pick (0xFF if none) and its rand(32), no break (rules-40 §21)
        for s in slot..30 {
            self.heap.recs[i][0x0B + s] = self.pick_cp(None, None).map_or(NONE, |p| p as u8);
            self.heap.recs[i][0x29 + s] = self.r(32) as u8;
        }
    }

    /// Contest resolution at the next year end (0x19890).
    pub fn contest_resolve(&mut self, ev: &mut Vec<Event>) {
        let Some(i) = self.heap.find(4, NOBODY, ANY) else { return };
        let r = self.heap.recs[i].clone();
        let j = r[5] as usize;
        let fee = heap::r32(&r, 0x47) as i32;
        for d in 0..5 {
            let g = r[6 + d] as usize;
            let mut scores: Vec<(i64, usize)> = vec![];
            for s in 0..30 {
                let e = r[0x0B + s] as usize;
                if e >= PERSONS || r[0x29 + s] & (1 << d) == 0 {
                    continue;
                }
                let best = self
                    .props_of(e, KIND_BRANCH)
                    .map(|b| self.cities[self.props[b].loc() as usize].yield_(g) as i64 * self.effective_skill(b, g) as i64)
                    .max()
                    .unwrap_or(0);
                scores.push((self.persons[j].favour(e) as i64 * best, s));
            }
            // judged when a human entered the discipline, whatever the scores (rules-13 §3.2)
            if !scores.iter().any(|&(_, s)| self.persons[r[0x0B + s] as usize].human()) {
                continue;
            }
            // strictly greater wins, ties to the lower slot
            scores.sort_by_key(|&(v, s)| (-v, s));
            let places: Vec<usize> = scores.iter().filter(|x| x.0 > 0).take(3).map(|x| r[0x0B + x.1] as usize).collect();
            for (k, &p) in places.iter().enumerate().rev() {
                self.add_cash(p, [4, 3, 2][k] * fee);
            }
            ev.push(Event::Contest { discipline: d as u8, good: g as u8, fee, winners: places.iter().map(|&p| p as u8).collect(), city: r[4], judge: j as u8, first: ev.iter().all(|e| !matches!(e, Event::Contest { .. })), last: false });
        }
        if let Some(Event::Contest { last, .. }) = ev.iter_mut().rev().find(|e| matches!(e, Event::Contest { .. })) {
            *last = true;
        }
        self.heap.delete(i);
    }
}

mod start;
mod tick;

#[cfg(test)]
mod tests;
