use super::*;

impl Game {
    /// Our own windows (Extras): ledger, prices, Chronik, keys, production help.
    pub(super) fn open_ours(&mut self, assets: &Assets, m: Menu, h: usize) {
        let mut f = Form::default();
        match m {
            Menu::Ledger(page) => {
                // ours (`prefs.ledger`): page 0 the years' net worth and cash with a bar like the Spielstand's
                // (rules-28 §3), page 1 the branches' sales minus wages, means and transport per year
                let pr = assets.prefs.borrow().clone();
                let tr = |de: &'static str, en: &'static str| pr.tr(de, en).to_string();
                let years: Vec<&super::super::LedgerYear> = self.ledger.iter().filter(|y| y.person as usize == h).rev().take(10).collect();
                f.raw(b"$Z$C^ ").txt(&tr("Bilanz", "Ledger")).raw(b" _$Z");
                if page == 0 {
                    let top = years.iter().map(|y| y.worth.max(0) as i64).max().unwrap_or(0);
                    let scale = [10_000i64, 25_000, 50_000, 100_000, 250_000, 500_000].into_iter().find(|&e| top <= e).unwrap_or(1_000_000);
                    self.score_bars = years.iter().map(|y| (y.worth.max(0) as i64 * 160 / scale).min(159) as i32).collect();
                    f.raw(b"$L$6>").txt(&tr("Jahr", "Year")).raw(b"$E$|$300]$R").txt(&tr("Vermögen", "Net worth")).raw(b"$E$|$190]$R").txt(&tr("Kasse", "Cash")).raw(b"$E$|$N");
                    for y in &years {
                        f.raw(b"$L$2>").item(b"   ".to_vec(), Action::Nothing).raw(b"$E$6>").txt(&y.year.to_string());
                        f.raw(b"$E$|$300]$R").txt(&dotted(y.worth)).raw(b"$E$|$190]$R").txt(&dotted(y.cash)).raw(b"$E$|$N");
                    }
                } else {
                    self.score_bars.clear();
                    // the cities with a result, most recent first, five at most
                    let mut cities: Vec<u8> = vec![];
                    for c in years.iter().flat_map(|y| y.branches.iter().map(|b| b.0)) {
                        if !cities.contains(&c) {
                            cities.push(c);
                        }
                    }
                    cities.truncate(4);
                    f.raw(b"$L$6>").txt(&tr("Jahr", "Year"));
                    for (k, &c) in cities.iter().enumerate() {
                        let name: String = self.loc(c).chars().take(5).collect();
                        f.raw(format!("$E$|${}]$R", 370 - 110 * k).as_bytes()).txt(&format!("{name}."));
                    }
                    f.raw(b"$E$|$N");
                    for y in &years {
                        f.raw(b"$L$6>").txt(&y.year.to_string());
                        for (k, &c) in cities.iter().enumerate() {
                            let v = y.branches.iter().filter(|b| b.0 == c).map(|b| b.1 - b.2).sum::<i32>();
                            f.raw(format!("$E$|${}]$R", 370 - 110 * k).as_bytes()).txt(&if y.branches.iter().any(|b| b.0 == c) { dotted(v) } else { "-".to_string() });
                        }
                        f.raw(b"$E$|$N");
                    }
                }
                if years.is_empty() {
                    f.raw(b"$C").txt(&tr("Noch kein Jahr abgeschlossen.", "No year finished yet.")).raw(b"$N");
                }
                f.raw(b"$Z$C").item(t(&if page == 0 { tr("Niederlassungen", "Branches") } else { tr("Vermögen", "Net worth") }), Action::Open(Menu::Ledger(1 - page)));
                let hh = ((years.len() as i32 + 4) * 24 + 60 + 39) / 40 * 40;
                self.popups.push_back(f.popup_at([40, 240 - hh / 2, 560, hh]).with_menu(m));
            }
            Menu::ProdHelp(b) => {
                // ours (`prefs.production_help`): the first production order's best worker:means ratio, the means its
                // workers use, the half output above the 30..39 cap, and the expected yield at the local price
                // (rules-02 §3.3 without the dice: `production_estimate`); then every good of the city
                let pr = assets.prefs.borrow().clone();
                let tr = |de: &'static str, en: &'static str| pr.tr(de, en).to_string();
                let c = self.st.props[b].loc() as usize;
                let ratio = |g: usize| {
                    let (r, k) = (mad_sim::economy::MEANS_DIV[g], 10);
                    let d = (1..=k).rev().find(|d| r % d == 0 && k % d == 0).unwrap_or(1);
                    format!("{}:{}", r / d, k / d)
                };
                f.raw(b"$Z$C^ ").txt(&tr("Produktionshilfe", "Production help")).raw(b" _$Z$L");
                if let Some(o) = (0..4).map(|k| self.st.props[b].order(k)).find(|o| o[0] == mad_sim::economy::ORDER_PRODUCE) {
                    let (g, w, m_) = (o[3] as usize % GOODS, o[4] as i32, o[5] as i32);
                    let (opt, price) = (mad_sim::economy::means_needed(g, w), self.st.cities[c].price(g) as i32);
                    // the means noun as in the order line (rules-36 §1): singular 0xB465C for 1, else the dative plural
                    let means = |n: i32| if n == 1 { assets.name_table((0xB465C, 15)) } else { self.tables.means_pl.clone() }.get(g).cloned().unwrap_or_default();
                    let out = self.st.production_estimate(b, g, w, m_);
                    let cost = self.st.order_forecast(h, c, g, w, m_);
                    let (rw, rm) = ratio(g).split_once(':').map(|(a, b)| (a.parse().unwrap_or(1), b.parse().unwrap_or(1))).unwrap_or((1, 1));
                    let worker = |n: i32| if n == 1 { tr("Arbeiter", "worker") } else { tr("Arbeiter", "workers") };
                    f.txt(&format!("{}: {} {rw} {} {} {rm} {}", self.good(g as u8), tr("am besten", "best"), worker(rw), tr("mit", "with"), means(rm))).raw(b"$N");
                    f.txt(&format!("{}: {w} {} {} {opt} {}", tr("Euer Auftrag", "Your order"), worker(w), tr("arbeiten am besten mit", "work best with"), means(opt))).raw(b"$N");
                    if w > 30 && !self.st.uncapped(b) {
                        f.txt(&tr("Über 30 Arbeiter (Grenze 30..39, zufällig) zählt der Rest nur halb.", "Above 30 workers (limit 30..39, random) the rest counts half.")).raw(b"$N");
                    }
                    f.txt(&format!("{}: {} x {}: {} Taler, {}: {}, {}: {}", tr("Erwartet", "Expected"), dotted(out), price, dotted(out * price), tr("Kosten", "cost"), dotted(cost), tr("Gewinn", "profit"), dotted(out * price - cost))).raw(b"$N");
                } else {
                    f.txt(&tr("Kein Produktionsauftrag.", "No production order.")).raw(b"$N");
                }
                f.raw(b"$Z$L").txt(&tr("Ware", "Good")).raw(b"$E$|$270]$R").txt(&tr("Verhältnis", "Ratio")).raw(b"$E$|$140]$R").txt(&tr("Mittelpreis", "Means cost")).raw(b"$E$|$20]$R").txt(&tr("Ortspreis", "Local price")).raw(b"$E$|$N");
                for g in self.city_goods(b) {
                    let g = g as usize;
                    f.raw(b"$L$|").txt(self.good(g as u8)).raw(b"$E$|$270]$R").txt(&ratio(g)).raw(b"$E$|$140]$R").txt(&mad_sim::economy::MEANS_COST[g].to_string()).raw(b"$E$|$20]$R").txt(&self.st.cities[c].price(g).to_string()).raw(b"$E$|$N");
                }
                // as high as the laid-out text needs (the wrapped lines vary with the good and the numbers)
                let mut p = f.popup_at([40, 0, 560, 480]).with_menu(m);
                let text_h = p.window(assets, &[]).map_or(440, |w| w.laid.height);
                if let super::super::Popup::Choice { rect, .. } = &mut p {
                    let hh = ((text_h + 2 * crate::text::INSET + 39) / 40 * 40).min(480);
                    *rect = [40, 240 - hh / 2, 560, hh];
                }
                self.popups.push_back(p);
            }
            Menu::Log(page) => {
                // ours (`prefs.event_log`): the session's report lines, newest first, paged by printed height
                let pr = assets.prefs.borrow().clone();
                let tr = |de: &'static str, en: &'static str| pr.tr(de, en).to_string();
                let pages = self.log_pages(assets);
                let page = (page as usize).min(pages.len().saturating_sub(1));
                f.raw(b"$Z$C^ ").txt(&tr("Chronik", "Log")).raw(b" _$Z$L");
                match pages.get(page) {
                    None => drop(f.raw(b"$N$C").txt(&tr("Noch nichts geschehen.", "Nothing happened yet.")).raw(b"$N")),
                    Some(r) => {
                        for (year, line) in self.log.iter().rev().skip(r.start).take(r.len()) {
                            f.txt(&format!("{year}: {line}")).raw(b"$N");
                        }
                    }
                }
                f.raw(b"$Z$C");
                if page > 0 {
                    f.item(t(&tr("Neuere", "Newer")), Action::Open(Menu::Log(page as u16 - 1))).raw(b"    ");
                }
                if page + 1 < pages.len() {
                    f.item(t(&tr("Frühere", "Older")), Action::Open(Menu::Log(page as u16 + 1)));
                }
                self.popups.push_back(f.popup_at([40, 30, 560, 420]).with_menu(m));
            }
            Menu::Prices => {
                // ours (`prefs.price_table`): every good in every city; the highest price of a good in gold, the lowest in red
                let pr = assets.prefs.borrow().clone();
                // no half lines around the title: the fifteen goods and the legend fill the window
                f.raw(b"$C^ ").txt(pr.tr("Preise", "Prices")).raw(b" _$N$L");
                let col = |k: usize| format!("$E$|${}]$R", 470 - 50 * k);
                for c in 0..CITIES {
                    f.raw(col(c).as_bytes()).txt(&self.loc(c as u8).chars().take(3).collect::<String>());
                }
                f.raw(b"$E$|$N");
                for g in 0..GOODS {
                    let best = (0..CITIES).map(|c| self.st.cities[c].price(g)).max().unwrap_or(0);
                    let low = (0..CITIES).map(|c| self.st.cities[c].price(g)).min().unwrap_or(0);
                    f.raw(b"$L$|").txt(self.good(g as u8));
                    for (c, city) in self.st.cities.iter().enumerate() {
                        let p = city.price(g);
                        f.raw(col(c).as_bytes());
                        if p == best {
                            f.raw(b"$g").txt(&p.to_string()).raw(b"$t");
                        } else if p == low {
                            f.raw(b"$h").txt(&p.to_string()).raw(b"$h");
                        } else {
                            f.txt(&p.to_string());
                        }
                    }
                    f.raw(b"$E$|$N");
                }
                f.raw(b"$C$g").txt(pr.tr("Gold", "Gold")).raw(b"$t").txt(pr.tr(": höchster Preis der Ware,  ", ": a good's highest price,  ")).raw(b"$h").txt(pr.tr("Rot", "Red")).raw(b"$h").txt(pr.tr(": niedrigster", ": its lowest"));
                self.popups.push_back(f.popup_at([10, 4, 620, 472]).with_menu(m));
            }
            Menu::Keys => {
                // ours (`prefs.shortcuts`): the key list, key ?
                let pr = assets.prefs.borrow().clone();
                f.raw(b"$Z$C^ ").txt(pr.tr("Tasten", "Keys")).raw(b" _$Z");
                // two columns: the Kontor places left, the general keys and the Extras' keys right
                let list = super::super::tips::key_list(&pr);
                let (places, rest) = list.split_at(super::super::tips::KEYS.len().min(list.len()));
                for k in 0..places.len().max(rest.len()) {
                    if let Some((key, what)) = places.get(k) {
                        f.raw(b"$|$L").txt(key).raw(b"$E$|$36[$L").txt(what).raw(b"$E");
                    }
                    if let Some((key, what)) = rest.get(k) {
                        f.raw(b"$|$300[$L").txt(key).raw(b"$E$|$378[$L").txt(what).raw(b"$E");
                    }
                    f.raw(b"$|$N");
                }
                let hh = ((places.len().max(rest.len()) as i32 + 2) * 24 + 60 + 39) / 40 * 40;
                self.popups.push_back(f.popup_at([10, 240 - hh.min(460) / 2, 620, hh.min(460)]).with_menu(m));
            }
            Menu::Stats(..) => self.open_stats(assets, m, h),
            _ => unreachable!(),
        }
    }
}
