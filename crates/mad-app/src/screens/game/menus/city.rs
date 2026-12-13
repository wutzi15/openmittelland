use super::*;

impl Game {
    /// City hall windows: the city, privileges and their dialogs, insurance, building projects.
    pub(super) fn open_city(&mut self, assets: &Assets, m: Menu, h: usize) {
        let mut f = Form::default();
        match m {
            Menu::City(c) => {
                // Layout after the original's window (rules-11 §11.2); icons are drawn by `draw_city_extras`.
                let city = &self.st.cities[c as usize];
                let owner = self.st.humans().find(|&p| self.st.branch_at(p, c as usize).is_some());
                let wage = ["sehr niedrig", "niedrig", "normal", "hoch", "sehr hoch"][(city.wage_level() / 21).min(4) as usize];
                // EXE strings 0xBE380.. in order, every line centred (live A/B capture); the rings, goods and the
                // Lager icon are drawn by `draw_city_extras` into the space the blanks leave
                let blanks = |px: i32| " ".repeat((px / 6).max(0) as usize);
                f.raw(&super::super::subst(&assets.text(0xBE380), b"%s", &t(self.loc(c))));
                f.raw(&super::super::subst(&assets.text(0xBE39C), b"%d", &t(&dotted(city.population()))));
                let rings = city.wealth() as i32 / 10 + 1;
                // 0xBE3AC "Reichtum: $g", one ring glyph 0x0E per wealth step, 0xBE3C4 "$t$Z"
                f.raw(&assets.text(0xBE3AC));
                // each ring with its space: the centred row is one space wider (live A/B 2026-11-15)
                for _ in 0..rings {
                    f.raw(b"\x0E ");
                }
                f.raw(&assets.text(0xBE3C4));
                if city.siege() != 0 {
                    f.txt("Belagerung").raw(b"$Z");
                }
                let tax = super::super::subst_seq(&assets.text(0xBE3EC), b"%d", &[t(&city.tax().to_string())]);
                f.raw(&super::super::subst(&tax, b"%s", &t(wage)));
                // rules-48 §2: the city's disaster record names the disaster and its year, the label highlighted
                match self.st.heap.find(2, mad_sim::heap::ANY, c) {
                    Some(i) => {
                        let r = &self.st.heap.recs[i];
                        let k = (r[4] as usize + 1).min(4);
                        let what = assets.name_table((0xB7054, 5)).get(k).cloned().unwrap_or_default();
                        let year = mad_sim::heap::r16(r, 6).to_string();
                        f.raw(b"$h").txt("Katastrophe:").raw(b"$h").txt(" ").raw(&super::super::subst(&t(&what), b"%l", year.as_bytes()));
                    }
                    None => {
                        f.txt("Katastrophe: keine");
                    }
                }
                f.raw(&assets.text(0xBE424));
                f.txt("Hauptproduktion: ").txt(&blanks(126)).raw(b"$Z");
                f.txt("Begehrte Güter:    ").txt(&blanks(126)).raw(b"$N$N$Z");
                // formats §11.2 (4): the Lager line; `%M` items are empty placeholders and left out
                let line = |a: u32| { let s = assets.text(a); s[s.windows(2).rposition(|w| w == b"%M").map_or(0, |i| i + 2)..].to_vec() };
                match self.st.branch_at(h, c as usize) {
                    // rules-23 §7.1: selling asks 0xBE58C (Ja/Nein) over the info window; the only branch gets 0xBE4D4
                    Some(b) if self.st.branches(h) > 1 => {
                        let ask = super::super::subst(&assets.text(0xBE58C), b"%s", &t(self.loc(c)));
                        let sell = Action::YesNo(ask, [140, 160, 360, 160], Box::new(Action::Sim(Command::SellBranch { branch: b as u8 }, Some(m))));
                        f.icon_item(&format!("Lager für {} Taler schließen", dotted(self.st.property_value(b).max(0) * 2 / 3)), sell)
                    }
                    Some(_) => f.raw(&super::super::subst(&line(0xBE4D4), b"%o", &t(self.loc(c)))),
                    None if owner.is_some() => f.raw(&line(0xBE480)),
                    None => {
                        // rules-23 §7.1: without the cash a box over the info window (0xBE500), no purchase
                        let price = self.st.branch_price(c as usize) as u32;
                        let short = (self.st.persons[h].cash() as u32) < price;
                        let mut act = if short { Action::Boxed(assets.text(0xBE500), [140, 160, 360, 160]) } else { Action::Sim(Command::BuyBranch { city: c }, None) };
                        // ours (`prefs.warnings`): the purchase would leave less cash than the confirmed orders cost
                        let (left, cost) = (self.st.persons[h].cash() - price as i32, self.st.props_of(h, mad_sim::state::KIND_BRANCH).map(|b| self.order_cost(b)).sum::<i32>());
                        if !short && assets.prefs.borrow().warnings && left < cost {
                            let pr = assets.prefs.borrow();
                            let q = format!("{} {} {} {} {}", pr.tr("Nach dem Kauf bleiben", "After the purchase"), dotted(left), pr.tr("Taler, die bestätigten Aufträge kosten", "Taler remain, the confirmed orders cost"), dotted(cost), pr.tr("Taler. Am Jahresende kann eine Pfändung drohen. Trotzdem kaufen?", "Taler. A seizure may follow at the year's end. Buy anyway?"));
                            act = Action::YesNo([b"$C".as_slice(), &t(&q), b"$N$N%m  %m"].concat(), [100, 140, 440, 200], Box::new(act));
                        }
                        f.icon_item(&format!("Lager für {} Taler eröffnen", dotted(price)), act)
                    }
                };
                // ours (house rule `late_sinks`): the endowment, where the player has a branch; not under siege (the
                // Belagerung row leaves no room for it, and a besieged city has other worries)
                if self.st.house.late_sinks && self.st.branch_at(h, c as usize).is_some() && self.st.cities[c as usize].siege() == 0 {
                    let pr = assets.prefs.borrow();
                    let (name, cost) = (self.loc(c), dotted(self.st.endow_cost(c as usize)));
                    let boxed = |s: String| Action::Boxed([b"$C".as_slice(), &t(&s)].concat(), [140, 160, 360, 160]);
                    let act = match self.st.endow_check(h, c as usize) {
                        Ok(_) => {
                            let q = pr.tr(&format!("Der Stadt {name} ein Bauwerk für {cost} Taler stiften? Das hebt ihren Reichtum und Eure Gunst bei den Bürgern."), &format!("Endow a building in {name} for {cost} Taler? It raises the city's wealth and the citizens' favour toward you.")).to_string();
                            Action::YesNo([b"$C".as_slice(), &t(&q), b"$N$N%m  %m"].concat(), [100, 140, 440, 200], Box::new(Action::Sim(Command::Endow { city: c }, Some(m))))
                        }
                        Err("the city wants for nothing") => boxed(pr.tr(&format!("{name} fehlt es an nichts mehr: die Stadt nimmt keine Stiftung an."), &format!("{name} wants for nothing: the city takes no endowment.")).to_string()),
                        Err(_) => boxed(pr.tr(&format!("Ein Bauwerk für {name} kostet {cost} Taler. So viel habt Ihr nicht."), &format!("A building for {name} costs {cost} Taler. You do not have that much.")).to_string()),
                    };
                    // on its own row: right under the Lager close item (no line end), half a line under the only
                    // branch's Lager text (`draw_city_extras` leaves the rows from this item on out of its layout)
                    f.raw(if self.st.branches(h) > 1 { b"$N$C".as_slice() } else { b"$Z$C" }).item(t(pr.tr(&format!("Bauwerk für {cost} Taler stiften"), &format!("Endow a building for {cost} Taler"))), act);
                }
                self.popups.push_back(f.popup_at([80, 20, 480, 440]).with_menu(m));
            }
            Menu::PrivCity(code) => {
                // rules-38 §2.3 / 2.6 / 2.7: bullet, the cycling city, (Keine)
                let (text, next) = match code {
                    9 => (2525, Action::Priv(9, self.priv_city as i32, 0)),
                    28 => (2145, Action::Open(Menu::PrivArmy(28))),
                    _ => (2477, Action::Open(Menu::PrivArmy(29))),
                };
                let src = assets.text_id(text);
                let city = t(self.loc(self.priv_city));
                self.form_icons.retain(|i| i.0 != m);
                let mut parts = src.split(|&b| b == b'%');
                f.raw(parts.next().unwrap_or_default());
                let mut first = true;
                for p in parts {
                    match p.first() {
                        Some(b'a') => {
                            self.form_icons.push((m, f.items.len(), 0x73));
                            f.item(b"   ".to_vec(), if first { next.clone() } else { Action::Close });
                            first = false;
                            f.raw(b" ").raw(&p[1..]);
                        }
                        Some(b'm') => {
                            f.item(city.clone(), Action::Step(Field::PrivCity(code), 1));
                            f.raw(&p[1..]);
                        }
                        _ => _ = f.raw(b"%").raw(p),
                    }
                }
                self.popups.push_back(f.popup_at([120, 120, 400, 240]).with_menu(m));
            }
            Menu::PrivArmy(code) => {
                // rules-38 §2.6 / 2.7: minimum N0 from the city's population, N spinner N0..50000, Handgeld 10·N (and
                // Sold 5·N for a siege) shown, not clickable
                let pop = self.st.cities[self.priv_city as usize % 10].population();
                let n0 = (pop / if code == 28 { 6 } else { 10 }).min(50000);
                self.priv_n = self.priv_n.clamp(n0, 50000);
                let n = self.priv_n;
                let src = super::super::subst(&assets.text_id(if code == 28 { 2146 } else { 2478 }), b"%d", &t(&dotted(n0)));
                self.form_icons.retain(|i| i.0 != m);
                let mut parts = src.split(|&b| b == b'%');
                f.raw(parts.next().unwrap_or_default());
                let (mut bullets, mut nums) = (0, 0);
                for p in parts {
                    match p.first() {
                        Some(b'a') => {
                            self.form_icons.push((m, f.items.len(), 0x73));
                            f.item(b"   ".to_vec(), if bullets == 0 { Action::Priv(code, self.priv_city as i32, n as i32) } else { Action::Close });
                            bullets += 1;
                            f.raw(b" ").raw(&p[1..]);
                        }
                        Some(b'm') => {
                            match nums {
                                0 => _ = f.digits(n, 5, Field::PrivN(n0, 50000)),
                                1 => _ = f.raw(&t(&dotted(10 * n))),
                                _ => _ = f.raw(&t(&dotted(5 * n))),
                            }
                            nums += 1;
                            f.raw(&p[1..]);
                        }
                        _ => _ = f.raw(b"%").raw(p),
                    }
                }
                self.popups.push_back(f.popup_at([120, 120, 400, 240]).with_menu(m));
            }
            Menu::Insurance => {
                // rules-38 §2.4: four toggles (bullet or value), Katastrophen 1, Prozesskosten 2, Überfälle 4, Sabotageakte 8
                f.raw(&super::super::subst(&assets.text_id(2632), b"%2N0", &t(&self.pref(h as u8, 2, 0))));
                self.form_icons.retain(|i| i.0 != m);
                let ins = self.st.persons[h].insurance();
                for (k, bit) in [1u8, 2, 4, 8].into_iter().enumerate() {
                    let line = super::super::subst(&assets.text_id(2633), b"%s", &assets.text_id(2634 + k as u32));
                    let (head, rest) = line.split_at(line.windows(2).position(|w| w == b"%a").map_or(0, |i| i + 2));
                    f.raw(&head[..head.len().saturating_sub(2)]).raw(b"$L");
                    self.form_icons.push((m, f.items.len(), 0x73));
                    f.item(b"   ".to_vec(), Action::Priv(25, bit as i32, 0));
                    let cut = rest.windows(2).position(|w| w == b"%m").unwrap_or(rest.len());
                    f.raw(b" ").raw(&rest[..cut]);
                    f.item(assets.text_id(2638 + u32::from(ins & bit != 0)), Action::Priv(25, bit as i32, 0));
                    f.raw(rest.get(cut + 2..).unwrap_or(&[]));
                }
                f.raw(&assets.text(0xC05F0));
                self.popups.push_back(f.popup_at([60, 120, 520, 240]).with_menu(m));
            }
            Menu::PrivAsk(code) => {
                let holder = self.priv_holder_of();
                let loc = self.st.persons[holder].loc();
                let name_id = u32::from_le_bytes(assets.exe_bytes(0x86778 + 4 * code as u32, 4).try_into().unwrap());
                let (rank, cost) = (t(&self.rank(h)), t(&dotted(self.priv_cost)));
                let tid = |n: u32| assets.text_id(n);
                let with = |n: u32| super::super::subst(&super::super::subst(&tid(n), b"%1N4", &rank), b"%d", &cost);
                let pick = |c: u8| Action::Open(Menu::Targets(Plot::Priv(c)));
                // rules-38 §2.8..2.17: the confirmation, its rect and what the first answer does
                let (src, rect, acts): (Vec<u8>, [i32; 4], Vec<Action>) = match code {
                    40 | 69 => (with(name_id + 2), [140, 100, 360, 280], vec![Action::Priv(code, 0, 0), Action::Close]),
                    48 | 74 | 79 if self.st.globals.b(0x85E79) != 0 => (assets.text(0xC0640), [140, 160, 360, 160], vec![]),
                    48 | 74 | 79 => (with(name_id + 2), [140, 120, 360, 240], vec![pick(code), Action::Close]),
                    53 => {
                        let k = (loc as u32).saturating_sub(10);
                        let s = super::super::subst_seq(&with(3055), b"%s", &[t(self.loc(loc)), tid(2000 + 3 * k), tid(2001 + 3 * k), tid(2002 + 3 * k)]);
                        (s, [120, 100, 400, 280], vec![Action::Priv(53, 0, self.priv_cost), Action::Close])
                    }
                    54 | 84 => (super::super::subst(&with(name_id + 4), b"%s", &t(self.loc(loc))), [120, 100, 400, 280], vec![Action::Priv(code, 0, self.priv_cost), Action::Priv(code, 1, self.priv_cost), Action::Close]),
                    55 | 86 => (with(name_id + 2), [160, 100, 320, 280], vec![Action::Priv(code, 0, self.priv_cost), Action::Close]),
                    80 => (with(2804), [160, 120, 320, 240], vec![pick(80), Action::Close]),
                    81 => (with(3063), [120, 100, 400, 280], vec![pick(81), Action::Close]),
                    _ => (with(3067), [160, 160, 320, 160], vec![pick(85), Action::Close]),
                };
                if acts.is_empty() {
                    f.raw(&src);
                } else {
                    f.inline(&src, acts);
                }
                self.popups.push_back(f.popup_at(rect).with_menu(m));
            }
            Menu::Project => {
                // rules-38 §2.14: forward X (0..9999) to a person, or not
                let src = assets.text_id(3059);
                self.form_icons.retain(|i| i.0 != m);
                let mut parts = src.split(|&b| b == b'%');
                f.raw(parts.next().unwrap_or_default());
                let mut first = true;
                for p in parts {
                    match p.first() {
                        Some(b'a') => {
                            self.form_icons.push((m, f.items.len(), 0x73));
                            let go = if self.priv_n > 0 { Action::Open(Menu::Targets(Plot::Priv(58))) } else { Action::Close };
                            f.item(b"   ".to_vec(), if first { go } else { Action::Close });
                            first = false;
                            f.raw(b" ").raw(&p[1..]);
                        }
                        Some(b'm') => {
                            f.digits(self.priv_n, 4, Field::PrivN(0, 9999));
                            f.raw(&p[1..]);
                        }
                        _ => _ = f.raw(b"%").raw(p),
                    }
                }
                self.popups.push_back(f.popup_at([120, 100, 400, 280]).with_menu(m));
            }
            Menu::Privileges => {
                // rules-38 §1: window (100, 40, 440, 400), "^ X Privilegien _", the holder's entries twelve per page, the
                // switch to the next blackmailed person, "Mehr Privilegien"
                let holder = if self.priv_holder == 0xFF { h } else { self.priv_holder as usize };
                let tid = |n: u32| assets.text_id(n);
                let name_id = |c: u8| u32::from_le_bytes(assets.exe_bytes(0x86778 + 4 * c as u32, 4).try_into().unwrap());
                // the title's `$N` leaves a blank line before the entries in the original (A/B): our `$Z$Z` matches it
                f.raw(&super::super::subst(&super::super::subst(&assets.text(0xC0584), b"%2N0", &t(&self.pref(holder as u8, 2, 0))), b"$N", b"$Z$Z"));
                self.form_icons.retain(|i| i.0 != m);
                let codes: Vec<u8> = (0..87).filter(|&c| mad_sim::laws::privilege_for(&self.st, holder, h, c) > 0).collect();
                // the next person after the holder who is blackmailed by the player, or the player (§1.4)
                let next = (1..=mad_sim::state::PERSONS).map(|d| (holder + d) % mad_sim::state::PERSONS).find(|&x| {
                    let pr = &self.st.persons[x];
                    pr.used() && (x == h || pr.favour(h) > 100)
                });
                let switch = next.filter(|&x| !(x == h && holder == h));
                let count = codes.len() + usize::from(switch.is_some());
                let (from, to) = if self.priv_page == 0 { (0, 12) } else { (12, usize::MAX) };
                let pr = &self.st.persons[holder];
                let loc = pr.loc();
                let city = (loc < 10).then(|| &self.st.cities[loc as usize]);
                let g = |a: usize| self.st.globals.b(a) as u32;
                for (k, &c) in codes.iter().enumerate() {
                    if k < from || k >= to {
                        continue;
                    }
                    let src = tid(name_id(c));
                    // the line: bullet, then the text with its arguments; a second `%m` is the setting item
                    let text_of = |n: u32| tid(n);
                    let label: Vec<u8> = src.strip_prefix(b"%m ").unwrap_or(&src).iter().copied().take_while(|&b| b != b'$').collect();
                    self.form_icons.push((m, f.items.len(), 0x73));
                    f.raw(b"$L$2>").item(b"   ".to_vec(), self.priv_action(assets, holder, c)).raw(b"$E$6>");
                    let level = |v: u8, base: u32| text_of(base + v as u32 / 21);
                    let setting: Option<(Vec<u8>, bool)> = match c {
                        14..=17 => city.map(|ct| (level(ct.0[0x7F + (c as usize - 14)], if c < 16 { 2725 } else { 2733 }), false)),
                        61 => Some((level(g(0x85A4D) as u8, 2741), false)),
                        64 => Some((text_of(2981 + g(0x85A4C).min(1)), false)),
                        71 => Some((text_of(2871 + g(0x85A4B).min(2)), false)),
                        22 => city.map(|ct| (vec![ct.tax()], true)),
                        31 => Some((vec![g(0x85A45 + (loc as usize).saturating_sub(10)) as u8], true)),
                        32 => Some((vec![g(0x85A48 + (loc as usize).saturating_sub(10)) as u8], true)),
                        51 => Some((vec![g(0x85A42 + (loc as usize).saturating_sub(10)) as u8], true)),
                        _ => None,
                    };
                    let label = match c {
                        4 => super::super::subst(&label, b"%s", &tid(2402 + (self.st.persons[h].gender() & 1) as u32)),
                        10 => super::super::subst(&label, b"%d", &t(&dotted(self.st.office_income(h)))),
                        13 => super::super::subst(&label, b"%s", &tid(2719 + self.st.persons[h].certificate().min(2) as u32)),
                        _ => label,
                    };
                    match setting {
                        Some((v, number)) => {
                            let cut = label.windows(2).position(|w| w == b"%m").unwrap_or(label.len());
                            f.raw(&label[..cut]);
                            if number {
                                f.digits(v[0] as u32, 2, Field::Priv(c));
                            } else {
                                f.item(v, Action::Step(Field::Priv(c), 1));
                            }
                            f.raw(label.get(cut + 2..).unwrap_or(&[]));
                        }
                        None => _ = f.raw(&label),
                    }
                    f.raw(b"$N$|");
                }
                if let Some(x) = switch {
                    let line = if x == h { assets.text(0xC05C0) } else { super::super::subst(&assets.text(0xC05A4), b"%2N1", &t(&self.pref(x as u8, 2, 1))) };
                    let label: Vec<u8> = line.iter().copied().skip_while(|&b| b != b'%').skip(3).take_while(|&b| b != b'$').collect();
                    if (from..to).contains(&codes.len()) {
                        self.form_icons.push((m, f.items.len(), 0x73));
                        f.raw(b"$N$L$2>").item(b"   ".to_vec(), Action::PrivHolder(if x == h { 0xFF } else { x as u8 })).raw(b"$E$6>").raw(&label).raw(b"$N$|");
                    }
                }
                // "Mehr Privilegien" (0xC05DC) at window y 364 when there is a second page, and on it to lead back
                // (rules-38 §1.3: the item is created at (240, 364))
                if count > 12 {
                    f.raw(b"$364{$C").item(assets.text(0xC05DC), Action::PrivPage);
                }
                self.popups.push_back(f.popup_at([100, 40, 440, 400]).with_menu(m));
            }
            _ => unreachable!(),
        }
    }
}
