//! The scenes and windows the report events open (court, life events and the rest).

use super::*;

impl Game {
    /// The scene popups of report event `ev[i]` (`n0`: popups before the report, `start`: the turn start's index;
    /// a certificate shown after the Erträge window goes to `cert`).
    pub(super) fn event_scene(&mut self, assets: &Assets, ev: &[SimEvent], i: usize, n0: usize, start: Option<usize>, cert: &mut Option<Popup>) {
        let e = &ev[i];
        match e {
            SimEvent::Jury { .. } | SimEvent::Bankrupt { .. } | SimEvent::Trial { .. } | SimEvent::TrialCosts { .. } => self.court_scene(assets, e, ev),
            // sabotage film (rules-15 §5.1), once per year end with 10 %
            SimEvent::Sabotage { saboteur, target, film: true, .. } if [saboteur, target].iter().any(|&&p| self.st.persons[p as usize].human()) => {
                self.sounds.push(0x0D);
                self.popups.extend(Self::film_song(assets, "SABOTAGE.FLC", 0x0D, 10));
            }
            // city disaster films (rules-15 §5.3): fire and avalanche
            // city disaster (rules-19 §1): the picture of the kind, the city and the sentence, the film for fire and
            // avalanche, then the damage captions (human branches and the insurance refund follow as further events)
            SimEvent::Disaster { city, kind, variant, lost, adj } => {
                let d = *kind as usize;
                self.disaster = d;
                let (pic, y) = ([0x86, 0xC9, 0xCA, 0x86][d], [216, 12, 12, 216][d]);
                let x = 2 * d + *variant as usize;
                let sentence = assets.text_table((0xB5E10, 8)).get(x).cloned().unwrap_or_default();
                let named = subst(&assets.text(0xBA898), b"%o", &t(self.loc(*city)));
                self.popups.push_back(Popup::Scene {
                    pic,
                    boxes: vec![
                        ([10, y, 620, 160], [speech(220_900 + u32::from(*city)), named].concat()),
                        ([10, y, 620, 160], [speech(220_910 + x as u32), b"$C".to_vec(), sentence].concat()),
                    ],
                });
                if d == 0 || d == 3 {
                    let mut film = Self::film(assets, if d == 0 { "FEUER.FLC" } else { "LAWINE.FLC" }, 12);
                    if let Some(Popup::Film(f)) = &mut film {
                        f.cue = Some(0x45); // rules-19 §1 step 5: sample 0x45 runs with the film
                    }
                    self.popups.extend(film);
                }
                let word = assets.text_table((0xB5E48, 4)).get(*adj as usize).cloned().unwrap_or_default();
                let market = assets.text_table((0xB5E58, 2)).get((d != 2) as usize).cloned().unwrap_or_default();
                let tail = subst_seq(&assets.text(0x9B0D7), b"%s", &[word, market]);
                let head = assets.text_table((0xB5E30, 4)).get(d).cloned().unwrap_or_default();
                let text = subst_seq(&subst(&head, b"%d", &t(&dotted(lost))), b"%s", &[tail]);
                self.popups.push_back(Popup::Scene { pic, boxes: vec![([10, y, 620, 280], text)] });
            }
            SimEvent::DisasterBranches { person, goods } => {
                let d = self.disaster;
                let (pic, y) = ([0x86, 0xC9, 0xCA, 0x86][d], [216, 12, 12, 216][d]);
                let extra: &[u8] = if *goods { b" und einige Waren " } else { b" " };
                let text = subst_seq(&subst(&assets.text(0x9B151), b"%2N0", &t(&self.pref(*person, 2, 0))), b"%s", &[extra.to_vec()]);
                self.popups.push_back(Popup::Scene { pic, boxes: vec![([10, y, 620, 280], text)] });
            }
            SimEvent::DisasterInsured { person, loss } => {
                let d = self.disaster;
                let (pic, y) = ([0x86, 0xC9, 0xCA, 0x86][d], [216, 12, 12, 216][d]);
                let text = subst(&subst(&assets.text(0xA9DBC), b"%2N1", &t(&self.pref(*person, 2, 1))), b"%d", &t(&dotted(loss)));
                self.popups.push_back(Popup::Scene { pic, boxes: vec![([10, y, 620, 280], text)] });
            }
            SimEvent::Succession { .. } | SimEvent::Duel { .. } | SimEvent::Died { .. } | SimEvent::Feast { .. } | SimEvent::Title { .. } | SimEvent::Certificate { .. } | SimEvent::ChildBorn { .. } | SimEvent::Vetoed { .. } => self.family_scene(assets, ev, i, n0, start, cert),
            // the conquest plays the film (rules-21 §2.3), before the conquest text, 10/100 s per frame (rules-56 §10);
            // a human besieger's plays before his plunder question (`Ask::SiegeWon`)
            SimEvent::SiegeWon { besieger, .. } if !self.st.persons[*besieger as usize].human() => self.popups.extend(Self::film_song(assets, "BELAGER.FLC", 8, 10)),
            // the Informant film: one of two, by the same config byte as the intro (rules-21 §4.2)
            SimEvent::SpyNotified { film: true, .. } => {
                let name = if assets.config.borrow().as_ref().is_some_and(|c| c.raw[0x273] != 0) { "INFORMNB.FLC" } else { "INFORMNT.FLC" };
                self.popups.extend(Self::film_song(assets, name, 0x0D, 10));
            }
            // a successful relief plays the film twice (rules-15 §5.2)
            SimEvent::Relief { ok: true, song, besieger, .. } => {
                let cs = if self.st.persons[*besieger as usize].human() { 12 } else { 10 };
                self.popups.extend(Self::film_song(assets, "ENTLAGER.FLC", *song, cs));
                self.popups.extend(Self::film_song(assets, "ENTLAGER.FLC", *song, cs));
            }
            // everybody is out (rules-16 §2): the dungeon corridor and the closing words in a caption menu with no item
            // (arrow, only a right click closes it), then the bare picture waits for a click with the wheel (live 2026-12-15)
            SimEvent::AllPlayersOut => {
                let words = [super::super::MENU_CAPTION, &speech(229_948), b"$C", &assets.text(0xBD5B0)].concat();
                self.popups.push_back(Popup::Scene { pic: 0xBA, boxes: vec![([10, 360, 620, 120], words), ([10, 360, 620, 120], vec![])] });
            }
            // a new branch (rules-16: speech 0227900 + city, message box (140, 160, 360, 160))
            SimEvent::BranchBought { prop, .. } if self.st.persons[self.st.props[*prop as usize].owner() as usize].human() => {
                let loc = self.st.props[*prop as usize].loc();
                let text = subst(&assets.text(0xBE548), b"%s", &t(self.loc(loc)));
                self.popups.push_back(Form::new(&[speech(227_900 + u32::from(loc)), text].concat()).popup(assets, 140, 360, None));
            }
            // the herald (rules-12 §3.6): centred heading and the call, at the top of the year-end window
            SimEvent::ManoeuvrePic { pic } => self.mv_pic = *pic,
            SimEvent::PrivCost { cost, .. } => self.priv_cost = *cost,
            SimEvent::Song { song, mode } => self.room_song = Some((*song, *mode)),
            SimEvent::IndulgenceCity { city } => self.ablass_city = *city,
            SimEvent::ApplyRivals(t) => self.apply_rivals = t.clone(),
            SimEvent::Notice { text } => self.popups.push_back(Form::new(&assets.text(*text)).popup(assets, 100, 440, None)),
            SimEvent::Scores { tax, tithe } => self.scores_tt = (*tax, *tithe),
            SimEvent::Herald { song } => {
                self.herald_song = Some(*song);
                self.popups.push_back(Popup::Chronicle(assets.text(0xC19D0)));
            }
            _ => {}
        }
    }

    /// The court scenes: the jury, the debtors' tower, the trial and its costs.
    pub(super) fn court_scene(&mut self, assets: &Assets, e: &SimEvent, ev: &[SimEvent]) {
        match e {
            // jury verdict (rules-15 §6.1): the tower or the night landscape with a caption
            SimEvent::Jury { person, guilty, tower, last_branch, song } => {
                self.jury_song = *song;
                // the jury votes on the county castle picture, a seal for every guilty vote (rules-15 §6.1)
                let county = State::jury_county(self.st.persons[*person as usize].loc()) as u16;
                // rules-71 §1: word table 0x87310 = [0x30, 0xA7, 0xB3]: a juror who has not voted shows the framed
                // Justice figure (ICONB3), a guilty vote the barred cell (ICON30), both 32 px at (62 + 44 i, 420);
                // a not-guilty vote restores the backdrop (nothing drawn); first all twelve, then the result
                // rules-15 §6.1 step 3: `$15H$C$g…` printed into the full-screen window (y 372), no box
                let caption = assets.text(0xC12F4);
                let wheels: Vec<(u16, i32, i32)> = (0..12).map(|i| (0xB3, 62 + 44 * i, 420)).collect();
                let result: Vec<(u16, i32, i32)> = (0..*guilty as i32).map(|i| (0x30, 62 + 44 * i, 420)).collect();
                self.popups.push_back(Popup::Court { pic: 0x193 + county, figures: wheels, boxes: vec![(FULL, caption.clone())], anim: None });
                self.popups.push_back(Popup::Court { pic: 0x193 + county, figures: result, boxes: vec![(FULL, caption)], anim: None });
                let who = t(&self.pref(*person, 1, 1));
                // step 6: the acquittal is a caption box; step 7: the tower text `$1H$g$4>$4<$C…` goes on line 1 of
                // the full-screen window
                let (pic, rect, addr) = if !*tower { (0xB8, [10, 220, 620, 100], 0xC1470) } else if *last_branch { (0xB9, FULL, 0xC13A8) } else { (0xB9, FULL, 0xC1320) };
                let said = match addr { 0xC1470 => 229_950, 0xC13A8 => 229_949, _ => 0 };
                let src = [if said > 0 { speech(said) } else { vec![] }, b"$C".to_vec(), subst(&assets.text(addr), b"%1N1", &who)].concat();
                self.popups.push_back(Popup::Scene { pic, boxes: vec![(rect, src)] });
            }
            // bankruptcy (rules-15 §6.2): the dungeon corridor and four captions
            SimEvent::Bankrupt { name, .. } => {
                let n = t(name);
                let boxes = vec![
                    ([40, 376, 560, 104], [speech(229951), subst(&assets.text(0xC1544), b"%1N0", &n)].concat()),
                    ([40, 380, 560, 80], [speech(229952), assets.text(0xC15A4)].concat()),
                    ([40, 380, 560, 100], [speech(229953), assets.text(0xC1620)].concat()),
                    ([40, 380, 560, 100], [speech(229954), subst(&assets.text(0xC167C), b"%1N1", &n)].concat()),
                ];
                self.popups.push_back(Popup::Scene { pic: 0xBA, boxes });
                let at = self.popups.back().map_or(0, Self::owner_key);
                self.gone.iter_mut().filter(|g| g.3 == 0).for_each(|g| g.3 = at);
            }
            // trial (rules-15 §6.3): the charge on the hall stairs, then the court room with its figures and the votes
            SimEvent::Trial { plaintiff, defendant, judges, kind, loc, votes } => {
                let human = |p: &u8| self.st.persons[*p as usize].human();
                if human(plaintiff) || human(defendant) || judges.iter().any(human) {
                    let cap = |addr: u32| [b"$C".to_vec(), assets.text(addr)].concat();
                    let word = assets.text(if *kind == 1 { 0xA837C } else { 0xA8372 });
                    let charge = subst_seq(&subst(&subst(&cap(0xA8332), b"%1N5", &t(&self.pref(*defendant, 1, 5))), b"%3N5", &t(&self.pref(*plaintiff, 3, 5))), b"%s", &[t(self.loc(*loc)), word]);
                    let bench = subst_seq(&cap(0xA83A3), b"%1N3", &judges.map(|j| t(&self.pref(j, 1, 3))));
                    self.popups.push_back(Popup::Scene { pic: 0xC1, boxes: vec![([20, 20, 600, 120], charge), ([20, 20, 600, 160], bench)] });
                    let male = |p: u8| self.st.persons[p as usize].gender() == 0;
                    let figures = vec![
                        (if male(judges[0]) { 0xE9 } else { 0xEA }, 126, 162),
                        (0xED, 60, 162),
                        (0xEE, 189, 162),
                        (if male(*defendant) { 0xE5 } else { 0xE6 }, 387, 223),
                        (if male(*plaintiff) { 0xE7 } else { 0xE8 }, 235, 306),
                    ];
                    let mut boxes = vec![];
                    let money = ev.iter().find_map(|e| if let SimEvent::TrialMoney { invested, bribes } = e { Some((invested, bribes)) } else { None });
                    if let Some((invested, _)) = money {
                        // investments of the computer sides (rules-18 §3); humans answered the dialog
                        for &p in invested {
                            boxes.push(([20, 20, 600, 120], subst(&[b"$C".to_vec(), assets.text(0xAFCFF)].concat(), b"%1N1", &t(&self.pref(p, 1, 1)))));
                        }
                    }
                    if let Some(SimEvent::TrialCharge { evidence, groups, plea }) = ev.iter().find(|e| matches!(e, SimEvent::TrialCharge { .. })) {
                        // reading of the charge (rules-18 §4)
                        let (dg, pg) = (self.st.persons[*defendant as usize].gender() as u32, self.st.persons[*plaintiff as usize].gender() as u32);
                        let pv = if human(plaintiff) { 1 } else { 2 };
                        let b = [20, 20, 600, 120];
                        let tab = |a: u32, n: usize| assets.text_table((a, n));
                        boxes.push((b, [speech(222_900), assets.text(0x99C64)].concat()));
                        let reader = if human(plaintiff) { (901, subst(&assets.text(0x99C82), b"%v", b"")) } else { (902, subst(&assets.text(0x99CB9), b"%1N3", &t(&self.pref(*plaintiff, 1, 3)))) };
                        boxes.push((b, [speech(222_000 + reader.0), reader.1].concat()));
                        for &(g, tx, c) in groups {
                            let bits: Vec<u32> = (0..10).filter(|b| evidence >> (10 * g as u32 + b) & 1 != 0).collect();
                            let more = usize::from(bits.len() > 1);
                            let conn = if g == groups[0].0 { 0 } else { 1 + c as usize };
                            let kind = tab(0xB5C84, 3).get(g as usize).cloned().unwrap_or_default();
                            let law = subst(&tab(0xB5C7C, 2).get(more).cloned().unwrap_or_default(), b"%s", &kind);
                            let word = tab(0xB5C64, 6).get(conn).cloned().unwrap_or_default();
                            let head = subst(&tab(0xB5C58, 3).get(tx as usize).cloned().unwrap_or_default(), b"%1N0", &t(&self.pref(*defendant, 1, 0)));
                            let head = subst_seq(&head, b"%s", &[word, law]);
                            boxes.push((b, [voice([0, 2, dg, 2], 907 - 2 * g as u32 + more as u32), head].concat()));
                            for bit in bits {
                                let n = 10 * g as u32 + bit;
                                boxes.push((b, [voice([pv, pg, 2, 2], n), tab(0xB5B5C, 30).get(n as usize).cloned().unwrap_or_default()].concat()));
                            }
                        }
                        // the plea of a computer defendant is spoken and shown (a human chose it in the dialog)
                        if !human(defendant) {
                            let plea_text = subst(&subst(&assets.text(0x99E7A), b"%1N1", &t(&self.pref(*defendant, 1, 1))), b"%s", &tab(0xB5C9C, 9).get(*plea as usize).cloned().unwrap_or_default());
                            boxes.push((b, [voice([2, dg, 2, 2], 30 + *plea as u32), plea_text].concat()));
                        }
                    }
                    if !ev.iter().any(|e| matches!(e, SimEvent::TrialTalk { .. })) {
                        boxes.push(([20, 20, 600, 120], assets.text(0xBB28C)));
                    }
                    if let Some(SimEvent::TrialTalk { witnesses, plea }) = ev.iter().find(|e| matches!(e, SimEvent::TrialTalk { .. })) {
                        // witnesses and pleas (rules-18 §6, §7), shown as captions without the columns and animated heads
                        let d = self.st.persons[*defendant as usize].gender() as usize;
                        let gold = |addr: u32| [b"$g".to_vec(), assets.text(addr)].concat();
                        let line = |tab: (u32, usize), i: usize| [b"$C$g".to_vec(), assets.text_table(tab).get(i).cloned().unwrap_or_default()].concat();
                        let b = [20, 20, 600, 120];
                        boxes.push((b, [speech(222_915), gold(0x968BA)].concat()));
                        // one popup per witness: the talking head (bank 0x18E + roll, 23 frames) on the outer side of its column
                        for &(side, v, k, head) in witnesses {
                            let (side, k) = (side as usize, k as usize);
                            if !boxes.is_empty() {
                                self.popups.push_back(Popup::Court { pic: 0xC6, figures: figures.clone(), boxes: std::mem::take(&mut boxes), anim: None });
                            }
                            let mut with_head = figures.clone();
                            with_head.push((0x18E + u16::from(head), 10 + 556 * side as i32, 10));
                            let column = if side == 0 { [78, 10, 322, 160] } else { [240, 10, 322, 160] };
                            // no click: the head's 2.76 s, then the speech or 2.5 s (rules-18 §6)
                            let text = [voice([v as u32, 0, d as u32, 2], 39 + 8 * side as u32 + k as u32), b"$760T".to_vec(), line((0xB58E4, 34), d + 2 * k + 16 * side)].concat();
                            self.popups.push_back(Popup::Court { pic: 0xC6, figures: with_head, boxes: vec![(column, text)], anim: Some((0, 22)) });
                        }
                        let pv = if human(plaintiff) { 1 } else { 2 };
                        let (pg, dg) = (self.st.persons[*plaintiff as usize].gender() as u32, d as u32);
                        let r = |i: usize| plea[i] as usize;
                        boxes.push((b, [speech(222_916), gold(0x955FB)].concat()));
                        // each plea line plays the figures' speech frames (rules-18 §7: 52..67, 68..83, 84..99; defence 0..15, 16..31, 32..48)
                        let pro = [(56 + r(0), line((0xB5730, 14), 7 * d + r(0)), Some((52, 67))), (63 + r(1), line((0xB5768, 12), 6 * d + r(1)), Some((68, 83))), (69 + r(2), line((0xB5798, 4), r(2)), Some((84, 99))), (73, line((0xB57B8, 2), d), None)];
                        for (n, text, frames) in pro {
                            // no click: the frames' 2.4 s, then the speech or 2.5 s (rules-18 §7.1)
                            let hold = if frames.is_some() { b"$400T".to_vec() } else { b"$500T".to_vec() };
                            let spoken = (b, [voice([pv, pg, dg, 2], n as u32), hold, text].concat());
                            match frames {
                                Some(anim) => {
                                    if !boxes.is_empty() {
                                        self.popups.push_back(Popup::Court { pic: 0xC6, figures: figures.clone(), boxes: std::mem::take(&mut boxes), anim: None });
                                    }
                                    self.popups.push_back(Popup::Court { pic: 0xC6, figures: figures.clone(), boxes: vec![spoken], anim: Some(anim) });
                                }
                                None => boxes.push(spoken),
                            }
                        }
                        boxes.push((b, [speech(222_917), gold(0xA15AC)].concat()));
                        let defence = [(74 + r(3), line((0xB6694, 3), r(3)), (0, 15)), (77 + r(4), line((0xB66AC, 4), d + 2 * r(4)), (16, 31)), (79 + r(5), line((0xB66BC, 4), d + 2 * r(5)), (32, 48))];
                        for (n, text, anim) in defence {
                            if !boxes.is_empty() {
                                self.popups.push_back(Popup::Court { pic: 0xC6, figures: figures.clone(), boxes: std::mem::take(&mut boxes), anim: None });
                            }
                            self.popups.push_back(Popup::Court { pic: 0xC6, figures: figures.clone(), boxes: vec![(b, [voice([11, dg, dg, 2], n as u32), b"$400T".to_vec(), text].concat())], anim: Some(anim) });
                        }
                    }
                    if let Some((_, bribes)) = money {
                        // the bribes (rules-18 §8): 0xACD18 / 0xACD3E for a computer side, 0xACD81 / 0xACDBD for a human
                        for (s, &(p, x)) in bribes.iter().enumerate() {
                            let none = u32::from(x == 0);
                            let (n, addr) = if human(&p) { (922 + none, [0xACD81, 0xACDBD][none as usize]) } else { (918 + 2 * s as u32 + none, [0xACD18, 0xACD3E][none as usize]) };
                            boxes.push(([20, 20, 600, 120], subst(&[speech(222_000 + n), assets.text(addr)].concat(), b"%1N1", &t(&self.pref(p, 1, 1)))));
                        }
                    }
                    boxes.push(([20, 20, 600, 120], [speech(222_924), cap(0xA5EE2)].concat()));
                    for (j, &judge) in judges.iter().enumerate() {
                        if j > 0 && judges[..j].contains(&judge) {
                            continue;
                        }
                        // "stimmt für..." stays 2 s, no click (rules-18 §9 step 3)
                        boxes.push(([20, 20, 600, 120], subst(&[b"$0T".to_vec(), cap(0xA5F1D)].concat(), b"%1N3", &t(&self.pref(judge, 1, 3)))));
                        // verdict in the judge's voice (rules-16: 1 human, 12..14 computer judges, gender slot)
                        let who = &self.st.persons[judge as usize];
                        let v = if who.human() { 1 } else { 12 + j as u32 % 3 };
                        let said = voice([v, who.gender() as u32, 2, 2], if votes[j] { 80 } else { 81 });
                        // the verdict words sit at the seat's figure (rules-18 §9: 190x30 strips at (56,151), (0,184), (108,127))
                        let seat = [[56, 151, 190, 30], [0, 184, 190, 30], [108, 127, 190, 30]][j.min(2)];
                        boxes.push((seat, [said, cap(if votes[j] { 0xA5F44 } else { 0xA5F34 })].concat()));
                    }
                    self.popups.push_back(Popup::Court { pic: 0xC6, figures: figures.clone(), boxes, anim: None });
                    // the summary with the figures' verdict animation (rules-18 §9: frames 100..133, speech 84/85)
                    let convicted = votes.iter().filter(|&&v| v).count() < 2;
                    let (head, said) = if convicted { (0xA5F9E, 84) } else { (0xA5FC0, 85) };
                    let gj = self.st.persons[judges[0] as usize].gender() as u32;
                    let gd = self.st.persons[*defendant as usize].gender() as u32;
                    // no click: the frames' 3.4 s, then the speech or 2.5 s
                    let text = [voice([1, gj, gd, 2], said), b"$1400T".to_vec(), subst(&cap(head), b"%1N1", &t(&self.pref(*defendant, 1, 1)))].concat();
                    self.popups.push_back(Popup::Court { pic: 0xC6, figures, boxes: vec![([20, 20, 600, 120], text)], anim: Some((100, 133)) });
                }
            }
            // trial costs (rules-18 §11), over the court picture: who pays, then the insurance
            SimEvent::TrialCosts { plaintiff, defendant, judges, payer, amount, insured }
                if [*plaintiff, *defendant].iter().chain(judges.iter()).any(|&p| self.st.persons[p as usize].human()) =>
            {
                let cap = |addr: u32| [b"$C".to_vec(), assets.text(addr)].concat();
                let who = t(&self.pref(*payer, 1, 1));
                let g = self.st.persons[*payer as usize].gender() as u32;
                let paid = subst(&subst(&cap(0xAFDCE), b"%d", &t(&dotted(amount))), b"%1N1", &who);
                let mut boxes = vec![([20, 20, 600, 160], [voice([0, 2, g, 2], 925 + u32::from(payer == defendant)), paid].concat())];
                if *insured {
                    boxes.push(([20, 20, 600, 120], [speech(222_927), subst(&cap(0xAFE07), b"%1N1", &who)].concat()));
                }
                self.popups.push_back(Popup::Court { pic: 0xC6, figures: vec![], boxes, anim: None });
            }
            _ => {}
        }
    }

    /// The life scenes: succession, funeral, births, vetoes, feasts, duels, titles and charters.
    pub(super) fn family_scene(&mut self, assets: &Assets, ev: &[SimEvent], i: usize, n0: usize, start: Option<usize>, cert: &mut Option<Popup>) {
        let e = &ev[i];
        match e {
            // the heir takes over (rules-15 §7.4): the notary's last words
            SimEvent::Succession { person, kids } => {
                let src = subst(&[b"$C".to_vec(), assets.text(0x9B4AF)].concat(), b"%1N0", &t(&self.pref(*person, 1, 0)));
                // the testament as it was read (rules-17 §5): the heir's name where the cycling item sat
                let will = subst(&assets.text(0xA9605), b"%m", &t(&self.person_name(*person)));
                let fifth = match kids { 2 => assets.text(0xA96A9), 3.. => assets.text(0xA96F8), _ => vec![] };
                // the signature is the testator's name; the person already carries the heir's
                let testator = ev.iter().find_map(|e| match e {
                    SimEvent::Died { person: p, name, female, .. } if p == person => Some(format!("{} {name}", self.tables.titles[usize::from(*female)][(self.st.persons[*p as usize].title() as usize).min(9)])),
                    _ => None,
                });
                let sign = subst(&assets.text(0xA975D), b"%1N0", &t(&testator.unwrap_or_else(|| self.person_name(*person))));
                let will = [will, fifth, sign].concat();
                let last = ev.iter().find_map(|e| match e {
                    SimEvent::Died { person: p, heckles, .. } if p == person => Some(Self::heckles(assets, heckles, 5)),
                    _ => None,
                });
                self.popups.push_back(Popup::Will(will));
                // rules-17 §4.2 step 3, §4.3: the speech or 3.5 s, then 2 s and the mourners; 4 s and no mourners when
                // the only child inherits
                let hold = if *kids == 1 { b"$3500I$4000T".as_slice() } else { b"$3500I$2000T" };
                let boxes = [vec![([0, 0, 640, 60], [speech(223_907), hold.to_vec(), src].concat())], last.unwrap_or_default()].concat();
                self.popups.push_back(Popup::Scene { pic: 0xC8, boxes });
            }
            // duel (rules-15 §7.7, only outlined there): the duelling ground and the outcome lines
            SimEvent::Duel { winner, loser, office_lost, scene } if [winner, loser].iter().any(|&&p| self.st.persons[p as usize].human()) => {
                // rules-22: the fight bank with the opening captions, the fight, the fog, taunts over the fog picture,
                // the second fog line and the result bank with the outcome lines
                let cap = |addr: u32| [b"$C".to_vec(), assets.text(addr)].concat();
                let tab = |a: u32, n: usize, i: usize| assets.text_table((a, n)).get(i).cloned().unwrap_or_default();
                let a = scene.insulter;
                let b = if *winner == a { *loser } else { *winner };
                let (ga, gb) = (self.st.persons[a as usize].gender() as usize, self.st.persons[b as usize].gender() as usize);
                let hum = |p: u8| self.st.persons[p as usize].human();
                let code = |p: u8| if hum(p) { self.st.persons[p as usize].gender() as u32 } else { 2 };
                let rect = [40, 40, 560, 120];
                let low = [240, 380, 320, 100];
                let (x, y) = if hum(a) { (a, b) } else { (b, a) };
                let fight = [0xD9u16, 0xDA, 0xDB, 0xDC][gb + 2 * ga];
                let voice_of = |g: usize| [if g == 0 { 2 } else { 1 }, g as u32, 2, 1];
                let place = scene.place as usize;
                let open = vec![
                    (rect, subst(&subst(&subst(&[speech(221_921 + place as u32), cap(0xA2B04)].concat(), b"%1N5", &t(&self.pref(x, 1, 5))), b"%s", &tab(0xB67AC, 11, place)), b"%4N5", &t(&self.pref(y, 4, 5)))),
                    (low, subst_seq(&[speech(221_932), cap(0xA3FEA)].concat(), b"%1N0", &[t(&self.pref(a, 1, 0)), t(&self.pref(b, 1, 0))])),
                    ([100, 180, 240, 120], [voice(voice_of(ga), scene.answers[0] as u32 + 1), tab(0xB6988, 8, scene.answers[0] as usize)].concat()),
                    ([250, 150, 240, 120], [voice(voice_of(gb), scene.answers[1] as u32 + 1), tab(0xB6988, 8, scene.answers[1] as usize)].concat()),
                    (low, [voice(voice_of(ga), 9), cap(0xA40D5)].concat()),
                    (low, [voice(voice_of(ga), 10), cap(0xA40FE)].concat()),
                ];
                self.popups.push_back(Popup::Court { pic: fight, figures: vec![(fight, 0, 0)], boxes: open, anim: None });
                let fog = (rect, [speech(221_933 + scene.fog as u32), tab(0xB6CA0, 8, scene.fog as usize)].concat());
                self.popups.push_back(Popup::Court { pic: fight, figures: vec![(fight, 0, 0)], boxes: vec![fog], anim: Some((0, 104)) });
                let mut taunts: Vec<([i32; 4], Vec<u8>)> = scene
                    .taunts
                    .iter()
                    .map(|&(side, k, x, y)| {
                        let who = if side == 0 { a } else { b };
                        let c0 = if hum(who) { 1 } else { 2 };
                        ([x as i32, y as i32, 240, 120], [voice([c0, self.st.persons[who as usize].gender() as u32, 2, 1], 11 + k as u32), tab(0xB5434, 63, k as usize)].concat())
                    })
                    .collect();
                taunts.push((rect, [speech(221_941 + scene.after as u32), tab(0xB7090, 5, scene.after as usize)].concat()));
                self.duel_fx = scene.fx.iter().cloned().collect();
                self.popups.push_back(Popup::Scene { pic: 0xD1, boxes: taunts });
                let q = [0xDDu16, 0xDE, 0xE0, 0xE1, 0xDF, 0xE3, 0xE2, 0xE4][4 * usize::from(*winner != a) + gb + 2 * ga];
                let g = self.st.persons[*loser as usize].gender();
                let mut boxes = vec![
                    (rect, subst(&[voice([0, 2, code(*winner), 1], 946), cap(0xA8277)].concat(), b"%1N1", &t(&self.pref(*winner, 1, 1)))),
                    (rect, subst(&subst(&[voice([0, 2, code(*loser), 1], 947), cap(0xA8296)].concat(), b"%1N1", &t(&self.pref(*loser, 1, 1))), b"%s", if g == 0 { b"Seine" } else { b"Ihre" })),
                ];
                if *office_lost {
                    let (who, pron) = if g == 0 { (&b"er"[..], &b"sein"[..]) } else { (&b"sie"[..], &b"ihr"[..]) };
                    let src = subst(&subst_seq(&[voice([0, 2, code(*loser), 1], 948), cap(0xA82D7)].concat(), b"%s", &[who.to_vec()]), b"%2N0", &t(&genitive(&self.first_name(*loser as usize))));
                    boxes[1] = (rect, subst(&src, b"%q", pron));
                }
                self.popups.push_back(Popup::Court { pic: q, figures: vec![(q, 0, 0)], boxes, anim: Some((0, 18)) });
            }
            // death (rules-15 §7.4): the candle film, gravestone with the epitaph, then the notary
            SimEvent::Died { name, female, nw, epitaph, heckles, .. } => {
                self.popups.extend(Self::film_song(assets, "KERZE.FLC", 9, 10));
                let n = t(name);
                let epi = assets.text_table((0xB6330, 18)).get(2 * *epitaph as usize + *female as usize).cloned().unwrap_or_default();
                let stone = [subst(&assets.text(0x9EB83), b"%1N0", &n), b"$Z".to_vec(), epi].concat();
                self.popups.push_back(Popup::Scene { pic: 0xC7, boxes: vec![([160, 150, 320, 200], [b"$C".to_vec(), stone].concat())] });
                let boxes: Vec<([i32; 4], Vec<u8>)> = assets
                    .text_table((0xB5E7C, 5))
                    .iter()
                    .enumerate()
                    .map(|(i, l)| {
                        // rules-16 §2: narrator steps 900, 901, 902+g, 904+g, 906 (step 0 uses the voice for one male heir or several)
                        let file = [213_900, 223_901, 223_902 + *female as u32, 223_904 + *female as u32, 223_906][i.min(4)];
                        // no click: the speech (or 2 s), then 4 s after the greeting and 2 s before the mourners (rules-17 §4.3)
                        let hold = format!("${}T", if i == 0 { 4000 } else { 2000 }).into_bytes();
                        ([0, 0, 640, 60], [speech(file), hold, subst(&subst(l, b"%1N0", &n), b"%d", &t(&dotted(nw)))].concat())
                    })
                    .collect();
                // mourners' heckles after steps 1..4 (rules-17 §4.3), as the sim drew them
                let mut with_heckles = vec![];
                for (i, b) in boxes.into_iter().enumerate() {
                    with_heckles.push(b);
                    with_heckles.extend(Self::heckles(assets, heckles, i as u8));
                }
                let boxes = with_heckles;
                self.popups.push_back(Popup::Scene { pic: 0xC8, boxes });
            }
            // feast (rules-15 §7.5): the lute picture and the captions; the quality words are read as consecutive
            // strings from 0x9EE23 and 0x9F02C, which index by quality is [UNVERIFIED]
            SimEvent::Feast { host, guests, quality, loc, cost, food_short, drink_short } if self.st.persons[*host as usize].human() => {
                let words = |first: u32, n: usize| -> Vec<Vec<u8>> {
                    let (mut a, mut out) = (first, vec![]);
                    for _ in 0..n {
                        let w = assets.text(a);
                        a += w.len() as u32 + 1;
                        out.push(w);
                    }
                    out
                };
                let q = *quality as usize;
                let how = words(0x9EE23, 5)[q.saturating_sub(1).min(4)].clone();
                let verdict = words(0x9F02C, 4)[q.saturating_sub(1).min(3)].clone();
                let cap = |addr: u32| [b"$C".to_vec(), assets.text(addr)].concat();
                let supply = match (*food_short, *drink_short) { (false, false) => 0x9EE3F, (true, false) => 0x9EEAB, (false, true) => 0x9EF30, _ => 0x9EF98 };
                let boxes = vec![
                    ([20, 340, 600, 140], subst(&subst(&cap(0x9ED91), b"%o", &t(self.loc(*loc))), b"%d", &t(&dotted(cost)))),
                    ([20, 340, 600, 140], cap(0x9EDD6)),
                    ([20, 340, 600, 140], subst(&subst(&cap(0x9EDFE), b"%w", guests.to_string().as_bytes()), b"%s", &how)),
                    ([20, 340, 600, 140], cap(supply)),
                    ([20, 340, 600, 140], subst(&cap(0x9F015), b"%s", &verdict)),
                ];
                self.popups.push_back(Popup::Scene { pic: 0xBB, boxes });
            }
            // title award (rules-19 §3, rules-03 §2.1): the charter comes before the bill
            SimEvent::Title { person, title, city, song, awarder } if self.st.persons[*person as usize].human() => {
                let pi = *person as usize;
                let pr = &self.st.persons[pi];
                let city = *city;
                self.award_song = *song;
                // the authority is picked by the sim (rules-41 §1)
                let awarder = if *awarder == 0xFF { *person } else { *awarder };
                let a = match *title { 1 => 0, 2 => 1, 3 | 4 => 2, _ => 3 };
                let name = t(&self.tables.titles[pr.gender() as usize % 2].get(*title as usize).cloned().unwrap_or_default());
                let emperor = self.st.heap.find(1, 0xC0, mad_sim::heap::ANY).map_or(0, |i| self.st.heap.recs[i][4] as usize);
                let emperor = assets.text_table((0xB707C, 5)).get(emperor).cloned().unwrap_or_default();
                let (me, who) = (*person, awarder);
                // the county and principality office pages follow in the same window (rules-27 §1)
                let extra = match *title {
                    3 => Some(subst(&subst(&assets.text(0xBD1A8), b"%1N1", &t(&self.pref(me, 1, 1))), b"%o", &t(self.loc(mad_sim::economy::COUNTY[city as usize % 10])))),
                    6 => Some(subst(&assets.text(0xBD298), b"%1N1", &t(&self.pref(me, 1, 1)))),
                    _ => None,
                };
                // the certificate names the person with the title held before it, also when it is shown before a
                // question while the banner already has the new one (live 2026-12-15: "dass Ihr, Herr anna, Euch
                // fortan >Bürger< nennen dürft" before the wedding questions)
                let early = self.turn_end.early_title.take();
                let pf = |p: u8, k: u8, n: u8| t(&self.pref(p, k, n));
                let base = assets.text([0xA914C, 0xA921C, 0xA9298, 0xA9315][a]);
                let src = match a {
                    0 => {
                        let s = subst_seq(&base, b"%s", &[t(self.loc(city)), name]);
                        subst(&subst(&subst(&s, b"%1N1", &pf(me, 1, 1)), b"%1N0", &pf(who, 1, 0)), b"%1N4", &pf(who, 1, 4))
                    }
                    1 | 2 => {
                        let s = subst(&base, b"%s", &name);
                        let s = subst(&subst(&subst(&s, b"%1N5", &pf(who, 1, 5)), b"%1N0", &pf(me, 1, 0)), b"%4N1", &pf(me, 4, 1));
                        subst(&subst(&s, b"%1N2", &pf(who, 1, 2)), b"%1N4", &pf(who, 1, 4))
                    }
                    _ => subst(&subst_seq(&base, b"%s", &[emperor.clone(), name, emperor]), b"%1N2", &pf(me, 1, 2)),
                };
                self.turn_end.early_title = early;
                self.popups.insert(n0.min(self.popups.len()), Popup::Award(src));
                if let Some(x) = extra {
                    self.popups.insert((n0 + 1).min(self.popups.len()), Popup::Award(x));
                }
            }
            // trade certificate II / III (rules-19 §3, 0x494F0): the charter of the city council or the county government
            SimEvent::Certificate { person, level } if matches!(*level, 1 | 2) && self.st.persons[*person as usize].human() => {
                let pi = *person as usize;
                let city = self.st.props_of(pi, mad_sim::state::KIND_BRANCH).next().map_or(self.st.persons[pi].loc(), |b| self.st.props[b].loc()) as usize % 10;
                // `level` is the new +0x05: 1 = certificate II, 2 = III (rules-27 §2)
                let (base, place, who) = if *level == 1 {
                    (assets.text(0xA93EF), self.loc(city as u8), t(&self.pref(*person, 3, 1)))
                } else {
                    (assets.text(0xA94B9), self.loc(mad_sim::economy::COUNTY[city]), t(&self.pref(*person, 1, 3)))
                };
                let src = subst(&subst(&subst(&base, b"%3N1", &who), b"%1N3", &who), b"%s", &t(place));
                // three lines back to back (rules-27 §2): the third names the office place
                let (l, place) = (12 * (u32::from(*level) - 1), if *level == 1 { city as u32 } else { u32::from(mad_sim::economy::COUNTY[city]) });
                let said = [speech(224_900 + l), speech(224_901 + l), speech(224_902 + place + 2 * u32::from(place >= 10))].concat();
                let pop = Popup::Award([said, src].concat());
                // at a turn start it follows the Erträge window (rules-55 §10)
                if start.is_some_and(|s| i > s) {
                    *cert = Some(pop);
                } else {
                    self.popups.insert(n0.min(self.popups.len()), pop);
                }
            }
            // the cradle (rules-19 §2.1): announcement text of the parent's gender, spoken, then the name dialog
            SimEvent::ChildBorn { parent, slot, female, cry } if self.st.persons[*parent as usize].human() => {
                let g = self.st.persons[*parent as usize].gender() as u32;
                let sex = assets.text_table((0xB7124, 2)).get(usize::from(*female)).cloned().unwrap_or_default();
                let text = subst_seq(&subst(&assets.text_table((0xB711C, 2))[g as usize], b"%1N1", &t(&self.pref(*parent, 1, 1))), b"%s", &[sex]);
                self.cradles.push(Cradle { slot: *slot, said: [speech(226_900 + 2 * g + u32::from(*female)), text].concat(), cry: *cry });
                self.entry.max = 20;
                self.open(assets, Menu::Naming(*slot));
            }
            // church wedding (rules-15 §7.1): portal, priest, vows and the feast verdict came with the questions

            // a computer canon forbids it (step 5); a human canon's veto was told with its answer
            SimEvent::Vetoed { person, target, canon } if self.st.persons[*person as usize].human() => {
                self.church_intro(assets, *person, *target);
                if !self.st.persons[*canon as usize].human() {
                    let c = |addr: u32| [b"$C".to_vec(), assets.text(addr)].concat();
                    self.popups.push_back(Popup::Scene { pic: 0xBE, boxes: vec![([20, 180, 600, 120], subst(&c(0x9D2C8), b"%1N5", &t(&self.pref(*canon, 1, 5)))), ([20, 180, 600, 120], c(0x9D32A))] });
                }
            }
            _ => {}
        }
    }
}
