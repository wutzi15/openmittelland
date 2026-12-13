use super::*;

impl Game {
    /// Offices and politics: scores, applications, law books, the office tree and bribery.
    pub(super) fn open_offices(&mut self, assets: &Assets, m: Menu, h: usize) -> Option<(Form, i32, i32)> {
        let mut f = Form::default();
        let (x, w) = (60, 520);
        match m {
            Menu::Spielstand => {
                self.kontor_left = true; // the Spielstand also restarts the Kontor loop (rules-39 §4)
                // rules-28: humans then each human's rival, score = cached net worth / 100, bar to the scale
                self.sim(assets, Command::ViewScores);
                let humans: Vec<usize> = self.st.humans().take(12).collect();
                let rivals: Vec<usize> = humans.iter().filter_map(|&h| self.st.clone().rival_of(h)).collect();
                let rows: Vec<usize> = humans.iter().chain(&rivals).copied().collect();
                let me = self.me();
                let cached = |p: usize| self.st.persons[p].nw_cache().max(0) as i64;
                let live = |p: usize| {
                    let (tax, tithe) = if Some(p) == me { self.scores_tt } else { (0, 0) };
                    (self.st.net_worth(p) as i64).max(0).saturating_sub(tax as i64 + tithe as i64).max(0)
                };
                let m_ = rows.iter().map(|&p| cached(p).max(live(p))).max().unwrap_or(0);
                let scale = [10_000i64, 25_000, 50_000, 100_000, 250_000, 500_000].into_iter().find(|&e| m_ <= e).unwrap_or(1_000_000);
                self.score_bars = rows.iter().map(|&p| (cached(p) * 200 / scale).min(199) as i32).collect();
                f.raw(b"$C^ Spielstand _$Z");
                for (i, &p) in rows.iter().enumerate() {
                    let msg = if i < humans.len() {
                        let s = super::super::subst(&super::super::subst(&assets.text(addr::IS_NOW), b"%1N0", &t(&self.pref(p as u8, 1, 0))), b"%1N4", &t(&self.rank(p)));
                        Action::Boxed(s, [160, 180, 320, 120])
                    } else {
                        let h = humans[i - humans.len()] as u8;
                        let f_ = if self.st.persons[p].gender() == 1 { "Gegenspielerin" } else { "Gegenspieler" };
                        let s = super::super::subst(&assets.text(0xC03C4), b"%1N1", &t(&self.pref(p as u8, 1, 1)));
                        let s = super::super::subst(&super::super::subst(&super::super::subst(&s, b"%1N4", &t(&self.rank(p))), b"%f", &t(f_)), b"%3N0", &t(&self.pref(h, 3, 0)));
                        Action::Boxed(s, [140, 160, 360, 160])
                    };
                    // only the bullet is the item (rules-28 §4): it at margin 12, the name at 36
                    f.raw(b"$L$2>").item(b"   ".to_vec(), msg).raw(b"$E$6>").txt(&self.pref(p as u8, 1, 0)).raw(b"$E$R").txt(&(cached(p) / 100).to_string()).raw(b"$E$|$N");
                }
                let h = (rows.len() as i32 * 24 + 99) / 40;
                self.popups.push_back(f.popup_at([40, 240 - 20 * h, 560, 40 * h]).with_menu(m));
                return None;
            }
            Menu::Apply => {
                // rules-64 §2: places 13..0, seats from the top, the vacant promotions (eligibility 2), the highest
                // free seat of a group only, at most six; each row a gem (the applicants) and "Ja"/"Nein" (apply)
                let applied: Vec<(u8, u8)> = self.st.heap.all(5, h as u8, ANY).into_iter().filter(|&i| self.st.heap.recs[i][3] & 0x80 == 0).map(|i| (self.st.heap.recs[i][4], self.st.heap.recs[i][5])).collect();
                let mut rows = vec![];
                for loc in (0..=13u8).rev() {
                    let top = match loc { 0..=9 => 9, 10..=12 => 12, _ => 10 };
                    for idx in (0..=top).rev() {
                        if rows.len() == 6 || self.st.eligibility(h, loc as usize, idx as usize) != 2 {
                            continue;
                        }
                        let group = mad_sim::career::seat_group(loc as usize, idx as usize);
                        if (idx as usize + 1..group.end).any(|i| self.st.eligibility(h, loc as usize, i) == 2) {
                            continue;
                        }
                        rows.push((loc, idx));
                    }
                }
                if rows.is_empty() {
                    self.popups.push_back(Form::new(&assets.text(addr::NO_OFFICES)).popup_at([160, 180, 320, 120]));
                    return None;
                }
                f.raw(&assets.text(0xBD048));
                let female = self.st.persons[h].gender() & 1 == 1;
                for (loc, idx) in rows {
                    let o = match loc { 0..=9 => idx as u32, 10..=12 => idx as u32 + 10, _ => idx as u32 + 23 };
                    let name = format!("{} in {}", self.assets_text_id(if female { 1407 + o } else { 72 + o }), self.loc(loc));
                    let on = applied.contains(&(loc, idx));
                    f.bullet(&t(&name), Action::Open(Menu::Applicants(loc, idx)));
                    f.raw(b"$E$R").item(assets.text(if on { super::super::addr::JA } else { super::super::addr::NEIN }), Action::Sim(Command::Apply { loc, idx, on: !on }, Some(m))).raw(b"$|");
                }
                self.popups.push_back(f.popup_at([80, 80, 480, 320]).with_menu(m));
                return None;
            }
            Menu::Applicants(loc, idx) => {
                // rules-64 §2: the other owners' applications for this seat in heap order, four named, then "...und
                // andere"; "Niemand" when there are none; any click closes. `$a` is the EXE's fixed `$L$2>-$E$B$6>`
                // (0xBB594): a dash, not a bullet item (live A/B 2026-11-22), so the window has no items
                f.raw(&assets.text(0xBD0B0));
                let others: Vec<u8> = self.st.heap.all(5, ANY, ANY).into_iter().filter(|&i| {
                    let r = &self.st.heap.recs[i];
                    r[1] as usize != h && r[3] & 0x80 == 0 && (r[4], r[5]) == (loc, idx)
                }).map(|i| self.st.heap.recs[i][1]).collect();
                let line = |src: Vec<u8>| src.strip_prefix(b"$a").map_or(src.clone(), |s| [b"$L$2>-$E$B$6>".as_slice(), s].concat());
                for (k, &a) in others.iter().enumerate() {
                    let src = if k == 4 {
                        assets.text(0xBD13C)
                    } else if let Some(&(hu, _)) = self.apply_rivals.iter().find(|&&(_, r)| r == a) {
                        let addr = if self.st.persons[a as usize].gender() & 1 == 1 { 0xBD100 } else { 0xBD0DC };
                        self.exe_fmt(assets, &assets.text(addr), &[mad_sim::WArg::P(a), mad_sim::WArg::P(hu)])
                    } else {
                        self.exe_fmt(assets, &assets.text(0xBD128), &[mad_sim::WArg::P(a), mad_sim::WArg::P(a)])
                    };
                    f.raw(&line(src));
                    if k == 4 {
                        break;
                    }
                }
                if others.is_empty() {
                    f.raw(&line(assets.text(0xBD150)));
                }
                self.popups.push_back(f.popup_at([60, 140, 520, 200]).with_menu(m));
                return None;
            }
            Menu::Laws(book) | Menu::LawEdit(book) => {
                // edit mode (rules-38 §3, privileges 56/59/82): the values are items that change the law
                let edit = matches!(m, Menu::LawEdit(_));
                // rules-04b §1.1: read-only browser with the three book buttons; the value words are
                // items in the original (editable with the minister's privilege, not built).
                let g = |a: usize| self.st.globals.b(a);
                let (heading, lines, strict): (u32, Vec<(u32, Vec<u8>)>, i32) = match book {
                    0 => {
                        let f = |k: usize| g(0x85A21 + k);
                        let w = |k: usize| -> Vec<u8> { assets.text(if f(k) == 0 { addr::ALLOWED } else { addr::FORBIDDEN }) };
                        let num = |v: String| t(&v);
                        let cash = self.st.globals.d(0x85A28);
                        let l = vec![
                            (0x895E7, w(0)),
                            (0x895F9, num(f(1).to_string())),
                            (0x89616, w(2)),
                            (0x8962E, w(3)),
                            (0x8964C, w(4)),
                            (0x8966A, num(f(5).to_string())),
                            (0x8968B, num(f(6).to_string())),
                            (0x896AB, num(dotted(cash))),
                            (0x896C3, num(g(0x85A2C).to_string())),
                            (0x896DF, assets.text(if g(0x85A2D) == 0 { addr::ALLOWED } else { addr::FORBIDDEN })),
                        ];
                        let st = f(0) as i32 + (f(1) > 9) as i32 + f(2) as i32 + f(3) as i32 + f(4) as i32 + (f(5) > 99) as i32 + (f(6) > 99) as i32 + (cash < 10000) as i32 + (g(0x85A2C) < 4) as i32 + g(0x85A2D) as i32;
                        (0x895CF, l, st / 2)
                    }
                    1 => {
                        let w = |k: usize| -> Vec<u8> { assets.text(if g(0x85A2E + k) == 0 { addr::ALLOWED } else { addr::FORBIDDEN }) };
                        let l: Vec<(u32, Vec<u8>)> = [0xA3DE5u32, 0xA3DF9, 0xA3E0C, 0xA3E1F, 0xA3E37, 0xA3E51, 0xA3E71, 0xA3E91, 0xA3EA7, 0xA3EBE].iter().enumerate().map(|(k, &a)| (a, w(k))).collect();
                        (0xA3DCE, l, (0..10).map(|k| g(0x85A2E + k) as i32).sum::<i32>() / 2)
                    }
                    _ => {
                        let w = |k: usize| -> Vec<u8> { assets.text(if g(0x85A38 + k) == 0 { addr::GODLY } else { addr::BLASPHEMOUS }) };
                        let mut l: Vec<(u32, Vec<u8>)> = [0xA3EF4u32, 0xA3F12, 0xA3F2A, 0xA3F44, 0xA3F57, 0xA3F6B, 0xA3F87, 0xA3F97, 0xA3FAC].iter().enumerate().map(|(k, &a)| (a, w(k))).collect();
                        l.push((0xA3FCA, t(&g(0x85A41).to_string())));
                        let st = (0..9).map(|k| g(0x85A38 + k) as i32).sum::<i32>() + (g(0x85A41) > 9) as i32;
                        (0xA3EDB, l, st / 2)
                    }
                };
                let words = [0xA5B9C, 0xA5BA9, 0xA5BB1, 0xA5BB9, 0xA5BC3];
                f.raw(b"$Z$C^ Gesetze in Mittelland _$Z");
                f.raw(&super::super::subst(&assets.text(heading), b"%s", &assets.text(words[strict.clamp(0, 4) as usize])));
                // each value is a `%m` item reserving the width of its digit count (formats §8.6): the line centres on it
                let adv = |c: u8| assets.font.advance[c as usize] as i32;
                // digit counts of the number items (formats §8.6 law book styles); the tithe line [UNVERIFIED] 2
                let digits = |a: u32| -> i32 { match a { 0x895F9 | 0x896C3 | 0xA3FCA => 2, 0x8966A | 0x8968B => 3, 0x896AB => 7, _ => 0 } };
                for (i, (a, value)) in lines.into_iter().enumerate() {
                    let n = digits(a);
                    let w = if n == 0 { 0 } else { (n - 1) * adv(b'.') / 3 + n * adv(b'0') };
                    let src = assets.text(a);
                    let cut = src.windows(2).position(|x| x == b"%m").unwrap_or(src.len());
                    f.raw(&src[..cut]);
                    if cut < src.len() {
                        match (edit, n) {
                            (false, _) => _ = f.item([vec![crate::text::PAD_MARK, w as u8], value].concat(), Action::Nothing),
                            // numbers zero-padded, stepping by the clicked digit
                            (true, 1..) => _ = f.digits(self.st.globals.law(book as usize, i), n as u32, Field::Law(book, i as u8)),
                            (true, _) => _ = f.item(value, Action::Sim(Command::EditLaw { book, i: i as u8, delta: 0 }, Some(m))),
                        }
                        f.raw(&src[cut + 2..]);
                    }
                }
                if edit {
                    self.popups.push_back(f.popup_at([80, 40, 480, 400]).with_menu(m));
                    return None;
                }
                f.raw(b"$Z$C");
                // icon items ICONB2..B4 (live A/B capture), drawn by the popup code
                for (k, name) in ["Finanzen", "Justiz", "Kirche"].iter().enumerate() {
                    f.icon_item(name, Action::Open(Menu::Laws(k as u8))).raw(if k < 2 { b"   ".as_slice() } else { b"" }); // EXE 0xBD17C
                }
                self.popups.push_back(f.popup_at([80, 40, 480, 400]).with_menu(m));
                return None;
            }
            Menu::Targets(plot) => {
                // Opening the office tree rolls its prices (rules-04 §2), as the original does.
                self.sim(assets, Command::OfficeTree);
                self.popups.push_back(super::super::Popup::Map(plot));
                return None;
            }
            Menu::Tree(plot, loc, church) => {
                let shame = super::super::subst(&assets.text_id(3060), b"%1N1", &t(&self.pref(h as u8, 1, 1)));
                let (priv_n, priv_cost) = (self.priv_n as i32, self.priv_cost);
                // rules-04 §5.4: the drop/keep question of an open trial (kind 0) or inquisition (kind 1)
                let drop: Vec<[Option<Vec<u8>>; 2]> = (0..self.st.persons.len()).map(|p| [0u8, 1].map(|k| self.st.open_trial(h, p, k).map(|_| super::super::subst(&assets.text([0xBCB04, 0xBCCD4][k as usize]), b"%4N1", &t(&self.pref(p as u8, 4, 1)))))).collect();
                let broke = self.st.persons[h].cash() <= 0;
                // Office tree (captured in the original for a city): three columns, office over name.
                let chosen = |p: usize| match plot {
                    Plot::Spies => Action::Spied(p as u8, self.prices.get(p).copied().unwrap_or(0)),
                    Plot::Saboteur => Action::Sabotage(p as u8, self.prices.get(p).copied().unwrap_or(0)),
                    Plot::Blackmail => Action::Blackmail(p as u8),
                    Plot::Denounce => Action::Open(Menu::Tree(Plot::DenounceTo(p as u8), loc, church)),
                    // rules-04 §5.3: L = V repeats the pick without a message
                    Plot::DenounceTo(v) if v as usize == p => Action::Open(Menu::Tree(plot, loc, church)),
                    Plot::DenounceTo(v) => Action::Sim(Command::Denounce { victim: v, listener: p as u8 }, None),
                    // privilege picks (rules-38 §2.9, 2.14..2.17)
                    Plot::Priv(80) => Action::Open(Menu::Tree(Plot::DiscordTo(p as u8), loc, church)),
                    Plot::DiscordTo(v) => Action::Priv(80, v as i32, p as i32),
                    Plot::Priv(58) if p == h => Action::Boxed(shame.clone(), [160, 160, 320, 120]),
                    Plot::Priv(58) => Action::Priv(58, p as i32, priv_n),
                    // rules-04 §5.4: an open inquisition asks 0xBCCD4 first at (120, 140, 400, 200) (rules-56 §6), item 0 drops it
                    Plot::Priv(81) if drop[p][1].is_some() => Action::Inline(drop[p][1].clone().unwrap(), vec![Action::Priv(81, p as i32, 0), Action::Close], [120, 140, 400, 200]),
                    Plot::Priv(81) => Action::Priv(81, p as i32, 0),
                    Plot::Priv(c) => Action::Priv(c, p as i32, priv_cost),
                    // rules-04 §5.1: without cash the sim answers 0xBC5CC instead of the amount window
                    Plot::Bribe if broke => Action::Sim(Command::Bribe { target: p as u8, amount: 0 }, None),
                    Plot::Bribe => Action::Open(Menu::BribeAmount(p as u8)),
                    // §5.4: an open trial asks 0xBCB04 first, item 0 drops it
                    Plot::Trial if drop[p][0].is_some() => Action::Inline(drop[p][0].clone().unwrap(), vec![Action::Sim(Command::FileTrial { target: p as u8 }, None), Action::Close], [160, 140, 320, 200]),
                    Plot::Trial => Action::Sim(Command::FileTrial { target: p as u8 }, None),
                    Plot::Insult => Action::Sim(Command::Insult { target: p as u8 }, None),
                };
                // rules-31: title, then one entry per office at (COL·100, ROW·36 + 48) in the 600x400 window,
                // centred in 200 px: office / heart name religion / bomb favour-bar spy
                // mode 12 (rules-29 §3): "^ Anschwärzen bei... _" without the place
                let title = if matches!(plot, Plot::DenounceTo(_)) { format!("{} bei...", plot.verb()) } else { format!("{} in {}", plot.verb(), self.loc(loc)) };
                f.raw(b"$H$C^ ").txt(&title).raw(b" _$N");
                let (n, obase, nbase) = tree_slots(loc, church);
                // the level toggle redraws the same window in its place (rules-31 §6), it does not stack a second one
                // (playtest: the church level went behind the bribery map)
                let at = self.popups.iter().position(|p| matches!(p, super::super::Popup::Choice { menu: Some(Menu::Tree(..)), .. }));
                self.popups.retain(|p| !matches!(p, super::super::Popup::Choice { menu: Some(Menu::Tree(..)), .. }));
                let mut cl = self.st.clone();
                let rival = cl.rival_of(h);
                // ours (office info): every human's rival, whose score the vote tops up with rand(20)
                self.tree_rivals = if assets.prefs.borrow().office_info { self.st.humans().filter_map(|x| cl.rival_of(x)).collect() } else { vec![] };
                self.tree_bars.clear();
                self.tree_rival = None;
                for i in 0..n {
                    let (k, idx) = (nbase + i, (obase + i) as u8);
                    let (col, row) = (COL[k], ROW[k]);
                    let y = row * 36 + 48;
                    // window y as text rows: odd multiples of 12 via $nH, even ones via $nH$Z
                    let pos = if (y / 12) % 2 == 1 { format!("$|${}H", (y / 12 - 1) / 2) } else { format!("$|${}H$Z", (y / 12 - 2) / 2) };
                    let (l, r) = (col * 100, 400 - col * 100);
                    // rules-31 §2.3: each entry prints with glyph spacing 0 (`$0s` … `$1s`) in its 200 px item
                    f.raw(format!("{pos}${l}[${r}]$0s$C").as_bytes());
                    match self.st.holder(loc as usize, idx as usize) {
                        None => {
                            f.txt(&self.office(loc, idx)).raw(b"$N").txt("(unbesetzt)").raw(b"$N");
                        }
                        Some(p) => {
                            let pr = &self.st.persons[p];
                            let heart = if self.st.heap.find(29, p as u8, mad_sim::heap::ANY).is_some() { "/" } else { " " };
                            let cross = match pr.religion() { 0 => "\"", 1 => "#", _ => " " };
                            let bomb = self.st.heap.all(7, h as u8, mad_sim::heap::ANY).into_iter().any(|r| self.st.heap.recs[r][4] as usize == p);
                            let spy = self.st.heap.all(6, h as u8, mad_sim::heap::ANY).into_iter().find(|&r| self.st.heap.recs[r][4] as usize == p);
                            let spy = match spy { None => " ", Some(r) if mad_sim::heap::r32(&self.st.heap.recs[r], 0x0B) == 0 => "@", Some(_) => "`" };
                            let fav = pr.favour(h) as i32;
                            // the whole entry is one menu item (rules-31 §5.2): all three lines carry the action
                            if Some(p) == rival {
                                self.tree_rival = Some(format!("{:?}", chosen(p)));
                            }
                            f.item(t(&self.office_of(p)), chosen(p)).raw(b"$N");
                            let name = t(&format!("{heart} {} {cross}", self.first_name(p)));
                            f.item(name, chosen(p));
                            f.raw(b"$N");
                            let mid = if fav > 100 || pr.human() { if fav > 100 { "=".to_string() } else { " ".repeat(3) } } else { " ".repeat((fav as usize + 5) / 5) };
                            f.item(t(&format!("{} {mid} {spy}", if bomb { "*" } else { " " })), chosen(p));
                            if fav <= 100 && !pr.human() {
                                self.tree_bars.push((20 + col * 100 + 100 - fav / 2, 40 + y + 54, fav));
                            }
                        }
                    }
                }
                f.raw(b"$1s$|$364{$C").item(t(if church { "Zur weltlichen Ebene..." } else { "Zur kirchlichen Ebene..." }), Action::Open(Menu::Tree(plot, loc, !church)));
                let w = f.popup_at([20, 40, 600, 400]).with_menu(m);
                match at {
                    Some(k) => self.popups.insert(k, w),
                    None => self.popups.push_back(w),
                }
                return None;
            }
            Menu::Listener(v) => {
                f.raw(b"$C^ Bei wem? _$Z$L");
                for p in self.targets(h).into_iter().filter(|&p| p != v as usize).take(12) {
                    f.item(t(&format!("{}, {}", self.person_name(p as u8), self.rank(p))), Action::Sim(Command::Denounce { victim: v, listener: p as u8 }, None)).raw(b"$N");
                }
                f.raw(b"$C").item(t(BACK), Action::Close);
            }
            Menu::BribeAmount(tg) => {
                // EXE 0xBC618: the bullet bribes with the amount of the 7-digit spinner (live A/B layout)
                let src = super::super::subst(&assets.text(0xBC618), b"%3N5", &t(&self.pref(tg, 3, 5)));
                let cut = src.windows(2).position(|w| w == b"%a").unwrap_or(src.len());
                f.raw(&src[..cut]);
                self.form_icons.retain(|i| i.0 != m);
                self.form_icons.push((m, f.items.len(), 0x73));
                f.item(b"    ".to_vec(), Action::Sim(Command::Bribe { target: tg, amount: self.bribe as i32 }, None));
                f.digits(self.bribe, 7, Field::Bribe).txt(" Taler"); // `%a%n Taler`: no space after the bullet
                // rules-04 §5.1: win_open(160, 120, 320, 240) (live A/B: the auto height was 40 px short)
                self.popups.push_back(f.popup_at([160, 120, 320, 240]).with_menu(m));
                return None;
            }
            _ => unreachable!(),
        }
        Some((f, x, w))
    }
}
