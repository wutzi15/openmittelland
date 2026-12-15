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
                    // a caption menu prints like a caption, 10 px above our window inset: text top at box y + 2 (live
                    // 2026-12-15: the vows at 182 in (80, 180, ..), the feast at 122 in (20, 120, ..); ours was 10 lower)
                    f.src.splice(0..0, *b"$g$2{");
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

    /// The pre-fight window's question after its page text (rules-52): 2881 ransom (5-digit spinner), 3069 attack,
    /// 2888..2890 helper bribes (a row per helper but the briber's own), 3142 side.
    fn prefight_question(&self, assets: &Assets, f: &mut Form, q: &mad_sim::fight::Parley) {
        use mad_sim::{WArg::{P, Word}, fight::Parley};
        let cut = |src: &[u8]| src.windows(2).position(|w| w == b"%a").unwrap_or(src.len());
        // the page so far stays above the question unless it opens a new page (`$P`)
        let start = |f: &mut Form, src: Vec<u8>| match src.strip_prefix(b"$P") {
            Some(r) => r.to_vec(),
            None => {
                f.raw(&self.page);
                src
            }
        };
        match q {
            Parley::None => {}
            Parley::Ransom { defender, attacker } => {
                let src = start(f, self.exe_fmt(assets, &assets.text_id(2881), &[P(*defender), P(*attacker)]));
                // `…$Z%a%m Taler.%aNiemals, ich gewinne!$|`: the bullet pays the spinner's amount
                let (head, tail) = src.split_at(cut(&src));
                let tail = tail.strip_prefix(b"%a%m").unwrap_or(tail);
                let (unit, rest) = tail.split_at(cut(tail));
                f.raw(head).item_bullet_raw(b"", Action::Answer(self.amts[0]));
                f.digits(self.amts[0], 5, Field::Amt(0, 99_999)).raw(unit).raw(b"$N");
                f.inline(rest, vec![Action::Answer(0)]);
            }
            Parley::Attack { attacker } => {
                let src = start(f, self.exe_fmt(assets, &assets.text_id(3069), &[P(*attacker)]));
                f.inline(&src, vec![Action::Answer(0), Action::Answer(1)]);
            }
            Parley::Bribe { briber, helpers } => {
                let src = start(f, self.exe_fmt(assets, &assets.text_id(2888), &[P(*briber)]));
                f.raw(&src);
                for (h, &(owner, word)) in helpers.iter().enumerate() {
                    // the briber's own troops: two invisible items (0xBBA90 `%M%M$E`)
                    if owner == *briber {
                        continue;
                    }
                    let row = self.exe_fmt(assets, &assets.text_id(2889), &[P(owner), Word(0xB601C, word)]);
                    let row = row.strip_prefix(b"%a%m").unwrap_or(&row);
                    let row = row.strip_suffix(b"$|").unwrap_or(row);
                    let amt = self.amts[h & 3];
                    f.item_bullet_raw(b"", Action::Answer(1 + ((h as u32) << 20 | amt)));
                    f.digits(amt, 5, Field::Amt(h as u8 & 3, 99_999)).raw(row).raw(b"$N$|");
                }
                f.inline(&assets.text_id(2890), vec![Action::Answer(0)]);
            }
            Parley::Side { helper, attacker, defender } => {
                let src = start(f, self.exe_fmt(assets, &assets.text_id(3142), &[P(*helper), P(*attacker), P(*defender)]));
                f.inline(&src, (0..3).map(Action::Answer).collect());
            }
        }
    }

    /// Dialogs for the sim questions with a real UI (rules-07 §5.5). Wording is ours except the
    /// occupy question, which is the EXE's (`0xBBE08`, castle; `0xBBF4C`, camp: the sim does not
    /// say which, so the castle text is used, with the location left out).
    pub(in crate::screens::game) fn question(&self, assets: &Assets, f: &mut Form, q: &mad_sim::Ask) {
        use mad_sim::Ask;
        match *q {
            Ask::PreFight { ref q, .. } => self.prefight_question(assets, f, q),
            Ask::Gift { target, prices, names } => {
                let src = self.gift_text(assets, target, prices, names);
                f.inline(&src, (0..4).map(Action::Answer).collect());
            }
            Ask::GiveUpCourtship { target, city } => {
                let src = super::super::subst(&super::super::subst(&assets.text(0x9D96C), b"%4N5", &t(&self.person_name(target))), b"%s", &t(self.loc(city)));
                f.inline(&src, vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::Vows { suitor, target, .. } => {
                let word = assets.text(if self.st.persons[target as usize].gender() == 0 { 0x9D4A8 } else { 0x9D4AE });
                let src = super::super::subst(&super::super::subst(&super::super::subst(&assets.text(0x9D427), b"%1N0", &t(&self.pref(suitor, 1, 0))), b"%4N0", &t(&self.pref(target, 4, 0))), b"%s", &word);
                f.inline(&src, (0..3).map(Action::Answer).collect());
            }
            Ask::WeddingFeast { spouse, city, prices, .. } => {
                let src = super::super::subst(&assets.text(0x9D605), b"%2N0", &t(&self.pref(spouse, 2, 0)));
                let src = super::super::subst(&src, b"%g", &t(&super::super::genitive(self.loc(city))));
                let src = super::super::subst_seq(&src, b"%d", &prices.map(|p| t(&dotted(p))));
                f.inline(&src, (0..5).map(|k| Action::Answer(if k == 4 { 4 } else { k })).collect());
            }
            Ask::BlackmailCanon { by, canon, .. } => {
                let src = super::super::subst(&super::super::subst(&assets.text(0xBA9AC), b"%1N0", &t(&self.pref(by, 1, 0))), b"%4N5", &t(&self.pref(canon, 4, 5)));
                f.inline(&src, vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::CanonVeto { canon, .. } => {
                let src = super::super::subst(&super::super::subst(&assets.text(0x9D215), b"%1N1", &t(&self.person_name(canon))), b"%1N4", &t(&self.rank(canon as usize)));
                f.inline(&src, vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::ContinueSiege { city, cost } => {
                // EXE 0x9F5B5: Ja! continues (0), Nein! (1)
                let src = super::super::subst(&super::super::subst(&assets.text(0x9F5B5), b"%o", &t(self.loc(city))), b"%d", &t(&dotted(cost)));
                f.inline(&src, vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::SiegeWon { city } => {
                // EXE 0x9F6C6: plunder (0), tribute (1), both (2)
                let src = super::super::subst(&assets.text(0x9F6C6), b"%o", &t(self.loc(city)));
                f.inline(&src, (0..3).map(Action::Answer).collect());
            }
            Ask::Vote { elector, ref candidates, for_, .. } => {
                // EXE 0xC18A0, or 0xC18C4 when the human votes for the appointer he blackmails (rules-12 §3.7 step 4);
                // the EXE strings end with `$N$H` (cursor home, for their own list); the list follows here
                let head = if for_ == 0xFF {
                    super::super::subst(&assets.text(0xC18A0), b"%1N3", &t(&self.pref(elector, 1, 3)))
                } else {
                    super::super::subst(&super::super::subst(&assets.text(0xC18C4), b"%1N3", &t(&self.pref(elector, 1, 3))), b"%4N3", &t(&self.pref(for_, 4, 3)))
                };
                f.raw(head.strip_suffix(b"$H").unwrap_or(&head)).raw(b"$Z$L");
                for (k, &c) in candidates.iter().enumerate() {
                    f.item(t(&format!("{}, {}", self.person_name(c), self.rank(c as usize))), Action::Answer(k as u32)).raw(b"$N");
                }
            }
            Ask::JuryBribe { person, county } => {
                // rules-15 §6.1: EXE 0xC121C in gold over the county castle picture, `%a%m Taler`: the bullet ends the
                // input with the amount, the 4-digit spinner sets it
                let src = super::super::subst(&super::super::subst(&assets.text(0xC121C), b"%1N1", &t(&self.pref(person, 1, 1))), b"%o", &t(self.loc(county)));
                let cut = src.windows(2).position(|w| w == b"%a").unwrap_or(src.len());
                f.raw(&src[..cut]);
                f.item_bullet_raw(b"", Action::Answer(self.amount));
                f.digits(self.amount, 4, Field::Amount).txt(" Taler").raw(b"$N");
            }
            Ask::TrialWitnesses { person } => {
                // EXE 0xAFD31: witnesses and court in one window; the sim asks twice, both answers
                // go out together (the following `TrialBribe` is then answered from the list)
                let src = assets.text(0xAFD31);
                let cut = src.windows(2).position(|w| w == b"%m").unwrap_or(src.len());
                let head = super::super::subst(&super::super::subst(&src[..cut], b"%1N0", &t(&self.pref(person, 1, 0))), b"$g", b"");
                f.raw(&head);
                f.digits(self.amount, 5, Field::Amount).txt(" Taler in Zeugen und").raw(b"$N$L");
                f.digits(self.bribe, 5, Field::Bribe).txt(" Taler in das hohe Gericht.").raw(b"$Z$C");
                f.item(t("Hier sind die Taler!"), Action::AnswerPair(self.amount, self.bribe));
            }
            // answered together with the witnesses; never shown on its own
            Ask::TrialBribe { .. } => {
                f.txt("");
            }
            Ask::FencingLesson { cost } => {
                // EXE 0xAEB44: En garde! (0) / Keine Gewalt! (1)
                let src = super::super::subst(&assets.text(0xAEB44), b"%d", &t(&dotted(cost)));
                f.inline(&src, vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::JudgeVote { judge } => {
                // EXE 0xA5F5A: Schuldig! (0) / Nicht schuldig. (1), a gold caption menu on the court room (rules-18 §9
                // step 5)
                let src = super::super::subst(&assets.text(0xA5F5A), b"%1N3", &t(&self.pref(judge, 1, 3)));
                f.inline(&src, vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::Sentence { defendant } => {
                // EXE 0xA600D `…Wählt!$Z%a%m$|` and the sentence names 0xA8201..0xA8263 (rules-18 §10 step 1): the bullet
                // ends, the cycling item steps, entry 3 (loss of title) skipped when the defendant has none
                let me = self.me().unwrap_or(0) as u8;
                let head = assets.text(0xA600D);
                let cut = head.windows(2).position(|w| w == b"%a").unwrap_or(head.len());
                f.raw(&super::super::subst(&head[..cut], b"%1N3", &t(&self.pref(me, 1, 3))));
                let names = [0xA8201u32, 0xA8209, 0xA8214, 0xA822B, 0xA823D, 0xA8252, 0xA8263];
                let skip3 = self.st.persons[defendant as usize].title() == 0;
                f.item_bullet_raw(b"", Action::Answer(self.amount)).item(assets.text(names[self.amount as usize % 7]), Action::Step(Field::Choice(7, skip3), 1)).raw(b"$|");
            }
            Ask::Plot { .. } => self.plot_question(assets, f, q),
            Ask::ContestEntry { person, fee, goods, paper } => {
                // newspaper contest entry (rules-13 §3.1): EXE 0x9A0C8, 0x9A2B4; a toggle line per discipline, then "Fertig"
                let paper = assets.name_table((0xB5D34, 6)).get(paper as usize % 6).cloned().unwrap_or_default();
                let head = super::super::subst(&super::super::subst(&assets.text(0x9A0C8), b"%s", &t(&paper)), b"%d", &t(&dotted(fee)));
                f.raw(&head).raw(&super::super::subst(&assets.text(0x9A2B4), b"%1N1", &t(&self.pref(person, 1, 1))));
                // the lines are 0x9A2EA "%a>%s %s<" (superlative, good; empty past the 10-entry table) and 0x9A2F6
                // "%aFertig": gem bullets, a chosen discipline's gem lit (multi-select, rules-13 §3.1; playtest report)
                let label = |src: Vec<u8>| src.windows(2).position(|w| w == b"%a").map_or(src.clone(), |i| src[i + 2..].to_vec()).strip_suffix(b"$|").map(<[u8]>::to_vec).unwrap_or_default();
                for (d, &g) in goods.iter().enumerate() {
                    let line = super::super::subst_seq(&assets.text(0x9A2EA), b"%s", &[t(&Self::superlative(assets, g)), t(self.good(g))]);
                    f.item_bullet_raw(&label(line), Action::Step(Field::Mask, 1 << d)).raw(b"$N");
                }
                f.item_bullet_raw(&label(assets.text(0x9A2F6)), Action::Answer(self.amount & 31));
            }
            Ask::AttendAuction { person } => {
                // EXE 0xBB0A8 "Euer Bargeld" with a cash line per human (0xBB0C0 / 0xBB0D8), then 0xBB100 Ja/Nein
                f.raw(&assets.text(0xBB0A8));
                for h in self.st.humans() {
                    let cash = self.st.persons[h].cash();
                    let line = assets.text(if cash < 0 { 0xBB0D8 } else { 0xBB0C0 });
                    f.raw(&super::super::subst(&super::super::subst(&line, b"%1N0", &t(&self.pref(h as u8, 1, 0))), b"%d", &t(&dotted(cash.abs()))));
                }
                let _ = person;
                f.raw(&assets.text(0xBB100));
                f.bind(assets.text(super::super::addr::JA), Action::Answer(0)).bind(assets.text(super::super::addr::NEIN), Action::Answer(1));
            }
            Ask::AuctionTick { price, high, .. } => {
                // one tick of the auction (rules-12 §3.5): the price line, then who presses his hotkey; 0 = nobody
                let line = match high {
                    Some(b) => super::super::subst(&super::super::subst(&assets.text(0xBADAC), b"%1N3", &t(&self.pref(b, 1, 3))), b"%d", &t(&dotted(price))),
                    None => super::super::subst(&assets.text_id(3370), b"%d", &t(&dotted(price))),
                };
                // idle ticks speak one of the auctioneer's calls (0228900..0228915, rules-14 §3), the closing hammer lines 916..918
                if high.is_none() {
                    f.raw(&super::super::speech(228900 + (price as u32 / 5) % 16));
                }
                // no items: the hall runs by itself and a human bids with his hotkey (rules-08 §1.4, `Game::auction_input`)
                f.raw(b"$C").raw(&line).raw(b"$Z");
                // ours (`prefs.skip_lot`): the lot is resolved without the human (`Game::auction_input`)
                if assets.prefs.borrow().skip_lot {
                    let p = assets.prefs.borrow();
                    f.raw(b"$C").item(t(p.tr("Tab: Posten überspringen", "Tab: skip this lot")), Action::SkipLot).raw(b"$N");
                }
            }
            Ask::Building { city, prices } => {
                // rules-38 §2.3: "%aEin%s für %d Taler.$|" per building, then "%aNichts!"; answer = the building.
                // rules-71 §7: printed under the city question, whose bullet and city name stay (inert)
                let mut acts = vec![Action::Inert];
                let mut src = super::super::subst(&assets.text_id(2525), b"%m", &t(self.loc(city)));
                for (k, p) in prices.iter().enumerate() {
                    src.extend(super::super::subst(&super::super::subst(&assets.text_id(2526), b"%s", &assets.text_id(2520 + k as u32)), b"%d", &t(&dotted(*p))));
                    acts.push(Action::Answer(k as u32));
                }
                src.extend(assets.text_id(2527));
                acts.push(Action::Answer(5));
                f.inline(&src, acts);
            }
            Ask::AuctionRefused { person, text, city } => {
                // a refused hotkey bid (rules-15 §1.4 step 5): message box (140, 160, 360, 160), closed by a click
                let src = super::super::subst(&super::super::subst(&assets.text(text), b"%1N0", &t(&self.pref(person, 1, 0))), b"%o", &t(self.loc(city)));
                f.raw(&src);
            }
            Ask::ResidenceSwap { branch, new_word } => {
                // EXE 0xBB14C: which of the two residences to sell; 0 sells the old one (keeps the won one)
                let me = self.me().unwrap_or(0) as u8;
                let b = branch as usize;
                let city = self.st.props[b].loc();
                let (old, oldv) = (self.st.props[b].residence(), self.st.residence_value_of(b));
                let newv = self.st.residence_value_word(city as usize, new_word);
                let s = super::super::subst(&super::super::subst(&assets.text(0xBB14C), b"%1N0", &t(&self.pref(me, 1, 0))), b"%o", &t(self.loc(city)));
                let s = super::super::subst_seq(&s, b"%3W", &[t(&self.wform(assets, 3, old)), t(&self.wform(assets, 3, new_word))]);
                let s = super::super::subst_seq(&s, b"%d", &[t(&oldv.to_string()), t(&newv.to_string())]);
                f.inline(&s, vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::BlackmailVerdict { by, judge } => {
                // EXE 0xBB334: the blackmailer may sway the vote; Schuldig! (0) / Nicht schuldig. (1)
                let src = super::super::subst(&super::super::subst(&assets.text(0xBB334), b"%1N0", &t(&self.pref(by, 1, 0))), b"%4N5", &t(&self.pref(judge, 4, 5)));
                f.inline(&super::super::subst(&src, b"$g", b""), vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::BuyCastle { prop, price } => {
                // EXE 0xC1D4C (rules-12 §3.5): a computer owner offers his castle; 0 buys, 1 declines
                let me = self.me().unwrap_or(0) as u8;
                let p = &self.st.props[prop as usize];
                let s = super::super::subst(&super::super::subst(&assets.text(0xC1D4C), b"%1N0", &t(&self.pref(me, 1, 0))), b"%1N1", &t(&self.pref(p.owner(), 1, 1)));
                f.inline(&super::super::subst(&super::super::subst(&s, b"%o", &t(self.loc(p.loc()))), b"%d", &t(&dotted(price))), vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::Apologise { target } => {
                let src = super::super::subst(&assets.text(0xBCC10), b"%4N1", &t(&self.pref(target, 4, 1)));
                f.inline(&src, vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::AcceptDuel { insulter, insulted, rolls: [taunt, voice, reason, place] } => {
                // the insult, spoken in the insulter's voice (rules-24 §1, rules-39 §2): a computer insulter's box 0x9B7D2
                // (occasion, reason), a human insulter's 0x9B99E (place)
                let tab = |a: u32, n: usize, k: u8| assets.text_table((a, n)).get(k as usize).cloned().unwrap_or_default();
                let said = super::super::voice([1 + voice as u32, self.st.persons[insulter as usize].gender() as u32 & 1, 2, 1], 11 + taunt as u32);
                let tn = tab(0xB5434, 12, taunt);
                let s = if self.st.persons[insulter as usize].human() {
                    let s = super::super::subst(&super::super::subst(&assets.text(0x9B99E), b"%4N0", &t(&self.pref(insulted, 4, 0))), b"%1N0", &t(&self.pref(insulted, 1, 0)));
                    super::super::subst_seq(&s, b"%s", &[tab(0xB5EF8, 6, place), tn])
                } else {
                    let s = super::super::subst(&assets.text(0x9B7D2), b"%1N5", &t(&self.pref(insulter, 1, 5)));
                    let s = super::super::subst(&super::super::subst(&s, b"%4N0", &t(&self.pref(insulted, 4, 0))), b"%1N0", &t(&self.pref(insulted, 1, 0)));
                    super::super::subst_seq(&s, b"%s", &[tab(0xB5EF8, 6, place), tab(0xB5F10, 8, reason), tn])
                };
                f.inline(&[said, s].concat(), vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::ConfirmCastleSale { buyer } => {
                // EXE 0xBF4C0 (rules-23 §4.2)
                let s = super::super::subst(&assets.text(0xBF4C0), b"%1N0", &t(&self.pref(buyer, 1, 0)));
                f.inline(&s, vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::AuctionCatalog { .. } => {
                f.txt("");
            }
            Ask::AuctionLine { step, kind, seller, winner, a, b, c, .. } => {
                // hall lines (rules-15 §1.4): the opening caption on top, the other lines in the text area at the bottom
                let text = match step {
                    0 => super::super::subst(&super::super::subst(&assets.text(0xBAE00), b"%l", &t(&a.to_string())), b"%o", &t(self.loc(b as u8 % 10))),
                    1 => match kind {
                        12 => super::super::subst(&super::super::subst(&assets.text_id(3100), b"%4u", &Game::u_form(assets, a, 19 + b as u32)), b"%3N5", &t(&self.pref(seller, 3, 5))),
                        14 => super::super::subst(&super::super::subst(&super::super::subst(&assets.text_id(3101), b"%5W", &t(&self.wform(assets, 5, a as u16))), b"%o", &t(self.loc(c as u8))), b"%3N5", &t(&self.pref(seller, 3, 5))),
                        _ => super::super::subst(&assets.text_id(3102), b"%s", &t(self.loc(c as u8))),
                    },
                    2 => t(&self.sold_line(assets, winner, kind, c as u8, a as u8, b as u8, a as u16)),
                    3 => assets.text(0xBADC4),
                    _ => [super::super::speech(228919), assets.text(if a == 1 { 0xBB1D0 } else { 0xBB228 })].concat(),
                };
                f.raw(b"$C").raw(&super::super::subst(&super::super::subst(&text, b"$g", b""), b"$15H", b""));
            }
            Ask::Plea => {
                // EXE 0x99E8D "was wollt Ihr sagen?" with one cycling item over the nine pleas of table 0xB5C9C
                // (rules-18 §4 step 5); a click on the upper half goes on, on the lower half back
                let me = self.me().unwrap_or(0) as u8;
                let head = assets.text(0x99E8D);
                let cut = head.windows(2).position(|w| w == b"%a").unwrap_or(head.len());
                f.raw(&super::super::subst(&super::super::subst(&head[..cut], b"$g", b""), b"%1N0", &t(&self.pref(me, 1, 0)))).raw(b"$Z$L");
                let plea = assets.text_table((0xB5C9C, 9)).get(self.amount as usize).cloned().unwrap_or_default();
                f.item(plea, Action::Step(Field::Choice(9, false), 1)).raw(b"$Z$C").item(t("Das sage ich!"), Action::Answer(self.amount));
            }
            Ask::LeaderLost { .. } => {
                f.raw(&assets.text(0xBB66C)).raw(b"$Z$C").item(t("Weiter"), Action::Answer(0));
            }
            Ask::ContinueAfterMission { .. } => {
                // EXE 0xBA858 "Wollt Ihr weiterspielen?": Ja continues (0), Nein ends the game (1)
                f.raw(&assets.text(0xBA858));
                f.bind(assets.text(super::super::addr::JA), Action::Answer(0)).bind(assets.text(super::super::addr::NEIN), Action::Answer(1));
            }
            Ask::OccupyCastle { code, attacker, loc, .. } => {
                // rules-59 §2: 0xBBE08 (castle) / 0xBBF4C (camp) with (A, P+1), on the page after the verdict
                let src = self.exe_fmt(assets, &assets.text(if code == 4 { 0xBBE08 } else { 0xBBF4C }), &[mad_sim::WArg::P(attacker), mad_sim::WArg::Loc(loc)]);
                let src = src.strip_prefix(b"$W$P").map(<[u8]>::to_vec).unwrap_or(src);
                f.inline(&src, vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::LoanOffer { lender, amount, rate, years } => {
                // EXE 0xC04F0: lender, lender's place, amount, rate, year due (live capture)
                let s = super::super::subst(&assets.text(0xC04F0), b"%1N3", &t(&self.pref(lender, 1, 3)));
                let s = super::super::subst(&s, b"%o", &t(self.loc(self.st.persons[lender as usize].loc())));
                let s = super::super::subst_seq(&s, b"%d", &[t(&dotted(amount.max(0) as u32)), t(&rate.to_string())]);
                let s = super::super::subst(&s, b"%l", &t(&(self.st.year as u32 + years as u32).to_string()));
                f.inline(&s, vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::PickDirector { ref candidates, ref fees } => {
                // rules-34 §3.1 (EXE 0xBEED8..): bullets per candidate, then the hire icon; a click on a
                // candidate hires at once (the original selects first, then hires with the icon)
                f.raw(&assets.text(0xBEED8));
                if candidates.is_empty() {
                    f.raw(&assets.text(0xBEEF8).iter().copied().skip_while(|&b| b != b'$').collect::<Vec<_>>());
                } else {
                    f.raw(&assets.text(0xBEF3C));
                    f.gems = true;
                    for (k, (&c, &fee)) in candidates.iter().zip(fees).enumerate() {
                        // `%a` = bullet at margin 12, text from margin 36 (rules-34 §3.1); item labels are raw, so no `%%`
                        let label: Vec<u8> = format!("{} für {fee}% des Einsatzes", self.pref(c, 1, 3)).chars().filter_map(super::super::cp437).collect();
                        f.bullet(&label, Action::Select(k as u32)).raw(b"$N$|");
                    }
                    let hire = (0..candidates.len() as u32).map(Action::Answer).collect();
                    f.raw(b"$Z$L").icon_item("Direktor einstellen", Action::WithSel(hire, false)).raw(b"$N");
                }
            }
            _ => unknown_question(f, q),
        }
    }

    /// The plot questions (`Ask::Plot`), by plot kind and step.
    fn plot_question(&self, assets: &Assets, f: &mut Form, q: &mad_sim::Ask) {
        use mad_sim::Ask;
        match *q {
            Ask::Plot { kind: 32 | 33 | 34 | 39 | 41 | 44 | 47 | 48, .. } => self.plot_question_business(assets, f, q),
            Ask::Plot { kind: 36 | 37 | 38 | 40 | 42 | 43 | 45 | 46 | 49, .. } => self.plot_question_society(assets, f, q),
            _ => unknown_question(f, q),
        }
    }

    /// Sub-plot questions of business: inventor, book, expedition, cartel, excavation, contracts, cart lease.
    fn plot_question_business(&self, assets: &Assets, f: &mut Form, q: &mad_sim::Ask) {
        use mad_sim::Ask;
        match *q {
            Ask::Plot { kind: 32, step, arg, .. } => {
                // inventor (rules-13 §2.1): EXE 0xA44DB, 0xA4767, 0xA49C7, 0xA5005; handler 0xA9EE0, 0xAA26D
                let text = |a: u32| assets.text(a);
                let (src, n) = match step {
                    0 => {
                        let tav = assets.name_table((0xB5AE4, 30)).get(arg as usize).cloned().unwrap_or_default();
                        (super::super::subst(&text(0xA44DB), b"%s", &t(&tav)), 3)
                    }
                    1 => (text(0xA4767), 2),
                    2 => {
                        let female = self.me().is_some_and(|h| self.st.persons[h].gender() == 1);
                        let price = self.st.cities[5].price(0) as i32 + 3;
                        (super::super::subst(&super::super::subst(&text(0xA49C7), b"%s", if female { b" Dame" } else { b"r Herr" }), b"%b", price.to_string().as_bytes()), 2)
                    }
                    3 => (text(0xA5005), 2),
                    10 => (text(0xA9EE0), 2),
                    _ => (super::super::subst(&text(0xAA26D), b"%d", &t(&dotted(arg))), 2),
                };
                f.inline(&src, (0..n).map(Action::Answer).collect());
            }
            Ask::Plot { kind: 41, step, arg, arg2 } => {
                // excavation (rules-13 §2.9): EXE 0xAC74F, 0x9E83F, 0x9E931 / 0x9E7BD, answers 0xAC7C6.
                // step 0: arg = cost, arg2 = branch; 10: arg = find, arg2 = branch; 11: arg = cost, arg2 = find (-1 none)
                let text = |a: u32| assets.text(a);
                // step 11 with a find: arg2 = find | answer << 4 | branch << 8, its reaction 0x9E8DF / 0x9E90E leads in
                let prop = if step == 11 { arg2 >> 8 } else { arg2 };
                let (word, city) = self.st.props.get(prop.max(0) as usize).map_or((0, 0), |p| (p.residence(), p.loc()));
                let src = match step {
                    0 => [super::super::subst(&super::super::subst(&super::super::subst(&text(0xAC74F), b"%2W", &t(&self.wform(assets, 2, word))), b"%d", &t(&dotted(arg))), b"%s", &t(self.loc(city))), text(0xAC7C6)].concat(),
                    10 => {
                        let find = assets.name_table((0xB62F0, 15)).get(arg as usize).cloned().unwrap_or_default();
                        let s = super::super::subst_seq(&text(0x9E83F), b"%s", &[t(&find), t(self.loc(city))]);
                        super::super::subst(&s, b"%4W", &t(&self.wform(assets, 4, word)))
                    }
                    _ => {
                        let lead = match arg2 {
                            ..0 => vec![],
                            _ if arg2 >> 4 & 1 == 0 => text(0x9E8DF),
                            _ => super::super::subst(&text(0x9E90E), b"%s", &t(self.loc(city))),
                        };
                        let head = if arg2 >= 0 { text(0x9E931) } else { text(0x9E7BD) };
                        [lead, super::super::subst(&head, b"%d", &t(&dotted(arg))), text(0xAC7C6)].concat()
                    }
                };
                f.inline(&src, vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::Plot { kind: 48, arg, arg2, .. } => {
                // cart lease offer (rules-13 §2.16): EXE 0xA8E7E; arg = yearly payment, arg2 = n | place << 8 | branch << 16
                let place = assets.name_table((0xB6EA0, 3)).get(((arg2 >> 8) & 255) as usize % 3).cloned().unwrap_or_default();
                let city = self.st.props.get((arg2 >> 16) as usize).map_or(String::new(), |p| self.loc(p.loc()).to_string());
                let me = self.me().unwrap_or(0) as u8;
                let src = super::super::subst_seq(&assets.text(0xA8E7E), b"%s", &[t(&place), t(&city)]);
                let src = super::super::subst(&super::super::subst(&super::super::subst(&src, b"%1N1", &t(&self.pref(me, 1, 1))), b"%l", &t(&(self.st.year as i32 + 5).to_string())), b"%w", &t(&(arg2 & 255).to_string()));
                f.inline(&super::super::subst(&src, b"%d", &t(&dotted(arg))), vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::Plot { kind: 44, arg, arg2, .. } => {
                // topple contract (rules-13 §2.12): EXE 0xA6B65; arg = reward, arg2 = target | figure << 8 | counter << 12
                let (x, figure, c) = ((arg2 & 255) as u8, ((arg2 >> 8) & 15) as usize, (arg2 >> 12) & 15);
                let me = self.me().unwrap_or(0) as u8;
                let fig = assets.name_table((0xB6C84, 3)).get(figure % 3).cloned().unwrap_or_default();
                let poss = assets.name_table((0xB6C90, 2)).get((self.st.persons[x as usize].gender() & 1) as usize).cloned().unwrap_or_default();
                let s = super::super::subst(&super::super::subst(&assets.text(0xA6B65), b"%1N0", &t(&self.pref(me, 1, 0))), b"%1N5", &t(&self.pref(x, 1, 5)));
                let s = super::super::subst_seq(&s, b"%s", &[t(&fig), t(&poss)]);
                let s = super::super::subst(&super::super::subst(&s, b"%l", &t(&(self.st.year as i32 + 3 + c).to_string())), b"%d", &t(&dotted(arg)));
                f.inline(&s, vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::Plot { kind: 47, arg, arg2, .. } => {
                // sales contract (rules-13 §2.15): EXE 0xA7495; arg = penalty, arg2 = c | city << 3 | good << 7 | name << 11 | adj << 18 | Q << 20
                let (c, city, g, name, adj, q) = (arg2 & 7, (arg2 >> 3) & 15, ((arg2 >> 7) & 15) as u8, (arg2 >> 11) & 127, (arg2 >> 18) & 3, (arg2 >> 20) & 1023);
                let price = if (g as usize) < 15 { self.st.cities[(city as usize).min(9)].price(g as usize) as i32 } else { 0 };
                let y = q * price / 2;
                let adjective = assets.name_table((0xB6D44, 4)).get(adj as usize).cloned().unwrap_or_default();
                let first = assets.name_table((0xB4FB8, 117)).get(name as usize).cloned().unwrap_or_default();
                let cname = t(self.loc(city as u8));
                let s = super::super::subst_seq(&assets.text(0xA7495), b"%s", &[t(&adjective), t(&first), cname.clone(), cname, t(self.good(g))]);
                let s = super::super::subst(&s, b"%w", &t(&c.to_string()));
                let s = super::super::subst_seq(&s, b"%d", &[t(&q.to_string()), t(&y.to_string()), t(&arg.to_string())]);
                f.inline(&s, vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::Plot { kind: 34, step: 10, arg, arg2 } => {
                // trade expedition (rules-13 §2.3): one window for carts and escort, both answers at once;
                // arg = free carts, arg2 = destination | W << 4 | M << 14
                let dest = assets.name_table((0xB6C44, 7)).get((arg2 & 15) as usize % 7).cloned().unwrap_or_default();
                let (w, m) = ((arg2 >> 4) & 1023, (arg2 >> 14) & 1023);
                let mut head = super::super::subst(&super::super::subst_seq(&assets.text(0xAA65D), b"%d", &[t(&w.to_string()), t(&m.to_string())]), b"%s", &t(&dest));
                let body = assets.text(0xAA710);
                let cut = body.windows(2).position(|w| w == b"%a").unwrap_or(body.len());
                head.extend(super::super::subst(&body[..cut], b"%d", &t(&dotted(arg))));
                f.raw(&head).raw(b"$Z$L");
                let (n, soldiers) = (self.amount.min(arg as u32), self.bribe);
                f.digits(n, 3, Field::Amount).txt(" Fuhrwerke mit ");
                f.digits(soldiers, 4, Field::Bribe).txt(&format!(" Söldnern als Eskorte. Eure Kosten: {} Taler.", 100 * n + 200 * soldiers)).raw(b"$Z$C");
                f.item(t("Losschicken"), Action::AnswerPair(n, soldiers));
            }
            Ask::Plot { kind: 34, .. } => {
                f.txt("");
            }
            Ask::Plot { kind: 39, step, arg, .. } => {
                // cartwright cartel (rules-13 §2.7): step 0 arg = city | figure << 4 | time << 6; step 1 arg = yearly price
                if step == 0 {
                    let city = t(self.loc((arg & 15) as u8 % 10));
                    let figure = assets.name_table((0xB4D58, 3)).get(((arg >> 4) & 3) as usize % 3).cloned().unwrap_or_default();
                    let time = assets.name_table((0xB4D4C, 3)).get(((arg >> 6) & 3) as usize % 3).cloned().unwrap_or_default();
                    let me = self.me().unwrap_or(0) as u8;
                    let s = super::super::subst_seq(&assets.text(0x88BB5), b"%s", &[city, t(&time), t(&figure)]);
                    f.inline(&super::super::subst(&s, b"%1N1", &t(&self.pref(me, 1, 1))), vec![Action::Answer(0), Action::Answer(1)]);
                } else {
                    // EXE 0x88E20: rent for 0..10 years (digit field) or shout "Betrüger!"
                    let head = assets.text(0x88E20);
                    let cut = head.windows(2).position(|w| w == b"%a").unwrap_or(head.len());
                    f.raw(&super::super::subst(&head[..cut], b"%d", &t(&dotted(arg)))).raw(b"$Z$L");
                    let y = self.amount.min(10);
                    f.item(t("Den Service"), Action::Answer(y)).raw(b" ");
                    f.digits(y, 2, Field::Amount).txt(if y == 1 { " Jahr" } else { " Jahre" }).txt(" mieten oder").raw(b"$N");
                    f.item(t("laut >Betrüger!< rufen"), Action::Answer(0));
                }
            }
            Ask::Plot { kind: 33, step, arg, arg2 } => {
                // book publishing (rules-13 §2.2)
                let nt = |addr: u32, n: usize, i: i32| assets.name_table((addr, n)).get(i as usize % n).cloned().unwrap_or_default();
                let me = self.me().unwrap_or(0);
                match step {
                    0 => {
                        // EXE 0x9CA0E: arg = name | profession << 7 | dress << 12 | season << 13
                        let (name, prof, dress, season) = (arg & 127, (arg >> 7) & 31, (arg >> 12) & 1, (arg >> 13) & 3);
                        let s = super::super::subst_seq(&assets.text(0x9CA0E), b"%s", &[t(&nt(0xB6028, 4, season)), t(&nt(0xB6038, 2, dress)), t(&nt(0xB4FB8, 117, name)), t(&nt(0xB596C, 32, prof))]);
                        f.inline(&s, vec![Action::Answer(0), Action::Answer(1)]);
                    }
                    1 => {
                        // EXE 0x9CBE7: arg = price, arg2 = book | grade << 6 | place << 10 | name << 11
                        let (book, grade, place, name) = (arg2 & 63, (arg2 >> 6) & 15, (arg2 >> 10) & 1, (arg2 >> 11) & 127);
                        let parts = [t(&self.st.name_str(self.st.persons[me].name() as usize)), t(&nt(0xB6048, 2, place)), t(&nt(0xB5530, 49, book)), t(&nt(0xB6050, 11, grade)), t(&nt(0xB4FB8, 117, name))];
                        let s = super::super::subst(&super::super::subst_seq(&assets.text(0x9CBE7), b"%s", &parts), b"%d", &t(&dotted(arg)));
                        f.inline(&s, vec![Action::Answer(0), Action::Answer(1)]);
                    }
                    10 => {
                        // EXE 0xA308B and the offer format 0xA3124; arg = three qualities (4 bits each), arg2 = book | grade << 6
                        let (book, grade) = (arg2 & 63, (arg2 >> 6) & 15);
                        let mut s = super::super::subst_seq(&assets.text(0xA308B), b"%s", &[t(&nt(0xB5530, 49, book)), t(&nt(0xB6050, 11, grade))]);
                        for k in 0..3 {
                            let q = (arg >> (4 * k)) & 15;
                            let line = super::super::subst_seq(&assets.text(0xA3124), b"%s", &[
                                t(&nt(0xB68BC, 2, q >> 3 & 1)), t(&nt(0xB68A4, 2, q >> 2 & 1)), t(&nt(0xB68AC, 2, q >> 1 & 1)), t(&nt(0xB68B4, 2, q & 1)),
                            ]);
                            let line = super::super::subst(&line, b"%d", &t(&dotted(q + 5)));
                            s = super::super::subst_seq_first_one(&s, &line);
                        }
                        f.inline(&s, (0..3).map(Action::Answer).collect());
                    }
                    _ => {
                        // EXE 0xA31DA: number of copies, 0..999
                        let head = assets.text(0xA31DA);
                        let cut = head.windows(2).position(|w| w == b"%a").unwrap_or(head.len());
                        f.raw(&head[..cut]).raw(b"$Z$L");
                        f.digits(self.amount.min(999), 3, Field::Amount).txt(" Stück ").raw(b"$N");
                        f.item(t("Drucken lassen"), Action::Answer(self.amount.min(999)));
                    }
                }
            }
            _ => unknown_question(f, q),
        }
    }

    /// Sub-plot questions of society: concert, wager, robbers, lecture, seminar, cards, wedding speech, revolt, regatta.
    fn plot_question_society(&self, assets: &Assets, f: &mut Form, q: &mad_sim::Ask) {
        use mad_sim::Ask;
        match *q {
            Ask::Plot { kind: 42, arg, arg2, .. } => {
                // church seminar offer (rules-13 §2.10): EXE 0x892D7; arg2 = title | city << 4 | season << 8
                let title = assets.name_table((0xB4E98, 4)).get((arg2 & 15) as usize % 4).cloned().unwrap_or_default();
                let season = assets.name_table((0xB715C, 4)).get((arg2 >> 8 & 3) as usize).cloned().unwrap_or_default();
                let city = self.loc(((arg2 >> 4) & 15) as u8 % 10).to_string();
                let src = super::super::subst(&super::super::subst_seq(&assets.text(0x892D7), b"%s", &[t(&title), t(&season), t(&city)]), b"%d", &t(&dotted(arg)));
                f.inline(&src, vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::Plot { kind: 49, step: 10, arg, arg2 } => {
                // regatta bribe (rules-13 §2.17): EXE 0xA575D with the official (arg) and his favour word 0xB6B28[arg2];
                // the amount (0..9999) is the answer
                let x = arg as u8;
                let word = assets.name_table((0xB6B28, 5)).get(arg2.clamp(0, 4) as usize).cloned().unwrap_or_default();
                let s = super::super::subst(&super::super::subst(&assets.text(0xA575D), b"%3N5", &t(&self.pref(x, 3, 5))), b"%1N0", &t(&self.pref(x, 1, 0)));
                let s = super::super::subst(&s, b"%s", &t(&word));
                let cut = s.windows(2).position(|w| w == b"%a").unwrap_or(s.len());
                f.raw(&s[..cut]);
                f.item(b"   ".to_vec(), Action::Answer(self.amount)).raw(b" ");
                f.digits(self.amount, 4, Field::Amount).txt(" Taler aufwenden!");
            }
            Ask::Plot { kind: 49, step, arg, .. } => {
                // regatta (rules-13 §2.17): EXE 0xA788B, 0xA79BE, 0xA7B39
                let src = match step {
                    0 => {
                        let tav = assets.name_table((0xB5AE4, 30)).get(arg as usize).cloned().unwrap_or_default();
                        super::super::subst(&assets.text(0xA788B), b"%s", &t(&tav))
                    }
                    1 => assets.text(0xA79BE),
                    _ => assets.text(0xA7B39),
                };
                f.inline(&src, vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::Plot { kind: 43, step, arg, arg2 } => {
                // card game 17+4 (rules-13 §2.11): arg2 = x | counter << 8
                let x = (arg2 & 255) as u8;
                let tav = assets.name_table((0xB5AE4, 30)).get(arg as usize).cloned().unwrap_or_default();
                match step {
                    10 => {
                        // EXE 0xA278A (first game) / 0xAF8D4 (rematch); the stake is the answer, 0 declines
                        let first = (arg2 >> 8) & 255 == 1;
                        let head = assets.text(if first { 0xA278A } else { 0xAF8D4 });
                        let cut = head.windows(2).position(|w| w == b"%a").unwrap_or(head.len());
                        let head = super::super::subst(&super::super::subst(&head[..cut], b"%s", &t(&tav)), b"%3N5", &t(&self.pref(x, 3, 5)));
                        f.raw(&head).raw(b"$Z$L");
                        f.item(t("Ja sagen und"), Action::Answer(self.amount)).raw(b" ");
                        f.digits(self.amount, 4, Field::Amount).txt(" Taler setzen").raw(b"$N");
                        f.item(t("oder lieber ablehnen?"), Action::Answer(0));
                    }
                    11 => {
                        let src = super::super::subst(&assets.text(0xA28F1), b"%d", &t(&dotted(arg)));
                        f.inline(&src, vec![Action::Answer(0), Action::Answer(1)]);
                    }
                    _ => {
                        let src = if arg == 1 { super::super::subst(&assets.text(0xA29F3), b"%3N1", &t(&self.pref(x, 3, 1))) } else { super::super::subst(&assets.text(0xA2A49), b"%1N1", &t(&self.pref(x, 1, 1))) };
                        f.inline(&src, vec![Action::Answer(0), Action::Answer(1)]);
                    }
                }
            }
            Ask::Plot { kind: 45, step, arg, arg2 } => {
                // wedding speech (rules-13 §2.13). Step 0: arg = x | county << 8. Step 10: arg = 3 fees (9 bits each),
                // arg2 = x | (rank | grade << 2) of the three monks (5 bits each) from bit 8
                let x = (if step == 0 { arg } else { arg2 } & 255) as u8;
                if step == 0 {
                    let me = self.me().unwrap_or(0) as u8;
                    let gword: &[u8] = if self.st.persons[me as usize].gender() == 1 { b" " } else { b"r " };
                    let euer = assets.text(if self.st.persons[x as usize].gender() == 0 { 0xB4270 } else { 0xB4274 });
                    let county = t(self.loc(((arg >> 8) & 255) as u8));
                    let s = super::super::subst(&super::super::subst(&assets.text(0xAADEC), b"%3N1", &t(&self.pref(x, 3, 1))), b"%1N0", &t(&self.pref(x, 1, 0)));
                    let name = t(&self.first_name(me as usize));
                    let s = super::super::subst_seq(&s, b"%s", &[county, gword.to_vec(), name, euer]);
                    f.inline(&super::super::subst(&s, b"%l", &t(&(self.st.year as i32 + 2).to_string())), vec![Action::Answer(0), Action::Answer(1)]);
                } else {
                    let grades = assets.name_table((0xB6AFC, 5));
                    let ranks = assets.name_table((0xB6B10, 3));
                    let mut s = super::super::subst(&assets.text(0xA544B), b"%4N1", &t(&self.pref(x, 4, 1)));
                    for k in 0..3 {
                        let look = (arg2 >> (8 + 5 * k)) & 31;
                        let (rank, grade) = ((look & 3) as usize, ((look >> 2) & 7) as usize);
                        let fee = (arg >> (9 * k)) & 511;
                        let piece = [t(grades.get(grade).map_or("", String::as_str)), t(ranks.get(rank).map_or("", String::as_str))];
                        s = super::super::subst_seq_first(&s, &piece, &fee.to_string());
                    }
                    f.inline(&s, (0..3).map(Action::Answer).collect());
                }
            }
            Ask::Plot { kind: 46, step, arg, arg2 } => {
                // peasant revolt (rules-13 §2.14): step 0 arg = x | county << 8; step 10 arg = mercenaries, arg2 = x | county << 8
                let packed = if step == 0 { arg } else { arg2 };
                let (x, county) = ((packed & 255) as u8, ((packed >> 8) & 3) as u8);
                if step == 0 {
                    let src = super::super::subst(&super::super::subst(&assets.text(0xAE05D), b"%3N5", &t(&self.pref(x, 3, 5))), b"%s", &t(self.loc(10 + county)));
                    f.inline(&src, vec![Action::Answer(0), Action::Answer(1)]);
                } else {
                    // EXE 0xAB114: "Wie viele wollt Ihr stellen?" with a 3-digit field (0 .. S)
                    let head = assets.text(0xAB114);
                    let cut = head.windows(2).position(|w| w == b"%a").unwrap_or(head.len());
                    f.raw(&super::super::subst(&head[..cut], b"%d", &t(&dotted(arg)))).raw(b"$Z$L");
                    f.digits(self.amount.min(arg as u32), 3, Field::Amount).txt(" Söldner!").raw(b"$N");
                    f.item(t("Entsenden"), Action::Answer(self.amount.min(arg as u32)));
                }
            }
            Ask::Plot { kind: 40, step, arg, arg2 } => {
                // scholar's lecture (rules-13 §2.8). Step 0 arg = profession | title << 4 | surname << 5 | city << 9 | reputation << 13 | name << 16
                let text = |a: u32| assets.text(a);
                match step {
                    0 => {
                        let nt = |addr: u32, n: usize, i: i32| t(assets.name_table((addr, n)).get(i as usize % n).map_or("", String::as_str));
                        let (prof, title, sur, city, rep, name) = (arg & 15, (arg >> 4) & 1, (arg >> 5) & 15, (arg >> 9) & 15, (arg >> 13) & 7, (arg >> 16) & 127);
                        let parts = [nt(0xB59F0, 7, rep), nt(0xB5A0C, 9, prof), nt(0xB5A30, 2, title), nt(0xB4FB8, 117, name), nt(0xB5A38, 10, sur), t(self.loc(city as u8 % 10))];
                        // the text starts "der %s %s %s %s %s in %s": reputation, profession, title, first name, surname, city
                        f.inline(&super::super::subst_seq(&text(0x97204), b"%s", &parts), vec![Action::Answer(0), Action::Answer(1)]);
                    }
                    10 => {
                        // led in by 0xA63D8 (city, title, surname, profession, hours, title) or, on a repeat, 0xA66AD
                        // (hours); arg = hours, arg2 = profession | title << 4 | surname << 5 | city << 9 | repeat << 13
                        let nt = |addr: u32, n: usize, i: i32| t(assets.name_table((addr, n)).get(i as usize % n).map_or("", String::as_str));
                        let lead = if arg2 >> 13 & 1 == 1 {
                            text(0xA66AD)
                        } else {
                            let title = nt(0xB5A30, 2, (arg2 >> 4) & 1);
                            super::super::subst_seq(&text(0xA63D8), b"%s", &[t(self.loc(((arg2 >> 9) & 15) as u8 % 10)), title.clone(), nt(0xB5A38, 10, (arg2 >> 5) & 15), nt(0xB5A0C, 9, arg2 & 15), title])
                        };
                        let src = [super::super::subst(&lead, b"%d", &t(&dotted(arg))), text(0xA6631)].concat();
                        f.inline(&src, (0..3).map(Action::Answer).collect());
                    }
                    11 => {
                        let g = t(self.good(arg as u8));
                        f.inline(&super::super::subst(&text(0xA6786), b"%s", &g), vec![Action::Answer(0), Action::Answer(1)]);
                    }
                    _ => {
                        // EXE 0xA6903: accept the offer A, or counter with the value of a 4-digit field
                        let head = text(0xA6903);
                        let cut = head.windows(2).position(|w| w == b"%a").unwrap_or(head.len());
                        f.raw(&super::super::subst(&super::super::subst(&head[..cut], b"%s", &t(self.good(arg2 as u8))), b"%d", &t(&dotted(arg)))).raw(b"$Z$L");
                        f.item(t(">Abgemacht!<"), Action::Answer(0)).raw(b"$N");
                        f.item(t(">Hm, wie wäre es mit"), Action::AnswerPair(1, self.amount)).raw(b" ");
                        f.digits(self.amount, 4, Field::Amount).txt(" Talern?<");
                    }
                }
            }
            Ask::Plot { kind: 37, arg, arg2, .. } => {
                // wager (rules-13 §2.5): intro 0x947A8 and the claim 0x9499C in one window.
                // arg2 = tavern | drink << 5 | hair << 8 | shoes << 11 | greeting << 14 | kind << 16 | byte5 << 18 | byte6 << 22
                let nt = |addr: u32, n: usize, i: i32| assets.name_table((addr, n)).get(i as usize % n).cloned().unwrap_or_default();
                let (tav, drink, hair, shoes, greet, kind) = (arg2 & 31, (arg2 >> 5) & 7, (arg2 >> 8) & 7, (arg2 >> 11) & 7, (arg2 >> 14) & 3, (arg2 >> 16) & 3);
                let (b5, b6) = ((arg2 >> 18) & 15, (arg2 >> 22) & 31);
                let intro = super::super::subst_seq(&assets.text(0x947A8), b"%s", &[t(&nt(0xB5AE4, 30, tav)), t(&nt(0xB55F8, 5, drink)), t(&nt(0xB560C, 7, hair)), t(&nt(0xB5628, 8, shoes))]);
                // the claim sub-format consumes (good, city, discipline): `%s` prints the next one, `%v` swallows it
                let args = [self.good(b6 as u8).to_string(), self.loc(b5 as u8 % 10).to_string(), nt(0xB5668, 8, b6)];
                let (mut claim, mut k) = (String::new(), 0);
                let fmt = nt(0xB565C, 3, kind);
                let mut it = fmt.chars().peekable();
                while let Some(c) = it.next() {
                    if c == '%' && matches!(it.peek(), Some('s' | 'v')) {
                        if it.next() == Some('s') {
                            claim.push_str(&args[k.min(2)]);
                        }
                        k += 1;
                    } else {
                        claim.push(c);
                    }
                }
                let line = super::super::subst_seq(&assets.text(0x9499C), b"%s", &[t(&nt(0xB564C, 4, greet)), t(&claim)]);
                let line = super::super::subst(&line, b"%d", &t(&dotted(arg)));
                f.inline(&[intro, line].concat(), vec![Action::Answer(0), Action::Answer(1)]);
            }
            Ask::Plot { kind: 38, step, arg, arg2 } => {
                // robbers' raid on a count's silver (rules-13 §2.6)
                let me = self.me().unwrap_or(0) as u8;
                let text = |a: u32| assets.text(a);
                match step {
                    0 => {
                        // EXE 0xA0DDB: arg = x | look << 8, arg2 = camp property
                        let x = (arg & 255) as u8;
                        let look = assets.name_table((0xB6658, 3)).get(((arg >> 8) & 3) as usize % 3).cloned().unwrap_or_default();
                        let gword: &[u8] = if self.st.persons[me as usize].gender() == 1 { b" " } else { b"r " };
                        let camp = self.st.props.get(arg2.max(0) as usize).map_or(String::new(), |p| self.loc(p.loc()).to_string());
                        let s = super::super::subst(&super::super::subst(&text(0xA0DDB), b"%1N1", &t(&self.pref(x, 1, 1))), b"%1N0", &t(&self.pref(me, 1, 0)));
                        let s = super::super::subst_seq(&s, b"%s", &[t(&look), gword.to_vec(), t(&camp)]);
                        f.inline(&s, vec![Action::Answer(0), Action::Answer(1)]);
                    }
                    1 => {
                        // EXE 0xA1106: bribe amount (digit row) or throw him out; both answers at once
                        let head = text(0xA1106);
                        let cut = head.windows(2).position(|w| w == b"%a").unwrap_or(head.len());
                        f.raw(&head[..cut]).raw(b"$Z$L");
                        f.item(t("den Mann mit"), Action::AnswerPair(self.amount, 0)).raw(b" ");
                        f.digits(self.amount, 5, Field::Amount).txt(" Talern bestechen oder").raw(b"$N");
                        f.item(t("ihn an die frische Luft setzen?"), Action::AnswerPair(0, 1));
                    }
                    11 => {
                        // EXE 0x885C6: the city guard at the door; submit or flee
                        let s = super::super::subst(&text(0x885C6), b"%1N0", &t(&self.pref(me, 1, 0)));
                        f.inline(&s, vec![Action::Answer(0), Action::Answer(1)]);
                    }
                    10 => {
                        // EXE 0x889DF: how many robbers, 0..min(T, 99); arg2 = the count's first-name index
                        let first = assets.name_table((0xB4FB8, 117)).get(arg2 as usize % 117).cloned().unwrap_or_default();
                        let head = text(0x889DF);
                        let cut = head.windows(2).position(|w| w == b"%a").unwrap_or(head.len());
                        f.raw(&super::super::subst(&head[..cut], b"%s", &t(&first))).raw(b"$Z$L");
                        f.item(t("Mit"), Action::Answer(self.amount.min(arg as u32))).raw(b" ");
                        f.digits(self.amount.min(arg as u32), 2, Field::Amount).txt(" Räubern!");
                    }
                    _ => {
                        f.txt("");
                    }
                }
            }
            Ask::Plot { kind: 36, step, arg, arg2 } => {
                // concert (rules-13 §2.4)
                let nt = |addr: u32, n: usize, i: i32| assets.name_table((addr, n)).get(i.max(0) as usize % n).cloned().unwrap_or_default();
                let me = self.me().unwrap_or(0) as u8;
                let female = self.st.persons[me as usize].gender() == 1;
                if step == 0 {
                    // EXE 0x9FBE9: arg = host | R << 8 | (quality + 16) << 16 | place << 22
                    let (x, r, q, place) = ((arg & 255) as u8, (arg >> 8) & 255, ((arg >> 16) & 63) - 16, (arg >> 22) & 15);
                    let gword: &[u8] = if female { b" " } else { b"r " };
                    let job = t(&nt(0xB6498, 2, female as i32));
                    let s = super::super::subst(&super::super::subst(&super::super::subst(&assets.text(0x9FBE9), b"%3N5", &t(&self.pref(x, 3, 5))), b"%1N1", &t(&self.pref(me, 1, 1))), b"%1N2", &t(&self.pref(x, 1, 2)));
                    let s = super::super::subst_seq(&s, b"%s", &[gword.to_vec(), job, t(self.loc(place as u8 % 10)), t(&nt(0xB646C, 11, q.clamp(0, 10)))]);
                    let s = super::super::subst(&super::super::subst(&s, b"%l", &t(&(self.st.year as i32 + 2).to_string())), b"%d", &t(&dotted(r)));
                    f.inline(&s, vec![Action::Answer(0), Action::Answer(1)]);
                } else {
                    // EXE 0xAF6CF: arg = n0 | n1 << 7 | n2 << 14 | host << 21, arg2 = (s_i + 8) 5 bits each | tavern groups from bit 15
                    let x = ((arg >> 21) & 255) as u8;
                    let tav = [nt(0xB5AE4, 30, (arg2 >> 15) & 15), nt(0xB5AE4, 30, 10 + ((arg2 >> 19) & 15)), nt(0xB5AE4, 30, 20 + ((arg2 >> 23) & 15))];
                    let mut s = super::super::subst(&assets.text(0xAF6CF), b"%3N1", &t(&self.pref(x, 3, 1)));
                    s = super::super::subst_seq(&s, b"%s", &[t(&tav[0]), t(&tav[1]), t(&tav[2])]);
                    for k in 0..3 {
                        let n = (arg >> (7 * k)) & 127;
                        let sk = ((arg2 >> (5 * k)) & 31) - 8;
                        let price = (30 - sk) * n;
                        s = super::super::subst_offer(&s, n, &t(&nt(0xB646C, 11, sk.clamp(0, 10))), price);
                    }
                    f.inline(&s, (0..3).map(Action::Answer).collect());
                }
            }
            _ => unknown_question(f, q),
        }
    }
}

/// A question without a dialog of its own: its debug text and "Weiter".
fn unknown_question(f: &mut Form, q: &mad_sim::Ask) {
    f.txt(&format!("{q:?}")).raw(b"$Z$C").item(t("Weiter"), Action::Answer(0));
}
