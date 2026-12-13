use super::*;

impl Game {
    /// The sim question window.
    pub(super) fn open_question(&mut self, assets: &Assets, m: Menu) -> Option<(Form, i32, i32)> {
        let mut f = Form::default();
        let (mut x, mut w) = (60, 520);
        match m {
            Menu::Question => {
                let q = self.pending.as_ref().map(|p| p.ask.clone())?;
                if let mad_sim::Ask::Match { fee, .. } = q {
                    // EXE 0x9DB78 on the matchmaker picture, no frame
                    let src = super::super::subst(&[b"$g".as_slice(), &assets.text(super::super::addr::KUPPLERIN_OFFER)].concat(), b"%d", &t(&dotted(fee)));
                    f.inline(&src, vec![Action::Answer(0), Action::Answer(1)]);
                    self.popups.push_back(f.popup_at([KUPPLERIN_OFFER_RECT[0], KUPPLERIN_OFFER_RECT[1], KUPPLERIN_OFFER_RECT[2], 100]).with_menu(m));
                    return None;
                }
                self.form_icons.retain(|i| i.0 != m);
                self.question(assets, &mut f, &q);
                if matches!(q, mad_sim::Ask::LoanOffer { .. }) {
                    (x, w) = (100, 440); // live capture: box x 100..540
                }
                if let mad_sim::Ask::PickDirector { candidates, .. } = &q {
                    let h = (48 * candidates.len() as i32 + 39) / 40 * 40 + 120;
                    self.form_icons.retain(|i| i.0 != m);
                    if !candidates.is_empty() {
                        self.form_icons.push((m, candidates.len(), 0x7A));
                    }
                    self.popups.push_back(f.popup_at([80, (480 - h) / 2, 480, h]).with_menu(m));
                    return None;
                }
                if matches!(q, mad_sim::Ask::JuryBribe { .. }) {
                    self.popups.push_back(f.popup_at([10, 280, 620, 200]).with_menu(m));
                    return None;
                }
                // church wedding caption menus (rules-15 §7.1 steps 5, 7, 9): gold text on the altar / banquet picture;
                // the human judge's vote (rules-18 §9 step 5) and sentence (§10 step 1) on the court room; "Wollt Ihr
                // weiterspielen?" on the lute picture (rules-39 §8)
                if let Some(rect) = match q {
                    mad_sim::Ask::BlackmailCanon { .. } | mad_sim::Ask::CanonVeto { .. } | mad_sim::Ask::Vows { .. } => Some([80, 180, 480, 280]),
                    mad_sim::Ask::WeddingFeast { .. } => Some([20, 120, 600, 360]),
                    mad_sim::Ask::JudgeVote { .. } => Some([20, 20, 600, 120]),
                    mad_sim::Ask::Sentence { .. } => Some([100, 20, 440, 200]),
                    mad_sim::Ask::ContinueAfterMission { .. } => Some([80, 180, 480, 120]),
                    _ => None,
                } {
                    f.src.splice(0..0, *b"$g");
                    self.popups.push_back(f.popup_at(rect).with_menu(m));
                    return None;
                }
                if matches!(q, mad_sim::Ask::FencingLesson { .. }) {
                    // rules-38 §2.5
                    self.popups.push_back(f.popup_at([140, 160, 360, 160]).with_menu(m));
                    return None;
                }
                if matches!(q, mad_sim::Ask::AttendAuction { .. }) {
                    self.popups.push_back(f.popup(assets, 120, 400, None).with_menu(m));
                    return None;
                }
                if matches!(q, mad_sim::Ask::Gift { .. } | mad_sim::Ask::Plot { .. } | mad_sim::Ask::ContinueSiege { .. } | mad_sim::Ask::SiegeWon { .. }) {
                    // rules-63 §2, rules-13, rules-21 §2.2: printed into the turn-end report window, no dialog of their own
                    if let mad_sim::Ask::SiegeWon { .. } = q {
                        // the conquest film plays first, 12/100 s per frame (rules-56 §10), then a fresh window (live A/B)
                        self.popups.extend(Self::film_song(assets, "BELAGER.FLC", 8, 12));
                        self.turn_end.window.clear();
                    }
                    self.turn_end.report_menu = Some((f.src.clone(), f.items.clone()));
                    // the window's text so far stands above the question; the gems of menus answered before are inert
                    let pre = super::super::report_src(&self.turn_end.window);
                    let n = pre.windows(2).filter(|w| w == b"%m").count();
                    f.src.splice(0..0, pre);
                    f.items.splice(0..0, std::iter::repeat_n(b"   ".to_vec(), n));
                    f.acts.splice(0..0, std::iter::repeat_n(Action::Inert, n));
                    // the lines before the question wait for a click only once they and the menu overflow the window
                    // (rules-42 §1 step 3: print never pages for a menu, rules-63 §2.3): a fresh window waits at its
                    // first overflow, a window continued under an answered menu once the text passes shown + h − 24
                    // (`scroll_sync`); a shorter window goes straight on to the menu
                    let [_, _, w, h] = super::super::REPORT_BOX;
                    if let Some(k) = self.popups.iter().rposition(|p| matches!(p, super::super::Popup::Report(l) if *l == self.turn_end.window)) {
                        let key = super::super::Game::report_key(&self.popups[k]);
                        let limit = match self.turn_end.continued {
                            Some((c, n)) if c == key => super::super::report_window(assets, &self.turn_end.window[..n.min(self.turn_end.window.len())]).laid.height + h - 24,
                            _ => h,
                        };
                        if f.layout_height(assets, w) <= limit {
                            self.popups.remove(k);
                            self.turn_end.continued = self.turn_end.continued.filter(|c| c.0 != key);
                            self.turn_end.turn_cash = self.turn_end.turn_cash.filter(|c| c.0 != key);
                        }
                    }
                    self.popups.push_back(f.popup_at(super::super::REPORT_BOX).with_menu(m));
                    return None;
                }
                if matches!(q, mad_sim::Ask::ContestEntry { .. }) {
                    // rules-13 §3.1: printed into the year-end "Ereignisse" window, scrolled to its last line
                    self.popups.push_back(f.popup_at(super::super::YEAR_BOX).with_menu(m));
                    return None;
                }
                if matches!(q, mad_sim::Ask::OccupyCastle { .. }) {
                    self.popups.push_back(f.popup_at(super::super::battle::REPORT_RECT).with_menu(m));
                    return None;
                }
                if matches!(q, mad_sim::Ask::Building { .. }) {
                    // the donation's scrolling window (rules-38 §2.3), closed with its line by `close_in_dialog`; a right
                    // click is "Nichts" (`choose`: last item + 1)
                    self.popups.push_back(f.popup_at([120, 120, 400, 240]).with_menu(Menu::PrivAsk(9)));
                    return None;
                }
                if matches!(q, mad_sim::Ask::PreFight { .. }) {
                    self.popups.push_back(f.popup_at([120, 120, 400, 240]).with_menu(m));
                    return None;
                }
                if matches!(q, mad_sim::Ask::AuctionRefused { .. }) {
                    self.popups.push_back(f.popup_at([140, 160, 360, 160]).with_menu(m));
                    return None;
                }
                if matches!(q, mad_sim::Ask::AuctionTick { .. } | mad_sim::Ask::AuctionLine { .. }) {
                    // the original prints the hall lines as gold text straight on the benches (live run 2026-11-10),
                    // bids at y = 372, the lot intro at y = 396 (rules-15 §1.4)
                    f.src.splice(0..0, *b"$g");
                    let rect = match q {
                        mad_sim::Ask::AuctionLine { step: 0, .. } => [10, 20, 620, 80],
                        mad_sim::Ask::AuctionLine { step: 1, .. } => [10, 390, 620, 90],
                        _ => [10, 366, 620, 114],
                    };
                    self.popups.push_back(f.popup_at(rect).with_menu(m));
                    return None;
                }
            }
            _ => unreachable!(),
        }
        Some((f, x, w))
    }
}
