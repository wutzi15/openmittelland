//! Scene popups: films, the church wedding, the matchmaker, mission success, scene music.

use super::*;

impl Game {
    /// Election, dismissal and concert scenes (rules-15 §2, §3), divine event boxes (rules-12 §3.10).
    pub(super) fn scene_extra(&mut self, assets: &Assets, e: &SimEvent) {
        if matches!(e, SimEvent::Divine { .. } | SimEvent::Tornado { .. } | SimEvent::Insulted { .. })
            && let Some(text) = self.describe(assets, e)
        {
            let rect = match e {
                SimEvent::Tornado { .. } => [80, 80, 480, 320],
                SimEvent::Insulted { .. } => [140, 120, 360, 240],
                _ => [160, 100, 320, 280],
            };
            self.popups.push_back(Form::new(&[b"$Z$L".to_vec(), t(&text)].concat()).popup_at(rect));
        }
        if let SimEvent::Election { loc, seat, religion, kind, winner, .. } = e
            && let Some(text) = self.describe(assets, e)
        {
            self.hold(*winner as usize, if *kind <= 1 { Held::Elect((*loc, *seat)) } else { Held::Scene(0) });
            // election screen (rules-15 §3.4): place picture, candidates, votes, result in caption boxes
            let o = match *loc { 0..=9 => *seat as usize, 10..=12 => *seat as usize + 10, _ => *seat as usize + 23 };
            let pic = Self::place_picture(*loc, mad_sim::career::is_church_office(o), *religion);
            if *kind <= 1 {
                let view = self.election_view(assets, e, pic);
                match self.popups.iter_mut().find_map(|p| if let Popup::Election(el) = p { (el.key == view.key).then_some(el) } else { None }) {
                    Some(el) => el.continue_with(view),
                    None => self.popups.push_back(Popup::Election(Box::new(view))),
                }
                return;
            }
            // no election (rules-15 §3.4 step 6): 0xC1978 / 0xC1998 `$8H$C$g…` on line 8 of the place picture
            let boxes = vec![(FULL, [b"$8H$C$g".to_vec(), t(text.split('\n').next_back().unwrap_or_default())].concat())];
            self.popups.push_back(Popup::Scene { pic, boxes });
            self.held_scene();
        }
        if let SimEvent::Dismissed { person, loc, idx, .. } = e
            && let Some(src) = self.dismissal_src(assets, e)
        {
            self.hold(*person as usize, Held::Scene(0));
            let o = match *loc { 0..=9 => *idx as usize, 10..=12 => *idx as usize + 10, _ => *idx as usize + 23 };
            // rules-71 §2: the picture's church argument is the whole byte +0x10, controller nibble included: a
            // dismissed human always gets the church variant, a computer only for a church office
            let church = self.st.persons[*person as usize].human() || mad_sim::career::is_church_office(o);
            let pic = Self::place_picture(*loc, church, self.st.persons[*person as usize].religion());
            // rules-15 §3.2/§3.3: the text (`$8H$C$g…`, `$7H` for two or three dismissers) is printed into the
            // full-screen window on the place picture, line by line with its own `$Z` breaks
            self.popups.push_back(Popup::Scene { pic, boxes: vec![(FULL, src)] });
            self.held_scene();
        }
        if let SimEvent::PlotNote { kind: 36, id: id @ 0..=2, a, b, c } = e {
            self.lute_song = Some(*c as u8);
            // concert day (rules-15 §2): the lute picture and three caption boxes
            let x = *a as u8;
            let res = [0xAA968, 0xAAA9C, 0xAAC0C][(*id as usize).min(2)];
            let boxes = vec![
                ([0, 380, 640, 100], subst(&assets.text(0xAA8DE), b"%3N2", &t(&self.pref(x, 3, 2)))),
                ([0, 420, 640, 60], assets.text(0xAAD2F)),
                ([0, 160, 640, 240], subst(&subst(&assets.text(res), b"%1N1", &t(&self.pref(x, 1, 1))), b"%d", &t(&dotted(b)))),
            ];
            self.popups.push_back(Popup::Scene { pic: 0xBB, boxes });
        }
    }

    /// The dismissal text (EXE 0xC170C, 0xC1734, 0xC1790; rules-12 §3.7) with its layout codes (`$8H`/`$7H`, `$Z`
    /// breaks); shown for humans, principality offices and a human's rival only.
    pub(super) fn dismissal_src(&self, assets: &Assets, e: &SimEvent) -> Option<Vec<u8>> {
        let SimEvent::Dismissed { person, by, loc, idx, rival } = e else { return None };
        if by.is_empty() || by.len() > 3 || !(self.st.persons[*person as usize].human() || *loc >= 13 || *rival != 0xFF) {
            return None;
        }
        let a: Vec<String> = by.iter().map(|&x| self.pref(x, 1, 3)).collect();
        // the office is already vacated: name the one that was lost
        let g = (self.st.persons[*person as usize].gender() & 1) as usize;
        let o = match *loc { 0..=9 => *idx as u32, 10..=12 => *idx as u32 + 10, _ => *idx as u32 + 23 };
        let noun = self.assets_text_id(if g == 1 { 1407 + o } else { 72 + o });
        // %0F: the office holder (accusative), or with a rival "%4N3, %2N0 %f" (rules-12 §1.6)
        let who = match *rival {
            0xFF => t(&format!("{}, {noun} in {}", self.pref(*person, 4, 1), self.loc(*loc))),
            r => t(&format!("{}, {} {}", self.pref(*person, 4, 1), self.pref(r, 2, 0), self.gegenspieler(*person))),
        };
        let src = match by.len() {
            1 => subst(&subst(&assets.text(0xC170C), b"%1N3", &t(&a[0])), b"%0F", &who),
            2 => {
                let mut s = subst(&subst_seq(&assets.text(0xC1734), b"%1N3", &[t(&a[0]), t(&a[1])]), b"%0F", &who);
                // the third appointer objected in vain (0xC1768), unless it is the rival's human
                let apps = self.st.appointers(*loc as usize, *idx as usize);
                if let (3, Some(&o)) = (apps.len(), apps.iter().find(|&&x| !by.contains(&(x as u8))))
                    && o as u8 != *rival
                {
                    s.extend(subst(&assets.text(0xC1768), b"%3N3", &t(&self.pref(o as u8, 3, 3))));
                }
                s
            }
            _ => subst(&subst_seq(&assets.text(0xC1790), b"%1N3", &[t(&a[0]), t(&a[1]), t(&a[2])]), b"%0F", &who),
        };
        Some(src)
    }

    /// A film popup (FLCFILME/<name>), or nothing when the file is missing.
    /// A film whose scene plays a song (rules-14 §4.1).
    pub(super) fn film_song(assets: &Assets, name: &str, song: u8, cs: u32) -> Option<Popup> {
        let mut p = Self::film(assets, name, cs)?;
        if let Popup::Film(f) = &mut p {
            f.song = Some(song);
        }
        Some(p)
    }

    /// A film with the caller's frame delay in 1/100 s (rules-56 §10 table; 0 keeps the header speed).
    pub(super) fn film(assets: &Assets, name: &str, cs: u32) -> Option<Popup> {
        crate::screens::film::Film::new(assets, name, |_| Next::Stay).map(|f| Popup::Film(Box::new(if cs > 0 { f.delay_cs(cs) } else { f })))
    }

    /// The mourners' lines after notary step `step` (rules-17 §4.3): left/right at y 421, centred at 451, in the
    /// drawn voice; step 5 uses the testament lines 0xB5ECC (files 014..018).
    pub(super) fn heckles(assets: &Assets, drawn: &[[u8; 5]], step: u8) -> Vec<([i32; 4], Vec<u8>)> {
        let (table, base) = if step < 5 { (assets.text_table((0xB5E94, 14)), 0) } else { (assets.text_table((0xB5ECC, 5)), 14) };
        drawn
            .iter()
            .filter(|h| h[0] == step)
            .map(|&[_, a, line, v, g]| {
                let (head, y) = [(&b"$L"[..], 421), (&b"$R"[..], 421), (&b"$C"[..], 451)][a as usize];
                // each heckle: flip, delay(2000), then until the speech ends (rules-17 §4.3 step 4)
                ([0, y, 640, 60], [voice([u32::from(v), u32::from(g), 2, 3], u32::from(base + line)), b"$2000U$0T".to_vec(), head.to_vec(), table[line as usize].clone()].concat())
            })
            .collect()
    }

    /// The song the current scene asks for (rules-14 §4.1), if any: matchmaker 0x11, auction 0x12, trial and
    /// back room 0x10, church and lender 0x0F, battle and trade map from their random groups (fixed pick here).
    pub(super) fn scene_song(&self) -> Option<u8> {
        match self.popups.front() {
            // the lute picture: the concert's drawn song (group 0x1D, rules-39 §6), else a fixed pick of the group
            Some(Popup::Scene { pic: 0xBB, .. }) => return Some(self.lute_song.unwrap_or([1, 4, 0x12, 0x18][self.st.year as usize % 4])),
            // the wedding banquet: its drawn song of the same group (rules-15 §7.1 step 8)
            Some(Popup::Scene { pic: 0xFF, .. }) if self.lute_song.is_some() => return self.lute_song,
            // disaster pictures (rules-19 §1: music 0x0D fire/avalanche, 0x0C flood, 0x0B plague), the cradle (0x16)
            // and the court room (0x10)
            Some(Popup::Scene { pic: 0x86, .. }) => return Some(0x0D),
            Some(Popup::Scene { pic: 0xC9, .. }) => return Some(0x0C),
            Some(Popup::Scene { pic: 0xCA, .. }) => return Some(0x0B),
            Some(Popup::Scene { pic: 0xCE, .. } | Popup::Choice { menu: Some(Menu::Naming(_)), .. }) => return Some(0x16),
            Some(Popup::Court { pic: 0xC6, .. }) => return Some(0x10),
            // death (rules-14: song 9, the funeral march from the candle film on): gravestone, notary, testament
            Some(Popup::Scene { pic: 0xC7 | 0xC8, .. } | Popup::Will(_)) => return Some(9),
            // the debt tower and the bankrupt's dungeon (rules-15 §6.1 step 7, §6.2: sound 0x0B); the mission
            // replay's tower caption sits in its own box (80, 200, ...) and keeps the replay's song
            Some(Popup::Scene { pic: 0xB9 | 0xBA, boxes }) if boxes[0].0[0] != 80 => return Some(0x0B),
            // acquitted by the jury: the night landscape with its drawn fanfare
            Some(Popup::Scene { pic: 0xB8, .. }) => return Some(self.jury_song),
            // the duel (rules-22 §2 step 4): song 0x17 from the fight bank to the result
            Some(Popup::Court { pic: 0xD9..=0xE4, .. } | Popup::Scene { pic: 0xD1, .. }) => return Some(0x17),
            Some(Popup::Film(f)) if f.song.is_some() => return f.song,
            // title charter (unspoken, unlike the certificates): the fanfare group {7, 0x0E} (rules-19 §3)
            Some(Popup::Award(src)) if speech_of(src).is_none() => return Some(self.award_song),
            Some(Popup::Chronicle(_) | Popup::YearReport(_)) if self.herald_song.is_some() => return self.herald_song,
            Some(p) if self.is_scene(p) => return Some(0x11),
            Some(Popup::Battle(v)) => return Some(v.song),
            Some(Popup::Choice { menu: Some(Menu::Question), .. }) => {
                return match self.pending.as_ref().map(|p| &p.ask) {
                    Some(Ask::AttendAuction { .. } | Ask::AuctionTick { .. }) => Some(0x12),
                    Some(Ask::JudgeVote { .. } | Ask::Sentence { .. } | Ask::TrialWitnesses { .. }) => Some(0x10),
                    Some(Ask::WeddingFeast { song, .. }) => Some(*song),
                    _ => None,
                };
            }
            _ => {}
        }
        match self.room {
            Some(Room::Kirche | Room::Kirchgang) => Some(0x0F),
            _ => None,
        }
    }

    /// The place picture of the office cycle (rules-15 §3.1): city 0xC1 / 0xC0, county 0x193 + place / 0xC2 or 0xC3,
    /// principality 0xBF / 0xBE.
    pub(super) fn place_picture(place: u8, church: bool, religion: u8) -> u16 {
        match (place, church) {
            (0..=9, false) => 0xC1,
            (0..=9, true) => 0xC0,
            (10..=12, false) => 0x193 + place as u16,
            (10..=12, true) => 0xC2 + (religion & 1) as u16,
            (_, false) => 0xBF,
            (_, true) => 0xBE,
        }
    }

    /// Matchmaker screens are drawn straight onto `ICONBD` (no window frame).
    pub(super) fn is_scene(&self, p: &Popup) -> bool {
        match p {
            Popup::Choice { menu: Some(Menu::Kupplerin), .. } => true,
            Popup::Choice { menu: Some(Menu::Question), .. } => matches!(self.pending.as_ref().map(|p| &p.ask), Some(Ask::Match { .. })),
            _ => false,
        }
    }

    /// Intro line of the matchmaker (EXE 0x9D9F9). The adjective follows rules-05 §2.5; the
    /// ending of the article and adjective for a male candidate is [UNVERIFIED].
    pub(super) fn kupplerin_intro(&self, assets: &Assets, c: usize) -> Vec<u8> {
        const ADJ: [&str; 5] = ["unbeliebte", "unbedeutende", "geachtete", "angesehene", "sehr angesehene"];
        let l = self.st.persons[c].loc();
        let w = match l {
            13 => 0,
            10..=12 => (l - 10) * 3 + 1,
            _ => l,
        };
        let fav: Vec<i32> = (0..self.st.persons.len()).filter(|&i| i != c && self.st.persons[i].used() && self.st.persons[i].loc() == w).map(|i| self.st.persons[i].favour(c) as i32).collect();
        let k = if fav.is_empty() { 2 } else { ((fav.iter().sum::<i32>() / fav.len() as i32 - 25) / 10).clamp(0, 4) as usize };
        let (art, ending) = if self.st.persons[c].gender() == 1 { ("eine", "") } else { ("ein", "r") };
        let src = subst(&assets.text(addr::KUPPLERIN), b"ein%s%s%s", &t(&format!("{art} {}{ending}", ADJ[k])));
        [b"$g".as_slice(), &subst(&src, b"%1N4", &t(&self.rank(c)))].concat()
    }

    /// The named child's cradle closes; the next birth of the same report opens its own.
    pub(super) fn cradle_done(&mut self, assets: &Assets) {
        self.popups.pop_front();
        if let Some(Popup::Choice { menu: Some(Menu::Naming(next)), .. }) = self.popups.front() {
            let next = *next;
            self.reopen(assets, Menu::Naming(next));
        }
    }

    /// Church wedding (rules-15 §7.1) step 1-4: the portal with the announcement, then the priest at the altar.
    pub(super) fn church_intro(&mut self, assets: &Assets, suitor: u8, target: u8) {
        if self.church > 0 {
            return;
        }
        self.church = 1;
        let c = |addr: u32| [b"$C".to_vec(), assets.text(addr)].concat();
        let pair = [t(&self.pref(suitor, 3, 1)), t(&self.pref(target, 3, 1))];
        let door = subst(&[speech(225_900 + self.st.persons[target as usize].gender() as u32), c(0x9D075)].concat(), b"%1N5", &t(&self.pref(target, 1, 5)));
        self.popups.push_back(Popup::Scene { pic: 0xC0, boxes: vec![([20, 180, 600, 120], door), ([20, 180, 600, 120], subst_seq(&c(0x9D0F6), b"%3N1", &pair))] });
        self.popups.push_back(Popup::Scene { pic: 0xBE, boxes: vec![([20, 180, 600, 200], c(0x9D11E))] });
    }

    /// The church scenes due before a wedding question: portal and priest before the first one, "keine Einwände"
    /// and the priest's question before the vows, rings, film and the title before the feast.
    pub(super) fn church_before(&mut self, assets: &Assets, q: &Ask) {
        let c = |addr: u32| [b"$C".to_vec(), assets.text(addr)].concat();
        match *q {
            Ask::BlackmailCanon { suitor, target, .. } | Ask::CanonVeto { suitor, target, .. } => self.church_intro(assets, suitor, target),
            Ask::Vows { suitor, target, canon } if self.church != 2 => {
                // rules-57 §3: a human canon's "keine Einwände" (0x9D288) came with his answer and goes straight to
                // the priest; a computer or blackmailed canon gives "Niemand scheint Einwände zu haben..." [UNVERIFIED];
                // with no canon the priest goes on at once (live 2026-12-15, `longrun/live-2026-12b/nm/x*.png`; rules-57
                // §3 had "Niemand..." for an absent canon too)
                let declined = self.church == 3 || canon.is_none();
                self.church_intro(assets, suitor, target);
                self.church = 2;
                let mut boxes = vec![];
                if !declined {
                    boxes.push(([20, 180, 600, 120], c(0x9D1E8)));
                }
                boxes.push(([20, 180, 600, 140], c(0x9D3A6)));
                self.popups.push_back(Popup::Scene { pic: 0xBE, boxes });
            }
            Ask::WeddingFeast { suitor, spouse, title, song, .. } => {
                self.lute_song = Some(song);
                self.popups.push_back(Popup::Scene { pic: 0xBE, boxes: vec![([20, 180, 600, 160], subst(&c(0x9D4B4), b"%1N1", &t(&self.pref(spouse, 1, 1))))] });
                self.popups.extend(Self::film(assets, "HOCHZEIT.FLC", 0));
                if let Some(tt) = title {
                    let name = &self.tables.titles[self.st.persons[suitor as usize].gender() as usize][(tt as usize).min(9)];
                    self.popups.push_back(Popup::Scene { pic: 0xFF, boxes: vec![([20, 340, 600, 80], subst(&c(0x9D5BE), b"%s", &t(name)))] });
                }
            }
            _ => {}
        }
    }

    /// The church texts an answer brings (rules-15 §7.1 steps 5, 7), shown before the sim goes on.
    pub(super) fn church_after(&mut self, assets: &Assets, q: &Ask, v: u32) {
        let c = |addr: u32| [b"$C".to_vec(), assets.text(addr)].concat();
        let boxes = match (q, v) {
            (Ask::CanonVeto { .. }, 0) => vec![c(0x9D2A7), c(0x9D32A)],
            (&Ask::CanonVeto { canon, .. }, _) => {
                self.church = 3;
                vec![subst(&c(0x9D288), b"%1N3", &t(&self.pref(canon, 1, 3)))]
            }
            (&Ask::Vows { target, .. }, 1) => {
                let his = if self.st.persons[target as usize].gender() == 0 { "seinen" } else { "ihren" };
                vec![subst(&subst(&c(0x9D53E), b"%1N1", &t(&self.pref(target, 1, 1))), b"%s", &t(his))]
            }
            (&Ask::Vows { target, .. }, 2) => vec![subst(&c(0x9D591), b"%1N1", &t(&self.pref(target, 1, 1)))],
            // step 9: the feast verdict follows the answer at once, on the banquet picture, spoken (playtest report:
            // it came after the year report)
            (Ask::WeddingFeast { .. }, v) => {
                let (slot, a) = if v < 4 { (225_902, 0x9D752) } else { (225_903, 0x9D777) };
                self.popups.push_back(Popup::Scene { pic: 0xFF, boxes: vec![([20, 340, 600, 80], [speech(slot), b"$C".to_vec(), assets.text(a)].concat())] });
                return;
            }
            _ => return,
        };
        self.popups.push_back(Popup::Scene { pic: 0xBE, boxes: boxes.into_iter().map(|b| ([20, 180, 600, 120], b)).collect() });
    }

    /// Screens after the offer: on accepting, the candidate and the gift advice; always the
    /// farewell. Order, the decline case and the pronoun words are [UNVERIFIED] (not captured);
    /// the candidate's portrait is not drawn.
    pub(super) fn kupplerin_after(&mut self, assets: &Assets, c: usize, accepted: bool) {
        let l = self.st.persons[c].loc();
        let w = match l {
            13 => 0,
            10..=12 => (l - 10) * 3 + 1,
            _ => l,
        };
        let male = self.st.persons[c].gender() == 0;
        let (dat, poss) = if male { (assets.text(0x9DAFD), assets.text(0x873DC)) } else { (assets.text(0x873E2), assets.text(0x873E6)) };
        // rules-61: decline → only the farewell (0, 420, 640, 60); accept → the candidate's portrait at (20, 390)
        // (gender byte 0: 0x18B + c mod 3, else 0x186 + c mod 5; no draw), then two click captions over it
        if !accepted {
            self.popups.push_front(Popup::Scene { pic: 0xBD, boxes: vec![([0, 420, 640, 60], assets.text(addr::KUPPLERIN_LEAVE))] });
            return;
        }
        let this = subst(&assets.text(addr::KUPPLERIN_THIS_IS), b"%1N5", &t(&self.person_name(c as u8)));
        // two `%s` in one string: dative pronoun, then possessive
        let adv = assets.text(addr::KUPPLERIN_ADVICE);
        let at = adv.windows(2).position(|x| x == b"%s").unwrap_or(0);
        let adv = [&adv[..at], &dat, &adv[at + 2..]].concat();
        let adv = subst(&subst(&adv, b"%s", &poss), b"%o", &t(self.loc(w)));
        let portrait = if male { 0x18B + c as u16 % 3 } else { 0x186 + c as u16 % 5 };
        self.popups.push_front(Popup::Court { pic: 0xBD, figures: vec![(portrait, 20, 390)], boxes: vec![([100, 390, 540, 90], this), ([100, 360, 540, 120], adv)], anim: None });
    }

    /// Mission success (rules-10 §5): "Erinnert Ihr Euch noch?" with the first history entry of
    /// each code, then the congratulation. Codes 2, 3, 5, 8, 9 need word tables that are not
    /// mapped yet and are left out.
    pub(super) fn mission_success_scenes(&self, assets: &Assets, h: usize) -> Vec<Popup> {
        const RECT: [i32; 4] = [80, 200, 480, 160];
        let me = t(&self.person_name(h as u8));
        let cap = |addr: u32| [b"$C".to_vec(), assets.text(addr)].concat();
        let said = |n: u32, src: Vec<u8>| [speech(n), src].concat();
        let mut scenes = vec![Popup::Scene { pic: 0xBB, boxes: vec![(RECT, said(229904, subst(&cap(0xBA56C), b"%1N1", &me))), (RECT, said(229905, cap(0xBA5A8)))] }];
        let recs = self.st.heap.all(57, h as u8, mad_sim::heap::ANY);
        for code in 0..10u8 {
            let Some(&i) = recs.iter().find(|&&i| self.st.heap.recs[i][4] == code) else { continue };
            let r = &self.st.heap.recs[i];
            let year = mad_sim::heap::r16(r, 5).to_string();
            let said_n = match code { 0 => 906, 1 => 907, 2 => 908, 3 => 909, 4 => 911 + (r[7] != 0) as u32, 5 => 910, 6 => 913, 7 => 914, 8 => 915, _ => 916 };
            let (pic, src) = match code {
                0 => (0xB9, assets.text(0xBA5C4)),
                1 if self.st.persons[h].spouse() != 0xFF => (0xC0, subst(&assets.text(0xBA5F4), b"%3N0", &t(&self.pref(self.st.persons[h].spouse(), 3, 0)))),
                // feast quality 0..5 at +7, table 0xB63AC (rules-42 §4, rules-56 §3)
                2 => {
                    let words = ["furchtbares", "ziemlich mäßiges", "durchschnittliches", "nettes", "wirklich gelungenes", "grandioses"];
                    (0xFF, subst(&assets.text(0xBA620), b"%s", &t(words[(r[7] as usize).min(5)])))
                }
                // concert: musicians and their grade word (0xB646C, as in the concert offer)
                3 => {
                    let grade = assets.name_table((0xB646C, 11)).get((r[8] as i8).clamp(0, 10) as usize).cloned().unwrap_or_default();
                    (0xBB, subst(&subst(&assets.text(0xBA644), b"%d", &t(&dotted(r[7]))), b"%s", &t(&grade)))
                }
                // rules-56 §2: sex at +7 picks the text (and speech 0x38F + sex), %l = year
                4 => (0xCE, assets.text(if r[7] != 0 { 0xBA700 } else { 0xBA6DC })),
                // promotion (rules-41 §2): +7 global office, +8 place; office noun by gender, the place picture
                5 => {
                    let female = self.st.persons[h].gender() & 1 == 1;
                    let noun = assets.name_table((if female { 0xB5854 } else { 0xB4378 }, 34)).get(r[7] as usize).cloned().unwrap_or_default();
                    let pic = Self::place_picture(r[8], mad_sim::career::is_church_office(r[7] as usize), self.st.persons[h].religion());
                    (pic, subst(&subst(&assets.text(if female { 0xBA6AC } else { 0xBA67C }), b"%s", &t(&noun)), b"%o", &t(self.loc(r[8]))))
                }
                6 => (0xCA, subst(&assets.text(0xBA724), b"%o", &t(self.loc(r[7])))),
                7 => (0xC9, subst(&assets.text(0xBA748), b"%o", &t(self.loc(r[7])))),
                // 8: a ransom taken instead of a raid, +7 = battle field, its landscape (rules-41 §2)
                8 => (battle::BACKGROUND[(r[7] as usize).min(4)], assets.text(0xBA770)),
                9 => (0xA3, subst(&assets.text(0xBA7AC), b"%o", &t(self.loc(r[7])))),
                _ => continue,
            };
            scenes.push(Popup::Scene { pic, boxes: vec![(RECT, said(229000 + said_n, subst(&[b"$C".to_vec(), src].concat(), b"%l", year.as_bytes())))] });
        }
        scenes.push(Popup::Scene { pic: 0xBB, boxes: vec![(RECT, subst(&cap(0xBA7E0), b"%1N0", &me))] });
        // one outro film by CONFIG 0x273 (rules-56 §4), with speech 13 (sound card, large-memory build: no music draw)
        let name = if assets.config.borrow().as_ref().is_some_and(|c| c.raw[0x273] != 0) { "OUTROB.FLC" } else { "OUTRO.FLC" };
        if let Some(mut p) = Self::film(assets, name, 10) {
            if let Popup::Film(f) = &mut p {
                f.voice = Some("0000013".into());
            }
            scenes.push(p);
        }
        scenes
    }
}
