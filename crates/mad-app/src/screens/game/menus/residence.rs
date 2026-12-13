use super::*;

impl Game {
    /// Branch and residence windows: storage, transport, directors, residence purchase and building.
    pub(super) fn open_residence(&mut self, assets: &Assets, m: Menu, h: usize) {
        let mut f = Form::default();
        match m {
            Menu::Storage(b) => {
                // rules-34 §2: window (60, 100, 520, 320), two columns, sell spinners, offers below
                let pr = &self.st.props[b];
                let c = pr.loc() as usize;
                let city = &self.st.cities[c];
                let (area, price) = ([pr.wood() as u32, pr.stone() as u32], [city.level_a() as u32, city.level_b() as u32]);
                f.raw(&super::super::subst(&assets.text(0xBEE28), b"%o", &t(self.loc(c as u8))));
                self.form_icons.retain(|i| i.0 != m);
                for k in 0..2usize {
                    let name = assets.text(0x87122 + 6 * k as u32);
                    let head = super::super::subst_seq(&super::super::subst(&assets.text(0xBEE48), b"%s", &name), b"%w", &[t(&area[k].to_string()), t(&price[k].to_string())]);
                    let cut = head.windows(2).position(|w| w == b"%j").unwrap_or(head.len());
                    f.raw(format!("$|$2H$Z${k}/").as_bytes()).raw(&head[..cut]);
                    self.form_icons.push((m, f.items.len(), 0x6F));
                    let amt = self.amts[k].min(area[k].min(999));
                    // the `%j` icon reserves 32 px (rules-47; live A/B)
                    f.item(vec![crate::text::PAD_MARK, 32], Action::Sim(Command::SellStorage { branch: b as u8, m2: amt as u16, stone: k == 1 }, Some(m)));
                    f.raw(b" ").digits(amt, 3, Field::Amt(k as u8, area[k].min(999))).raw(b" m$18c verkaufen$E");
                }
                let mut row = [0i32; 2];
                for s in 0..3u8 {
                    let v = rd16(&self.st.globals.0, G(OFFERS) + 6 * c + 2 * s as usize) as u32;
                    if v == 0 {
                        continue;
                    }
                    let (k, v) = if v > 10000 { (1usize, v - 10000) } else { (0, v) };
                    let y = 192 + 36 * row[k];
                    row[k] += 1;
                    let pos = if (y / 12) % 2 == 1 { format!("$|${}H", (y / 12 - 1) / 2) } else { format!("$|${}H$Z", (y / 12 - 2) / 2) };
                    f.raw(format!("{pos}${k}/").as_bytes());
                    self.form_icons.push((m, f.items.len(), 0x78 + k as u16));
                    f.item([t(&format!("      {} m", dotted(v))), vec![18], t(" kaufen")].concat(), Action::Sim(Command::BuyStorage { branch: b as u8, k: s }, Some(m))).raw(b"$E");
                }
                if row == [0, 0] {
                    f.raw(b"$|$7H").raw(&assets.text(0xBEEA8));
                }
                self.popups.push_back(f.popup_at([60, 100, 520, 320]).with_menu(m));
            }
            Menu::Transport(b, tr) => {
                // rules-34 §4: window (100, 20, 440, 440); `tr` 0..2 is the page-1 kind, 3..5 page 2 (Mehr...)
                let pr = &self.st.props[b];
                let c = pr.loc() as usize;
                let (tk, k) = (tr as usize % 3, tr as usize);
                if tk == 1 && !mad_sim::economy::navigable(c) {
                    self.popups.push_back(Form::new(&super::super::subst(&assets.text(0xBF0B0), b"%o", &t(self.loc(c as u8)))).popup_at([160, 160, 320, 160]));
                    return;
                }
                let o = pr.owner();
                let count = |ty: u8, kk: usize| -> u32 { self.st.heap.all(ty, o, b as u8).into_iter().filter(|&i| self.st.heap.recs[i][4] as usize == kk).map(|i| self.st.heap.recs[i][5] as u32).sum() };
                let (inbuild, inrepair) = (count(10, k), count(11, k));
                let more = pr.trans(tk + 3) != 0 || count(10, tk + 3) != 0 || count(11, tk + 3) != 0;
                let names = |a: u32| assets.name_table((a, 3));
                let title = if more {
                    super::super::subst_seq(&assets.text(0xBF100), b"%s", &[t(&names(0xB4954)[tk]), t(&names(0xB4960)[tk])])
                } else {
                    super::super::subst(&assets.text(0xBF114), b"%s", &t(&names(0xB4954)[tk]))
                };
                f.raw(&title);
                let (stock, cond, p) = (pr.trans(k) as u32, pr.cond(k) as u32, self.st.cities[c].tprice(k) as u32);
                // display-only counts are 2-digit number items without padding: a fixed slot, the digits left in it
                // (rules-47 §7, formats §8.6; live A/B: "Im Lager: 1" is centred on the slot)
                let num = |v: u32| [&[crate::text::PAD_MARK, num_slot(assets, 2)][..], &t(&v.to_string())].concat();
                f.raw(&assets.text(0xBF124)).bind(num(stock), Action::Nothing);
                if stock > 0 {
                    f.raw(&super::super::subst(&assets.text(0xBF13C), b"%d", &t(&cond.to_string())));
                } else {
                    f.raw(&assets.text(0xBF14C));
                }
                // 0xBF15C: Im Bau / In Reparatur, then the sell row (icon, spinner, price shown as cond·P/300)
                let body = assets.text(0xBF15C);
                let cut = body.windows(2).position(|w| w == b"%j").unwrap_or(body.len());
                f.raw(&super::super::subst_seq(&body[..cut], b"%d", &[t(&dotted(p)), t(&dotted((100 - cond.min(100)) * p / 100))]));
                f.bind(num(inbuild), Action::Nothing).bind(num(inrepair), Action::Nothing);
                let br = b as u8;
                let amt = |s: usize, max: u32| self.amts[s].min(max);
                let row = |f: &mut Form, icon: u16, s: usize, max: u32, label: &str, act: Action, icons: &mut Vec<(Menu, usize, u16)>| {
                    icons.push((m, f.items.len(), icon));
                    // the `%j` icon reserves its 32 px, then a space (rules-47; was five spaces = 30 px)
                    f.item(vec![crate::text::PAD_MARK, 32], act).raw(b" ").digits(amt(s, max), 2, Field::Amt(s as u8, max)).txt(label).raw(b"$Z");
                };
                let mut icons = vec![];
                let sell = Action::Sim(Command::SellTransporters { branch: br, t: k as u8, n: amt(0, stock) as u8 }, Some(m));
                row(&mut f, 0x6F, 0, stock, &format!(" Verkaufen zu {} Talern", dotted(cond * p / 300)), sell, &mut icons);
                if k < 3 {
                    let build = Action::Sim(Command::BuildTransporters { branch: br, t: k as u8, n: amt(1, 99 - inbuild.min(99)) as u8 }, Some(m));
                    row(&mut f, 0x82, 1, 99 - inbuild.min(99), " Bauauftrag", build, &mut icons);
                } else {
                    f.raw(b"$Z");
                }
                let repair = Action::Sim(Command::RepairTransporters { branch: br, t: k as u8, n: amt(2, stock) as u8 }, Some(m));
                row(&mut f, 0x83, 2, stock, " Reparatur", repair, &mut icons);
                let lot = if !self.st.auction_pending() {
                    Action::Boxed(assets.text(0xBF200), [140, 180, 360, 120])
                } else if self.st.lot_full(self.me().unwrap_or(0), b, k, amt(3, stock) as u8) {
                    Action::Boxed(super::super::subst(&assets.text(0xBF234), b"%8s", &assets.text_id(7 * 107 + 19 + k as u32)), [160, 160, 320, 160])
                } else {
                    Action::Sim(Command::AuctionTransporters { branch: br, t: k as u8, n: amt(3, stock) as u8 }, Some(m))
                };
                row(&mut f, 0x70, 3, stock, " Versteigern", lot, &mut icons);
                if more {
                    f.raw(b"$|$16H$Z$C").item(t("Mehr..."), Action::Open(Menu::Transport(b, ((k + 3) % 6) as u8)));
                }
                self.form_icons.retain(|i| i.0 != m);
                self.form_icons.extend(icons);
                self.trans_pic = (m, [0x7C, 0x7E, 0x80, 0x7D, 0x7F, 0x81][k]);
                self.popups.push_back(f.popup_at([100, 20, 440, 440]).with_menu(m));
            }
            Menu::Directors => {
                // §10.2: window (40, y) width 560, one row per director with his budget.
                let rows: Vec<(usize, u8)> = self
                    .st
                    .props_of(h, mad_sim::state::KIND_BRANCH)
                    .filter_map(|b| {
                        let d = self.st.props[b].director();
                        (d != mad_sim::state::NONE).then_some((b, d))
                    })
                    .collect();
                if rows.is_empty() {
                    f.raw(&assets.text(addr::NO_DIRECTORS));
                    // a plain message box when there are none (live A/B capture)
                    self.popups.push_back(f.popup(assets, 160, 320, Some(m)));
                    return;
                } else {
                    f.raw(&assets.text(addr::DIRECTORS_TITLE));
                    for (b, d) in rows {
                        f.raw(b"$L").txt(&format!("{} in {}:", self.person_name(d), self.loc(self.st.props[b].loc()))).raw(b"$E$R");
                        f.digits(self.st.props[b].budget(), 6, Field::Budget(b)).txt(" Taler").raw(b"$N");
                    }
                    f.raw(&assets.text(addr::DIRECTORS_FOOT));
                }
                let h = (f.layout_height(assets, 560) + 12).clamp(80, 440);
                self.popups.push_back(f.popup_at([40, (480 - h) / 2, 560, h]).with_menu(m));
            }
            Menu::Residence(b) => {
                // rules-34 §1: window (60, 40, 520, 400), picture of the level, six icon items
                let pr = &self.st.props[b];
                let (word, c) = (pr.residence(), pr.loc());
                f.raw(&assets.text(0xBE8E4));
                if pr.has_residence() {
                    if word & 0xE0 == 0 {
                        f.raw(b"$N");
                    }
                    let s = super::super::subst(&assets.text(0xBE8F8), b"%1W", &t(&self.wform(assets, 1, word)));
                    f.raw(&super::super::subst(&s, b"%o", &t(self.loc(c))));
                } else {
                    f.raw(&super::super::subst(&assets.text(0xBE908), b"%o", &t(self.loc(c))));
                }
                f.raw(&assets.text(0xBE934));
                let sell = super::super::subst(&super::super::subst(&assets.text(0xBEAD8), b"%4W", &t(&self.wform(assets, 4, word))), b"%d", &t(&dotted(self.st.residence_value_of(b) / 3)));
                let cost = (self.st.res_value(b, (word & 0xFF) | 0x6400) - self.st.residence_value_of(b)).max(100);
                let reno = super::super::subst(&super::super::subst(&super::super::subst(&assets.text(0xBED84), b"%2W", &t(&self.wform(assets, 2, word))), b"%d", &t(&dotted(cost))), b"%l", &t(&(self.st.year as u32 + 1 + ((word >> 8) < 25) as u32).to_string()));
                let lot = Action::Open(Menu::ResAuction(b));
                let acts = [
                    (3, "Kaufen", Action::Open(Menu::ResBuy(b))),
                    (3, "Bauen", Action::Open(Menu::ResBuild(b))),
                    (7, "Verkaufen", Action::ConfirmText(sell, [80, 120, 480, 240], Box::new(Action::Sim(Command::SellResidence { branch: b as u8 }, Some(m))))),
                    (6, "Versteigern", lot),
                    (7, "Erweitern", Action::Open(Menu::ResExtend(b))),
                    (7, "Renovieren", Action::ConfirmText(reno, [80, 100, 480, 280], Box::new(Action::Sim(Command::RenovateResidence { branch: b as u8 }, Some(m))))),
                ];
                for (flags, label, act) in acts {
                    let act = self.residence_check(assets, b, flags).unwrap_or(act);
                    f.icon_item(label, act).raw(b"$Z");
                }
                self.popups.push_back(f.popup_at([60, 40, 520, 400]).with_menu(m));
            }
            Menu::ResBuy(b) => {
                // rules-35 §1: the three offers with bullets (price V·11/10), credit line, Kaufen icon;
                // a click on an offer buys at once (the original selects, then buys with the icon)
                let pr = &self.st.props[b];
                let c = pr.loc() as usize;
                f.raw(&assets.text(0xBE99C));
                f.gems = true;
                self.form_icons.retain(|i| i.0 != m);
                let mut buys = vec![];
                for k in 0..3u8 {
                    let w = self.st.residence_offer(c, k as usize);
                    let label = format!("{} für {} Taler", self.wform(assets, 5, w), dotted(self.st.res_value(b, w) * 11 / 10));
                    f.bullet(&label.chars().filter_map(super::super::cp437).collect::<Vec<u8>>(), Action::Select(k as u32)).raw(b"$Z$|");
                    buys.push(Action::Sim(Command::BuyResidence { branch: b as u8, k }, Some(Menu::Residence(b))));
                }
                if pr.has_residence() {
                    f.raw(&super::super::subst(&assets.text(0xBE9F8), b"%d", &t(&dotted(self.st.residence_value_of(b) * 2 / 3))));
                }
                f.raw(b"$Z$L");
                self.form_icons.push((m, f.items.len(), 0x6A));
                f.icon_item("Kaufen", Action::WithSel(buys, false)).raw(b"$N");
                self.popups.push_back(f.popup_at([60, 40, 520, 400]).with_menu(m));
            }
            Menu::ResBuild(b) => {
                // rules-35 §2: all ten levels with their listed price, credit line, Bauen icon
                let pr = &self.st.props[b];
                let c = pr.loc() as usize;
                f.raw(&assets.text(0xBEA28));
                f.gems = true;
                self.form_icons.retain(|i| i.0 != m);
                let lvl = self.st.cities[c].building_level() as i64;
                let mut builds = vec![];
                for k in 0..10u16 {
                    builds.push(Action::Sim(Command::BuildResidence { branch: b as u8, level: k as u8 }, Some(Menu::Residence(b))));
                    let price = (lvl + 150) * self.st.res_value(b, 0x5000 | k) / 200;
                    let name: Vec<u8> = Self::u_form(assets, 1, 0x3A + k as u32);
                    f.bullet(&name, Action::Select(k as u32));
                    f.raw(b"$E$R").txt(&format!("{} Taler", dotted(price))).raw(b"$E$|$N");
                }
                if pr.has_residence() {
                    f.raw(&super::super::subst(&assets.text(0xBEA78), b"%d", &t(&dotted(self.st.residence_value_of(b) * 2 / 3))));
                }
                f.raw(b"$Z$L");
                self.form_icons.push((m, f.items.len(), 0x6E));
                f.icon_item("Bauen", Action::WithSel(builds, true)).raw(b"$N");
                self.popups.push_back(f.popup_at([120, 20, 400, 440]).with_menu(m));
            }
            Menu::ResAuction(b) => {
                // rules-35 §4: three layouts (no auction / lot exists / register), one click closes
                let pr = &self.st.props[b];
                let word = pr.residence();
                f.raw(&assets.text(0xBEB34));
                self.form_icons.retain(|i| i.0 != m);
                let auction = self.st.heap.find(3, mad_sim::state::NOBODY, mad_sim::heap::ANY).map(|i| self.st.heap.recs[i][3] as u32);
                match auction {
                    None => {
                        f.raw(&assets.text(0xBEB54).iter().copied().take_while(|&c| c != b'%').collect::<Vec<u8>>()).raw(b"$Z");
                    }
                    Some(n) => {
                        let year = t(&(self.st.year as u32 + n).to_string());
                        let lot = self.st.heap.find(14, pr.owner(), b as u8).is_some();
                        let (addr, form, act, label) = if lot {
                            (0xBEB90, 1, Action::Sim(Command::WithdrawLot { prop: b as u8 }, None), "Angebot zurückziehen")
                        } else {
                            (0xBEC04, 4, Action::Sim(Command::AuctionProperty { prop: b as u8 }, None), "Versteigern")
                        };
                        let s = super::super::subst(&super::super::subst(&assets.text(addr), b"%l", &year), format!("%{form}W").as_bytes(), &t(&self.wform(assets, form, word)));
                        f.raw(&s[..s.windows(2).position(|w| w == b"%j" || w == b"%M").unwrap_or(s.len())]);
                        self.form_icons.push((m, f.items.len(), 0x70));
                        f.icon_item(label, act).raw(b"$Z");
                        self.form_icons.push((m, f.items.len(), 0x30));
                        f.icon_item("Zurück.", Action::Close).raw(b"$N");
                    }
                }
                self.popups.push_back(f.popup_at([80, 120, 480, 240]).with_menu(m));
            }
            Menu::ResExtend(b) => {
                // rules-35 §5: the missing extensions with their cost; a click orders that one
                let word = self.st.props[b].residence();
                if word & 0xE0 == 0xE0 {
                    self.popups.push_back(Form::new(&super::super::subst(&assets.text(0xBEC7C), b"%3W", &t(&self.wform(assets, 3, word)))).popup_at([160, 140, 320, 200]));
                    return;
                }
                f.raw(&super::super::subst(&assets.text(0xBECBC), b"%3W", &t(&self.wform(assets, 3, word))));
                f.gems = true;
                self.form_icons.retain(|i| i.0 != m);
                let v0 = self.st.residence_value_of(b);
                for (bit, name) in [(0x20u8, "Park"), (0x40, "Nebengebäude"), (0x80, "Ländereien")] {
                    if word as u8 & bit == 0 {
                        let cost = self.st.res_value(b, word | bit as u16) - v0;
                        f.bullet(&format!("{name} für {} Taler", dotted(cost)).chars().filter_map(super::super::cp437).collect::<Vec<u8>>(), Action::Sim(Command::ExtendResidence { branch: b as u8, bits: bit }, Some(Menu::Residence(b)))).raw(b"$N$|");
                    }
                }
                f.raw(b"$Z$L");
                self.form_icons.push((m, f.items.len(), 0x71));
                f.icon_item("Erweitern lassen", Action::Close).raw(b"$N");
                self.popups.push_back(f.popup_at([80, 120, 480, 240]).with_menu(m));
            }
            Menu::Director(b) => {
                let d = self.st.props[b].director();
                if d == mad_sim::state::NONE {
                    self.sim(assets, Command::HireDirector { branch: b as u8 });
                    return;
                }
                // rules-34 §3.2: one box (80, 120, 480, 240) with the dismissal icon 0x7B
                let s = super::super::subst(&assets.text(0xBEFE0), b"%3N5", &t(&self.pref(d, 3, 5)));
                let s = super::super::subst_seq(&s, b"%d", &[t(&self.st.director_fee_pct(d as usize).to_string()), t(&dotted(self.st.props[b].budget()))]);
                let s = super::super::subst(&super::super::subst(&s, b"%1N0", &t(&self.pref(d, 1, 0))), b"%4N1", &t(&self.pref(d, 4, 1)));
                let cut = s.windows(2).position(|w| w == b"%j").unwrap_or(s.len());
                f.raw(&s[..cut]);
                self.form_icons.retain(|i| i.0 != m);
                self.form_icons.push((m, f.items.len(), 0x7B));
                let label = s[cut..].strip_prefix(b"%j").unwrap_or(b"").iter().copied().take_while(|&c| c != b'$').collect::<Vec<u8>>();
                f.item([b"     ".to_vec(), label].concat(), Action::Sim(Command::FireDirector { branch: b as u8 }, None)).raw(b"$N");
                self.popups.push_back(f.popup_at([80, 120, 480, 240]).with_menu(m));
            }
            _ => unreachable!(),
        }
    }
}
