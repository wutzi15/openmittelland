use super::*;

impl Game {
    /// Castle and camp windows: orders, info, recruiting, manoeuvres, toll, expansion, improvements, sale.
    pub(super) fn open_castle(&mut self, assets: &Assets, m: Menu, h: usize) {
        let mut f = Form::default();
        match m {
            Menu::Expand(q) => {
                self.amount = 0;
                let pr = &self.st.props[q];
                let castle = pr.kind() == KIND_CASTLE;
                f.raw(&super::super::subst(&assets.text(if castle { 0xBF700 } else { 0xBF71C }), b"%o", &t(self.loc(pr.loc()))));
                let (a, b) = if castle { ("Sicherheit", "Kasematten") } else { ("Tarnung", "Strohmatten") };
                // R + 0x12 of the static record 0x8647C (26 bytes, index = location - 14): the year of construction (live: 1210)
                let year = u16::from_le_bytes(assets.exe_bytes(0x8647C + 26 * (pr.loc() as u32 - 14) + 0x12, 2).try_into().unwrap_or([0; 2]));
                // rules-27 §3: the goods in stock (all 15 summed) for camps and stocked castles, else the year built
                let goods: u32 = (0..15).map(|g| pr.stock(g) as u32).sum();
                if goods > 0 || !castle {
                    let dotted = goods.to_string().as_bytes().rchunks(3).rev().map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join(".");
                    f.raw(&super::super::subst(&assets.text(0xBF734), b"%d", dotted.as_bytes()));
                } else {
                    f.raw(&super::super::subst(&assets.text(0xBF748), b"%l", year.to_string().as_bytes()));
                }
                // condition line and action row as the live capture shows them: the line above the icon row, two columns
                // rules-26 §5.1: the condition item at window y 354, the action row at y 384
                f.raw(b"$354{$C$/").txt(&format!("{a}: {}%", pr.b3())).raw(b"$E$1/").txt(&format!("{b}: {}", pr.b4())).raw(b"$|$384{$C$/");
                f.icon_item(a, Action::Open(Menu::Improve(q, 0))).raw(b"$E$1/");
                f.icon_item("Erweitern", Action::Open(Menu::Improve(q, 1))).raw(b"$|");
                self.popups.push_back(f.popup_at([100, 20, 440, 440]).with_menu(m));
            }
            Menu::Improve(q, which) => {
                let pr = &self.st.props[q];
                let castle = pr.kind() == KIND_CASTLE;
                let (cur, cap, digits) = if which == 0 { (pr.b3() as u32, 100u32, 2) } else { (pr.b4() as u32, 150, 3) };
                let amount = self.amount.min(cap.saturating_sub(cur));
                let title = match (which, castle) {
                    (0, true) => "Sicherheit verbessern",
                    (0, false) => "Tarnung verbessern",
                    (_, true) => "Zollburg erweitern",
                    _ => "Räuberlager erweitern",
                };
                let what = match (which, castle) {
                    (0, _) => "% verbessern",
                    (_, true) => " Kasematten bauen",
                    _ => " Strohmatten stopfen",
                };
                f.raw(b"$P$C^ ").txt(title).raw(b" _$N$N$C");
                f.item(t("      "), Action::Fortify(q, which, amount as u8)).digits(amount, digits, Field::Amount).txt(what).raw(b"$N$N$C");
                f.txt(&format!("Kosten: {} Taler", dotted(self.st.fortify_cost(q, which, amount as u8) as u32))).raw(b"$N");
                self.popups.push_back(f.popup_at([120, 160, 400, 160]).with_menu(m));
            }
            Menu::Recruit(q) => {
                let castle = self.st.props[q].kind() == KIND_CASTLE;
                let have: u32 = self.st.heap.all(15, h as u8, q as u8).iter().map(|&i| mad_sim::heap::r16(&self.st.heap.recs[i], 4) as u32).sum();
                f.raw(&assets.text(if castle { 0xBFA2C } else { 0xBFA4C }));
                f.txt(&format!("Werbegelder: {} Taler", dotted(have))).raw(b"$N$15H$C");
                f.item(t("      "), Action::Recruit(q, self.amount as u16)).digits(self.amount.min(9999), 4, Field::Amount).txt(" Taler investieren").raw(b"$N");
                self.popups.push_back(f.popup_at([100, 20, 440, 440]).with_menu(m));
            }
            Menu::Manoeuvre(q) => {
                self.sim(assets, Command::ManoeuvreView);
                let pr = &self.st.props[q];
                let n: i32 = (0..4).map(|k| pr.troops(k) as i32).sum();
                let avg = if n == 0 { 50 } else { (0..4).map(|k| pr.troops(k) as i32 * pr.training(k) as i32).sum::<i32>() / n };
                let words = assets.name_table((0xB6814, 10));
                f.raw(&assets.text(0xBFAA0));
                f.raw(&super::super::subst(&assets.text(0xBFAB4), b"%s", &t(&words[(avg as usize / 11).min(9)])));
                let cost = 15 * n + (self.st.year as i32 * 277) % 20;
                f.raw(b"$14H$C").txt(&format!("Ein Manöver kostet {} Taler.", dotted(cost as u32))).raw(b"$Z$L$12>");
                f.icon_item("Durchführen lassen", Action::Manoeuvre(q)).raw(b"$N");
                self.popups.push_back(f.popup_at([100, 20, 440, 440]).with_menu(m));
            }
            Menu::Toll(q) => {
                let rate = self.st.castles[self.st.props[q].loc() as usize - 14].toll_rate;
                f.raw(b"$Z$C^ Zollsatz Burg ").txt(self.loc(self.st.props[q].loc())).raw(b" _$N$15H$C");
                f.txt("Zollsatz: ").digits(rate as u32, 2, Field::Toll(q)).txt("%").raw(b"$N");
                self.popups.push_back(f.popup_at([100, 20, 440, 440]).with_menu(m));
            }
            Menu::CastleInfo(k) => {
                // rules-26 §2: picture and icons are drawn by the popup code; text from EXE 0xBF2B8 / 0xBF36C
                let Some(q) = self.place_prop(k) else { return };
                let (castle, owner) = (self.st.props[q].kind() == KIND_CASTLE, self.st.props[q].owner());
                let loc = t(self.loc(14 + k));
                let val = t(&dotted(self.st.property_value(q) as u32));
                let toll = t(&self.st.castles.get(k as usize).map_or(0, |c| c.toll_rate).to_string());
                let who = t(&self.pref(owner, 3, 5));
                let base = assets.text(if castle { 0xBF2B8 } else { 0xBF36C });
                let head = super::super::subst_seq(&super::super::subst(&super::super::subst(&base, b"%o", &loc), b"%3N5", &who), b"%d", &if castle { vec![val, toll] } else { vec![val] });
                f.raw(&head);
                // a single item (camp owner, non-owner) is centred with its icon (live captures); the owner's two castle items sit left and right
                let single = !(castle && owner as usize == h);
                f.raw(if single { b"$C".as_slice() } else { b"$L$14>" });
                // the single item is an icon item: the icon reserves 32 px, then a space and the label (live A/B)
                let put = |f: &mut Form, s: &str, a: Action| {
                    if single {
                        f.icon_item(s, a);
                    } else {
                        f.item(t(s), a);
                    }
                };
                let pb = q as u8;
                let again = Some(Menu::CastleInfo(k));
                if owner as usize == h {
                    let buyers = self.st.heap.all(17, mad_sim::heap::ANY, pb).len();
                    let sell = if buyers == 0 { Action::Bytes(super::super::subst(&assets.text(0xBF420), b"%s", &loc)) } else { Action::Open(Menu::CastleSell(k)) };
                    put(&mut f, "Verkaufen", sell);
                    if castle {
                        if let Some(i) = self.st.heap.find(16, h as u8, pb) {
                            let year = (self.st.year as u32 + self.st.heap.recs[i][3] as u32).to_string();
                            f.raw(b"$N").raw(&super::super::subst(&super::super::subst(&assets.text(0xBF348), b"%s", &loc), b"%l", year.as_bytes()));
                        } else {
                            let lot = if let Some(&i) = self.st.heap.all(3, mad_sim::heap::ANY, mad_sim::heap::ANY).first() {
                                let year = (self.st.year as u32 + self.st.heap.recs[i][3] as u32).to_string();
                                let q = super::super::subst(&super::super::subst(&assets.text(0xBF51C), b"%l", year.as_bytes()), b"%s", &loc);
                                Action::ConfirmText(q, [140, 140, 360, 200], Box::new(Action::Sim(Command::AuctionProperty { prop: pb }, again)))
                            } else {
                                Action::Bytes(assets.text(0xBF4E4))
                            };
                            f.raw(b"$E$51>").item(t("Versteigern"), lot);
                        }
                    }
                } else if self.st.heap.find(17, h as u8, pb).is_some() {
                    put(&mut f, "Kaufinteresse zurückziehen", Action::Sim(Command::Interest { prop: pb, on: false }, again));
                } else if self.st.heap.all(17, mad_sim::heap::ANY, pb).len() < 6 {
                    put(&mut f, "Kaufinteresse bekunden", Action::Sim(Command::Interest { prop: pb, on: true }, again));
                }
                f.raw(b"$|");
                self.popups.push_back(f.popup_at([80, 20, 480, 440]).with_menu(m));
            }
            Menu::CastleSell(k) => {
                let Some(q) = self.place_prop(k) else { return };
                let pb = q as u8;
                let head = super::super::subst_seq(&assets.text(0xBF454), b"%s", &[t(self.loc(14 + k))]);
                let head = super::super::subst(&head, b"%d", &t(&dotted(self.st.property_value(q) as u32)));
                let mut src = [head, b"$L".to_vec()].concat();
                let mut acts = vec![];
                for i in self.st.heap.all(17, mad_sim::heap::ANY, pb).into_iter().take(6) {
                    let b = self.st.heap.recs[i][1];
                    src.extend([b"%a".to_vec(), t(&self.person_name(b)), b"$N".to_vec()].concat());
                    acts.push(Action::Sim(Command::SellCastle { prop: pb, buyer: b }, Some(Menu::CastleInfo(k))));
                }
                src.extend(b"%aNiemandem$N");
                acts.push(Action::Close);
                f.inline(&src, acts);
                self.popups.push_back(f.popup_at([140, 140, 360, 200]).with_menu(m));
            }
            Menu::Orders(p) => {
                // rules-26 §3.3: the order book is a parchment strip over the bottom of the castle or camp screen,
                // one line per slot: "Überfallt Seefels mit 5+0+0+1   Söldner  <status glyph>"
                let shown = self.popups.iter().any(|q| matches!(q, super::super::Popup::Choice { menu: Some(Menu::Orders(o)), .. } if *o == p));
                if let Some(b) = self.book_shown.get_mut(self.st.props[p].loc().wrapping_sub(14) as usize) {
                    *b = !shown;
                }
                if shown {
                    self.popups.retain(|q| !matches!(q, super::super::Popup::Choice { menu: Some(Menu::Orders(o)), .. } if *o == p));
                    return;
                }
                let pr = &self.st.props[p];
                let castle = pr.kind() == KIND_CASTLE;
                let base = if castle { 0x10 } else { 0x20 };
                let perm = if castle { [0usize, 1, 2, 3] } else { [0, 3, 2, 1] };
                let verbs = ["Kein Auftrag", "Überfallt", "Schickt", if castle { "Überwacht" } else { "Plündert" }];
                // rules-26 §3.1 step 3: text cursor y 338 on screen
                f.raw(b"$18{");
                for k in 0..2u8 {
                    let o = pr.order(k as usize);
                    let ty = o[0].saturating_sub(base).min(3);
                    let fld = |x| Field::Order(p, k, x);
                    if ty == 0 {
                        f.raw(b"$C").item(t("                                Kein Auftrag                                "), Action::Step(fld(OrderField::TroopKind), 1)).raw(b"$N$|$L");
                        continue;
                    }
                    f.raw(b"$R$25<").item(t(verbs[ty as usize]), Action::Step(fld(OrderField::TroopKind), 1)).raw(b" ");
                    let target = if ty == 3 { self.loc(10 + o[2]) } else { self.loc(14 + o[2]) };
                    f.item(t(target), Action::Step(fld(OrderField::TroopTarget), 1));
                    if ty != 2 {
                        f.txt(" mit ");
                    } else {
                        f.txt(" ");
                    }
                    for (q, &slot) in perm.iter().enumerate() {
                        if q > 0 {
                            f.txt("+");
                        }
                        f.digits(o[3 + slot] as u32, 2, fld(OrderField::Troop(slot as u8)));
                    }
                    let one = perm.iter().map(|&sl| o[3 + sl] as u32).sum::<u32>() == 1;
                    let noun = match (castle, ty == 2 || one) {
                        (true, true) => "Söldner",
                        (true, false) => "Söldnern",
                        (false, true) => "Räuber",
                        (false, false) => "Räubern",
                    };
                    f.raw(b"$E$2<$L$82>").txt(noun).raw(b"$E$R");
                    match o[7] {
                        mad_sim::economy::ST_DONE => {}
                        st => {
                            f.item(vec![0x0D + st.min(2)], Action::ToggleOrder(p, k));
                        }
                    }
                    f.raw(b"$N$|$L");
                }
                self.popups.push_back(f.popup_at([0, 320, 640, 80]).with_menu(m));
            }
            _ => unreachable!(),
        }
    }
}
