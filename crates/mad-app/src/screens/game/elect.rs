//! The election screen (rules-15 §3.4) and the persons held as before an election or dismissal.

use super::*;

/// One step of the election screen: a strip line at y 421, a coin for candidate `coin`, and whether it ends after
/// 180 ticks (else only on a click).
pub(super) struct ElectStep {
    pub(super) strip: Vec<u8>,
    pub(super) coin: Option<usize>,
    pub(super) timed: bool,
    /// a human elector picks a candidate line here (the sim's `Ask::Vote`)
    pub(super) ask: bool,
}

/// rules-15 §3.4: everything is printed straight onto the place picture; the votes come one by one.
/// The scene a held person waits for (`Game::held`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Held {
    Elect((u8, u8)),
    /// a `Popup::Scene` by the address of its boxes (0 until pushed)
    Scene(usize),
}

pub(super) struct Elect {
    /// (place, seat): the vote question and the finished election share one screen
    pub(super) key: (u8, u8),
    pub(super) pic: u16,
    head: Vec<u8>,
    pub(super) names: Vec<Vec<u8>>,
    /// the privileged candidate's line 0xC183C (`$N$C…`), printed right under the candidate lines (rules-44 §3)
    pub(super) note: Vec<u8>,
    pub(super) steps: Vec<ElectStep>,
    pub(super) pos: usize,
    pub(super) ms: u32,
}

impl Elect {
    /// The wait of a timed step: 180 ticks of `menu`'s timeout (rules-15 §3.4) read as 1/100 s [UNVERIFIED unit].
    pub(super) const TIMEOUT_MS: u32 = 1800;

    /// Next step; false when the screen is done.
    pub(super) fn advance(&mut self) -> bool {
        self.pos += 1;
        self.ms = 0;
        self.pos < self.steps.len()
    }

    /// The candidate line under the pointer (bullet at x 120, name from 150, 24 px per line).
    pub(super) fn line_at(&self, (x, y): (i32, i32)) -> Option<usize> {
        let k = (y - 150 + 4).div_euclid(24);
        ((100..560).contains(&x) && (0..self.names.len() as i32).contains(&k)).then_some(k as usize)
    }

    /// Takes the steps of the same election once more (the finished one after a human vote): the screen goes on
    /// where it stands, past the vote just made.
    pub(super) fn continue_with(&mut self, next: Elect) {
        let past_ask = self.steps.get(self.pos).is_some_and(|st| st.ask);
        (self.steps, self.names, self.head, self.note) = (next.steps, next.names, next.head, next.note);
        if past_ask {
            self.pos += 1;
            self.ms = 0;
        }
        self.pos = self.pos.min(self.steps.len().saturating_sub(1));
    }

    pub(super) fn coins(&self) -> Vec<usize> {
        let mut n = vec![0; self.names.len()];
        for st in &self.steps[..=self.pos.min(self.steps.len() - 1)] {
            if let Some(c) = st.coin.filter(|&c| c < n.len()) {
                n[c] += 1;
            }
        }
        n
    }

    pub(super) fn draw(&self, frame: &mut Frame, assets: &Assets, ticks: u32, mouse: (i32, i32)) {
        frame.blit(&assets.icon(self.pic)[0], 0, 0);
        caption(assets, [0, 0, 640, 480], &self.head).draw_text(frame, assets);
        let coin = assets.icon(0x19C);
        for (i, (name, n)) in self.names.iter().zip(self.coins()).enumerate() {
            let y = 150 + 24 * i as i32;
            // bullet item (style 0x90, glyph 0x73) at x 120, the name at x 150 (rules-15 §3.4 step 2)
            // the gems show only while a human elector picks (live A/B 2026-11-22: not before, not after his vote, not
            // when he only applies); the line under the pointer lights its gem (0x74), as every gem does
            if self.steps.get(self.pos).is_some_and(|st| st.ask) {
                let lit = self.line_at(mouse) == Some(i);
                frame.blit(&assets.icon(if lit { 0x74 } else { 0x73 })[0], 120, y + 3);
            }
            // the caption box prints 12 px in: the name starts at x 150 (live A/B 2026-11-22: ours was at 162)
            caption(assets, [138, y - 2, 502, 24], name).draw_text(frame, assets);
            // coins stack right to left in front of the bullet, at most six (step 4)
            for k in 0..n.min(6) as i32 {
                if let Some(img) = coin.get((ticks as usize / 7 + k as usize) % coin.len().max(1)) {
                    frame.blit(img, 96 - 18 * k, 153 + 24 * i as i32);
                }
            }
        }
        if !self.note.is_empty() {
            // the cursor stands under the last candidate line; the text's own `$N` moves it one line down
            let y = 150 + 24 * self.names.len() as i32;
            caption(assets, [0, y - 2, 640, 72], &self.note).draw_text(frame, assets);
        }
        if let Some(st) = self.steps.get(self.pos).filter(|st| !st.strip.is_empty()) {
            caption(assets, [0, 419, 640, 60], &st.strip).draw_text(frame, assets);
        }
    }
}

impl Game {
    /// The election screen's content (rules-15 §3.4, texts rules-12 §3.7 steps 1..5) from the finished election.
    pub(super) fn election_view(&self, assets: &Assets, e: &SimEvent, pic: u16) -> Elect {
        let SimEvent::Election { loc, seat, candidates, votes, winner, kind, rivals, privileged, .. } = e else { unreachable!() };
        self.election_screen(assets, (*loc, *seat), pic, candidates, rivals, *privileged, votes, Some((*winner, *kind)), None)
    }

    /// Builds the screen: header, candidate lines, the privileged line, every vote (a computer's "X stimmt für..."
    /// and "Y!", a human's prompt and "Y!"), then the result, or the prompt of the human who votes now.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn election_screen(&self, assets: &Assets, (loc, seat): (u8, u8), pic: u16, candidates: &[u8], rivals: &[u8], privileged: bool, votes: &[(u8, u8)], result: Option<(u8, u8)>, now: Option<(u8, u8)>) -> Elect {
        let o = match loc { 0..=9 => seat as u32, 10..=12 => seat as u32 + 10, _ => seat as u32 + 23 };
        let office_name = t(assets.name_table((0xB4378, 34)).get(o as usize).map_or("", String::as_str));
        let head = subst(&subst_seq(&assets.text(0xC17C8), b"%s", &[office_name]), b"%o", &t(self.loc(loc)));
        let names = candidates
            .iter()
            .enumerate()
            .map(|(k, &c)| {
                let s = match rivals.get(k).copied().filter(|&r| r != 0xFF) {
                    Some(r) => format!("{}, {} {}", self.pref(c, 1, 0), self.pref(r, 2, 0), self.gegenspieler(c)),
                    None => format!("{}, {}", self.pref(c, 1, 0), self.rank(c as usize)),
                };
                [b"$L".to_vec(), t(&s)].concat()
            })
            .collect();
        let prompt = |el: u8, for_: u8| {
            // 0xC18A0, or 0xC18C4 when the human votes in place of the appointer he blackmails (step 4)
            let p = if for_ == 0xFF {
                subst(&assets.text(0xC18A0), b"%1N3", &t(&self.pref(el, 1, 3)))
            } else {
                subst(&subst(&assets.text(0xC18C4), b"%1N3", &t(&self.pref(el, 1, 3))), b"%4N3", &t(&self.pref(for_, 4, 3)))
            };
            p.strip_suffix(b"$H").map(<[u8]>::to_vec).unwrap_or(p)
        };
        // the candidate lines alone first, until a click (live A/B 2026-11-22: 23 s without a click stay); the
        // privileged candidate's line 0xC183C stands under them from the start, the one click covers both (rules-44 §3:
        // every candidate bullet is set to the 1 px glyph 0xCD right after its line, so no gem shows before a prompt)
        let mut steps = vec![ElectStep { strip: vec![], coin: None, timed: false, ask: false }];
        let mut note = vec![];
        if privileged && let Some(&x) = candidates.first() {
            let q = if self.st.persons[x as usize].gender() & 1 == 1 { "ihr" } else { "sein" };
            let s = subst(&subst(&assets.text(0xC183C), b"%1N4", &t(&self.rank(x as usize))), b"%1N1", &t(&self.pref(x, 1, 1)));
            note = subst(&s, b"%q", q.as_bytes());
        }
        for &(el, c) in votes {
            let coin = candidates.iter().position(|&x| x == c);
            if self.st.persons[el as usize].human() {
                // the human's question, already answered by now (the blackmail variant is not told apart here)
                steps.push(ElectStep { strip: prompt(el, 0xFF), coin: None, timed: false, ask: true });
            } else {
                steps.push(ElectStep { strip: subst(&assets.text(0xC190C), b"%1N3", &t(&self.pref(el, 1, 3))), coin: None, timed: true, ask: false });
            }
            steps.push(ElectStep { strip: subst(&assets.text(0xC1928), b"%4N0", &t(&self.pref(c, 4, 0))), coin, timed: true, ask: false });
        }
        if let Some((el, for_)) = now {
            steps.push(ElectStep { strip: prompt(el, for_), coin: None, timed: false, ask: true });
        }
        if let Some((winner, kind)) = result {
            let wr = candidates.iter().position(|&c| c == winner).and_then(|k| rivals.get(k)).copied().unwrap_or(0xFF);
            let g = (self.st.persons[winner as usize].gender() & 1) as usize;
            let noun = t(&self.assets_text_id(if g == 1 { 1407 + o } else { 72 + o }));
            let text = match kind {
                0 => subst_seq(&subst(&assets.text(0xC1934), b"%1F", &t(&self.fpair(winner, wr, 1))), b"%s", std::slice::from_ref(&noun)),
                _ => subst(&assets.text(0xC1954), b"%2F", &t(&self.fpair(winner, wr, 2))),
            };
            steps.push(ElectStep { strip: subst(&text, b"%o", &t(self.loc(loc))), coin: None, timed: false, ask: false });
        }
        Elect { key: (loc, seat), pic, head, names, note, steps, pos: 0, ms: 0 }
    }

    /// Shows `p` as before the reported command until `scene` has left the screen (`held`).
    pub(super) fn hold(&mut self, p: usize, scene: Held) {
        if p < self.st.persons.len() {
            let pr = self.before.as_ref().map_or(&self.st.persons[p], |b| &b[p]).clone();
            self.held.push((p, pr, scene));
        }
    }

    /// The scene just pushed is the one the last `Held::Scene(0)` waits for.
    pub(super) fn held_scene(&mut self) {
        if let Some(Popup::Scene { boxes, .. }) = self.popups.back() {
            let at = boxes.as_ptr() as usize;
            self.held.iter_mut().filter(|h| h.2 == Held::Scene(0)).for_each(|h| h.2 = Held::Scene(at));
        }
    }

    /// Drops the held persons whose scene is gone.
    pub(super) fn release_held(&mut self) {
        let popups = &self.popups;
        let open = |k: usize| popups.iter().any(|p| Self::owner_key(p) == k);
        self.owned.retain(|o| open(o.0));
        self.gone.retain(|g| open(g.3));
        self.held.retain(|h| {
            popups.iter().any(|p| match (p, h.2) {
                (Popup::Election(el), Held::Elect(k)) => el.key == k,
                (Popup::Scene { boxes, .. }, Held::Scene(at)) => boxes.as_ptr() as usize == at,
                _ => false,
            })
        });
    }

    /// The next-year election list (EXE 0xC1FD4, lines 0xC2004 "%s in %o" for seat groups, 0xC2010 "Der %s von %o").
    pub(super) fn next_elections(&self, assets: &Assets, list: &[(u8, u8)]) -> Vec<u8> {
        let mut src = assets.text(0xC1FD4).strip_prefix(b"$V$P").map(<[u8]>::to_vec).unwrap_or_default();
        let (plural, single) = (assets.name_table((0xB4A28, 34)), assets.name_table((0xB4378, 34)));
        for &(l, i) in list {
            let g = match l { 0..=9 => i as usize, 10..=12 => i as usize + 10, _ => i as usize + 23 };
            let (addr, table) = if i == 0 || (l < 10 && i == 7) { (0xC2004, &plural) } else { (0xC2010, &single) };
            let line = subst_seq(&assets.text(addr), b"%s", &[t(table.get(g).map_or("", String::as_str))]);
            src.extend(subst(&line, b"%o", &t(self.loc(l))));
        }
        src
    }

    /// The election screen ends on the human's vote prompt the sim waits for (an answered vote is followed by its coin).
    pub(super) fn live_vote(&self, el: &Elect) -> bool {
        matches!(self.pending.as_ref().map(|p| &p.ask), Some(Ask::Vote { .. })) && el.steps.last().is_some_and(|s| s.ask)
    }
}
