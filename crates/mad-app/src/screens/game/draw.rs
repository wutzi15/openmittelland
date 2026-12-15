//! Drawing the game screen: the Kontor and rooms with their banner, and the popup in front.

use super::*;

impl Game {
    #[cfg(test)]
    pub(super) fn banner_text(&self, title: &[u8]) -> Vec<u8> {
        self.banner_text_sub(title, None)
    }

    /// `sub`: markup in place of the name line (ours: the Kreditbuch summary).
    fn banner_text_sub(&self, title: &[u8], sub: Option<&[u8]>) -> Vec<u8> {
        let Some(h) = self.banner_person() else { return vec![] };
        let mut src = [b"$t$|$H$3<$R".as_slice(), title, b", A.D. ", &t(&self.shown_year().to_string()), b"$|$C$("].concat();
        match sub {
            Some(s) => src.extend(s),
            None => src.extend(t(&format!("{}, {}", self.person_name(h as u8), self.rank(h)))),
        }
        src.extend(b"$)$g$d");
        src
    }

    /// Gold display text (§9.1), highlighted when cash is negative.
    pub(super) fn gold_text(&self) -> Vec<u8> {
        let Some(h) = self.banner_person() else { return vec![] };
        // the bill page shows the cash right after paying; later pages the cash after the turn end
        let cash = match self.popups.front() {
            Some(Popup::Bill(_, c)) => *c,
            // a turn-end question is open: the cash after the bill, not the cash before the turn end (playtest report)
            _ if self.pending.is_some() && self.turn_end.pending_cash.is_some() => self.turn_end.pending_cash.unwrap(),
            Some(p @ Popup::Report(_)) if self.turn_end.turn_cash.is_some_and(|(k, _)| k == Self::report_key(p)) => self.turn_end.turn_cash.unwrap().1,
            _ => self.st.persons[h].cash(),
        };
        // thousands dotted like every %d (live A/B: "50.000.000 Taler")
        let n = t(&dotted(cash));
        if cash < 0 || self.gold_hot { [b"$t$L$h".as_slice(), &n, b" Taler$h$N"].concat() } else { [b"$t$L".as_slice(), &n, b" Taler$N"].concat() }
    }

    pub(super) fn draw_banner(&self, frame: &mut Frame, assets: &Assets, title: &[u8], icon: bool) {
        self.draw_banner_sub(frame, assets, title, icon, None)
    }

    pub(super) fn draw_banner_sub(&self, frame: &mut Frame, assets: &Assets, title: &[u8], icon: bool, sub: Option<&[u8]>) {
        if icon {
            frame.blit(&assets.icon(BANNER)[0], 1, 0);
        }
        text::draw(frame, &assets.font, &text::layout(&assets.font, &self.banner_text_sub(title, sub), &[], &[], 640, &[]), 0, 0);
        // Item text starts at the item's own origin; the window inset does not apply ([UNVERIFIED]).
        let gold = text::layout(&assets.font, &self.gold_text(), &[], &[], GOLD_RECT[2] + 24, &[]);
        text::draw(frame, &assets.font, &gold, GOLD_RECT[0] - 12, GOLD_RECT[1] - 12);
    }

    /// Ours: a one-line gold hint at the bottom of a full-screen scene.
    fn draw_hint(frame: &mut Frame, assets: &Assets, text: &str) {
        Window::new(assets, [20, 436, 600, 40], &[b"$g$C".to_vec(), t(text)].concat(), &[], &[], &[]).draw_text(frame, assets);
    }

    /// §9.3 report spread: book + banner "Erträge"; left page production rows with goods sprites,
    /// right page exports. The "^ Produktion _" heading is not an EXE string we located; ours.
    /// City info (rules-11 §11.2): wealth rings, goods sprites and the warehouse icon next to the
    /// text rows. Which goods count as "Hauptproduktion" / "Begehrte Güter" is [UNVERIFIED]:
    /// the three best and three worst yields.
    fn draw_city_extras(&self, frame: &mut Frame, assets: &Assets, c: u8, w: &Window) {
        let mut rows: Vec<(i32, i32)> = vec![]; // (y, right edge) per text row
        for &(x, y, g) in w.laid.glyphs.iter().filter(|g| g.2 != text::SPACE) {
            let r = x + assets.font.glyphs[g as usize].width as i32 + 1;
            match rows.last_mut() {
                Some(last) if last.0 == y => last.1 = last.1.max(r),
                _ => rows.push((y, r)),
            }
        }
        let (ox, oy) = (80, 20);
        let own = self.me().is_some_and(|h| self.st.branch_at(h, c as usize).is_some());
        // ours (`late_sinks`): the endowment item is the last one, after a line end; its rows are no Lager line
        if own && self.st.house.late_sinks && self.st.cities[c as usize].siege() == 0 && !w.laid.items.is_empty() {
            let it = w.item_rect(w.laid.items.len() - 1);
            rows.retain(|r| r.0 + oy + 10 < it.y);
        }
        // Begehrte Güter is the row before the blank gap above the Lager line (which may wrap to two rows)
        let Some(n) = rows.windows(2).rposition(|w| w[1].0 - w[0].0 > 30).map(|i| i + 2) else { return };
        if n < 6 {
            return;
        }
        let city = &self.st.cities[c as usize];
        // rules-48 §1: one good per group of five, the best by yield (Hauptproduktion) and by price · 100 / (7 + g)
        // (Begehrte Güter), strict `>` from 0 so ties and all-zero groups keep the lower good
        let best = |v: &dyn Fn(usize) -> i32| -> Vec<usize> {
            (0..3).map(|k| (5 * k..5 * k + 5).fold((5 * k, 0), |(bg, bv), g| if v(g) > bv { (g, v(g)) } else { (bg, bv) }).0).collect()
        };
        let haupt = best(&|g| city.yield_(g) as i32);
        let begehrt = best(&|g| city.price(g) as i32 * 100 / (7 + g as i32));
        // %j sprites 36 px wide, 42 apart, top 6 px above the line; x from the centred lines (rules-48 §1.3)
        for (row, goods, x0) in [(n - 3, haupt, 278), (n - 2, begehrt, 273)] {
            let y = rows[row].0;
            for (k, g) in goods.into_iter().enumerate() {
                frame.blit(&assets.icon(GOOD_SPRITE + g as u16)[0], ox + x0 + 42 * k as i32, oy + y - 6);
            }
        }
        // the Lager item's icon ICON2F at the item's start (live A/B capture)
        // (an only branch has no Lager item: the item there is ours, the endowment)
        if !w.laid.items.is_empty() && !(own && self.me().is_some_and(|h| self.st.branches(h) <= 1)) {
            let it = w.item_rect(0);
            frame.blit(&assets.icon(if own { 0x30 } else { 0x2F })[0], it.x, it.y - ICON_DY); // open / close (formats §11.2)
        }
    }

    fn draw_map(&self, frame: &mut Frame, assets: &Assets, plot: Plot, mouse: (i32, i32)) {
        // over the room it was opened from (bribery comes from the Kontor's gold display, live capture)
        match self.room {
            Some(r) => self.draw_room(frame, assets, r, mouse, false),
            None => {
                frame.blit(&assets.icon(KONTOR_BG)[0], 0, 0);
                self.draw_banner(frame, assets, &assets.text(addr::KONTOR), true);
            }
        }
        let (ox, oy) = Self::MAP_AT;
        frame.blit(&assets.icon(0x25)[0], ox, oy);
        let hit = self.map_hit(assets, mouse);
        let title = match hit {
            Some(l) => format!("{} in {}", plot.verb(), self.loc(l)),
            None => format!("{}...", plot.verb()),
        };
        let src = [b"$C^ ".as_slice(), &t(&title), b" _"].concat();
        text::draw(frame, &assets.font, &text::layout(&assets.font, &src, &[], &[], 480, &[]), ox, oy);
        // rules-29 §4: the place's sprite 0x106 + place at its highlight origin
        if let Some(l) = hit {
            let (hx, hy) = MAP_HL[l as usize];
            frame.blit(&assets.icon(0x106 + l as u16)[0], ox + hx, oy + hy);
        }
    }

    /// A catalogue page of the auction (rules-15 §1.2): the open book, "Position n" and the lot picture on the
    /// left, the Exposé text on the right.
    #[allow(clippy::too_many_arguments)]
    fn draw_catalogue(&self, frame: &mut Frame, assets: &Assets, n: u8, kind: u8, pic: u16, seller: u8, v: [i32; 4], price: i32) {
        frame.blit(&assets.icon(BOOK)[0], 0, 40);
        frame.blit(&assets.icon(BANNER)[0], 1, 0);
        text::draw(frame, &assets.font, &text::layout(&assets.font, &assets.text(0xBAE24), &[], &[], 640, &[]), 0, 0);
        let left = [b"$t$|$4H$10>$56<$Z$C^ Position ".to_vec(), t(&(n as u32 + 1).to_string()), b" _$N$N".to_vec()].concat();
        text::draw(frame, &assets.font, &text::layout(&assets.font, &left, &[], &[], 640, &[]), 0, 0);
        frame.blit(&assets.icon(pic)[0], 118, 150);
        let u_form = |count: i32, id: u32| -> Vec<u8> {
            let w = |n: u32| assets.text_id(n).iter().filter_map(|&c| crate::input::from_cp437(c)).collect::<String>();
            // grammatical gender of the noun (0 m, 1 f, 2 n); the residence names 58..67 by their German genders [UNVERIFIED table]
        let g = match id { 20 | 23 | 60 | 61 | 62 | 67 => 2, 24 | 58 | 59 | 63 | 65 | 66 => 1, _ => 0 };
            t(&if count == 1 { format!("{} {}", w(3 * 107 + 3 + g), w(3 * 107 + id)) } else { format!("{count} {}", w(7 * 107 + id)) })
        };
        let me = t(&self.pref(seller, 3, 5));
        let right = match kind {
            12 => subst_seq(&subst_seq(&subst(&assets.text(0xBAE64), b"%4u", &u_form(v[0], 19 + v[1] as u32)), b"%3N5", std::slice::from_ref(&me)), b"%d", &[t(&v[2].to_string()), t(&price.to_string())]),
            14 => subst(&subst(&subst(&subst(&assets.text(0xBAF20), b"%5W", &t(&self.wform(assets, 5, v[0] as u16))), b"%o", &t(self.loc(v[1] as u8))), b"%3N1", &t(&self.pref(seller, 3, 1))), b"%d", &t(&dotted(price))),
            _ => {
                let adj = assets.name_table((0xB6F8C, 5)).get(v[0].clamp(0, 4) as usize).cloned().unwrap_or_default();
                let s = subst(&subst(&assets.text(0xBAFD0), b"%1N1", &t(&self.pref(seller, 1, 1))), b"%se", &t(&format!("{adj}e")));
                let s = subst(&subst(&s, b"%o", &t(self.loc(v[1] as u8))), b"%4u", &u_form(v[2], 33));
                subst_seq(&s, b"%d", &[t(&v[3].to_string()), t(&price.to_string())])
            }
        };
        text::draw(frame, &assets.font, &text::layout(&assets.font, &right, &[], &[], 640, &[]), 0, 0);
    }

    fn draw_ertraege(&self, frame: &mut Frame, assets: &Assets, prod: &[(u8, u32)], exports: Option<i64>, given: u32) {
        frame.blit(&assets.icon(BOOK)[0], 0, 40);
        self.draw_banner(frame, assets, &assets.text(addr::ERTRAEGE), true);
        // EXE 0xBD9E0 `$t$|$4H$10>$56<$Z$C^ Produktion _$Z` (rules-23 §1; live A/B: the half line before the heading)
        let mut left = assets.text(0xBD9E0);
        let mut items = vec![];
        let mut amounts = vec![];
        let mut sprites = vec![];
        if prod.is_empty() {
            left.extend(assets.text(addr::NONE_PRODUCED));
        }
        // rules-38 §8: rows in good order, at most 13 (11 with the given-away line); after the 8th row the second
        // column (the right page) starts; goods past the list are summed in "Weiteres" (0xBDA68, icon 0x150)
        let mut goods: Vec<(u8, u32)> = prod.iter().copied().filter(|p| p.1 > 0).collect();
        goods.sort_by_key(|p| p.0);
        let cap = if given > 0 { 11 } else { 13 };
        // rules-50 §3: each good's row is preceded by its harvest line for up to 1.5 s, the row then replaces it;
        // "Weiteres" and the exports follow the last row
        let (shown, n_goods) = (self.ert_reveal.0, goods.len().min(cap));
        let more: u32 = goods.iter().skip(cap).map(|p| p.1).sum();
        let rows: Vec<(u16, Vec<u8>, u32)> = goods
            .iter()
            .take(cap)
            .map(|&(g, n)| (GOOD_SPRITE + g as u16, [t(self.good(g)), b":".to_vec()].concat(), n))
            .chain((goods.len() > cap).then(|| (0x150, b"Weiteres:".to_vec(), more)))
            .collect();
        for (k, (icon, name, n)) in rows.into_iter().enumerate() {
            if k == 8 {
                left.extend(b"$|$4H$56>$10<");
            }
            if k == shown && k < n_goods {
                let g = goods[k].0 as usize;
                let q = ((129 - self.st.weather[g] as i32) / 12).clamp(0, 4) as usize;
                let word = assets.name_table((0xB62C8, 5)).get(q).cloned().unwrap_or_default();
                left.extend(subst(&assets.text_id(2061 + g as u32), b"%s", &t(&word)));
                break;
            }
            // `$L       %s:$E$R%d$Z`, the good name as an item so its line position is known
            left.extend(b"$L       %m$E$R%d$Z");
            items.push(name);
            amounts.push(t(&dotted(n)));
            sprites.push((icon, if k < 8 { 60 } else { 336 }));
        }
        let refs: Vec<&[u8]> = items.iter().map(Vec::as_slice).collect();
        let args: Vec<&[u8]> = amounts.iter().map(Vec::as_slice).collect();
        let laid = text::layout(&assets.font, &left, &refs, &args, 640, &[]);
        text::draw(frame, &assets.font, &laid, 0, 0);
        for (&(icon, x), it) in sprites.iter().zip(&laid.items) {
            frame.blit(&assets.icon(icon)[0], x, it.y - 9);
        }
        if shown < n_goods {
            return;
        }
        // the exports follow the production rows on the right page when those reach it [UNVERIFIED], else at its top
        let mut right = if sprites.len() > 8 {
            let used = laid.items.last().map_or(0, |it| it.y + 24);
            [format!("$|$56>$10<${}{{", used).into_bytes(), assets.text(addr::EXPORTS)].concat()
        } else {
            [b"$|$4H$56>$10<".as_slice(), &assets.text(addr::EXPORTS)].concat()
        };
        let rev = exports.map(|r| t(&dotted(r)));
        right.extend(assets.text(if rev.is_some() { addr::EXPORTS_BROUGHT } else { addr::NO_EXPORTS }));
        let mut args: Vec<&[u8]> = rev.iter().map(Vec::as_slice).collect();
        // rules-23 §1 quirk: a counter of exactly 1 prints as 2
        let given_s = t(&given.max(if given == 1 { 2 } else { 0 }).to_string());
        if given > 0 {
            right.extend(assets.text(addr::GIVEN_AWAY));
            args.push(&given_s);
        }
        text::draw(frame, &assets.font, &text::layout(&assets.font, &right, &[], &args, 640, &[]), 0, 0);
    }

    /// Pointer over a form item: +/- for digits, up/down for words (spec 01).
    pub(super) fn form_cursor(w: &Window, acts: &[Action], mouse: (i32, i32)) -> Cursor {
        let Some(k) = w.item_at(mouse) else { return Cursor::Arrow };
        let r = w.item_rect(k);
        match acts[k] {
            Action::Step(f, _) => Cursor::for_half(mouse.1 < r.y + r.h / 2, !f.is_word()),
            _ => Cursor::Arrow,
        }
    }

    pub(super) fn draw_screen(&self, frame: &mut Frame, assets: &Assets, mouse: (i32, i32)) -> Option<Cursor> {
        frame.begin(assets);
        if let Some(c) = self.draw_full_popup(frame, assets, mouse) {
            return c;
        }
        let mut cursor = Cursor::Arrow;
        let free = self.popups.is_empty();
        // a question asked over a battle (pre-fight window rules-52, leader lost, occupy) shows the field under it
        let field = self.popups.iter().skip(1).find_map(|p| if let Popup::Battle(v) = p { v.live.then_some(v) } else { None });
        if let Some(v) = field {
            v.draw(frame, assets, (-1, -1));
        } else if matches!(self.popups.front(), Some(Popup::Choice { rect, .. }) if *rect == REPORT_BOX) {
            // a menu inside the turn-end report window (the courtship gifts, rules-63 §2): the desk and its banner
            frame.blit(&assets.icon(0xB7)[0], 0, 0);
            self.draw_banner(frame, assets, &assets.text(0xBB3B0), true);
        } else {
        match self.room {
            Some(r) => {
                if r == Room::Optionen {
                    // the options window floats over the Kontor
                    frame.blit(&assets.icon(KONTOR_BG)[0], 0, 0);
                    self.draw_banner(frame, assets, &assets.text(addr::KONTOR), true);
                }
                self.draw_room(frame, assets, r, mouse, free && self.branch.is_none())
            }
            None => {
                frame.blit(&assets.icon(KONTOR_BG)[0], 0, 0);
                self.draw_banner(frame, assets, &assets.text(addr::KONTOR), true);
            }
        }
        match self.branch {
            Some(b) => cursor = self.draw_branch(frame, assets, b, if free { mouse } else { (-1, -1) }),
            None if self.room.is_none() => {
                // The hovered hotspot's label in gold, centred on its §9.2 position; a dialog opened from a
                // hotspot leaves its label on screen underneath (live captures: Spielstand, Geld zum Fenster…)
                let at = if free { Some(mouse) } else { self.spot_click };
                if let Some(&(spot, label, (lx, ly), _)) = at.and_then(|m| SPOTS.iter().find(|s| hit(s.3, m))) {
                    let src = [b"$g$C".as_slice(), &self.spot_label(assets, spot, label)].concat();
                    // one line centred on x, clipped by the screen edge when it does not fit (checked
                    // against the original: "Geld zum Fenster hinauswerfen" runs off the right edge)
                    let w = 1280;
                    text::draw(frame, &assets.font, &text::layout(&assets.font, &src, &[], &[], w, &[]), lx - w / 2, ly - 12);
                }
            }
            // the wage percentages show the plus/minus pointer by half (live 2026-12-14)
            None if free && self.room == Some(Room::Bezahlung) => {
                if let Some((_, _, dir)) = self.wage_at(assets, mouse) {
                    cursor = Cursor::for_half(dir > 0, true);
                }
            }
            None => {}
        }
        }
        if let Some(Popup::Map(plot)) = self.popups.front() {
            self.draw_map(frame, assets, *plot, mouse);
            return Some(Cursor::Arrow);
        }
        // a message over the office list leaves the list visible underneath (live A/B)
        let is_tree = |p: &Popup| matches!(p, Popup::Choice { menu: Some(Menu::Tree(..)), .. });
        let is_score = |p: &Popup| matches!(p, Popup::Choice { menu: Some(Menu::Spielstand), .. });
        let is_strip = |p: &Popup| matches!(p, Popup::Choice { menu: Some(Menu::Orders(_)), .. });
        if let (Some(front), Some(under)) = (self.popups.front(), self.popups.get(1))
            && is_strip(under)
            && !is_strip(front)
            && let Some(w) = under.window(assets, &[])
        {
            w.draw_over(frame, assets, |_| {});
        }
        // a privilege's info box opens over the privileges menu, which stays with its gems (live A/B; Bewerbung too)
        let is_priv = |p: &Popup| matches!(p, Popup::Choice { menu: Some(Menu::Privileges | Menu::City(_) | Menu::Apply), .. });
        if let (Some(front), Some(under)) = (self.popups.front(), self.popups.get(1))
            && is_priv(under)
            && !is_priv(front)
            && let Some(w) = under.window(assets, &[])
        {
            w.draw_over(frame, assets, |_| {});
            if let Popup::Choice { menu: Some(Menu::City(c)), .. } = under {
                // the city info's goods and Lager icons stay under its message box (live A/B)
                self.draw_city_extras(frame, assets, *c, &w);
            } else {
                for k in 0..w.laid.items.len() {
                    let it = w.item_rect(k);
                    if it.w < 20 {
                        frame.blit(&assets.icon(0x73)[0], it.x, it.y);
                    }
                }
            }
        }
        if let (Some(front), Some(under)) = (self.popups.front(), self.popups.get(1))
            && !is_tree(front)
            && !is_score(front)
            && (is_tree(under) || is_score(under))
            && let Some(w0) = under.window(assets, &[])
        {
            // the entry under the pointer stays lit under a message box (live A/B: the spy price over the tree)
            let lit: Vec<usize> = match (is_tree(under), under) {
                (true, Popup::Choice { acts, .. }) => {
                    let key = |k: usize| acts.get(k).map(|a| format!("{a:?}"));
                    let hot = w0.item_at(mouse).and_then(key);
                    (0..acts.len())
                        .filter(|&k| {
                            let a = key(k);
                            (a.is_some() && a == hot) != (a.is_some() && a == self.tree_rival)
                        })
                        .collect()
                }
                _ => vec![],
            };
            let w = under.window(assets, &lit).unwrap_or(w0);
            let tree = is_tree(under);
            w.draw_over(frame, assets, |f| if tree { f.blit(&assets.icon(0x1B9)[0], 20, 40) });
            let bars: Vec<(i32, i32, i32)> = if tree { self.tree_bars.clone() } else { (0..self.score_bars.len()).map(|k| (256, w.item_rect(k).y + 3, self.score_bars[k])).collect() };
            for (x, y, bw) in bars {
                frame.fill_rgb([x, y, bw, if tree { 9 } else { 15 }], [0, 0, 0]);
            }
            if !tree {
                for k in 0..self.score_bars.len() {
                    let it = w.item_rect(k);
                    frame.blit(&assets.icon(0x73)[0], it.x, it.y);
                }
            }
        }
        if let Some(p) = self.popups.front()
            && let Some(w) = p.window(assets, &[])
        {
            let mut hover: Vec<usize> = w.item_at(mouse).filter(|_| !self.hover.off).into_iter().collect();
            let editing = self.save_edit.filter(|_| matches!(p, Popup::Choice { menu: Some(Menu::Save), .. }));
            if let Some(k) = editing {
                // the slot being named is red with a red "<" after the text (live A/B)
                hover = vec![k as usize];
            }
            let tree = matches!(p, Popup::Choice { menu: Some(Menu::Tree(..)), .. });
            if let (true, Popup::Choice { acts, .. }) = (tree, p) {
                // rules-31 §5.2/§3.3: an entry lights up as a whole; the rival's entry is lit at rest and dark under the pointer
                let key = |k: usize| acts.get(k).map(|a| format!("{a:?}"));
                let hot = hover.first().and_then(|&k| key(k));
                hover = (0..acts.len())
                    .filter(|&k| {
                        let a = key(k);
                        let lit = a.is_some() && a == hot;
                        let rival = a.is_some() && a == self.tree_rival;
                        lit != rival
                    })
                    .collect();
            }
            p.window(assets, &hover).unwrap().draw_over(frame, assets, |f| {
                if tree {
                    // rules-31 §4: the parchment ICONR9 with the shields and arms painted in, over the frame
                    f.blit(&assets.icon(0x1B9)[0], 20, 40);
                }
            });
            // ours (Extras "Spielstand-Vorschau"): the slot under the pointer, or the one being named, in the list's
            // empty right part (the slot names end before it)
            if let Popup::Choice { menu: Some(Menu::Save | Menu::Load), rect: [x, y, w, h], .. } = *p
                && let Some(Some(pv)) = hover.first().and_then(|&k| self.previews.get(k))
            {
                crate::preview::draw(frame, assets, pv, [x + w - crate::preview::COL_W - 8, y + 56, h - 64]);
            }
            if let Popup::Choice { gems: true, items, acts, .. } = p {
                // measured: the gem sits 21 px left of the choice text, centred on its row
                let w2 = p.window(assets, &[]).unwrap();
                for (k, item) in items.iter().enumerate() {
                    let it = w2.item_rect(k);
                    // lit (0x74) when selected or under the pointer: the kind-0x90 painter swaps the bullet on hover
                    // (rules-63 §2; playtest report)
                    let selected = self.sel == Some(k as u32) && self.sel_menu.is_some_and(|m| matches!(p, Popup::Choice { menu: Some(x), .. } if *x == m));
                    // the contest entry is a multi-select: every chosen discipline keeps its gem lit
                    let chosen = k < 5 && matches!(self.pending.as_ref().map(|q| &q.ask), Some(Ask::ContestEntry { .. })) && self.amount >> k & 1 == 1;
                    let live = !matches!(acts.get(k), Some(Action::Inert));
                    let id = if selected || chosen || (live && hover.contains(&k)) { 0x74 } else { 0x73 };
                    // the bullet is the item itself (`%a`), its top on the line's top (live A/B: Kerzen, Optionen);
                    // a spinner digit next to it is no bullet
                    // scrolled menus: no gem above or below the window
                    let inside = !matches!(p, Popup::Choice { rect, .. } if w2.scroll && (it.y < rect[1] || it.y + 16 > rect[1] + rect[3]));
                    if it.w < 20 && !item.last().is_some_and(u8::is_ascii_digit) && inside {
                        frame.blit(&assets.icon(id)[0], it.x, it.y);
                    }
                }
            }
            if let Popup::Choice { acts, .. } = p {
                cursor = Self::form_cursor(&w, acts, mouse);
            }
            if let Some(k) = editing {
                let it = w.item_rect(k as usize);
                text::draw_caret(frame, &assets.font, it.x + it.w, it.y);
            }
            if tree {
                for &(x, y, w) in &self.tree_bars {
                    frame.fill_rgb([x, y, w, 9], [0, 0, 0]);
                }
            }
            if let Popup::Choice { menu: Some(m), .. } = p {
                let w2 = p.window(assets, &[]).unwrap();
                for &(_, k, id) in self.form_icons.iter().filter(|i| i.0 == *m) {
                    let it = w2.item_rect(k);
                    // the 18 px bullet's top on the line's top, the 32 px icons ICON_DY above it (live A/B)
                    frame.blit(&assets.icon(id)[0], it.x, it.y + if id == 0x73 { 0 } else { -ICON_DY });
                }
            }
            if let Popup::Choice { menu: Some(m @ Menu::Transport(..)), .. } = p
                && self.trans_pic.0 == *m
            {
                frame.blit(&assets.icon(self.trans_pic.1)[0], 100 + 12, 20 + 48);
            }
            if let Popup::Choice { menu: Some(Menu::Residence(b)), .. } = p {
                // rules-34 §1: the level's picture and the six item icons
                let pr = &self.st.props[*b];
                if pr.has_residence() {
                    frame.blit(&assets.icon(0x60 + (pr.residence() & 0x1F).min(9))[0], 60 + 186, 40 + 144);
                }
                let w2 = p.window(assets, &[]).unwrap();
                for (k, id) in [0x6A, 0x6E, 0x6F, 0x70, 0x71, 0x72].into_iter().enumerate() {
                    let it = w2.item_rect(k);
                    frame.blit(&assets.icon(id)[0], it.x, it.y - ICON_DY);
                }
            }
            if let Popup::Choice { menu: Some(Menu::Spielstand | Menu::Ledger(0)), .. } = p {
                // rules-28 §3: solid black bars from x 256, 15 px high, 3 px below the row's line top
                // (ours: the ledger's net worth bars likewise, from x 420)
                let x0 = if matches!(p, Popup::Choice { menu: Some(Menu::Spielstand), .. }) { 256 } else { 420 };
                let w2 = p.window(assets, &[]).unwrap();
                for (k, &bw) in self.score_bars.iter().enumerate() {
                    let it = w2.item_rect(k);
                    if bw > 0 {
                        frame.fill_rgb([x0, it.y + 3, bw, 15], [0, 0, 0]);
                    }
                    frame.blit(&assets.icon(0x73)[0], it.x, it.y);
                }
            }
            if let Popup::Choice { menu: Some(m @ Menu::Stats(..)), .. } = p {
                self.draw_stats(frame, assets, *m);
            }
            if let Popup::Choice { menu: Some(m @ (Menu::Expand(q) | Menu::Improve(q, _))), .. } = p {
                let pr = &self.st.props[*q];
                let castle = pr.kind() == mad_sim::state::KIND_CASTLE;
                let w2 = p.window(assets, &[]).unwrap();
                match m {
                    Menu::Expand(_) => {
                        frame.blit(&assets.icon(if castle { 0x8B + pr.loc() as u16 - 14 } else { 0x8E })[0], 160, 112);
                        for (k, id) in [if castle { 0x8F } else { 0xA7 }, 0x90].into_iter().enumerate() {
                            let it = w2.item_rect(k);
                            frame.blit(&assets.icon(id)[0], it.x, it.y - ICON_DY);
                        }
                    }
                    Menu::Improve(_, which) => {
                        let it = w2.item_rect(0);
                        frame.blit(&assets.icon(if *which == 1 { 0x90 } else if castle { 0x8F } else { 0xA7 })[0], it.x, it.y - ICON_DY);
                    }
                    _ => {}
                }
            }
            if let Popup::Choice { menu: Some(m @ (Menu::Recruit(q) | Menu::Manoeuvre(q) | Menu::Toll(q))), .. } = p {
                let castle = self.st.props[*q].kind() == mad_sim::state::KIND_CASTLE;
                let (pic, over, icon) = match m {
                    Menu::Recruit(_) => (if castle { 0x91 } else { 0xA8 }, None, 0x6A),
                    Menu::Manoeuvre(_) => (self.mv_pic, None, 0x92),
                    _ => (0x93, Some(0xA2 - self.st.castles[self.st.props[*q].loc() as usize - 14].toll_rate.min(14) as u16), 0),
                };
                frame.blit(&assets.icon(pic)[0], 160, 112);
                if let Some(o) = over {
                    frame.blit(&assets.icon(o)[0], 160, 112);
                }
                if icon != 0 {
                    let w2 = p.window(assets, &[]).unwrap();
                    let it = w2.item_rect(0);
                    frame.blit(&assets.icon(icon)[0], it.x, it.y - ICON_DY);
                }
            }
            if let Popup::Choice { menu: Some(Menu::CastleInfo(k)), .. } = p
                && let Some(q) = self.place_prop(*k)
            {
                let pr = &self.st.props[q];
                frame.blit(&assets.icon(if pr.kind() == mad_sim::state::KIND_CASTLE { 0x8B + *k as u16 } else { 0x8E })[0], 160, 122);
                let me = self.me().unwrap_or(0);
                let mine = pr.owner() as usize == me;
                let castle = pr.kind() == mad_sim::state::KIND_CASTLE;
                let icons: &[(u16, i32)] = match (mine, castle) {
                    (true, true) if !self.st.heap.has_key(16, q as u8) => &[(0x6F, 126), (0x70, 350)],
                    (true, false) => &[(0x30, -1)],
                    (false, _) if self.st.heap.find(17, me as u8, q as u8).is_some() => &[(0x6A, -1)],
                    (false, _) if self.st.heap.all(17, mad_sim::heap::ANY, q as u8).len() < 6 => &[(0x6A, -1)],
                    _ => &[],
                };
                // x -1: the centred single item, icon at the item's start
                for &(i, x) in icons {
                    let x = if x < 0 { p.window(assets, &[]).unwrap().item_rect(0).x } else { x };
                    frame.blit(&assets.icon(i)[0], x, 410);
                }
            }
            if let Popup::Choice { menu: Some(Menu::City(c)), .. } = p {
                self.draw_city_extras(frame, assets, *c, &w);
            }
            if let Popup::Choice { menu: Some(Menu::Laws(_)), items, .. } = p {
                let w2 = p.window(assets, &[]).unwrap();
                for k in 0..3 {
                    let it = w2.item_rect(items.len() - 3 + k);
                    frame.blit(&assets.icon(0xB2 + k as u16)[0], it.x, it.y - ICON_DY);
                }
            }
            if let Popup::Choice { menu: Some(Menu::Music), .. } = p {
                // Volume bars (live A/B 2026-11-14): a black 128 x 15 box every 24 px, the red fill 9 px high from its
                // left edge, one pixel per level 0..127; the speech bar shows its level halved (rules-44 §1.2)
                for (i, &v) in self.cfg.vol.iter().enumerate() {
                    let y = 183 + 24 * i as i32;
                    frame.fill_rgb([300, y, 128, 15], [0, 0, 0]);
                    let v = if i == 2 { v as i32 / 2 } else { v as i32 };
                    frame.fill_rgb([300, y + 3, v, 9], [198, 41, 41]);
                }
            }
        }
        Some(cursor)
    }

    /// A popup that fills the screen drawn alone (battle, film, scenes, reports, the Erträge); `None` for a
    /// window over the Kontor, a room or a branch screen.
    fn draw_full_popup(&self, frame: &mut Frame, assets: &Assets, mouse: (i32, i32)) -> Option<Option<Cursor>> {
        match self.popups.front() {
            Some(Popup::Battle(v)) => return Some(v.draw(frame, assets, mouse)),
            Some(Popup::Film(f)) => return Some(f.draw(frame, assets, mouse)),
            Some(Popup::NextPlayer(src)) => {
                frame.blit(&assets.icon(NEXT_PLAYER_BG)[0], 0, 0);
                text::draw(frame, &assets.font, &text::layout(&assets.font, src, &[], &[], 640, &[]), 0, 0);
                return Some(Some(Cursor::Arrow));
            }
            Some(p @ Popup::Choice { menu: Some(Menu::Naming(_)), .. }) => {
                frame.blit(&assets.icon(0xCE)[0], 0, 0);
                // the name being typed is the focused field, drawn highlighted with its caret (rules-42 §3)
                p.window(assets, &[0]).unwrap().draw_text(frame, assets);
                return Some(Some(Cursor::Arrow));
            }
            Some(p @ Popup::Choice { items, acts, .. }) if self.is_scene(p) => {
                frame.blit(&assets.icon(KUPPLERIN_BG)[0], 0, 0);
                let hover: Vec<usize> = p.window(assets, &[]).unwrap().item_at(mouse).filter(|_| !self.hover.off).into_iter().collect();
                let w = p.window(assets, &hover).unwrap();
                w.draw_text(frame, assets);
                for k in 0..items.len() {
                    let it = w.item_rect(k);
                    let x = if it.w < 20 { it.x } else { it.x - 21 };
                    frame.blit(&assets.icon(0x73)[0], x, it.y);
                }
                return Some(Some(Self::form_cursor(&w, acts, mouse)));
            }
            Some(Popup::Choice { menu: Some(Menu::Question), .. }) if matches!(self.pending.as_ref().map(|q| &q.ask), Some(Ask::AuctionCatalog { .. })) => {
                if let Some(Ask::AuctionCatalog { n, kind, pic, seller, a, b, c, d, price }) = self.pending.as_ref().map(|q| q.ask.clone()) {
                    self.draw_catalogue(frame, assets, n, kind, pic, seller, [a, b, c, d], price);
                }
                return Some(Some(Cursor::Arrow));
            }
            Some(p @ Popup::Choice { menu: Some(Menu::Question), acts, .. })
                if matches!(self.pending.as_ref().map(|q| &q.ask), Some(Ask::JuryBribe { .. } | Ask::BlackmailCanon { .. } | Ask::CanonVeto { .. } | Ask::Vows { .. } | Ask::WeddingFeast { .. } | Ask::JudgeVote { .. } | Ask::Sentence { .. } | Ask::ContinueAfterMission { .. })) =>
            {
                // caption menus on a picture, frameless gold text, ICON73 bullets: the creditors' jury on the county castle
                // (rules-15 §6.1), the wedding questions on the altar and the banquet (§7.1), the human judge's vote and
                // sentence on the court room (rules-18 §9, §10; its figures are not drawn here), "Wollt Ihr
                // weiterspielen?" on the lute picture with plain text items (rules-39 §8)
                let ask = self.pending.as_ref().map(|q| &q.ask);
                let pic = match ask {
                    Some(Ask::JuryBribe { county, .. }) => 0x193 + *county as u16,
                    Some(Ask::WeddingFeast { .. }) => 0xFF,
                    Some(Ask::ContinueAfterMission { .. }) => 0xBB,
                    Some(Ask::JudgeVote { .. } | Ask::Sentence { .. }) => 0xC6,
                    _ => 0xBE,
                };
                frame.blit(&assets.icon(pic)[0], 0, 0);
                let hover: Vec<usize> = p.window(assets, &[]).unwrap().item_at(mouse).filter(|_| !self.hover.off).into_iter().collect();
                let w = p.window(assets, &hover).unwrap();
                w.draw_text(frame, assets);
                let gems = match ask {
                    Some(Ask::JuryBribe { .. }) => 1,
                    Some(Ask::ContinueAfterMission { .. }) => 0,
                    _ => acts.len(),
                };
                for k in 0..gems {
                    let it = w.item_rect(k);
                    // the sentence's cycling item is a text item, no gem
                    if it.w < 20 {
                        frame.blit(&assets.icon(0x73)[0], it.x, it.y);
                    }
                }
                return Some(Some(Self::form_cursor(&w, acts, mouse)));
            }
            Some(p @ Popup::Choice { menu: Some(Menu::Question), .. }) if matches!(self.pending.as_ref().map(|q| &q.ask), Some(Ask::AuctionRefused { .. })) => {
                // a refused bid: the hall with the auctioneer at rest, the message box over it
                frame.blit(&assets.icon(0xD2)[0], 0, 0);
                frame.blit_clip(&assets.icon(0xD5)[0], 0, 0, false, false, [196, 28, 413, 192]);
                p.window(assets, &[]).unwrap().draw_over(frame, assets, |_| {});
                return Some(Some(Cursor::Arrow));
            }
            Some(p @ Popup::Choice { menu: Some(Menu::Question), .. }) if matches!(self.pending.as_ref().map(|q| &q.ask), Some(Ask::AuctionTick { .. } | Ask::AttendAuction { .. } | Ask::AuctionLine { .. })) => {
                // auction hall (rules-15 §1): the room with the auctioneer, the lot picture, the text area at the bottom
                let (bank, lot) = match self.pending.as_ref().map(|q| &q.ask) {
                    Some(Ask::AuctionTick { high, pic, .. }) => (Some(0xD5 + high.map_or(0, |h| h as u16 % 4)), Some(*pic)),
                    Some(Ask::AuctionLine { step: 1..=3, pic, winner, .. }) => (Some(0xD5 + *winner as u16 % 4), Some(*pic)),
                    _ => (None, None),
                };
                frame.blit(&assets.icon(if bank.is_some() { 0xD2 } else { 0xC1 })[0], 0, 0);
                if let Some(bank) = bank {
                    // the auctioneer: frame 0 of his bank is a patch at (196, 28); the sim's strip (rules-25 §1) is composited
                    // cumulatively over it, the segments new since the last tick at 55 ms (one BIOS tick) a frame
                    let clip = [196, 28, 413, 192];
                    frame.blit_clip(&assets.icon(bank)[0], 0, 0, false, false, clip);
                    if let Some(Ask::AuctionTick { strip, fresh, .. }) = self.pending.as_ref().map(|q| &q.ask) {
                        let mut budget = self.timers.ask as usize / 55;
                        for (n, &(sb, a, b)) in strip.iter().enumerate() {
                            let bank = assets.icon(sb);
                            for k in a..b {
                                if n >= *fresh as usize {
                                    if budget == 0 {
                                        break;
                                    }
                                    budget -= 1;
                                }
                                frame.blit_clip(bank.get(k as usize).unwrap_or(&bank[0]), 0, 0, false, false, clip);
                            }
                        }
                    }
                }
                if let Some(pic) = lot {
                    let (x, y) = if (0x160..=0x169).contains(&pic) || (0x16A..=0x16C).contains(&pic) { (437, 56) } else { (445, 44) };
                    frame.blit(&assets.icon(pic)[0], x, y);
                }
                let hover: Vec<usize> = p.window(assets, &[]).unwrap().item_at(mouse).filter(|_| !self.hover.off).into_iter().collect();
                let w = p.window(assets, &hover).unwrap();
                if matches!(self.pending.as_ref().map(|q| &q.ask), Some(Ask::AttendAuction { .. })) {
                    // the attendance question is a parchment window (120, 240 − h/2, 400, h, 0x8810), rules-12 §3.5
                    // (playtest report: dark text straight on the picture)
                    w.draw(frame, assets);
                } else {
                    w.draw_text(frame, assets); // gold text straight on the hall, no parchment (live run 2026-11-10)
                }
                if let Popup::Choice { acts, .. } = p {
                    return Some(Some(Self::form_cursor(&w, acts, mouse)));
                }
                return Some(Some(Cursor::Arrow));
            }
            Some(Popup::Court { pic, .. }) if self.reveal.as_ref().is_some_and(|(rp, _)| rp == pic) => {
                let mut full = Frame::new(assets.palette);
                full.blit(&assets.icon(*pic)[0], 0, 0);
                frame.fill_rgb([0, 0, 640, 480], [0, 0, 0]);
                self.reveal.as_ref().unwrap().1.draw(frame, &full);
                return Some(Some(Cursor::Arrow));
            }
            Some(p @ Popup::Court { pic, figures, anim, .. }) => {
                frame.blit(&assets.icon(*pic)[0], 0, 0);
                let per = Self::frame_ms(*pic, *anim);
                let step = anim.map_or(0, |(a, b)| (a + (self.timers.court / per) as usize).min(b));
                for &(icon, x, y) in figures {
                    let bank = assets.icon(icon);
                    // bank frames after 0 are deltas over the figure's full frame 0 (their opaque parts are small), played in
                    // sequence from the segment's first frame; the court figures rest while a head talks (rules-18 §6)
                    frame.blit(&bank[0], x, y);
                    let moving = !((0xE5..=0xF0).contains(&icon) && figures.iter().any(|f| (0x18E..=0x195).contains(&f.0)));
                    if let (true, Some((from, _))) = (moving, *anim) {
                        for k in from.max(1)..=step {
                            if let Some(img) = bank.get(k) {
                                frame.blit(img, x, y);
                            }
                        }
                    }
                }
                p.window(assets, &[]).unwrap().draw_text(frame, assets);
                if assets.prefs.borrow().skip_trial && self.skippable(p) {
                    Self::draw_hint(frame, assets, assets.prefs.borrow().tr("Leertaste: überspringen", "Space: skip"));
                }
                return Some(Some(Cursor::Arrow));
            }
            Some(Popup::Scene { pic, .. }) if self.reveal.as_ref().is_some_and(|(rp, _)| rp == pic) => {
                let mut full = Frame::new(assets.palette);
                full.blit(&assets.icon(*pic)[0], 0, 0);
                frame.fill_rgb([0, 0, 640, 480], [0, 0, 0]);
                self.reveal.as_ref().unwrap().1.draw(frame, &full);
                return Some(Some(Cursor::Arrow));
            }
            Some(p @ Popup::Election(el)) => {
                el.draw(frame, assets, self.timers.scene.ms / 10, mouse);
                if assets.prefs.borrow().skip_trial && self.skippable(p) {
                    Self::draw_hint(frame, assets, assets.prefs.borrow().tr("Leertaste: überspringen", "Space: skip"));
                }
                return Some(Some(Cursor::Arrow));
            }
            Some(p @ Popup::Scene { pic, .. }) => {
                frame.blit(&assets.icon(*pic)[0], 0, 0);
                p.window(assets, &[]).unwrap().draw_text(frame, assets);
                if assets.prefs.borrow().skip_trial && self.skippable(p) {
                    Self::draw_hint(frame, assets, assets.prefs.borrow().tr("Leertaste: überspringen", "Space: skip"));
                }
                return Some(Some(Cursor::Arrow));
            }
            Some(p @ Popup::Bill(..)) => {
                frame.blit(&assets.icon(0xB7)[0], 0, 0);
                self.draw_banner(frame, assets, &assets.text(0xBB3B0), true);
                p.window(assets, &[]).unwrap().draw_over(frame, assets, |_| {});
                return Some(Some(Cursor::Arrow));
            }
            Some(p @ Popup::Will(_)) => {
                frame.blit(&assets.icon(0xC8)[0], 0, 0);
                p.window(assets, &[]).unwrap().draw_over(frame, assets, |_| {});
                return Some(Some(Cursor::Arrow));
            }
            Some(p @ Popup::Award(_)) => {
                frame.blit(&assets.icon(0xB7)[0], 0, 0);
                p.window(assets, &[]).unwrap().draw_over(frame, assets, |f| f.blit(&assets.icon(0xCB)[0], 80 + 26, 20 + 360));
                return Some(Some(Cursor::Arrow));
            }
            Some(p @ (Popup::YearReport(_) | Popup::Chronicle(_))) => {
                frame.blit(&assets.icon(0xB8)[0], 0, 0);
                // banner of player 0xFF (formats §9.1): the title alone, no gold display or name
                frame.blit(&assets.icon(BANNER)[0], 1, 0);
                let title = [b"$t$|$H$Z$CEreignisse in Mittelland, A.D. ".as_slice(), &t(&self.shown_year().to_string())].concat();
                text::draw(frame, &assets.font, &text::layout(&assets.font, &title, &[], &[], 640, &[]), 0, 0);
                p.window(assets, &[]).unwrap().with_text_dy(-self.scroll_of(p)).draw_over(frame, assets, |_| {});
                return Some(Some(Cursor::Arrow));
            }
            Some(p @ Popup::Report(lines)) => {
                // turn-end report (rules-12 §2): wooden desk ICONB7, banner "Ereignisse", text window at (30, 110, 520, 290)
                frame.blit(&assets.icon(0xB7)[0], 0, 0);
                self.draw_banner(frame, assets, &assets.text(0xBB3B0), true);
                let w = p.window(assets, &[]).unwrap().with_text_dy(-self.scroll_of(p));
                w.draw_over(frame, assets, |_| {});
                // the gift menu's choices keep their gems (rules-63 §2; playtest report), the chosen one lit (live A/B)
                let [_, y, _, h] = REPORT_BOX;
                let lit = report_lit(lines);
                for k in 0..w.laid.items.len() {
                    let it = w.item_rect(k);
                    if it.y >= y && it.y + 16 <= y + h {
                        frame.blit(&assets.icon(if lit.contains(&k) { 0x74 } else { 0x73 })[0], it.x, it.y);
                    }
                }
                return Some(Some(Cursor::Arrow));
            }
            Some(Popup::Map(_)) => {}
            Some(Popup::Ertraege { prod, exports, given }) => {
                self.draw_ertraege(frame, assets, prod, *exports, *given);
                return Some(Some(Cursor::Arrow));
            }
            _ => {}
        }
        None
    }
}
