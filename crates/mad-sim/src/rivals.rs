//! House rule `rival_traders` (ours, not in the original; docs/IMPL-GAPS.md "Extras"): computer persons with a
//! branch produce and sell goods with the human's formulas, so part of their wealth is earned.
//!
//! Year end (`rivals_produce`): every computer branch with an empty store plans one production order of 20 workers
//! (10 or 5 when half the owner's net worth does not cover the cost; a human may set 40 in each of four slots). It looks at
//! every good its city yields (yield 101 or more; the houses are old ones, no certificate is asked) and every city it
//! could sell in, and takes the pair with the highest expected profit: `production_estimate` units at the price the
//! slippage curve gives there (`economy::slipped`, whether or not the `slippage` rule is on), less sales tax and
//! tithe, cart trips, toll, wages and means. Each plan books its units in its market, so the next house sees that
//! market as supplied and turns to another city or good; no plan with less than a quarter of its cost as profit is
//! made. The owner pays wages and means (`wage_cost`, `MEANS_COST`), the storage the goods need (wood, the city's
//! price per m²) and the carts for the trip (the city's cart price); `production_output` rolls the real amount.
//!
//! First human turn start of the year (`rivals_sell`, after the sales counters are reset, before the human's own
//! shipments arrive): every computer branch sells its whole store in lots of a twentieth of a city's population,
//! each lot where the next unit fetches most (own city, or by cart: 100 units a cart, `TRIP_COST` a trip, the
//! county's toll as for a human). The sales count in the cities' `sold` figures, so the turn-end price update and
//! the `slippage` rule see them; they do not count as the human's turnover.
//!
//! The original yearly wealth drift (`init_wealth`) stays, and a replaced person starts from the office's wealth
//! again, so fortunes end with their owners; cash is capped by `add_cash` as everywhere.

use crate::economy::*;
use crate::state::*;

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

    /// Year end: the computer branches produce (module doc). Nothing happens, and nothing is drawn, with the rule off.
    pub fn rivals_produce(&mut self) {
        if !self.house.rival_traders {
            return;
        }
        let blocked: Vec<bool> = (0..CITIES).map(|c| self.city_blocked(c)).collect();
        // units booked per (good, city) by this year's plans
        let mut booked = [[0u64; CITIES]; GOODS];
        for b in self.rival_branches() {
            let (p, c) = (self.props[b].owner() as usize, self.props[b].loc() as usize);
            if (0..GOODS).any(|g| self.props[b].stock(g) > 0) {
                continue; // last year's goods are still there (no human turn started)
            }
            // half the net worth, on credit if need be: the wealth drift leaves a merchant whose city grew with a
            // negative cash figure (the branch counts the population)
            let budget = self.net_worth(p) / 2;
            // (profit, good, workers, market)
            let mut best: Option<(i64, usize, i32, usize)> = None;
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
                            best = Some((profit, g, w, d));
                        }
                    }
                    break; // the largest order the cash allows
                }
            }
            let Some((_, g, w, d)) = best else { continue };
            let m = means_needed(g, w);
            self.pay(p, self.wage_cost(p, c, g, w) + m * MEANS_COST[g]);
            let out = self.production_output(b, g, w, m).clamp(0, 9999);
            booked[g][d] += out as u64;
            // storage for the goods, carts for the trip
            let prop = &self.props[b];
            let room = (prop.wood() as i32 + prop.stone() as i32) * 17;
            let wood = (((out - room).max(0) + 16) / 17).min(4999 - prop.wood() as i32).max(0);
            let carts = if d == c { 0 } else { ((out + 99) / 100 - prop.trans(KARREN) as i32).clamp(0, 99 - prop.trans(KARREN) as i32) };
            self.pay(p, wood * self.cities[c].level_a() as i32 + carts * self.cities[c].tprice(KARREN) as i32);
            let w0 = self.props[b].wood();
            self.props[b].set_wood(w0 + wood as u16);
            self.add_transporters(b, KARREN, carts as u8, 100);
            self.add_goods(b, g, out as u16);
        }
    }

    /// Turn start: the computer branches sell their stores (module doc). Draws nothing.
    pub fn rivals_sell(&mut self) {
        if !self.house.rival_traders {
            return;
        }
        let blocked: Vec<bool> = (0..CITIES).map(|c| self.city_blocked(c)).collect();
        for b in self.rival_branches() {
            let (p, c) = (self.props[b].owner() as usize, self.props[b].loc() as usize);
            let mut carts = self.props[b].trans(KARREN) as i64 * CAP[KARREN] as i64;
            let mut cash = 0i64;
            for g in 0..GOODS {
                let mut left = self.props[b].stock(g) as i64;
                self.props[b].set_stock(g, 0);
                while left > 0 {
                    // where the next unit fetches most; a cart trip costs TRIP_COST / CAP a unit
                    let next = |d: usize| {
                        let city = &self.cities[d];
                        let pop = city.population().max(1) as i64;
                        let net = city.price(g) as i64 * (pop - city.sold(g) as i64).max(pop / 4) * (100 - dues(self, d)) / pop;
                        net - if d == c { 0 } else { 100 * (TRIP_COST[KARREN] / CAP[KARREN]) as i64 + 100 * toll(self, d, g, 100).1 / 100 }
                    };
                    let d = (0..CITIES)
                        .filter(|&d| d == c || (carts > 0 && !blocked[c] && !blocked[d]))
                        .max_by_key(|&d| (next(d), d == c))
                        .unwrap_or(c);
                    let mut q = left.min((self.cities[d].population() as i64 / 20).max(1));
                    if d != c {
                        q = q.min(carts);
                        carts -= q;
                        let (k, tl) = toll(self, d, g, q);
                        let share = self.globals.b(ga::TOLL_SHARE + k) as i64;
                        self.castles[k].acc = self.castles[k].acc.wrapping_add(((100 - share) * tl / 100) as u32);
                        if let Some(kz) = self.holder(COUNTY[d] as usize, 6) {
                            self.add_cash(kz, (share * tl / 100) as i32);
                        }
                        cash -= q * TRIP_COST[KARREN] as i64 / CAP[KARREN] as i64 + tl;
                    }
                    cash += self.market_sale(d, g, q as u32, 0) as i64 * (100 - dues(self, d)) / 100;
                    left -= q;
                }
            }
            self.add_cash(p, cash as i32);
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

    /// Off: no computer branch ever holds goods or more than its first carts and 15 m² (the original's world).
    /// On: the merchants produce, grow their stores and earn, the others are untouched in kind, and the checker holds.
    #[test]
    fn house_rivals_trade() {
        let off = years(false, 12);
        for b in off.rival_branches() {
            let p = &off.props[b];
            assert!((0..GOODS).all(|g| p.stock(g) == 0) && p.wood() == 15 && p.trans(KARREN) <= 5);
        }
        let on = years(true, 12);
        crate::soak::check(&on).unwrap();
        let bs = on.rival_branches();
        assert!(bs.iter().filter(|&&b| on.props[b].wood() > 15).count() * 2 > bs.len(), "most houses trade");
        // the first turn start of the year sold everything
        assert!(bs.iter().all(|&b| (0..GOODS).all(|g| on.props[b].stock(g) == 0)));
        let worth = |st: &State| -> i64 { st.rival_branches().iter().map(|&b| st.props[b].owner()).collect::<std::collections::BTreeSet<_>>().iter().map(|&p| st.net_worth(p as usize) as i64).sum() };
        assert!(worth(&on) > worth(&off), "{} {}", worth(&on), worth(&off));
        assert!(on.computers().all(|p| on.persons[p].cash() <= CASH_LIMIT));
    }

    /// One year by hand: the plan pays wages, means, storage and carts, the goods are in the store at the year end,
    /// and the next turn start sells them without a draw: the owner ends with more cash than before the plan, the
    /// cities count every unit as sold, and the human's turnover figures stay empty.
    #[test]
    fn house_rivals_one_year() {
        let mut st = State::new_game(7, 1, &[HumanSetup::test(2)]).unwrap();
        st.house.rival_traders = true;
        st.run(&mut Auto);
        let b = st.rival_branches()[0];
        let p = st.props[b].owner() as usize;
        st.persons[p].set_cash_raw(50_000);
        st.rivals_produce();
        let stock = |st: &State, b: usize| (0..GOODS).map(|g| st.props[b].stock(g) as u32).sum::<u32>();
        let (made, all) = (stock(&st, b), st.rival_branches().iter().map(|&x| stock(&st, x)).sum::<u32>());
        let paid = 50_000 - st.persons[p].cash();
        assert!(made > 200 && paid > 0 && st.props[b].wood() as u32 * 17 + 17 > made, "{made} {paid}");
        let rng = st.rng;
        for c in 0..CITIES {
            for g in 0..GOODS {
                st.cities[c].set_sold(g, 0);
            }
        }
        st.rivals_sell();
        let sold: u32 = (0..CITIES).flat_map(|c| (0..GOODS).map(move |g| (c, g))).map(|(c, g)| st.cities[c].sold(g)).sum();
        assert_eq!((sold, st.rng), (all, rng));
        assert!(st.persons[p].cash() > 50_000, "{}", st.persons[p].cash());
        assert!((0..CITIES).all(|c| (0..GOODS).all(|g| st.globals.sales(g, c) == 0)));
    }
}
