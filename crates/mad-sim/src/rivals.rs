//! House rule `rival_traders` (ours, not in the original; docs/IMPL-GAPS.md "Extras"): computer persons with a
//! branch produce and trade goods with the human's records, so part of their wealth is earned.
//!
//! Year end (`rivals_produce`): every computer branch with an empty store and no order pending plans one
//! production order of 20 workers (10 or 5 when half the owner's net worth does not cover the cost; a human may set
//! 40 in each of four slots). It looks at every good its city yields (yield 101 or more; the houses are old ones, no
//! certificate is asked) and every city it could sell in, and takes the pair with the highest expected profit:
//! `production_estimate` units at the price the slippage curve gives there (`economy::slipped`, whether or not the
//! `slippage` rule is on), less sales tax and tithe, cart trips, toll, wages and means. Each plan books its units in
//! its market, so the next house sees that market as supplied and turns to another city or good; no plan with less
//! than a quarter of its cost as profit is made. The owner pays wages and means (`wage_cost`, `MEANS_COST`), the
//! storage the estimate needs (wood, the city's price per m²) and the carts the trip needs beyond those at home or
//! on the road (the city's cart price). The order is a type-8 record of the owner keyed by the branch, as a human's
//! settlement writes it.
//!
//! Turn start (`rivals_sell`, after the sales counters are reset, before the human's own shipments arrive; also on
//! a turn the human sits in the tower): (1) the computers' shipments of last year arrive: each meets
//! `shipment_mishaps` once, then sells at its destination (`market_sale`, less tax and tithe) and the carts return
//! home; a blocked city sends goods and carts back. (2) The production records yield `production_output` into the
//! store (`add_goods`). (3) Every computer branch ships each good it holds to the market where the whole lot pays
//! most after trip and toll (slippage curve over what is sold or shipped there this turn): its own city sells at
//! once; elsewhere a type-9 record (kind 2, carts, condition of the branch's carts) leaves with as much as the carts
//! at home take, the carts leave the branch, the trip cost and the toll are paid now (toll shares as for a human),
//! and the rest sells at home. The record is a real shipment for the year: a human's raid can take it (the
//! original's computer raids pick human victims only) and it counts into the castles' average shipment.
//!
//! Records: production type 8 with counter 1 (written after the year-end record pass, so it lives to the turn start);
//! shipments type 9 with counter `LEG` = 3, so they still read 2 at the next turn start, where the original's own
//! computer shipments (`npc_shipment`, counter 2 before the same year end's pass) read 1. With the rule off the
//! records age out through the year-end pass like any computer record. New records keep `RESERVE` heap bytes free
//! for the original's own records; without room the goods sell at home. Sales count in the cities' `sold` figures,
//! not as the human's turnover.
//!
//! The original yearly wealth drift (`init_wealth`) stays, and a replaced person starts from the office's wealth
//! again, so fortunes end with their owners; cash is capped by `add_cash` as everywhere.

use crate::economy::*;
use crate::heap::{self, ANY, HEAP_BYTES, SIZE};
use crate::state::*;

/// Counter of a computer trade shipment at creation (module doc).
const LEG: u8 = 3;
/// Heap bytes the rule never takes.
const RESERVE: usize = 2000;

/// Sales tax and tithe percent a seller pays in city c.
fn dues(st: &State, c: usize) -> i64 {
    let k = if c == 0 { 0 } else { (c - 1) / 3 };
    (st.cities[c].tax() as i64 + st.globals.b(ga::TITHE + k) as i64).min(100)
}

/// Toll for `q` units of g carted into city d (rules-02 §4.2 as in the settlement): (county castle, toll).
fn toll(st: &State, d: usize, g: usize, q: i64) -> (usize, i64) {
    let k = COUNTY[d] as usize - 10;
    (k, if d == 0 { 0 } else { st.castles[k].toll_rate as i64 * q * value(g) as i64 / 100 })
}

impl State {
    /// Branches of computer persons, in slot order.
    pub fn rival_branches(&self) -> Vec<usize> {
        (0..PROPS)
            .filter(|&b| {
                let p = &self.props[b];
                let o = p.owner() as usize;
                p.kind() == KIND_BRANCH && (p.loc() as usize) < CITIES && o < PERSONS && self.persons[o].used() && !self.persons[o].human()
            })
            .collect()
    }

    /// Live records of type t owned by a computer person whose key is a branch of that owner.
    fn rival_records(&self, t: u8) -> Vec<usize> {
        self.heap
            .all(t, ANY, ANY)
            .into_iter()
            .filter(|&i| {
                let (o, b) = (self.heap.recs[i][1] as usize, self.heap.recs[i][2] as usize);
                o < PERSONS && self.persons[o].used() && !self.persons[o].human() && b < PROPS && self.props[b].kind() == KIND_BRANCH && self.props[b].owner() as usize == o
            })
            .collect()
    }

    /// The rule's shipments on the road (counter above 1, see the module doc).
    fn rival_shipments(&self) -> Vec<usize> {
        self.rival_records(9).into_iter().filter(|&i| self.heap.recs[i][3] >= 2).collect()
    }

    fn rival_room(&self, t: u8) -> bool {
        self.heap.used_bytes() + SIZE[t as usize] as usize + RESERVE <= HEAP_BYTES
    }

    /// Year end: the computer branches order production (module doc). Nothing happens, and nothing is drawn, with
    /// the rule off.
    pub fn rivals_produce(&mut self) {
        if !self.house.rival_traders {
            return;
        }
        let blocked: Vec<bool> = (0..CITIES).map(|c| self.city_blocked(c)).collect();
        let pending: Vec<usize> = self.rival_records(8).into_iter().map(|i| self.heap.recs[i][2] as usize).collect();
        let mut on_road = [0i32; PROPS];
        for i in self.rival_shipments() {
            on_road[self.heap.recs[i][2] as usize] += self.heap.recs[i][8] as i32;
        }
        // units booked per (good, city) by this year's plans
        let mut booked = [[0u64; CITIES]; GOODS];
        for b in self.rival_branches() {
            let (p, c) = (self.props[b].owner() as usize, self.props[b].loc() as usize);
            if (0..GOODS).any(|g| self.props[b].stock(g) > 0) || pending.contains(&b) || !self.rival_room(8) {
                continue;
            }
            // half the net worth, on credit if need be: the wealth drift leaves a merchant whose city grew with a
            // negative cash figure (the branch counts the population)
            let budget = self.net_worth(p) / 2;
            // (profit, good, workers, market, units)
            let mut best: Option<(i64, usize, i32, usize, i32)> = None;
            for g in (0..GOODS).filter(|&g| self.cities[c].yield_(g) >= 101) {
                for w in [20, 10, 5] {
                    let cost = self.wage_cost(p, c, g, w) + means_needed(g, w) * MEANS_COST[g];
                    if cost > budget {
                        continue;
                    }
                    let out = self.production_estimate(b, g, w, means_needed(g, w)).clamp(0, 9999) as i64;
                    for d in (0..CITIES).filter(|&d| d == c || !(blocked[c] || blocked[d])) {
                        let city = &self.cities[d];
                        let rev = slipped(city.price(g) as u64, city.population() as u64, booked[g][d], out as u64) as i64;
                        let trip = if d == c { 0 } else { (out + 99) / 100 * TRIP_COST[KARREN] as i64 + toll(self, d, g, out).1 };
                        let profit = rev * (100 - dues(self, d)) / 100 - trip - cost as i64;
                        if profit * 4 >= cost as i64 && best.is_none_or(|x| profit > x.0) {
                            best = Some((profit, g, w, d, out as i32));
                        }
                    }
                    break; // the largest order the cash allows
                }
            }
            let Some((_, g, w, d, out)) = best else { continue };
            let m = means_needed(g, w);
            self.pay(p, self.wage_cost(p, c, g, w) + m * MEANS_COST[g]);
            booked[g][d] += out as u64;
            // storage for the goods, carts for the trip (those on the road are back before the goods ship)
            let prop = &self.props[b];
            let room = (prop.wood() as i32 + prop.stone() as i32) * 17;
            let wood = (((out - room).max(0) + 16) / 17).min(4999 - prop.wood() as i32).max(0);
            let have = prop.trans(KARREN) as i32 + on_road[b];
            let carts = if d == c { 0 } else { ((out + 99) / 100 - have).clamp(0, 99 - have.min(99)) };
            self.pay(p, wood * self.cities[c].level_a() as i32 + carts * self.cities[c].tprice(KARREN) as i32);
            let w0 = self.props[b].wood();
            self.props[b].set_wood(w0 + wood as u16);
            self.add_transporters(b, KARREN, carts as u8, 100);
            if let Some(i) = self.heap.alloc(8, p as u8, b as u8, 1) {
                self.heap.recs[i][4..7].copy_from_slice(&[g as u8, w as u8, m as u8]);
            }
        }
    }

    /// Turn start: the computers' shipments arrive, their production comes in and ships out (module doc). Runs once
    /// a year: a second human's turn start finds nothing left to do.
    pub fn rivals_sell(&mut self) {
        if !self.house.rival_traders {
            return;
        }
        // (1) arrivals
        let mut cash = vec![0i64; PERSONS];
        for i in self.rival_shipments() {
            self.shipment_mishaps(i);
            let r = self.heap.recs[i].clone();
            self.heap.delete(i);
            let (p, b, qty, g, cnt, t, d, cond) = (r[1] as usize, r[2] as usize, heap::r16(&r, 5), r[7] as usize, r[8], r[9] as usize, r[10] as usize, r[11]);
            let c = self.props[b].loc() as usize;
            if g >= GOODS || t >= TRANSPORTERS {
                continue;
            }
            if d >= CITIES || self.city_blocked(d) || self.city_blocked(c) {
                self.add_goods(b, g, qty);
            } else {
                cash[p] += self.market_sale(d, g, qty as u32, 0) as i64 * (100 - dues(self, d)) / 100;
            }
            self.add_transporters(b, t, cnt, cond);
        }
        // (2) production
        for i in self.rival_records(8) {
            let r = self.heap.recs[i].clone();
            self.heap.delete(i);
            let (b, g, w, m) = (r[2] as usize, r[4] as usize, r[5] as i32, r[6] as i32);
            if g < GOODS {
                let out = self.production_output(b, g, w, m).clamp(0, 9999);
                self.add_goods(b, g, out as u16);
            }
        }
        // (3) dispatch
        let blocked: Vec<bool> = (0..CITIES).map(|c| self.city_blocked(c)).collect();
        let mut shipped = [[0u64; CITIES]; GOODS];
        for b in self.rival_branches() {
            let (p, c) = (self.props[b].owner() as usize, self.props[b].loc() as usize);
            for g in 0..GOODS {
                let q = self.props[b].stock(g) as i64;
                if q == 0 {
                    continue;
                }
                self.props[b].set_stock(g, 0);
                let carts = self.props[b].trans(KARREN) as i64;
                // (net per lot, market, units on the road)
                let worth = |st: &State, d: usize, n: i64| {
                    let city = &st.cities[d];
                    let rev = slipped(city.price(g) as u64, city.population() as u64, city.sold(g) as u64 + shipped[g][d], n as u64) as i64;
                    rev * (100 - dues(st, d)) / 100
                };
                let mut best = (worth(self, c, q), c, 0i64);
                if !blocked[c] && self.rival_room(9) {
                    for d in (0..CITIES).filter(|&d| d != c && !blocked[d]) {
                        let n = q.min(carts * CAP[KARREN] as i64);
                        if n == 0 {
                            break;
                        }
                        let net = worth(self, d, n) + worth(self, c, q - n) - (n + 99) / 100 * TRIP_COST[KARREN] as i64 - toll(self, d, g, n).1;
                        if net > best.0 {
                            best = (net, d, n);
                        }
                    }
                }
                let (_, d, n) = best;
                if n > 0 {
                    let cnt = ((n + 99) / 100) as u8;
                    let (k, tl) = toll(self, d, g, n);
                    let share = self.globals.b(ga::TOLL_SHARE + k) as i64;
                    self.castles[k].acc = self.castles[k].acc.wrapping_add(((100 - share) * tl / 100) as u32);
                    if let Some(kz) = self.holder(COUNTY[d] as usize, 6) {
                        self.add_cash(kz, (share * tl / 100) as i32);
                    }
                    cash[p] -= cnt as i64 * TRIP_COST[KARREN] as i64 + tl;
                    shipped[g][d] += n as u64;
                    let cond = self.props[b].cond(KARREN);
                    self.props[b].set_trans(KARREN, carts as u8 - cnt);
                    if let Some(i) = self.heap.alloc(9, p as u8, b as u8, LEG) {
                        let r = &mut self.heap.recs[i];
                        r[4] = 2;
                        heap::w16(r, 5, n as u16);
                        r[7] = g as u8;
                        r[8] = cnt;
                        r[9] = KARREN as u8;
                        r[10] = d as u8;
                        r[11] = cond;
                    }
                }
                if q > n {
                    cash[p] += self.market_sale(c, g, (q - n) as u32, 0) as i64 * (100 - dues(self, c)) / 100;
                }
            }
        }
        for (p, x) in cash.into_iter().enumerate() {
            let x = x.clamp(-(i32::MAX as i64), i32::MAX as i64) as i32;
            if x > 0 {
                self.add_cash(p, x);
            } else if x < 0 {
                self.pay(p, -x);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::HumanSetup;
    use crate::{Auto, Command};

    fn years(on: bool, n: u16) -> State {
        let mut st = State::new_game(7, 1, &[HumanSetup::test(2)]).unwrap();
        st.house.rival_traders = on;
        st.run(&mut Auto);
        while st.year < 1600 + n {
            st.apply(Command::EndTurn, &mut Auto);
        }
        st
    }

    /// Off: no computer branch ever holds goods or more than its first carts and 15 m² (less after a disaster), and no computer owns a
    /// production record (the original's world). On: the merchants produce, grow their stores, ship and earn, and
    /// the checker holds.
    #[test]
    fn house_rivals_trade() {
        let off = years(false, 12);
        for b in off.rival_branches() {
            let p = &off.props[b];
            // a city disaster burns storage (rules-06 §2), so at most the first 15 m²
            assert!((0..GOODS).all(|g| p.stock(g) == 0) && p.wood() <= 15 && p.trans(KARREN) <= 5);
        }
        assert!(off.rival_records(8).is_empty() && off.rival_shipments().is_empty());
        let on = years(true, 12);
        crate::soak::check(&on).unwrap();
        let bs = on.rival_branches();
        assert!(bs.iter().filter(|&&b| on.props[b].wood() > 15).count() * 2 > bs.len(), "most houses trade");
        // the turn start shipped or sold everything; goods are on the road
        assert!(bs.iter().all(|&b| (0..GOODS).all(|g| on.props[b].stock(g) == 0)));
        assert!(!on.rival_shipments().is_empty());
        let worth = |st: &State| -> i64 { st.rival_branches().iter().map(|&b| st.props[b].owner()).collect::<std::collections::BTreeSet<_>>().iter().map(|&p| st.net_worth(p as usize) as i64).sum() };
        assert!(worth(&on) > worth(&off), "{} {}", worth(&on), worth(&off));
        assert!(on.computers().all(|p| on.persons[p].cash() <= CASH_LIMIT));
    }

    /// One year by hand: the plan pays wages, means, storage and carts and leaves a production record; the turn
    /// start produces and ships (carts leave the branch, a shipment record is on the road); a year later the
    /// shipment sells at its market, the carts come home, the owner has more cash than before the plan, and the
    /// human's turnover figures stay empty.
    #[test]
    fn house_rivals_one_year() {
        let mut st = State::new_game(7, 1, &[HumanSetup::test(2)]).unwrap();
        st.house.rival_traders = true;
        st.run(&mut Auto);
        st.persons.iter_mut().for_each(|p| if p.used() && !p.human() { p.set_cash_raw(50_000) });
        st.rivals_produce();
        let orders = st.rival_records(8);
        assert!(!orders.is_empty() && st.rival_branches().iter().all(|&b| (0..GOODS).all(|g| st.props[b].stock(g) == 0)));
        let b = st.heap.recs[orders[0]][2] as usize;
        let p = st.props[b].owner() as usize;
        assert!(st.persons[p].cash() < 50_000);
        st.rivals_sell();
        assert!(st.rival_records(8).is_empty());
        let ships = st.rival_shipments();
        assert!(!ships.is_empty(), "something ships");
        let s = ships[0];
        let (o, sb) = (st.heap.recs[s][1] as usize, st.heap.recs[s][2] as usize);
        let home = st.props[sb].trans(KARREN);
        let cash = st.persons[o].cash();
        // the year-end record pass ages the records once; the next turn start finds them still on the road
        st.computer_record_pass(&mut Auto, &mut vec![]);
        assert_eq!(st.rival_shipments().len(), ships.len());
        for c in 0..CITIES {
            for g in 0..GOODS {
                st.cities[c].set_sold(g, 0);
            }
        }
        st.rivals_sell();
        assert!(st.rival_shipments().is_empty());
        // the carts come home (a mishap may have cost one)
        assert!(st.props[sb].trans(KARREN) > home);
        assert!(st.persons[o].cash() > cash, "{} {}", st.persons[o].cash(), cash);
        assert!((0..CITIES).any(|c| (0..GOODS).any(|g| st.cities[c].sold(g) > 0)));
        assert!((0..CITIES).all(|c| (0..GOODS).all(|g| st.globals.sales(g, c) == 0)));
    }
}
