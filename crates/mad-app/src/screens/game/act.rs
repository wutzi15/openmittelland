//! Carrying out the actions of menu items and hotspots.

use super::*;

impl Game {
    /// A yes/no dialog from an EXE string at a documented rectangle.
    /// Ours (pref `sell_all`): the Ja/Nein question before `Action::SellAll`.
    pub(super) fn sell_all_ask(&self, assets: &Assets) -> Action {
        let p = assets.prefs.borrow();
        let mut q = p.tr("Die Vorräte aller Niederlassungen vor Ort verkaufen?", "Sell the stock of every branch locally?").to_string();
        // ours (house rule `slippage`): what the sales fetch now, next to the list prices
        if let (true, Some(h)) = (self.st.house.slippage, self.me()) {
            let (rev, list) = self.st.props_of(h, mad_sim::state::KIND_BRANCH).map(|b| self.sale_quote(b, None)).fold((0, 0), |a, q| (a.0 + q.0, a.1 + q.1));
            q += &format!(" {} {} Taler ({} {}).", p.tr("Erlös:", "Revenue:"), dotted(rev), p.tr("Listenpreis", "list price"), dotted(list));
        }
        let s = [&b"$C"[..], &t(&q), b"$N$N%m  %m"].concat();
        Action::YesNo(s, [120, 140, 400, 200], Box::new(Action::SellAll))
    }

    /// Ours (pref `sell_all`): one `SellStock` (all goods) per branch, in slot order, exactly what the empty-warehouse
    /// icon does by hand; then a summary per city.
    fn sell_all(&mut self, assets: &Assets) {
        let Some(h) = self.me() else { return };
        let mut rows = vec![];
        for b in self.st.props_of(h, mad_sim::state::KIND_BRANCH).collect::<Vec<_>>() {
            let (cash0, units) = (self.st.persons[h].cash(), (0..mad_sim::state::GOODS).map(|g| self.st.props[b].stock(g) as u32).sum::<u32>());
            self.sim(assets, Command::SellStock { branch: b as u8, good: 0xFF, qty: 0 });
            rows.push((self.st.props[b].loc(), units, self.st.persons[h].cash() - cash0));
        }
        let p = assets.prefs.borrow();
        let mut f = Form::new(b"$C^ ");
        f.txt(p.tr("Alles verkauft", "Sold everything")).raw(b" _$Z$N");
        // one row per city: "City: n Waren" left, the revenue right (the Optionen rows' `$E$R` layout)
        let total: i32 = rows.iter().map(|r| r.2).sum();
        let last = (p.tr("Zusammen", "Total").to_string(), String::new(), total);
        for (name, units, rev) in rows.iter().map(|&(c, u, r)| (self.loc(c).to_string(), format!(" {u} {}", p.tr("Waren", "goods")), r)).chain([last]) {
            if units.is_empty() {
                f.raw(b"$N");
            }
            f.raw(b"$|$L").txt(&format!("{name}:{units}")).raw(b"$E$R").txt(&format!("{} Taler", dotted(rev))).raw(b"$N");
        }
        let popup = f.popup(assets, 100, 440, None);
        self.popups.push_front(popup);
    }

    pub(super) fn yes_no(assets: &Assets, src: Vec<u8>, rect: [i32; 4], yes: Action) -> Popup {
        // These strings end in `%m  %m`: Ja, Nein.
        let mut f = Form::new(&src);
        f.bind(assets.text(addr::JA), yes).bind(assets.text(addr::NEIN), Action::Close);
        f.popup_at(rect)
    }

    pub(super) fn end_turn_dialog(&self, assets: &Assets) -> Option<Popup> {
        // ours (`prefs.warnings`): the turn-start warnings again, since buying or ordering during the turn can cause them
        if let Some(h) = self.me()
            && assets.prefs.borrow().warnings
            && let lines = self.warning_lines(assets, h)
            && !lines.is_empty()
        {
            let pr = assets.prefs.borrow();
            let mut f = Form::new(b"$C^ ");
            f.txt(pr.tr("Warnung", "Warning")).raw(b" _$Z$L");
            for l in lines {
                f.txt(&l).raw(b"$N$Z");
            }
            f.raw(b"$C").txt(pr.tr("Runde trotzdem beenden?", "End the turn anyway?")).raw(b"$N$N%m  %m");
            f.bind(assets.text(addr::JA), Action::EndTurn).bind(assets.text(addr::NEIN), Action::Close);
            return Some(f.popup(assets, 100, 440, None));
        }
        if self.cfg.end & 0x20 != 0 {
            Some(Self::yes_no(assets, assets.text(addr::END_TURN), [160, 160, 320, 160], Action::EndTurn))
        } else if self.cfg.end & 0x10 != 0 && self.unvisited {
            Some(Self::yes_no(assets, assets.text(addr::NOT_VISITED), [140, 160, 360, 160], Action::EndTurn))
        } else {
            None
        }
    }

    /// Runs an action that was not triggered from the front popup (room hotspots).
    pub(super) fn act_keep(&mut self, a: Action, ctx: &mut Ctx) -> Next {
        self.popups.push_front(Popup::Report(vec![]));
        self.act(a, ctx)
    }

    /// Ours (pref `confirmations`): the Ja/Nein question before an action the original runs at once. Selling a
    /// branch or residence and hiring a saboteur already ask in the original; a human castle buyer is asked by the sim.
    fn safety(&self, assets: &Assets, a: &Action) -> Option<Vec<u8>> {
        let p = assets.prefs.borrow();
        if !p.confirmations {
            return None;
        }
        let (de, en) = match a {
            Action::Sim(Command::Bribe { .. }, _) => ("Wirklich bestechen?", "Really bribe?"),
            Action::Sim(Command::Denounce { .. }, _) => ("Wirklich anschwärzen?", "Really denounce?"),
            Action::Sim(Command::SellCastle { .. }, _) => ("Wirklich verkaufen?", "Really sell?"),
            Action::Blackmail(_) => ("Wirklich erpressen?", "Really blackmail?"),
            Action::Dismiss(..) => ("Söldner wirklich entlassen?", "Really dismiss the troops?"),
            Action::Spied(target, _) if self.me().is_some_and(|me| self.st.spy_contract(me, *target as usize).is_none()) => ("Wirklich Spione anheuern?", "Really hire spies?"),
            _ => return None,
        };
        Some([&b"$C"[..], &t(p.tr(de, en)), b"$N$N%m  %m"].concat())
    }

    /// Ours (pref `cost_guard`): the Ja/Nein question before a purchase that leaves the cash below 0 (mild while the
    /// overdraft is tolerated, strong once the year-end seizure starts): residence,
    /// storage and transporter purchases, a courtship gift, the castle offer. The price is what the command takes on
    /// a copy of the state (its draws go with the copy), or the price the sim asked.
    pub(super) fn cost_guard(&self, assets: &Assets, a: &Action) -> Option<Vec<u8>> {
        let p = assets.prefs.borrow();
        if !p.cost_guard {
            return None;
        }
        let h = self.me()?;
        let mut copy = self.st.clone();
        let cash = match a {
            Action::Sim(cmd @ (Command::BuyResidence { .. } | Command::BuildResidence { .. } | Command::ExtendResidence { .. } | Command::RenovateResidence { .. } | Command::BuyStorage { .. } | Command::BuildTransporters { .. } | Command::RepairTransporters { .. }), _) => {
                copy.apply(cmd.clone(), &mut mad_sim::Auto);
                self.st.persons[h].cash()
            }
            Action::Answer(v) => {
                let price = match self.pending.as_ref().map(|p| &p.ask) {
                    Some(Ask::BuyCastle { price, .. }) if *v == 0 => *price,
                    Some(Ask::Gift { prices, .. }) if (*v as usize) < 3 => prices[*v as usize],
                    _ => return None,
                };
                // a turn-end question: the cash after the bill, as the banner shows it
                let cash = self.turn_end.pending_cash.unwrap_or(self.st.persons[h].cash());
                copy.persons[h].set_cash_raw(cash.saturating_sub(price));
                cash
            }
            _ => return None,
        };
        let left = copy.persons[h].cash();
        if left >= 0 || left >= cash {
            return None;
        }
        // the year-end debt check tolerates an overdraft of 1/20 of the net worth (rules-02 §10.1); below it the
        // seizure starts, and with it the jury and the tower
        let mut q = format!("{} {} {}", p.tr("Nach dem Kauf sind", "After the purchase the cash is"), dotted(left), p.tr("Taler in der Kasse.", "Taler."));
        match copy.debt_outlook(h) {
            None => {
                let allowed = (copy.net_worth(h) / 20).max(0);
                q += p.tr(&format!(" Ein Minus bis {} Taler wird geduldet.", dotted(allowed)), &format!(" An overdraft up to {} Taler is tolerated.", dotted(allowed)));
            }
            Some((debt, last)) => {
                q += p.tr(&format!(" Das sind {} Taler unter dem erlaubten Minus: am Jahresende drohen Pfändung, Gericht und Turm!", dotted(debt)), &format!(" That is {} Taler below the allowed overdraft: seizure, court and tower threaten at the year's end!", dotted(debt)));
                if last && !copy.house.debt_mercy {
                    q += p.tr(" Auch die letzte Niederlassung kann verloren gehen.", " Even the last branch may be lost.");
                }
            }
        }
        q += p.tr(" Trotzdem kaufen?", " Buy anyway?");
        Some([&b"$C"[..], &t(&q), b"$N$N%m  %m"].concat())
    }

    pub(super) fn act(&mut self, a: Action, ctx: &mut Ctx) -> Next {
        // ours (pref `confirmations`): the question sits over the window the action came from; Ja runs the action
        // as if clicked there, Nein closes the question only
        if let Action::Sure(a) = a {
            self.popups.pop_front();
            return self.act_now(*a, ctx);
        }
        if let Some(q) = self.safety(ctx.assets, &a) {
            self.popups.push_front(Self::yes_no(ctx.assets, q, [140, 160, 360, 160], Action::Sure(Box::new(a))));
            return Next::Stay;
        }
        if let Some(q) = self.cost_guard(ctx.assets, &a) {
            self.popups.push_front(Self::yes_no(ctx.assets, q, [100, 120, 440, 240], Action::Sure(Box::new(a))));
            return Next::Stay;
        }
        self.act_now(a, ctx)
    }

    fn act_now(&mut self, a: Action, ctx: &mut Ctx) -> Next {
        if let Action::Select(k) = a {
            // the list stays open; the bullets show the selection
            self.sel = if self.sel == Some(k) { None } else { Some(k) };
            self.sel_menu = match self.popups.front() { Some(Popup::Choice { menu, .. }) => *menu, _ => None };
            return Next::Stay;
        }
        // an inert gem (a menu answered earlier in the same window) does nothing; the window stays while the sim waits
        if matches!(a, Action::Inert) {
            return Next::Stay;
        }
        if matches!(a, Action::WithSel(_, false)) && self.sel.is_none() {
            // the confirm icon without a selection: nothing happens, the list stays (live A/B)
            return Next::Stay;
        }
        // an office-list entry's action keeps the list open underneath (rules-31 §6)
        // (also Spielstand: its row boxes appear over the list)
        // (and the privileges menu: its info boxes open over it, live A/B 2026-11-15)
        let tree = matches!(self.popups.front(), Some(Popup::Choice { menu: Some(Menu::Tree(..) | Menu::Spielstand | Menu::Privileges | Menu::City(_)), .. }))
            // (and Bewerbung: the applicants window opens over its list, live A/B 2026-11-22)
            || matches!((self.popups.front(), &a), (Some(Popup::Choice { menu: Some(Menu::Apply), .. }), Action::Open(Menu::Applicants(..))));
        // a running battle view stays while its tactic answers go out; the fight's end finishes it
        let live = matches!(self.popups.front(), Some(Popup::Battle(v)) if v.live) && matches!(a, Action::Answer(_));
        if live {
        } else if !tree || matches!(a, Action::Close | Action::Nothing) {
            self.popups.pop_front();
        } else if let Action::Open(m) = a {
            // a window opened from the list goes on top of it
            let n = self.popups.len();
            self.open(ctx.assets, m);
            if self.popups.len() > n
                && let Some(p) = self.popups.pop_back()
            {
                self.popups.push_front(p);
            }
            return Next::Stay;
        }
        if self.host_only(&a) {
            return Next::Stay;
        }
        match a {
            Action::Close | Action::Nothing | Action::SkipLot => {}
            Action::EndTurn => {
                (self.branch, self.room) = (None, None);
                self.undo = ctx.assets.prefs.borrow().undo.then(|| Box::new(self.st.clone()));
                self.sim(ctx.assets, Command::EndTurn);
            }
            Action::Undo => {
                if let Some(g) = self.undo_game(ctx.assets) {
                    return Next::Go(Box::new(g));
                }
            }
            // Spiel beenden (0x4D880, rules-38 §6): the game goes to slot 5 [UNVERIFIED: whether the options screen asks
            // for the save], then the credits, then the program ends
            Action::Credits => return self.credits(ctx),
            Action::Quit => {
                self.save_on_exit(ctx.assets);
                return self.credits(ctx);
            }
            Action::Branch(b) => {
                self.branch = Some(b);
                self.unvisited = false;
            }
            Action::GiveUp => {
                (self.branch, self.room) = (None, None);
                // `GiveUp` runs on to the next player itself; a second run showed the game-over scene twice
                self.sim(ctx.assets, Command::GiveUp);
            }
            Action::Room(r) => {
                // leaving the Kontor for one of these rooms re-rolls its music on the way back (rules-39 §4)
                if matches!(r, Some(Room::Schreibstube | Room::Bezahlung | Room::Hinterzimmer | Room::Handel | Room::Kirche)) {
                    self.kontor_left = true;
                }
                (self.branch, self.room) = (None, r);
                // entry music (rules-14 §4.2): trade map and Löhne (0x57E70) group 0x19, castle screen group 0x1A, back room 0x10
                let music = match r {
                    Some(Room::Handel | Room::Bezahlung) => Some((0x19, 2, false)),
                    Some(Room::Burg(_)) => Some((0x1A, 2, false)),
                    Some(Room::Hinterzimmer) => Some((0x10, 2, true)),
                    _ => None,
                };
                if let Some((song, mode, coin)) = music {
                    self.sim(ctx.assets, Command::Music { song, mode, coin });
                }
                if let Some(Room::Burg(p)) = r
                    && self.book_shown.get(self.st.props[p].loc().wrapping_sub(14) as usize) == Some(&true)
                {
                    self.open(ctx.assets, Menu::Orders(p));
                }
            }
            // the EXE's message box is 320 wide at x 160 (live A/B: Bewerbung, Direktoren)
            Action::Text(a) => self.popups.push_front(Form::new(&ctx.assets.text(a)).popup(ctx.assets, 160, 320, None)),
            Action::Bytes(src) => self.popups.push_front(Form::new(&src).popup(ctx.assets, 140, 360, None)),
            Action::Boxed(src, rect) => self.popups.push_front(Form::new(&src).popup_at(rect)),
            Action::SellAll => self.sell_all(ctx.assets),
            Action::Inline(src, acts, rect) => {
                let mut f = Form::new(b"");
                f.inline(&src, acts);
                self.popups.push_front(f.popup_at(rect));
            }
            Action::NewPlayer => {
                // rules-11 §1: before 1671, fewer than six humans, a free start city; one EXE text each
                let free = self.st.clone().pick_start_city().is_some();
                if self.st.year >= 1671 || self.st.humans().count() >= 6 || !free {
                    let refusal = if self.st.humans().count() >= 6 { 0xBDCD0 } else if self.st.year >= 1671 { 0xBDD54 } else { 0xBDDC4 };
                    let mut f = Form::new(&ctx.assets.text(refusal));
                    f.bind(ctx.assets.text(addr::JA), Action::Close);
                    // the no-start-city text sits in the box of the question before it (live 2026-12-15, `ns2`)
                    let rect = if refusal == 0xBDDC4 { [160, 160, 320, 160] } else { [140, 140, 360, 200] };
                    self.popups.push_front(f.popup_at(rect));
                } else {
                    return Next::Go(Box::new(crate::screens::setup::PlayerSetup::join(self.st.clone())));
                }
            }
            Action::ConfirmText(s, rect, yes) => {
                // the EXE's `%j Ja$Z%j Nein` lines are menu items, like `%a`
                let mut f = Form::new(b"");
                let mut src = s.clone();
                while let Some(k) = src.windows(2).position(|w| w == b"%j") {
                    src[k + 1] = b'a';
                }
                f.inline(&src, vec![*yes, Action::Close]);
                self.popups.push_front(f.popup_at(rect));
            }
            Action::Confirm(a, yes) => self.popups.push_front(Self::yes_no(ctx.assets, ctx.assets.text(a), [160, 160, 320, 160], *yes)),
            Action::Sure(a) => return self.act_now(*a, ctx),
            Action::YesNo(s, rect, yes) => self.popups.push_front(Self::yes_no(ctx.assets, s, rect, *yes)),
            Action::Sell(b, good, qty) => {
                let qty = if qty == 0 && good != 0xFF { self.st.props[b].stock(good as usize) } else { qty };
                self.sim(ctx.assets, Command::SellStock { branch: b as u8, good, qty });
            }
            // a privilege dialog starts fresh: first allowed city, number 0 (the army dialog raises it to its minimum)
            Action::Open(m @ (Menu::PrivCity(_) | Menu::Project)) => {
                if let Menu::PrivCity(code) = m {
                    self.priv_city = self.priv_cities(code).first().copied().unwrap_or(0);
                }
                self.priv_n = 0;
                self.open(ctx.assets, m);
            }
            // castle info (0x549C0) rolls the castle music group on opening (rules-14 §4.2, place kinds < 3)
            Action::Open(m @ Menu::CastleInfo(_)) => {
                self.sim(ctx.assets, Command::Music { song: 0x1A, mode: 2, coin: false });
                self.open(ctx.assets, m);
            }
            Action::Open(m) => self.open(ctx.assets, m),
            a @ (Action::Recruit(..) | Action::Dismiss(..) | Action::Fortify(..) | Action::Manoeuvre(..)) => return self.act_troops(a, ctx),
            Action::Sim(cmd, then) => {
                // church bells after a donation or candle (0x49), the organ for an indulgence (0x4A)
                match cmd {
                    Command::Candles | Command::Alms => self.sounds.push(0x49),
                    // formats §10.6: leaving the church closes the church screen
                    Command::LeaveChurch => self.room = None,
                    Command::Indulgence => {
                        self.sounds.push(0x4A);
                        // rules-04b Ablass: the human then gets 0xACF03 in a box (160, 160, 320, 160)
                        self.popups.push_back(Form::new(&ctx.assets.text(0xACF03)).popup_at([160, 160, 320, 160]));
                    }
                    // rules-12 §3.8: the human's success box 2407 (the second-mistress box 2404 is the menu's)
                    Command::TakeMistress => self.popups.push_back(Form::new(&ctx.assets.text_id(2407)).popup_at([160, 140, 320, 200])),
                    _ => {}
                }
                self.sim(ctx.assets, cmd);
                if let Some(m) = then {
                    self.open(ctx.assets, m);
                }
            }
            a @ (Action::Spied(..) | Action::Medicus | Action::Blackmail(..) | Action::Evidence(..) | Action::Sabotage(..)) => return self.act_backroom(a, ctx),
            a @ (Action::Priv(..) | Action::PrivView(..) | Action::PrivPage | Action::PrivHolder(..)) => return self.act_priv(a, ctx),
            a @ Action::Opt(..) => return self.act_opt(a, ctx),
            Action::Step(..) | Action::ToggleOrder(..) => unreachable!("handled by click_form"),
            a @ (Action::Save(..) | Action::SaveName(..) | Action::Load(..)) => return self.act_saves(a, ctx),
            a @ (Action::AnswerPair(..) | Action::Answer(..) | Action::WithSel(..)) => return self.act_answer(a, ctx),
            Action::Select(_) | Action::Inert => unreachable!("returned above"),
        }
        Next::Stay
    }

    /// Troops: recruiting, dismissing, fortifying and the manoeuvre.
    fn act_troops(&mut self, a: Action, ctx: &mut Ctx) -> Next {
        match a {
            Action::Recruit(p, amount) => {
                self.sim(ctx.assets, Command::Recruit { prop: p as u8, money: amount });
                self.amount = 0;
                self.open(ctx.assets, Menu::Recruit(p));
            }
            Action::Dismiss(p, slot, n) => self.sim(ctx.assets, Command::Dismiss { prop: p as u8, slot, amount: n }),
            Action::Fortify(p, which, amount) => {
                self.sim(ctx.assets, Command::Fortify { prop: p as u8, which, amount });
                self.amount = 0;
                self.open(ctx.assets, Menu::Improve(p, which));
            }
            Action::Manoeuvre(p) => {
                let before: Vec<u8> = (0..4).map(|k| self.st.props[p].training(k)).collect();
                self.sim(ctx.assets, Command::Manoeuvre { prop: p as u8 });
                let camp = self.st.props[p].kind() != mad_sim::state::KIND_CASTLE;
                let names = ctx.assets.name_table((if camp { 0xB6BF0 } else { 0xB6BE0 }, 4));
                let k = (0..4).find(|&k| self.st.props[p].training(k) != before[k]).unwrap_or(0);
                let msg = if camp { 0xBFB34 } else { 0xBFB04 };
                self.popups.push_front(Form::new(&subst(&ctx.assets.text(msg), b"%s", &t(&names[k]))).popup(ctx.assets, 140, 360, None));
                self.open(ctx.assets, Menu::Manoeuvre(p));
            }
            _ => unreachable!("dispatched by `act_now`"),
        }
        Next::Stay
    }

    /// Privileges: the view, the dialogs and the holder pages.
    fn act_priv(&mut self, a: Action, ctx: &mut Ctx) -> Next {
        match a {
            Action::PrivView(code) => {
                let holder = self.priv_holder_of();
                self.sim(ctx.assets, Command::PrivilegeView { holder: holder as u8, code });
                self.open(ctx.assets, Menu::PrivAsk(code));
            }
            Action::Priv(code, a, b) => {
                let holder = self.priv_holder_of();
                self.popups.retain(|p| !matches!(p, Popup::Choice { menu: Some(Menu::PrivCity(_) | Menu::PrivArmy(_) | Menu::PrivAsk(_) | Menu::Project | Menu::Tree(..)), .. } | Popup::Map(_)));
                let loc = self.st.persons[holder].loc() as usize;
                self.sim(ctx.assets, Command::Privilege { holder: holder as u8, code, a, b });
                let tid = |n: u32| ctx.assets.text_id(n);
                let name_id = u32::from_le_bytes(ctx.assets.exe_bytes(0x86778 + 4 * code as u32, 4).try_into().unwrap());
                // the army dialog prints "Euer Heer wird mit Waffen ausgerüstet..." under its text and waits for a click
                // (rules-38 §2.6 step 6, §2.7)
                if matches!(code, 28 | 29) {
                    self.open(ctx.assets, Menu::PrivArmy(code));
                    if let Some(p) = self.popups.pop_back() {
                        self.close_in_dialog(p, &tid(2147));
                    }
                }
                // the info boxes after a dialog (rules-38 §2.10, 2.11)
                let after = match code {
                    53 => Some((subst(&tid(3056), b"%s", &t(self.loc(loc as u8))), [160, 180, 320, 120])),
                    54 | 84 if a < 2 => Some((subst_seq(&tid(name_id + 5), b"%s", &[t(self.loc(loc as u8)), tid(name_id + 2 + a as u32)]), [160, 140, 320, 200])),
                    _ => None,
                };
                if let Some((src, rect)) = after {
                    self.popups.push_front(Form::new(&src).popup_at(rect));
                }
                if code == 25 {
                    self.reopen(ctx.assets, Menu::Insurance);
                }
            }
            Action::PrivPage => {
                self.priv_page ^= 1;
                self.reopen(ctx.assets, Menu::Privileges);
            }
            Action::PrivHolder(x) => {
                (self.priv_holder, self.priv_page) = (x, 0);
                self.reopen(ctx.assets, Menu::Privileges);
            }
            _ => unreachable!("dispatched by `act_now`"),
        }
        Next::Stay
    }

    /// The back room: spies, the medicus, blackmail, evidence and sabotage.
    fn act_backroom(&mut self, a: Action, ctx: &mut Ctx) -> Next {
        match a {
            Action::Spied(target, price) => {
                let Some(me) = self.me() else { return Next::Stay };
                let name = self.person_name(target);
                let first = self.first_name(target as usize);
                let genitive = if first.ends_with(['s', 'z', 'x']) { format!("{first}'") } else { format!("{first}s") };
                let Some(i) = self.st.spy_contract(me, target as usize) else {
                    self.sim(ctx.assets, Command::Spies { target, price });
                    // the yearly cost is a third of the tree price (rules-04 §3.2; live A/B)
                    let src = subst(&subst(&ctx.assets.text(0xBC904), b"%3N1", &t(&self.pref(target, 3, 1))), b"%d", dotted(price / 3).as_bytes());
                    self.popups.push_front(Form::new(&src).popup(ctx.assets, 120, 400, None));
                    return Next::Stay;
                };
                // A contract exists: the EXE's menus for a running (0xBC7E8) or paused (0xBC840) one.
                let toggle = Action::Sim(Command::Spies { target, price: 0 }, None);
                let (src, acts) = if self.st.heap.recs[i][9] != 0 {
                    (ctx.assets.text(0xBC7E8), vec![Action::Evidence(target), toggle, Action::Close])
                } else {
                    (ctx.assets.text(0xBC840), vec![toggle, Action::Evidence(target), Action::Sim(Command::CancelSpies { target }, None), Action::Close])
                };
                let src = subst(&subst(&src, b"%4N3", &t(&name)), b"%2N1", &t(&genitive));
                let mut f = Form::new(b"");
                f.inline(&src, acts);
                self.popups.push_front(f.popup(ctx.assets, 120, 400, None));
            }
            Action::Medicus => {
                let Some(me) = self.me() else { return Next::Stay };
                let level = 11 - (self.st.persons[me].life() as usize / 2).min(11);
                // the twelve verdicts follow each other in the EXE, one NUL apart
                let mut a = 0xA1E50;
                let mut line = vec![];
                for _ in 0..=level {
                    line = ctx.assets.text(a);
                    a += line.len() as u32 + 1;
                    while ctx.assets.exe_bytes(a, 1) == [0] {
                        a += 1;
                    }
                }
                let src = subst(&ctx.assets.text(0xA1E09), b"%s", &line);
                self.popups.push_front(Form::new(&src).popup(ctx.assets, 120, 400, None));
            }
            Action::Blackmail(target) => self.sim(ctx.assets, Command::Blackmail { target }),
            Action::Evidence(target) => {
                let Some(me) = self.me() else { return Next::Stay };
                let n = self.st.spy_contract(me, target as usize).map_or(0, |i| mad_sim::heap::r32(&self.st.heap.recs[i], 0x0B).count_ones());
                let src = subst(&subst(&ctx.assets.text(0xBC8BC), b"%3N5", &t(&self.person_name(target))), b"%d", &t(&dotted(n)));
                // What can be done with evidence is ours: blackmail or denounce (rules-04 §3.4, §3.5).
                let mut f = Form::new(&src);
                f.raw(b"$Z$C").item(t("Erpressen"), Action::Blackmail(target)).raw(b"   ").item(t("Anzeigen"), Action::Open(Menu::Listener(target))).raw(b"   ").item(t("Zurück"), Action::Close);
                self.popups.push_front(f.popup(ctx.assets, 120, 400, None));
            }
            Action::Sabotage(target, price) => {
                let name = self.first_name(target as usize);
                let genitive = if name.ends_with(['s', 'z', 'x']) { format!("{name}'") } else { format!("{name}s") };
                let (src, acts) = if self.st.saboteur_on(self.me().unwrap_or(0), target as usize).is_some() {
                    (ctx.assets.text(0xBC994), vec![Action::Sim(Command::CancelSaboteur { target }, None), Action::Close])
                } else {
                    (ctx.assets.text(0xBCA0C), vec![Action::Sim(Command::Saboteur { target, price }, None), Action::Close])
                };
                let _ = genitive;
                let src = subst(&subst(&src, b"%2N1", &t(&self.pref(target, 2, 1))), b"%d", dotted(price).as_bytes());
                let mut f = Form::new(b"");
                f.inline(&src, acts);
                self.popups.push_front(f.popup(ctx.assets, 120, 400, None));
            }
            _ => unreachable!("dispatched by `act_now`"),
        }
        Next::Stay
    }

    /// The option windows: game options and our Extras.
    fn act_opt(&mut self, a: Action, ctx: &mut Ctx) -> Next {
        match a {
            Action::Opt(o, m) => {
                let mut failed = None;
                match o {
                    Opt::Flag(bit) => {
                        self.cfg.opts ^= bit;
                        (self.cfg.end, self.cfg.announce) = (self.cfg.opts as u8, self.cfg.opts & 0x100 != 0);
                    }
                    // steps of 8, clamped at 0 and the top (rules-44 §1.2)
                    Opt::Vol(i, d) => {
                        let (v, top) = (self.cfg.vol[i], if i == 2 { 255 } else { 127 });
                        self.cfg.vol[i] = if d < 0 { v.saturating_sub(8) } else if v >= top - 8 { top } else { v + 8 };
                    }
                    // Sprachausgabe is bit 0x80 of the option dword (rules-44 §1.2)
                    Opt::Voice => self.cfg.opts ^= 0x80,
                    Opt::Film => self.cfg.black_box = !self.cfg.black_box,
                    Opt::Scroll => self.cfg.text_speed = (self.cfg.text_speed + 1) % 6,
                    Opt::Pref(k) => {
                        let mut p = ctx.assets.prefs.borrow_mut();
                        match k {
                            Pref::Fullscreen => p.fullscreen ^= true,
                            Pref::IntegerScale => p.integer_scale ^= true,
                            Pref::Look => p.look = p.look.next(),
                            Pref::Speed => p.speed = p.speed % 4 + 1,
                            Pref::Autosave => p.autosave_years = match p.autosave_years { 0 => 1, 1 => 5, 5 => 10, _ => 0 },
                            Pref::Undo => p.undo ^= true,
                            Pref::SavePreview => p.save_preview ^= true,
                            // Aus, Ein (box at the pointer), Zeile (line at the bottom)
                            Pref::Tooltips => (p.tooltips, p.tip_line) = match (p.tooltips, p.tip_line) {
                                (false, _) => (true, false),
                                (true, false) => (true, true),
                                (true, true) => (false, false),
                            },
                            Pref::Shortcuts => p.shortcuts ^= true,
                            Pref::Warnings => p.warnings ^= true,
                            Pref::Lang => p.lang = if p.lang == crate::prefs::Lang::De { crate::prefs::Lang::En } else { crate::prefs::Lang::De },
                            Pref::ProductionHelp => p.production_help ^= true,
                            Pref::DebtMercy => p.debt_mercy ^= true,
                            Pref::MoreWorkers => p.more_workers ^= true,
                            Pref::SeedChoice => p.seed_choice ^= true,
                            Pref::Network => p.network ^= true,
                            Pref::SellAll => p.sell_all ^= true,
                            Pref::Ledger => p.ledger ^= true,
                            Pref::PriceTable => p.price_table ^= true,
                            Pref::EventLog => p.event_log ^= true,
                            Pref::Stats => p.stats ^= true,
                            Pref::OrderCopy => p.order_copy ^= true,
                            Pref::Confirmations => p.confirmations ^= true,
                            Pref::OfficeInfo => p.office_info ^= true,
                            Pref::SkipTrial => p.skip_trial ^= true,
                            Pref::ContestNames => p.contest_names ^= true,
                            Pref::AutoHeir => p.auto_heir ^= true,
                            Pref::Slippage => p.slippage ^= true,
                            Pref::RivalTraders => p.rival_traders ^= true,
                            Pref::LateSinks => p.late_sinks ^= true,
                            Pref::AutoRepair => p.auto_repair ^= true,
                            Pref::Reactivate => p.reactivate ^= true,
                            Pref::CostGuard => p.cost_guard ^= true,
                            Pref::LoanSummary => p.loan_summary ^= true,
                            Pref::ReportHeader => p.report_header ^= true,
                            Pref::SkipLot => p.skip_lot ^= true,
                            Pref::MidiMusic => {
                                p.midi_music ^= true;
                                ctx.audio.use_midi(p.midi_music, ctx.music_dir.as_deref());
                                self.midi_problem = ctx.audio.midi_problem();
                            }
                        }
                        self.st.house = p.house();
                        if let Err(e) = p.save(&ctx.assets.user_saves) {
                            failed = Some(e);
                        }
                    }
                }
                // the Musik screen saves the config when it is left; the others wait for the next save point (rules-44 §1.1)
                if m == Menu::Music {
                    failed = failed.or(self.store_config(ctx.assets).err());
                }
                self.open(ctx.assets, m);
                if let Some(e) = failed {
                    self.popups.push_front(write_failed(ctx.assets, &e));
                }
            }
            _ => unreachable!("dispatched by `act_now`"),
        }
        Next::Stay
    }

    /// Saving and loading.
    fn act_saves(&mut self, a: Action, ctx: &mut Ctx) -> Next {
        match a {
            Action::SaveName(k) => {
                (self.save_edit, self.entry) = (Some(k), TextEntry { buf: vec![], max: 30 });
                self.open(ctx.assets, Menu::Save);
            }
            Action::Save(k) => match self.with_preview(ctx.assets, ctx.assets.write_save(k, &self.st.to_game_dat())) {
                Ok(p) => {
                    eprintln!("saved {}", p.display());
                    if let Err(e) = self.store_config(ctx.assets) {
                        self.popups.push_front(write_failed(ctx.assets, &e));
                        return Next::Stay;
                    }
                    // "Spielstand gespeichert..." (EXE 0xBDC78)
                    self.popups.push_front(Form::new(&ctx.assets.text(0xBDC78)).popup(ctx.assets, 100, 440, None));
                }
                Err(e) => self.info(ctx.assets, &format!("Fehler beim Speichern: {e}")),
            },
            Action::Load(k) => match menu::read_save(ctx.assets, &ctx.assets.save_path(k), Some(self.st.rng)) {
                Ok(g) => return Next::Go(Box::new(g)),
                Err(e) => self.info(ctx.assets, &e),
            },
            _ => unreachable!("dispatched by `act_now`"),
        }
        Next::Stay
    }

    /// Answers to the sim's questions and choices from a list.
    fn act_answer(&mut self, a: Action, ctx: &mut Ctx) -> Next {
        match a {
            Action::AnswerPair(a, b) => {
                if let Some(Pending { cmd, mut answers, .. }) = self.pending.take() {
                    answers.extend([a, b]);
                    self.run_cmd(ctx.assets, cmd, answers);
                }
            }
            Action::WithSel(acts, _) => {
                let Some(k) = self.sel.take() else { return Next::Stay };
                if let Some(a) = acts.get(k as usize).cloned() {
                    return self.act(a, ctx);
                }
            }
            Action::Answer(v) => {
                if let Some(Pending { cmd, mut answers, ask }) = self.pending.take() {
                    answers.push(v);
                    if let Ask::Tactics { .. } = ask {
                        self.tactic_answer(&mut answers);
                    }
                    self.church_after(ctx.assets, &ask, v);
                    // a menu printed into the report window (gifts, sub-plots) stays there, the reaction prints right
                    // under it (rules-63 §2, rules-13)
                    if let Some((src, items)) = self.turn_end.report_menu.take() {
                        // the chosen gem stays lit (live A/B 2026-11-22); inline menus answer bullet k with Answer(k)
                        self.turn_end.window.push(raw_line(&answered(&src, &items), Some(v as usize)));
                        // the siege goes on (0x9F69D) or is dissolved (0x9F673), printed under the answer (rules-21 §2.2)
                        if let Ask::ContinueSiege { .. } = ask {
                            self.turn_end.window.push(raw_line(&ctx.assets.text(if v == 0 { 0x9F69D } else { 0x9F673 }), None));
                        }
                    }
                    self.run_cmd(ctx.assets, cmd, answers);
                    if let Ask::Match { target, .. } = ask {
                        self.kupplerin_after(ctx.assets, target as usize, v == 0);
                    }
                    // the donation prints "Ihr stiftet ein..." under the building menu and waits for a click (rules-38
                    // §2.3 step 4)
                    if let Ask::Building { city, .. } = ask
                        && v < 5
                        && self.pending.is_none()
                    {
                        let tid = |n: u32| ctx.assets.text_id(n);
                        let mut f = Form::default();
                        self.question(ctx.assets, &mut f, &ask);
                        let msg = subst_seq(&tid(2528), b"%s", &[tid(2520 + v), t(self.loc(city))]);
                        self.close_in_dialog(f.popup_at([120, 120, 400, 240]).with_menu(Menu::PrivAsk(9)), &msg);
                    }
                }
            }
            _ => unreachable!("dispatched by `act_now`"),
        }
        Next::Stay
    }

    /// Ours: the game as it was before the last turn end (like a load of that moment), once.
    pub(super) fn undo_game(&mut self, assets: &Assets) -> Option<Game> {
        let mut st = *self.undo.take()?;
        // a fresh seed, so the same decisions can turn out differently
        st.rng = mad_sim::rng::Rng::new(crate::screens::setup::clock_seed());
        let mut g = Game::start(assets, st);
        g.seed = self.seed;
        Some(g)
    }

    fn info(&mut self, assets: &Assets, s: &str) {
        let mut f = Form::new(b"$C");
        f.txt(s);
        self.popups.push_front(f.popup(assets, 100, 440, None));
    }

    /// Click on a form item: words and digits step by the clicked half and the open menu is
    /// rebuilt; everything else acts.
    /// A dialog that prints its closing line under its own text and waits for a click (rules-38 §2.3 step 4, §2.6
    /// step 6): `p` as it was answered, its items inert, `msg` below; any click closes it (`click_form`).
    fn close_in_dialog(&mut self, p: Popup, msg: &[u8]) {
        let Popup::Choice { rect, mut src, items, acts, menu, gems } = p else { return };
        src.extend_from_slice(msg);
        let acts = vec![Action::Inert; acts.len()];
        self.popups.push_front(Popup::Choice { rect, src, items, acts, menu, gems });
    }

    pub(super) fn click_form(&mut self, ctx: &mut Ctx, w: &Window, acts: &[Action], pos: (i32, i32)) -> Next {
        // A window without choices (information, or an answered dialog with its closing line, `close_in_dialog`)
        // closes on any click; the Bewerbung applicants window only on a right click (live A/B 2026-11-22: left
        // clicks on its text and its corner do nothing)
        if acts.iter().all(|a| matches!(a, Action::Inert)) {
            if !matches!(self.popups.front(), Some(Popup::Choice { menu: Some(Menu::Applicants(..)), .. })) {
                self.popups.pop_front();
            }
            return Next::Stay;
        }
        let Some(k) = w.item_at(pos) else { return Next::Stay };
        let r = w.item_rect(k);
        let up = pos.1 < r.y + r.h / 2;
        match acts[k].clone() {
            Action::Step(f, step) => self.step(ctx.assets, f, if up { step } else { -step }),
            Action::ToggleOrder(b, k) => {
                let on = self.st.props[b].order(k as usize)[7] != mad_sim::economy::ST_CONFIRMED;
                self.sim(ctx.assets, Command::ConfirmOrder { branch: b as u8, slot: k, on });
            }
            a => return self.act(a, ctx),
        }
        if let Some(Popup::Choice { menu: Some(m), .. }) = self.popups.front() {
            let m = *m;
            self.reopen(ctx.assets, m);
        }
        Next::Stay
    }
}
