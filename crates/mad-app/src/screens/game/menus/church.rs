use super::*;

impl Game {
    /// Church windows, the matchmaker and the child's naming.
    pub(super) fn open_church(&mut self, assets: &Assets, m: Menu, h: usize) -> Option<(Form, i32, i32)> {
        let mut f = Form::default();
        let (mut x, mut w) = (60, 520);
        match m {
            Menu::Kupplerin => return None,
            Menu::Naming(slot) => {
                // on the cradle (rules-19 §2.1 steps 7, 8): the announcement at the top, then EXE 0xBAA4C
                // ("$16H$C... Welchen Namen soll das Kind tragen?$Z%m$N") on line 16; the name is typed, Enter confirms
                let said = self.cradles.iter().find(|c| c.slot == slot).map(|c| c.said.clone()).unwrap_or_default();
                let head = assets.text(0xBAA4C);
                let mut label = self.entry.buf.clone();
                label.push(b'$'); // the caret: glyph 0x24, a solid wedge (rules-42 §3; items print `$` literally)
                f.raw(&said);
                f.raw(&head.iter().copied().take_while(|&b| b != b'%').collect::<Vec<_>>());
                f.item(label, Action::Nothing);
                f.raw(b"$N");
                self.popups.push_back(f.popup_at([0, 0, 640, 480]).with_menu(m));
                return None;
            }
            Menu::Candles | Menu::Alms => {
                let (a, price, cmd) = if m == Menu::Candles {
                    (addr::CANDLES, self.st.church_prices()[0], Command::Candles)
                } else {
                    (addr::ALMS, self.st.church_prices()[1], Command::Alms)
                };
                let src = super::super::subst(&assets.text(a), b"%d", &t(&dotted(price)));
                // live A/B 2026-11-14: both windows are centred on x 320 (Kerzen 1541 px off, the price; Spenden 657)
                (x, w) = if m == Menu::Candles { (160, 320) } else { (140, 360) };
                f.inline(&src, vec![Action::Sim(cmd, None), Action::Close]);
            }
            Menu::Pray => {
                self.sim(assets, Command::Pray);
                (x, w) = (160, 320); // original 163..476; the 12 px inset would wrap the line at 316
                f.raw(&assets.text(addr::PRAY));
            }
            Menu::Indulgence => {
                let price = self.st.indulgence_price(h);
                self.sim(assets, Command::IndulgenceView);
                let city = self.loc(self.ablass_city).to_string();
                let src = super::super::subst(&super::super::subst(&assets.text(0xACE40), b"%d", &t(&dotted(price))), b"%s", &t(&city));
                (x, w) = (140, 360);
                f.inline(&src, vec![Action::Sim(Command::Indulgence, None), Action::Close]);
            }
            Menu::Testament => {
                use mad_sim::heap::ANY;
                let kids: Vec<usize> = self.st.heap.all(31, h as u8, ANY).into_iter().filter(|&i| self.st.heap.recs[i][3] < 45).collect();
                let heir = kids.iter().find(|&&i| self.st.heap.recs[i][4] & 0x80 != 0).map_or("Das Erzbistum".to_string(), |&i| self.st.name_str(self.st.heap.recs[i][5] as usize));
                f.raw(&assets.text(0xA9605));
                f.bind(t(&heir), Action::Sim(Command::Testament { d: 1 }, Some(Menu::Testament)));
                match kids.len() {
                    0 | 1 => {}
                    2 => {
                        f.raw(&assets.text(0xA96A9));
                    }
                    _ => {
                        f.raw(&assets.text(0xA96F8));
                    }
                }
                f.raw(b"$Z$C").item(t(BACK), Action::Close);
                (x, w) = (120, 400);
            }
            Menu::Feast(d) => {
                let branches: Vec<usize> = self.st.props_of(h, mad_sim::state::KIND_BRANCH).collect();
                if branches.is_empty() {
                    return None;
                }
                let city = |b: usize| self.loc(self.st.props[b].loc()).to_string();
                if let Some(i) = self.st.heap.find(28, h as u8, mad_sim::heap::ANY) {
                    // 0x9DF77: a feast is already planned
                    let (b, year) = (self.st.heap.recs[i][2] as usize, self.st.year + self.st.heap.recs[i][3] as u16 - 1);
                    let src = super::super::subst(&super::super::subst(&assets.text(0x9DF77), b"%s", &t(&city(b))), b"%l", &t(&year.to_string()));
                    (x, w) = (140, 360); // centred like the measured Spenden window
                    f.inline(&src, vec![Action::Sim(Command::PlanFeast { branch: b as u8, size: 0, musicians: 0, years: 0 }, None), Action::Close]);
                } else {
                    let word = |a: u32| assets.text(a);
                    let sizes = [0x9DE0C, 0x9DE15, 0x9DE1F, 0x9DE26].map(word);
                    let bands = [0x9DE2F, 0x9DE3F, 0x9DE4A, 0x9DE59, 0x9DE5F].map(word);
                    let k = d[2] as usize % branches.len();
                    let next = |i: usize, n: u8, max: u8| {
                        let mut e = d;
                        e[i] = (n + 1) % max;
                        Action::Open(Menu::Feast(e))
                    };
                    f.raw(b"$Z$L").txt("Was für ein Fest soll es geben?").raw(b"$N$Z$L").txt("Ein ").raw(b"%m");
                    f.bind(sizes[d[0] as usize].clone(), next(0, d[0], 4));
                    f.txt(" Fest mit ").raw(b"%m");
                    f.bind(bands[d[1] as usize].clone(), next(1, d[1], 5));
                    f.txt(" Musikern.").raw(b"$N$Z$L").txt("Wann soll das Fest stattfinden?").raw(b"$N$Z$L").txt("Im Jahr ").raw(b"%m");
                    f.bind(t(&(self.st.year + d[3] as u16).to_string()), next(3, d[3], 11));
                    f.txt("!").raw(b"$N$Z$L").txt("Wo soll das Fest stattfinden?").raw(b"$N$Z$L").txt("In ").raw(b"%m");
                    f.bind(t(&city(branches[k])), next(2, d[2], branches.len() as u8));
                    f.raw(b"$N$Z$L");
                    let plan = Command::PlanFeast { branch: branches[k] as u8, size: d[0], musicians: d[1], years: d[3] };
                    f.item(t("Fest planen"), Action::Sim(plan, None)).raw(b"$N");
                    f.item(t(BACK), Action::Close);
                    (x, w) = (120, 400);
                }
            }
            Menu::Convert | Menu::Leave => {
                let net = self.st.net_worth(h).max(0);
                // centred on x 320 like the measured Kerzen and Spenden windows (live A/B 2026-11-14)
                (x, w) = if m == Menu::Convert { (160, 320) } else { (140, 360) };
                if m == Menu::Convert {
                    let to = if self.st.persons[h].religion() == 0 { "katholisch" } else { "evangelisch" };
                    let src = super::super::subst(&super::super::subst(&assets.text(0xA8527), b"%d", &t(&dotted(net / 30))), b"%s", &t(to));
                    f.inline(&src, vec![Action::Sim(Command::Convert, None), Action::Close]);
                } else {
                    let warn = assets.text(if self.st.persons[h].church() { 0xAB6F6 } else { 0xAB6B2 });
                    let src = super::super::subst(&super::super::subst(&assets.text(0xAB732), b"%s", &warn), b"%d", &t(&dotted(net / 10)));
                    f.inline(&src, vec![Action::Sim(Command::LeaveChurch, None), Action::Close]);
                }
            }
            Menu::JoinChurch => {
                // `0xAB5E4`: "Den evangelischen, den katholischen oder besser doch keinen" (religion 0, 1).
                let acts = vec![Action::Sim(Command::JoinChurch { religion: 0 }, None), Action::Sim(Command::JoinChurch { religion: 1 }, None), Action::Close];
                f.inline(&assets.text(addr::CONFESSIONLESS), acts);
            }
            _ => unreachable!(),
        }
        Some((f, x, w))
    }
}
