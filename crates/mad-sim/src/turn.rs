//! Turn and year loop (rules-01 §3), turn start reports (rules-02 §3.3, §4.4, §5.2), turn-end
//! settlement (rules-02 §7) and year end (rules-01 §3.2 with the subsystem docs).

use crate::economy::*;
use crate::heap::{self, ANY};
use crate::laws::{self, has};
use crate::state::*;
use crate::{Ask, Choices, Event};

/// Kontor actions of the current human (phase 4) plus `EndTurn`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    EndTurn,
    /// Write an order slot (status is set by the sim: 1 if feasible, else 0).
    SetOrder { branch: u8, slot: u8, order: [u8; 8] },
    ConfirmOrder { branch: u8, slot: u8, on: bool },
    /// Buy storage offer `k` (0..2) for the branch's city (rules-02 §5.2).
    BuyStorage { branch: u8, k: u8 },
    SellStorage { branch: u8, m2: u16, stone: bool },
    BuildTransporters { branch: u8, t: u8, n: u8 },
    SellTransporters { branch: u8, t: u8, n: u8 },
    RepairTransporters { branch: u8, t: u8, n: u8 },
    /// 0 directors, 1 workers, 2 mercenaries, 3 robbers.
    SetPay { which: u8, pct: u8 },
    Apply { loc: u8, idx: u8, on: bool },
    /// Opens the office tree: rolls all prices (rules-04 §2), returned as `Event::TreePrices`.
    OfficeTree,
    Bribe { target: u8, amount: i32 },
    Spies { target: u8, price: u32 },
    CancelSpies { target: u8 },
    Saboteur { target: u8, price: u32 },
    CancelSaboteur { target: u8 },
    Blackmail { target: u8 },
    Denounce { victim: u8, listener: u8 },
    Matchmaker,
    TakeMistress,
    NameChild { slot: u8, name: String },
    Recruit { prop: u8, money: u16 },
    Manoeuvre { prop: u8 },
    /// Opening the manoeuvre window draws its picture from the game RNG (rules-27 §4).
    ManoeuvreView,
    /// Entering the Kontor (0x5D610) rolls its music: `rand(100) < 25`, then `rand(100) < 50` for 0x15 or 0x13 (rules-14 §4).
    KontorView,
    /// A screen's `music(song, mode)` call (rules-14 §4): codes 0x19..0x1E are random groups drawn from the game RNG;
    /// `coin`: the back room's `rand(100) < 50` picks mode 0, else mode 2.
    Music { song: u8, mode: u8, coin: bool },
    /// Opening the indulgence offer draws its city: one rand(10) after the price (rules-04b Ablass).
    IndulgenceView,
    /// Opening the Bewerbung window: `human_rival_of` for every human (rules-64 §2, draws).
    ApplyView,
    /// Opening Spielstand: tax and tithe are credited again (rules-28 §2) and reported for the bar scale.
    ViewScores,
    TollRate { prop: u8, rate: u8 },
    /// Improve security (`which` 0, at most 100) or build casemates (1, at most 150) of an owned castle or camp for the
    /// value difference (rules-26 §5.1; no affordability check).
    /// Send `amount` men of troop slot `slot` home without pay or refund (lower half of a count on the castle screen, rules-26 §3.2).
    Dismiss { prop: u8, slot: u8, amount: u8 },
    Fortify { prop: u8, which: u8, amount: u8 },
    /// Office tree mode 5: file (or withdraw) a trial (rules-04b §3.1).
    FileTrial { target: u8 },
    /// Plan or cancel a feast (rules-08 §2.1).
    PlanFeast { branch: u8, size: u8, musicians: u8, years: u8 },
    /// Office tree mode 6 / privilege 26 (rules-08 §3).
    Insult { target: u8 },
    /// Auction lots (rules-08 §1.2): transporters (type 12), a residence or castle (14 / 16).
    AuctionTransporters { branch: u8, t: u8, n: u8 },
    AuctionProperty { prop: u8 },
    /// Withdraw a residence lot (type 14) from the coming auction (rules-35 §4).
    WithdrawLot { prop: u8 },
    /// Opening the castle info screen: with nobody interested, `rand(100) < 50` makes a computer person interested (rules-08 §1.5).
    CastleOffers { prop: u8 },
    /// Sell an owned castle or camp to an interested person for its value (rules-23 §4.2).
    SellCastle { prop: u8, buyer: u8 },
    /// Express or withdraw interest in somebody else's castle or camp (rules-26 §2, at most six interested).
    Interest { prop: u8, on: bool },
    /// Privilege menu action (see `State::use_privilege` for a/b per code).
    Privilege { holder: u8, code: u8, a: i32, b: i32 },
    /// Opening a privilege's dialog draws the cost it shows (`standing`, rules-38 §2): `Event::PrivCost`.
    PrivilegeView { holder: u8, code: u8 },
    /// Law book edit mode (rules-38 §3): line `i` of `book` toggles (flag) or moves by `delta` (number, clamped to its
    /// range); needs privilege 56 / 59 / 82.
    EditLaw { book: u8, i: u8, delta: i32 },
    /// Testament editor: move the main heir by d (rules-05 §7.1); needs privilege 6.
    Testament { d: i8 },
    /// Kontor actions of rules-11 (kontor.rs).
    /// Directors §7: hire asks `Ask::PickDirector`; fire; set the yearly budget.
    HireDirector { branch: u8 },
    FireDirector { branch: u8 },
    SetBudget { branch: u8, budget: u32 },
    /// §1
    BuyBranch { city: u8 },
    SellBranch { branch: u8 },
    /// §3: good 0xFF = sell every good completely; otherwise `qty` units of `good`.
    SellStock { branch: u8, good: u8, qty: u16 },
    /// §2: buy offer k (0..2, `State::residence_offer`), build level 0..9, sell, extensions
    /// (wanted bit set of 0x20/0x40/0x80), renovate.
    BuyResidence { branch: u8, k: u8 },
    BuildResidence { branch: u8, level: u8 },
    SellResidence { branch: u8 },
    ExtendResidence { branch: u8, bits: u8 },
    RenovateResidence { branch: u8 },
    /// §4: one inquiry at the money lender (`Ask::LoanOffer`).
    AskLender,
    /// record index of the loan in `State::heap` (from the loan book)
    RepayLoan { loan: u16 },
    /// §5 Kircheneintritt (free)
    JoinChurch { religion: u8 },
    /// §6
    GiveUp,
    Convert,
    LeaveChurch,
    Indulgence,
    Candles,
    Pray,
    Alms,
    /// House rule `late_sinks`: pay for a public building in a city with an own branch (`State::endow_check`).
    Endow { city: u8 },
}

/// Storage offers per city (`0x85D01`, three u16 per city, value + 10000 = stone; rules-09 §5.8).
const OFFERS: usize = 0x85D01;

impl State {
    /// `music(code, ..)` resolves the random groups 0x19..0x1E with one game-RNG draw (rules-14 §1); other codes
    /// are songs.
    pub fn song(&mut self, code: u8) -> u8 {
        match code {
            0x19 => [0x12, 0x13, 0x14, 0x15, 0x01, 0x04, 0x0A, 0x12, 0x15][self.r(9) as usize],
            0x1A => [2, 3][self.r(2) as usize],
            0x1B => [0x10, 6, 3][self.r(3) as usize],
            0x1C => [2, 3, 0x10, 6][self.r(4) as usize],
            0x1D => [1, 4, 0x12, 0x18][self.r(4) as usize],
            0x1E => [7, 0x0E][self.r(2) as usize],
            s => s,
        }
    }

    fn offer(&self, c: usize, k: usize) -> u16 {
        rd16(&self.globals.0, G(OFFERS) + 6 * c + 2 * k)
    }
    fn set_offer(&mut self, c: usize, k: usize, v: u16) {
        wr16(&mut self.globals.0, G(OFFERS) + 6 * c + 2 * k, v)
    }

    /// Next human after `i` (rules-01 §3): smallest j > i with controller nibble set.
    pub fn next_human(&self, i: usize) -> u8 {
        ((i + 1)..PERSONS).find(|&j| self.persons[j].used() && self.persons[j].human()).map_or(NOBODY, |j| j as u8)
    }

    /// Advance until the current human is in the Kontor (phase 4) or the game is over.
    pub fn run(&mut self, ch: &mut dyn Choices) -> Vec<Event> {
        let mut ev = vec![];
        loop {
            if self.year >= 2000 {
                ev.push(Event::GameOver);
                return ev;
            }
            if self.current >= NOBODY {
                let Some(first) = self.humans().next() else {
                    ev.push(Event::AllPlayersOut);
                    return ev;
                };
                self.current = first as u8;
                self.phase = 0;
                // the turn-end windows come before the year end and its battles (live A/B: bill, toll, then the
                // computer's castle attack)
                ch.show(&ev);
                ev.extend(self.year_end(ch));
                self.heap.compact();
                self.year += 1;
                self.city_growth();
                continue;
            }
            let h = self.current as usize;
            match self.phase {
                0 => {
                    ev.push(Event::TurnStart { person: h as u8, year: self.year });
                    self.prison_last = self.prison_check(h);
                    if self.prison_last {
                        // house rule `rival_traders`: the computers' year goes on (nothing without the rule)
                        if self.year > 1600 {
                            self.rivals_sell();
                        }
                        ev.push(Event::TurnSkipped { person: h as u8 });
                        self.phase = 6;
                    } else {
                        ev.extend(self.turn_start(h));
                        self.phase = 4;
                    }
                }
                1..=4 => return ev,
                5 => {
                    ev.extend(self.settlement(h, ch));
                    if self.persons[h].used() && self.persons[h].human() {
                        ev.push(Event::TurnEndCash { person: h as u8, cash: self.persons[h].cash() });
                    }
                    self.phase = 6;
                }
                _ => {
                    self.heap.compact();
                    self.current = self.next_human(h);
                    self.phase = 0;
                }
            }
        }
    }

    /// rules-01 §3.1 step 1 / rules-04b §3.6: types 20, then 21 separately.
    /// The "Produktion" page (rules-38 §8): the listed goods (13, or 11 when some were given away) each draw one
    /// rand(3) and gain 1 + rand(3); when more goods were produced than fit, every index after the last listed one
    /// up to 14 draws rand(3) and adds it to the *next* index (quirk: 15 is person byte 0xEF, director pay).
    pub fn production_skill(&mut self, h: usize, total: &[u32], gave: bool, ev: &mut Vec<Event>) {
        for g in (0..GOODS).filter(|&g| total[g] > 0) {
            let q = ((59 - (self.weather[g] as i32 - 70)) / 12) as u8;
            ev.push(Event::Harvest { good: g as u8, quality: q });
        }
        let shown = if gave { 11 } else { 13 };
        let (mut listed, mut after) = (0, GOODS);
        for g in (0..GOODS).filter(|&g| total[g] > 0) {
            if listed == shown {
                after = g;
                break;
            }
            listed += 1;
            let s = (self.persons[h].skill(g) as u32 + 1 + self.r(3)).min(150) as u8;
            self.persons[h].set_skill(g, s);
            ev.push(Event::SkillGain { good: g as u8, skill: s });
        }
        for g in after..GOODS {
            let up = self.r(3);
            if g + 1 < GOODS {
                let s = (self.persons[h].skill(g + 1) as u32 + up).min(150) as u8;
                self.persons[h].set_skill(g + 1, s);
            } else {
                let v = (self.persons[h].pay_directors() as u32 + up).min(150) as u8;
                self.persons[h].set_pay_directors(v);
            }
        }
    }

    pub fn prison_check(&mut self, h: usize) -> bool {
        let mut skip = false;
        for t in [20, 21] {
            if let Some(i) = self.heap.find(t, h as u8, ANY) {
                if self.heap.recs[i][3] == 0 {
                    self.heap.delete(i);
                } else {
                    self.heap.recs[i][3] -= 1;
                    skip = true;
                    // rules-04b §2: the skipped turn's message writes history code 0 (debtors' tower)
                    self.history(h, 0, 0, 0);
                }
            }
        }
        skip
    }

    /// rules-01 §3.3 city growth, 3 RNG calls per city.
    pub fn city_growth(&mut self) {
        for c in 0..CITIES {
            let p = self.cities[c].population();
            let g = 1000 + self.r(50);
            self.cities[c].set_population((p as u64 * g as u64 / 1000) as u32);
            let r = self.cities[c].rights().wrapping_add(self.r(200));
            self.cities[c].set_rights(r);
            if self.r(100) < 7 {
                let e = self.cities[c].extra88() + 1;
                self.cities[c].set_extra88(e);
            }
        }
    }

    // ---- phase 0 ----

    /// `turn_start_reports` (0x4B900), steps in the order of rules-37 §1.
    pub fn turn_start(&mut self, h: usize) -> Vec<Event> {
        let mut ev = vec![];
        let hb = h as u8;
        self.globals.set_d(ga::TURN_FLAGS, 0);
        self.globals.set_b(ga::WORKERS_GONE, 0);
        // give-away counter 0x85CC1 = 0 (rules-37 §1 #1, rules-55 §2)
        self.globals.set_d(ga::GIVEN_AWAY, 0);
        for c in 0..CITIES {
            for g in 0..GOODS {
                self.cities[c].set_sold(g, 0);
                self.globals.set_sales(g, c, 0);
            }
        }
        if self.year > 1600 {
            self.rivals_sell();
            ev.extend(self.arrivals(h));
            // troop orders 51/53/54 return to the home garrison (rules-07 §4)
            for t in [51u8, 53, 54] {
                for i in self.heap.all(t, hb, ANY) {
                    let home = self.heap.recs[i][2] as usize;
                    if self.props[home].owner() as usize == h {
                        for k in 0..4 {
                            let v = self.props[home].troops(k).saturating_add(self.heap.recs[i][5 + k]);
                            self.props[home].set_troops(k, v);
                        }
                    }
                    self.heap.delete(i);
                }
            }
            self.garrison_trim();
            for g in 0..GOODS {
                self.weather[g] = 70 + self.r(60) as u8;
            }
            // production (§3.3)
            let mut total = [0u32; GOODS];
            let mut gave = false;
            for i in self.heap.all(8, hb, ANY) {
                let r = self.heap.recs[i].clone();
                let (b, g, w, m) = (r[2] as usize, r[4] as usize, r[5] as i32, r[6] as i32);
                self.heap.delete(i);
                if self.props[b].kind() != KIND_BRANCH || self.props[b].owner() != hb || g >= GOODS {
                    continue;
                }
                let out = self.production_output(b, g, w, m);
                let given = self.add_goods(b, g, out as u16);
                total[g] += out as u16 as u32;
                ev.push(Event::Produced { branch: b as u8, good: g as u8, amount: out as u16 as u32 });
                if given > 0 {
                    gave = true;
                    ev.push(Event::GivenAway { branch: b as u8, amount: given });
                }
            }
            self.production_skill(h, &total, gave, &mut ev);
            // transporters built / repaired (types 10, 11) with counter exactly 0, after the report's click;
            // a repair always draws rand(30), the foreign cartel decides whether it counts (rules-37 §1 #15/16)
            let cartel = self.heap.all(39, ANY, ANY).into_iter().any(|i| self.heap.recs[i][1] != hb);
            for t in [10u8, 11] {
                for i in self.heap.all(t, hb, ANY) {
                    let r = self.heap.recs[i].clone();
                    if r[3] != 0 {
                        continue;
                    }
                    let b = r[2] as usize;
                    let cond = if t == 11 {
                        let x = self.r(30) as u8;
                        if cartel { 100 - x } else { 100 }
                    } else {
                        100
                    };
                    if self.props[b].kind() == KIND_BRANCH && self.props[b].owner() == hb {
                        self.add_transporters(b, r[4] as usize, r[5], cond);
                        ev.push(Event::TransportersBuilt { branch: b as u8, t: r[4], n: r[5] });
                    }
                    self.heap.delete(i);
                }
            }
            self.deliver_residences(h);
        }
        // certificate award 0x494F0 (rules-37 §1 #18, rules-55 §10): after the Erträge window and the
        // type-10/11/13 deliveries, before the offers; outside the year > 1600 block
        if self.persons[h].certificate_due() != 0 {
            self.persons[h].set_certificate_due(0);
            let c = self.persons[h].certificate() + 1;
            self.persons[h].set_certificate(c);
            ev.push(Event::Certificate { person: h as u8, level: c });
        }
        // residence and storage offers, interleaved per slot (rules-37 §1 #19)
        for c in 0..CITIES {
            let cur = self.branch_at(h, c).map_or(15, |b| self.props[b].wood() as u32 + self.props[b].stone() as u32);
            let mut offers = [(0u16, false); 3];
            for (k, o) in offers.iter_mut().enumerate() {
                self.roll_residence_offer(c, k);
                *o = self.storage_offer(cur, k);
                self.set_offer(c, k, o.0 + if o.1 { 10000 } else { 0 });
            }
            ev.push(Event::StorageOffer { city: c as u8, offers });
        }
        for l in 0..PERSONS {
            self.globals.set_b(ga::DENOUNCE + l, 0);
        }
        // church prices: 0x85D3D = standing(40) first, then 0x85D41 = standing(30) (rules-37 §1 #21)
        let alms = self.standing(h, 40);
        let candles = self.standing(h, 30);
        self.set_church_prices([candles, alms]);
        self.roll_lender_mood();
        self.globals.set_b(ga::PROPOSALS, 0);
        // order refresh (rules-37 §1 #24, rules-55 §12): every property of h, 0x45820; then each status-3 slot
        // (any kind: production, transports 2..5, patrol, raid) is reserved, set to 2 and refreshed again
        for p in (0..PROPS).filter(|&p| self.props[p].owner() as usize == h && self.props[p].kind() < KIND_FREE).collect::<Vec<_>>() {
            self.refresh_orders(p);
            for k in 0..4 {
                let mut o = self.props[p].order(k);
                if self.has_order(p, k) && o[7] == ST_DONE {
                    self.reserve(p, k, true);
                    o[7] = ST_CONFIRMED;
                    self.props[p].set_order(k, o);
                    self.refresh_orders(p);
                }
            }
        }
        if self.house.reactivate {
            self.reactivate_orders(h);
        }
        self.run_directors(h, 0);
        ev
    }

    /// 0x446F0: every castle and camp sheds men above its capacity (byte +4), one at a time from slots
    /// 0, 1, 2, 3, 0, … (rules-37 §1 #8, [L]).
    fn garrison_trim(&mut self) {
        for p in 0..PROPS {
            if !matches!(self.props[p].kind(), KIND_CASTLE | KIND_CAMP) {
                continue;
            }
            let cap = self.props[p].b4() as u32;
            let mut k = 0;
            while (0..4).map(|j| self.props[p].troops(j) as u32).sum::<u32>() > cap {
                let v = self.props[p].troops(k);
                if v > 0 {
                    self.props[p].set_troops(k, v - 1);
                }
                k = (k + 1) % 4;
            }
        }
    }

    /// §4.4 arrivals of type-9 records of h, in heap order.
    fn arrivals(&mut self, h: usize) -> Vec<Event> {
        let mut ev = vec![];
        let hb = h as u8;
        let mut cash = 0i32;
        let bonus = self.sale_bonus(h);
        for i in self.heap.all(9, hb, ANY) {
            let r = self.heap.recs[i].clone();
            self.heap.delete(i);
            let (src, kind, qty, g, cnt, t, dest, cond) =
                (r[2] as usize, r[4], heap::r16(&r, 5), r[7] as usize, r[8], r[9] as usize, r[10] as usize, r[11]);
            if self.props[src].kind() != KIND_BRANCH || self.props[src].owner() != hb {
                continue;
            }
            let src_city = self.props[src].loc() as usize;
            let back = |st: &mut State, ev: &mut Vec<Event>| {
                if kind <= 5 && g < GOODS {
                    st.add_goods(src, g, qty);
                }
                st.add_transporters(src, t, cnt, cond);
                ev.push(Event::Returned { branch: src as u8 });
            };
            if (dest < CITIES && self.city_blocked(dest)) || self.city_blocked(src_city) {
                back(self, &mut ev);
                continue;
            }
            match kind {
                2 | 3 if dest < CITIES => {
                    let rev = self.market_sale(dest, g, qty as u32, bonus) as i32;
                    let s = self.globals.sales(g, dest).wrapping_add(rev as u32);
                    self.globals.set_sales(g, dest, s);
                    cash += rev;
                    self.add_transporters(src, t, cnt, cond);
                    ev.push(Event::Sold { branch: src as u8, good: g as u8, city: dest as u8, qty, revenue: rev });
                }
                4 | 5 => match self.branch_at(h, dest) {
                    Some(d) => {
                        self.add_goods(d, g, qty);
                        self.add_transporters(d, t, cnt, cond);
                        ev.push(Event::Arrived { branch: d as u8, good: g as u8, qty });
                    }
                    None => back(self, &mut ev),
                },
                // a sale to no city (or an unknown kind): the load comes back instead of vanishing
                _ => back(self, &mut ev),
            }
        }
        self.add_cash(h, cash);
        ev
    }

    // ---- castles (rules-07 §2) ----

    /// §2.2 add_troops (0x45240).
    /// Returns the capped count, negative on an over-full property; `rand(4)` only when a man fits (rules-41 §4).
    pub fn add_troops(&mut self, prop: usize, men: u32, training: u8) -> i32 {
        let p = &self.props[prop];
        let cur: i32 = (0..4).map(|k| p.troops(k) as i32).sum();
        let cap = p.b4() as i32 - cur;
        let men = if men as i32 + cur > p.b4() as i32 { cap } else { men as i32 };
        if men <= 0 {
            return men;
        }
        let mut k = self.r(4) as usize;
        let p = &mut self.props[prop];
        for _ in 0..men {
            let c = p.troops(k) as u32;
            p.set_training(k, ((p.training(k) as u32 * c + training as u32) / (c + 1)) as u8);
            p.set_troops(k, (c + 1) as u8);
            k = (k + 1) % 4;
        }
        men
    }

    /// rules-02 §4.5 `0x618C0`: this turn's sales tax and tithe of human `h`, credited to the city and
    /// church treasuries (also on every Spielstand opening, rules-28 §2).
    pub fn tax_tithe(&mut self, h: usize) -> (i32, i32) {
        let (mut tax, mut tithe) = (0i32, 0i32);
        let exempt = has(self, h, 57);
        for c in 0..CITIES {
            if !exempt {
                let rate = self.cities[c].tax() as i64;
                let t: i64 = (0..GOODS).map(|g| rate * self.globals.sales(g, c) as i64 / 100).sum();
                tax += t as i32;
                let a = ga::TAX_TREASURY + 4 * c;
                self.globals.set_d(a, self.globals.d(a).wrapping_add(t as u32));
            }
            if !exempt && self.persons[h].religion() != 2 && !has(self, h, 11) {
                let k = if c == 0 { 0 } else { (c - 1) / 3 };
                let rate = self.globals.b(ga::TITHE + k) as i64;
                let t: i64 = (0..GOODS).map(|g| rate * self.globals.sales(g, c) as i64 / 100).sum();
                tithe += t as i32;
                let a = ga::TITHE_TREASURY + 4 * c;
                self.globals.set_d(a, self.globals.d(a).wrapping_add(t as u32));
            }
        }
        (tax, tithe)
    }
}

mod commands;
mod settlement;
mod year_end;

#[cfg(test)]
mod tests;
