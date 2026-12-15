//! Kontor commands of the current human (phase 4): `apply` and its `validate` sanity checks.

use super::*;

impl State {
    pub fn apply(&mut self, cmd: Command, ch: &mut dyn Choices) -> Vec<Event> {
        let h = self.current as usize;
        if self.current >= NOBODY || !(1..=4).contains(&self.phase) {
            return vec![Event::Refused("not in the Kontor")];
        }
        if !self.validate(&cmd) {
            return vec![Event::Refused("not allowed")];
        }
        let mut ev = vec![];
        match cmd {
            Command::EndTurn => {
                self.phase = 5;
                ev.extend(self.run(ch));
            }
            Command::SetOrder { branch, slot, order } => self.edit_order(branch, slot, order),
            Command::ConfirmOrder { branch, slot, on } => self.confirm_order(branch, slot, on),
            Command::BuyStorage { branch, k } => self.buy_storage(h, branch, k),
            Command::SellStorage { branch, m2, stone } => self.sell_storage(h, branch, m2, stone),
            Command::BuildTransporters { branch, t, n } => self.build_transporters(h, branch, t, n, &mut ev),
            Command::SellTransporters { branch, t, n } => self.sell_transporters(h, branch, t, n),
            Command::RepairTransporters { branch, t, n } => self.repair_transporters(h, branch, t, n),
            Command::SetPay { which, pct } => {
                // rules-54: the wage spinner keeps 50..150 % in even steps
                let pct = pct.clamp(50, 150) & !1;
                match which {
                    0 => self.persons[h].set_pay_directors(pct),
                    1 => self.persons[h].set_pay_workers(pct),
                    2 => self.persons[h].set_pay_mercs(pct),
                    _ => self.persons[h].set_pay_robbers(pct),
                }
            }
            Command::Apply { loc, idx, on } => {
                if !on || self.eligibility(h, loc as usize, idx as usize) == 2 {
                    self.apply_for(h, loc as usize, idx as usize, on);
                }
            }
            Command::OfficeTree => {
                let p = self.office_tree_prices(h);
                ev.push(Event::TreePrices(p));
            }
            // rules-04 §5.1: the spinner runs 0..cash
            Command::Bribe { target, amount } => ev.extend(self.bribe(h, target as usize, amount.min(self.persons[h].cash()))),
            Command::Spies { target, price } => self.spies(h, target as usize, price),
            Command::CancelSpies { target } => self.cancel_spies(h, target as usize),
            Command::Saboteur { target, price } => self.saboteur(h, target as usize, price),
            Command::CancelSaboteur { target } => self.cancel_saboteur(h, target as usize),
            Command::Blackmail { target } => ev.push(self.blackmail(h, target as usize)),
            Command::Denounce { victim, listener } => ev.extend(self.denounce(h, victim as usize, listener as usize)),
            Command::Matchmaker if self.heap.has(30, h as u8) => {
                let i = self.heap.find(30, h as u8, ANY).unwrap();
                let (target, city) = (self.heap.recs[i][9], self.heap.recs[i][10]);
                if ch.ask(&Ask::GiveUpCourtship { target, city }) == 0 {
                    self.heap.delete(i);
                }
            }
            Command::Matchmaker => match self.matchmaker_offer(h) {
                Ok((c, fee, w)) => {
                    if ch.ask(&Ask::Match { target: c as u8, fee }) == 0 {
                        self.start_courtship(h, c, fee, w);
                    }
                }
                Err(text) => ev.push(Event::Notice { text }),
            },
            Command::TakeMistress => self.take_mistress(h, &mut ev),
            Command::NameChild { slot, name } => self.set_name_str(slot as usize, &name),
            Command::Recruit { prop, money } => {
                let money = money.min(9999); // rules-26 §5.2: per investment, no per-turn total
                if money > 0
                    && let Some(i) = self.heap.alloc(15, h as u8, prop, 1) {
                        self.pay(h, money as i32);
                        heap::w16(&mut self.heap.recs[i], 4, money);
                    }
            }
            Command::Manoeuvre { prop } => self.manoeuvre(prop as usize),
            Command::ViewScores => {
                let (tax, tithe) = self.tax_tithe(h);
                ev.push(Event::Scores { tax, tithe });
            }
            Command::IndulgenceView => ev.push(Event::IndulgenceCity { city: self.r(10) as u8 }),
            Command::ApplyView => {
                let hs: Vec<usize> = self.humans().collect();
                let table = hs.into_iter().map(|x| (x as u8, self.rival_of(x).map_or(NONE, |r| r as u8))).collect();
                ev.push(Event::ApplyRivals(table));
            }
            Command::ManoeuvreView => ev.push(Event::ManoeuvrePic { pic: 0x199 + self.r(3) as u16 }),
            Command::Music { song, mode, coin } => {
                let song = self.song(song);
                let mode = if coin && self.r(100) < 50 { 0 } else { mode };
                ev.push(Event::Song { song, mode });
            }
            Command::KontorView => {
                if self.r(100) < 25 {
                    let song = if self.r(100) < 50 { 0x15 } else { 0x13 };
                    ev.push(Event::Song { song, mode: 2 });
                }
            }
            Command::Dismiss { prop, slot, amount } => {
                let pr = &mut self.props[prop as usize];
                pr.set_troops(slot as usize, pr.troops(slot as usize).saturating_sub(amount));
            }
            Command::Fortify { prop, which, amount } => {
                let q = prop as usize;
                let cost = self.fortify_cost(q, which, amount);
                let add = self.fortify_amount(q, which, amount);
                if add > 0 {
                    let pr = &mut self.props[q];
                    if which == 0 { pr.set_b3(pr.b3() + add) } else { pr.set_b4(pr.b4() + add) }
                    self.pay(h, cost);
                }
            }
            Command::TollRate { prop, rate } => {
                let k = self.props[prop as usize].loc() as usize - 14;
                self.castles[k].toll_rate = rate.min(14);
            }
            Command::FileTrial { target } => ev.extend(self.file_trial(h, target as usize)),
            Command::PlanFeast { branch, size, musicians, years } => {
                ev.extend(self.plan_feast(h, branch as usize, size, musicians, years))
            }
            Command::Insult { target } => ev.extend(self.insult(h, target as usize, ch)),
            Command::Convert => self.convert(h),
            Command::LeaveChurch => self.leave_church(h),
            Command::Indulgence => {
                self.indulgence(h);
            }
            Command::AuctionTransporters { branch, t, n } => {
                self.lot_transporters(h, branch as usize, t as usize, n)
            }
            Command::AuctionProperty { prop } => self.lot_property(h, prop as usize),
            Command::WithdrawLot { prop } => {
                if let Some(i) = self.heap.find(14, h as u8, prop) {
                    self.heap.delete(i);
                }
            }
            Command::CastleOffers { prop } => self.castle_offers(prop as usize),
            Command::Interest { prop, on } => {
                let mine = self.heap.find(17, h as u8, prop);
                match (on, mine) {
                    (true, None) if self.heap.all(17, crate::heap::ANY, prop).len() < 6 => {
                        self.heap.alloc(17, h as u8, prop, 100);
                    }
                    (false, Some(i)) => self.heap.delete(i),
                    _ => {}
                }
            }
            Command::SellCastle { prop, buyer } => self.sell_castle(h, prop as usize, buyer as usize, ch),
            Command::Privilege { holder, code, a, b } => {
                ev.extend(self.use_privilege(h, holder as usize, code, a, b, ch))
            }
            Command::Testament { d } => self.testament_step(h, d as i32),
            Command::PrivilegeView { holder, code } => {
                let cost = self.privilege_cost(h, holder as usize, code);
                self.priv_cost = Some((holder, code, cost));
                ev.push(Event::PrivCost { code, cost });
            }
            Command::EditLaw { book, i, delta } => self.edit_law(book, i, delta),
            Command::HireDirector { branch } => {
                self.hire_director(h, branch as usize, ch)
            }
            Command::FireDirector { branch } => self.props[branch as usize].set_director(NONE),
            Command::SetBudget { branch, budget } => self.props[branch as usize].set_budget(budget),
            Command::BuyBranch { city } => ev.extend(self.buy_branch(h, city as usize)),
            Command::SellBranch { branch } => {
                ev.extend(self.sell_branch(h, branch as usize))
            }
            Command::SellStock { branch, good, qty } => {
                self.sell_local(h, branch as usize, (good != 0xFF).then_some(good as usize), qty);
            }
            Command::BuyResidence { branch, k } => {
                ev.extend(self.buy_residence(h, branch as usize, k as usize))
            }
            Command::BuildResidence { branch, level } => {
                ev.extend(self.build_residence(h, branch as usize, level))
            }
            Command::SellResidence { branch } => {
                self.sell_residence(h, branch as usize);
            }
            Command::ExtendResidence { branch, bits } => ev.extend(self.extend_residence(h, branch as usize, bits)),
            Command::RenovateResidence { branch } => ev.extend(self.renovate_residence(h, branch as usize)),
            Command::AskLender => ev.extend(self.ask_lender(h, ch)),
            Command::Endow { city } => ev.push(self.endow(h, city as usize)),
            Command::RepayLoan { loan } => self.repay_loan(loan as usize),
            Command::JoinChurch { religion } => self.join_church(h, religion),
            Command::GiveUp => {
                self.give_up(h);
                ev.extend(self.run(ch));
            }
            Command::Candles => self.candles(h),
            Command::Pray => self.pray(),
            Command::Alms => self.alms(h),
        }
        ev
    }

    /// Sanity checks of a Kontor command of the current human against the state: indices in range, the property of
    /// the right kind and owned (for interest: somebody else's castle or camp), persons in use, the privilege held.
    /// `apply` refuses a command that fails here without touching the state.
    pub(super) fn validate(&self, cmd: &Command) -> bool {
        let h = self.current as usize;
        let mine = |p: u8| (p as usize) < PROPS && self.props[p as usize].owner() as usize == h && self.props[p as usize].kind() != KIND_FREE;
        let branch = |p: u8| mine(p) && self.props[p as usize].kind() == KIND_BRANCH;
        let fort = |p: u8| mine(p) && matches!(self.props[p as usize].kind(), KIND_CASTLE | KIND_CAMP);
        let person = |p: u8| (p as usize) < PERSONS && self.persons[p as usize].used();
        let tr = |t: u8| (t as usize) < TRANSPORTERS;
        match *cmd {
            Command::SetOrder { branch: b, slot, .. } | Command::ConfirmOrder { branch: b, slot, .. } => mine(b) && slot < 4,
            Command::BuyStorage { branch: b, k } | Command::BuyResidence { branch: b, k } => branch(b) && k < 3,
            Command::BuildTransporters { branch: b, t, .. }
            | Command::SellTransporters { branch: b, t, .. }
            | Command::RepairTransporters { branch: b, t, .. }
            | Command::AuctionTransporters { branch: b, t, .. } => branch(b) && tr(t),
            Command::BuildResidence { branch: b, level } => branch(b) && level < 10,
            Command::SellStorage { branch: b, .. }
            | Command::HireDirector { branch: b }
            | Command::FireDirector { branch: b }
            | Command::SetBudget { branch: b, .. }
            | Command::SellBranch { branch: b }
            | Command::SellResidence { branch: b }
            | Command::ExtendResidence { branch: b, .. }
            | Command::RenovateResidence { branch: b } => branch(b),
            Command::SellStock { branch: b, good, .. } => branch(b) && (good == 0xFF || (good as usize) < GOODS),
            Command::PlanFeast { branch: b, .. } => (b as usize) < PROPS,
            Command::SetPay { which, .. } => which < 4,
            Command::Endow { city } => (city as usize) < CITIES,
            // places 0..13; the last index is 9 in a city, 12 in a county, 10 in the principality (rules-44 §3)
            Command::Apply { loc, idx, .. } => loc < 14 && idx <= [9, 12, 10][(loc >= 10) as usize + (loc == 13) as usize],
            Command::Bribe { target, .. }
            | Command::CancelSpies { target }
            | Command::CancelSaboteur { target }
            | Command::Blackmail { target }
            | Command::FileTrial { target }
            | Command::Insult { target } => person(target),
            Command::Spies { target, price } | Command::Saboteur { target, price } => person(target) && price <= 9_999_999,
            Command::Denounce { victim, listener } => person(victim) && person(listener),
            Command::TakeMistress => has(self, h, 4),
            Command::Testament { .. } => has(self, h, 6),
            // only a born child's reserved name slot (counter below 45, rules-05 §4)
            Command::NameChild { slot, .. } => {
                slot < 32 && self.heap.all(31, h as u8, ANY).into_iter().any(|i| self.heap.recs[i][3] < 45 && self.heap.recs[i][5] == slot)
            }
            Command::Recruit { prop, .. } | Command::Manoeuvre { prop } | Command::CastleOffers { prop } => fort(prop),
            Command::Dismiss { prop, slot, .. } => fort(prop) && slot < 4,
            Command::Fortify { prop, which, .. } => fort(prop) && which < 2,
            Command::TollRate { prop, .. } => fort(prop) && self.props[prop as usize].kind() == KIND_CASTLE,
            Command::AuctionProperty { prop } | Command::WithdrawLot { prop } => mine(prop),
            Command::SellCastle { prop, buyer } => fort(prop) && person(buyer),
            Command::Interest { prop, .. } => {
                (prop as usize) < PROPS && !mine(prop) && matches!(self.props[prop as usize].kind(), KIND_CASTLE | KIND_CAMP)
            }
            Command::Privilege { holder, .. } | Command::PrivilegeView { holder, .. } => person(holder),
            Command::EditLaw { book, i, .. } => book < 3 && i < 10 && has(self, h, [56, 59, 82][book as usize]),
            Command::RepayLoan { loan } => {
                let l = loan as usize;
                l < self.heap.recs.len() && self.heap.live(l) && self.heap.recs[l][0] == 56 && self.heap.recs[l][1] as usize == h
            }
            Command::Convert | Command::LeaveChurch => self.persons[h].religion() != 2,
            Command::EndTurn
            | Command::OfficeTree
            | Command::Matchmaker
            | Command::ManoeuvreView
            | Command::KontorView
            | Command::Music { .. }
            | Command::IndulgenceView
            | Command::ApplyView
            | Command::ViewScores
            | Command::BuyBranch { .. }
            | Command::AskLender
            | Command::JoinChurch { .. }
            | Command::GiveUp
            | Command::Indulgence
            | Command::Candles
            | Command::Pray
            | Command::Alms => true,
        }
    }

    /// §2.3 manoeuvre.
    fn manoeuvre(&mut self, prop: usize) {
        let h = self.props[prop].owner() as usize;
        let total: i32 = (0..4).map(|k| self.props[prop].troops(k) as i32).sum();
        let cost = 15 * total + (self.year as i32 * 277) % 20;
        self.pay(h, cost);
        let k = self.r(4) as usize;
        let m = if has(self, h, 37) || has(self, h, 66) { 15 } else { 1 };
        let add = 5 + self.r(10) + self.r(m);
        let t = (self.props[prop].training(k) as u32 + add).min(100) as u8;
        self.props[prop].set_training(k, t);
    }

    fn edit_order(&mut self, branch: u8, slot: u8, mut order: [u8; 8]) {
        let (b, k) = (branch as usize, slot as usize);
        self.forget_lapsed(b, k);
        // rules-36 §4, §6: an edit leaves the status to the redraw refresh: a confirmed order is reserved
        // again and stays confirmed while feasible, else drops to 0; any other order shows its feasibility
        let was = self.props[b].order(k)[7];
        if was == ST_CONFIRMED {
            self.reserve(b, k, false);
        }
        order[7] = 0;
        self.props[b].set_order(k, order);
        let ok = self.order_feasible(b, k);
        order[7] = match (was == ST_CONFIRMED, ok) {
            (true, true) => ST_CONFIRMED,
            (_, true) => ST_POSSIBLE,
            (_, false) => ST_IMPOSSIBLE,
        };
        self.props[b].set_order(k, order);
        if order[7] == ST_CONFIRMED {
            self.reserve(b, k, true);
        }
    }

    fn confirm_order(&mut self, branch: u8, slot: u8, on: bool) {
        let (b, k) = (branch as usize, slot as usize);
        self.forget_lapsed(b, k);
        let mut o = self.props[b].order(k);
        if on && o[7] == ST_POSSIBLE && self.order_feasible(b, k) {
            self.reserve(b, k, true);
            o[7] = ST_CONFIRMED;
        } else if !on && o[7] == ST_CONFIRMED {
            self.reserve(b, k, false);
            o[7] = ST_POSSIBLE;
        }
        self.props[b].set_order(k, o);
    }

    fn buy_storage(&mut self, h: usize, branch: u8, k: u8) {
        let b = branch as usize;
        let c = self.props[b].loc() as usize;
        let v = self.offer(c, k as usize);
        let (size, stone) = if v > 10000 { (v - 10000, true) } else { (v, false) };
        let cur = if stone { self.props[b].stone() } else { self.props[b].wood() };
        let capped = cur + size > 4999;
        let size = size.min(4999u16.saturating_sub(cur));
        let price = if stone { self.cities[c].level_b() } else { self.cities[c].level_a() } as i32;
        if size > 0 && c < CITIES {
            self.pay(h, size as i32 * price);
            if stone { self.props[b].set_stone(cur + size) } else { self.props[b].set_wood(cur + size) }
            // rules-34 §2: a capped purchase only reduces the offer, otherwise it is used up
            self.set_offer(c, k as usize, if capped { v - size } else { 0 });
        }
    }

    fn sell_storage(&mut self, h: usize, branch: u8, m2: u16, stone: bool) {
        let b = branch as usize;
        let c = self.props[b].loc() as usize;
        let cur = if stone { self.props[b].stone() } else { self.props[b].wood() };
        let m2 = m2.min(cur);
        let price = if stone { self.cities[c].level_b() } else { self.cities[c].level_a() } as i32;
        self.add_cash(h, m2 as i32 * price);
        if stone { self.props[b].set_stone(cur - m2) } else { self.props[b].set_wood(cur - m2) }
    }

    fn build_transporters(&mut self, h: usize, branch: u8, t: u8, n: u8, ev: &mut Vec<Event>) {
        // rules-34 §4: one type-10 record per kind with counter BT[k], reused; at most 99 pending
        // (the stock is not counted, correction to rules-02 §6)
        let b = branch as usize;
        let (t, c) = (t as usize, self.props[b].loc() as usize);
        let recs: Vec<usize> = self.heap.all(10, h as u8, branch).into_iter().filter(|&i| self.heap.recs[i][4] as usize == t).collect();
        let pending: u32 = recs.iter().map(|&i| self.heap.recs[i][5] as u32).sum();
        if n == 0 {
            // rules-34 §4: "if n > 0", otherwise nothing
        } else if (needs_water(t) && !navigable(c)) || pending + n as u32 > 99 {
            ev.push(Event::Refused("cannot build"));
        } else if let Some(i) = recs.into_iter().find(|&i| self.heap.recs[i][3] == BUILD_YEARS[t]).or_else(|| {
            let i = self.heap.alloc(10, h as u8, branch, BUILD_YEARS[t])?;
            self.heap.recs[i][4] = t as u8;
            self.heap.recs[i][5] = 0;
            Some(i)
        }) {
            self.pay(h, self.cities[c].tprice(t) as i32 * n as i32);
            self.heap.recs[i][5] += n;
        }
    }

    fn sell_transporters(&mut self, h: usize, branch: u8, t: u8, n: u8) {
        let b = branch as usize;
        let (t, c) = (t as usize, self.props[b].loc() as usize);
        let n = n.min(self.props[b].trans(t));
        let v = self.props[b].cond(t) as i32 * n as i32 * self.cities[c].tprice(t) as i32 / 200;
        self.add_cash(h, v);
        let left = self.props[b].trans(t) - n;
        self.props[b].set_trans(t, left);
    }

    /// Price of repairing `n` transporters of kind `t` at branch `b`: the window bills page 1's kind `t % 3` at its
    /// condition and price (rules-02 §6 quirk).
    pub(crate) fn repair_cost(&self, b: usize, t: usize, n: u8) -> i32 {
        let (bill, c) = (t % 3, self.props[b].loc() as usize);
        n as i32 * self.cities[c].tprice(bill) as i32 * (100 - self.props[b].cond(bill) as i32) / 100
    }

    pub(crate) fn repair_transporters(&mut self, h: usize, branch: u8, t: u8, n: u8) {
        // rules-34 §4: one type-11 record per kind (counter 1), reused; billed by `repair_cost`
        let (b, k) = (branch as usize, t as usize);
        let n = n.min(self.props[b].trans(k));
        if n > 0 {
            let rec = self.heap.all(11, h as u8, branch).into_iter().find(|&i| self.heap.recs[i][4] as usize == k && self.heap.recs[i][3] == 1).or_else(|| {
                let i = self.heap.alloc(11, h as u8, branch, 1)?;
                self.heap.recs[i][4] = k as u8;
                self.heap.recs[i][5] = 0;
                Some(i)
            });
            if let Some(i) = rec {
                let cost = self.repair_cost(b, k, n);
                self.pay(h, cost);
                self.heap.recs[i][5] = self.heap.recs[i][5].saturating_add(n);
                let left = self.props[b].trans(k) - n;
                self.props[b].set_trans(k, left);
            }
        }
    }

    fn edit_law(&mut self, book: u8, i: u8, delta: i32) {
        let (b, i) = (book as usize, i as usize);
        let old = self.globals.law(b, i) as i64;
        let range = match (b, i) {
            (0, 1) => Some((0, 33)),
            (0, 5 | 6) => Some((50, 150)),
            (0, 7) => Some((0, 9_999_999)),
            (0, 8) => Some((2, 10)),
            (2, 9) => Some((0, 25)),
            _ => None,
        };
        let v = match range {
            Some((lo, hi)) => (old + delta as i64).clamp(lo, hi),
            None => old ^ 1,
        };
        self.globals.set_law(b, i, v as u32);
    }
}
