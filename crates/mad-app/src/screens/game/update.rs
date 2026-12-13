//! `Game::update` helpers: timers, audio, and input per front popup.

use super::*;

impl Game {
    /// The pointer's rest time, hover and gold highlight, and the report scroll.
    fn track_pointer(&mut self, assets: &Assets, input: &Input, click: Option<(i32, i32)>, dt_ms: u32) {
        // ours (`prefs.tooltips`): the rest time of the pointer, restarted by a move or any input
        self.tip = Rest { at: input.mouse, ms: if self.tip.at == input.mouse && input.events.is_empty() { self.tip.ms.saturating_add(dt_ms) } else { 0 } };
        match self.popups.front() {
            None => self.gold_hot = self.me().is_some() && hit(GOLD_RECT, click.unwrap_or(input.mouse)),
            Some(Popup::Map(Plot::Bribe)) => {}
            Some(_) => self.gold_hot = false,
        }
        let idx = self.popups.front().and_then(|p| p.window(assets, &[])).and_then(|w| w.item_at(click.unwrap_or(input.mouse)));
        if idx != self.hover.item {
            self.hover = Hover { item: idx, off: false };
        }
        if idx.is_some() && click.is_some() {
            self.hover.off = true;
        }
        if self.scroll.s < self.scroll.target {
            self.timers.scroll += dt_ms;
            while self.timers.scroll >= SCROLL_MS && self.scroll.s < self.scroll.target {
                self.timers.scroll -= SCROLL_MS;
                self.scroll.s = (self.scroll.s + SCROLL_STEPS[self.cfg.text_speed as usize]).min(self.scroll.target);
            }
        } else {
            self.timers.scroll = 0;
        }
    }

    /// Erträge: one harvest line per produced good, 1.5 s each, a key or right click skips it (rules-50 §3).
    /// True while a line is still being revealed.
    fn ertraege_reveal(&mut self, input: &Input, dt_ms: u32) -> bool {
        if let Some(Popup::Ertraege { prod, given, .. }) = self.popups.front() {
            let n_goods = prod.iter().filter(|p| p.1 > 0).count().min(if *given > 0 { 11 } else { 13 });
            if self.ert_reveal.0 < n_goods {
                self.ert_reveal.1 += dt_ms;
                let skip = input.events.iter().any(|e| matches!(e, Event::Right(..) | Event::Key(_)));
                if skip || self.ert_reveal.1 >= 1500 {
                    self.ert_reveal = (self.ert_reveal.0 + 1, 0);
                }
                return true;
            }
        }
        false
    }

    /// The click wait's clock and the cradle's second baby sound.
    fn tick_waits(&mut self, assets: &Assets, dt_ms: u32) {
        let key = self.wait_key();
        self.timers.wait = Clock { ms: if key == self.timers.wait.key { self.timers.wait.ms + dt_ms } else { 0 }, key };
        if self.timers.cry > 0 {
            self.timers.cry = self.timers.cry.saturating_sub(dt_ms);
            if self.timers.cry == 0 {
                self.cradle_done(assets);
            }
        }
    }

    /// A film in front runs alone; true when it took this frame.
    fn film_update(&mut self, ctx: &mut Ctx, input: &Input, dt_ms: u32) -> bool {
        // ours (`prefs.skip_trial`): Space on the funeral's candle film skips the whole funeral
        if matches!(self.popups.front(), Some(Popup::Film(_)))
            && input.events.contains(&Event::Key(Key::Char(b' ')))
            && ctx.assets.prefs.borrow().skip_trial
            && self.skip_scenes()
        {
            return true;
        }
        if let Some(Popup::Film(f)) = self.popups.front_mut() {
            if let Some(n) = f.cue.take()
                && let Some(w) = ctx.assets.sample_wav(n)
            {
                ctx.audio.play_wav(w);
            }
            if let Some(v) = f.voice.take()
                && let Some(w) = ctx.assets.speech_wav(&v)
            {
                f.hold_ms = wav_ms(&w);
                ctx.audio.play_wav(w);
            }
            f.update(ctx, input, dt_ms);
            if f.done() {
                self.popups.pop_front();
            }
            return true;
        }
        false
    }

    /// Question, clock, effect, court, election and scene box timers.
    fn tick_timers(&mut self, dt_ms: u32) {
        self.timers.ask += dt_ms;
        self.timers.clock = self.timers.clock.wrapping_add(dt_ms);
        for d in &mut self.fx_due {
            d.0 = d.0.saturating_sub(dt_ms);
        }
        self.sounds.extend(self.fx_due.iter().filter(|d| d.0 == 0).map(|d| d.1));
        self.fx_due.retain(|d| d.0 > 0);
        if matches!(self.popups.front(), Some(Popup::Court { .. })) {
            if self.court_len != self.popups.len() {
                (self.court_len, self.timers.court) = (self.popups.len(), 0);
            }
            self.timers.court += dt_ms;
        }
        if let Some(Popup::Election(el)) = self.popups.front_mut() {
            el.ms += dt_ms;
            self.timers.scene.ms += dt_ms;
            if el.steps.get(el.pos).is_some_and(|st| st.timed) && el.ms >= Elect::TIMEOUT_MS && !el.advance() {
                self.popups.pop_front();
            }
        }
        if let Some(Popup::Scene { boxes, .. } | Popup::Court { boxes, .. }) = self.popups.front() {
            let key = (self.popups.len(), boxes.len());
            if self.timers.scene.key != key {
                self.timers.scene = Clock { ms: 0, key };
            }
            self.timers.scene.ms += dt_ms;
            if hold_of(&boxes[0].1).is_some_and(|h| self.timers.scene.ms >= h.ms(self.timers.speech))
                && let Some(Popup::Scene { boxes, .. } | Popup::Court { boxes, .. }) = self.popups.front_mut()
            {
                boxes.remove(0);
                if boxes.is_empty() {
                    self.popups.pop_front();
                }
            }
        }
    }

    /// The scanline reveal of the front scene's picture; true while it runs.
    fn reveal_step(&mut self, input: &Input) -> bool {
        // the duel ground and the jury court's closing pictures open with the scanline reveal (rules-16b §8)
        // (the fog picture opens from both edges, 0x2C140; the others and the duel's result bank from the centre, 0x2C460)
        match self.popups.front() {
            Some(Popup::Scene { pic, .. } | Popup::Court { pic: pic @ 0xDD..=0xE4, .. }) if matches!(*pic, 0xD1 | 0xB8 | 0xB9 | 0xDD..=0xE4) => {
                if self.revealed != Some(*pic) && self.reveal.is_none() {
                    self.revealed = Some(*pic);
                    self.reveal = Some((*pic, crate::screens::reveal::Reveal::new((*pic as u32).wrapping_mul(2_654_435_761) ^ self.st.year as u32, 0..480, *pic == 0xD1)));
                }
            }
            _ => self.revealed = None,
        }
        if let Some((_, r)) = &mut self.reveal {
            let skip = input.events.iter().any(|e| matches!(e, Event::Left(..)));
            for _ in 0..2 {
                r.step();
            }
            if skip || r.finished() {
                self.reveal = None;
            }
            return true;
        }
        false
    }

    /// Click and queued effect samples, the front box's speech, scene and room music.
    fn play_audio(&mut self, ctx: &mut Ctx, input: &Input) {
        // clicks: left 0x42, other buttons 0x4C; queued effects; scene music
        for e in &input.events {
            match e {
                Event::Left(..) => self.sounds.push(0x42),
                Event::Right(..) => self.sounds.push(0x4C),
                _ => {}
            }
        }
        for n in std::mem::take(&mut self.sounds) {
            if let Some(w) = ctx.assets.sample_wav(n) {
                ctx.audio.play_wav(w);
            }
        }
        let want = match self.popups.front() {
            _ if self.cfg.opts & 0x80 == 0 => None,
            Some(Popup::Scene { boxes, .. } | Popup::Court { boxes, .. }) => speech_of(&boxes[0].1).map(|n| (boxes.len(), n)),
            Some(Popup::Choice { src, .. } | Popup::Award(src)) => speech_of(src).map(|n| (src.len(), n)),
            _ => None,
        };
        if want != self.spoken {
            if let Some((_, name)) = &want
                && let Some(w) = join_wavs(name.split('+').filter_map(|n| ctx.assets.speech_wav(n)).collect())
            {
                // the duel raises the speech gain by a tenth (rules-25 §2)
                let duel = self.popups.iter().any(|p| matches!(p, Popup::Scene { pic: 0xD1, .. } | Popup::Court { pic: 0xD9..=0xE4, .. }));
                // the default speech level 175 is the EXE's 160 %, one bar step (16) is 8 (rules-25 §2, rules-44 §1.2)
                let v = (SPEECH_GAIN as i32 + (self.cfg.vol[2] as i32 - 175) / 2).clamp(0, 255) as u32;
                self.timers.speech = wav_ms(&w);
                ctx.audio.play_wav(speech_gain(w, if duel { (v * 11 / 10).min(255) } else { v }));
            } else {
                self.timers.speech = 0;
            }
            // the cradle starts the first baby sound together with the narration (rules-19 §2.1 step 6)
            if let Some(Popup::Choice { menu: Some(Menu::Naming(slot)), .. }) = self.popups.front()
                && let Some(&Cradle { cry: [x, _], .. }) = self.cradles.iter().find(|c| c.slot == *slot)
                && let Some(w) = ctx.assets.speech_wav(&format!("{:07}", 14 + x))
            {
                ctx.audio.play_wav(w);
            }
            self.spoken = want;
        }
        if let Some(song) = self.scene_song() {
            ctx.audio.play_song(ctx.music_dir.as_deref(), song);
        }
        match self.room_song.take() {
            Some((song, 2)) => ctx.audio.play_song_if_idle(ctx.music_dir.as_deref(), song),
            Some((song, _)) => ctx.audio.play_song(ctx.music_dir.as_deref(), song),
            None => {}
        }
    }

    /// Input on the battle field in front; `None` when no battle is in front.
    fn battle_input(&mut self, ctx: &mut Ctx, input: &Input) -> Option<Next> {
        let Some(Popup::Battle(v)) = self.popups.front_mut() else { return None };
        v.tick();
        for n in v.take_sounds() {
            if let Some(w) = ctx.assets.sample_wav(n) {
                ctx.audio.play_wav(w);
            }
        }
        // every human side asked in this battle polls its own hotkey (two humans: rules-71 §5)
        let hotkeys: Vec<(u8, u8)> = if matches!(self.pending.as_ref().map(|q| &q.ask), Some(Ask::Tactics { .. })) {
            v.askers().into_iter().filter(|&(_, p)| self.st.persons[p as usize].human()).map(|(part, p)| (part, self.st.persons[p as usize].hotkey())).collect()
        } else {
            vec![]
        };
        let side_of = |c: u8| hotkeys.iter().find(|h| h.1.eq_ignore_ascii_case(&c)).map(|h| h.0);
        for e in &input.events {
            match *e {
                // intro captions wait for a click (rules-50 §1.2)
                Event::Left(..) | Event::Right(..) if v.caption_open() => {
                    if v.next_caption() {
                        match self.pending.as_ref().map(|q| &q.ask) {
                            Some(Ask::BattleIntro { .. } | Ask::PreFight { q: mad_sim::fight::Parley::None, .. }) => return Some(self.act(Action::Answer(0), ctx)),
                            // the last page is read: the question comes up in the window (rules-52)
                            Some(Ask::PreFight { .. } | Ask::OccupyCastle { .. }) => {
                                if let Some(k) = self.popups.iter().position(|p| matches!(p, Popup::Choice { menu: Some(Menu::Question), .. }))
                                    && let Some(p) = self.popups.remove(k)
                                {
                                    self.popups.push_front(p);
                                }
                                return Some(Next::Stay);
                            }
                            _ => {}
                        }
                    }
                }
                Event::Key(Key::Char(c)) if v.live && !v.menu_open() && !v.caption_open() && side_of(c).is_some() => {
                    self.battle_hotkey(ctx.assets, side_of(c).unwrap_or(0));
                    return Some(Next::Stay);
                }
                Event::Left(..) | Event::Right(..) if v.report_open() => v.next_report(),
                // a message over the field ("Wohlan", rules-52 §5) takes the click first: the fight starts
                // after it (live A/B 2026-11-17: one click, no skip to the fight's end under the caption)
                Event::Left(x, y) if v.overlay_open() => {
                    if let battle::Overlaid::Submit = v.click_overlay(ctx.assets, (x, y)) {
                        let a = v.answer();
                        v.close_menu();
                        return Some(self.act(Action::Answer(a), ctx));
                    }
                }
                Event::Right(..) if v.overlay_open() => v.dismiss_overlay(),
                _ if !v.done() => v.skip(),
                Event::Left(x, y) if v.menu_open() => v.click((x, y)),
                Event::Right(..) if v.menu_open() => {
                    if let battle::Overlaid::Submit = v.finish_menu() {
                        let a = v.answer();
                        v.close_menu();
                        return Some(self.act(Action::Answer(a), ctx));
                    }
                }
                Event::Key(Key::Escape) if v.menu_open() => {
                    v.close_menu();
                    return Some(self.act(Action::Answer(u32::MAX), ctx));
                }
                Event::Left(..) | Event::Right(..) | Event::Key(Key::Escape) if !v.live => {
                    self.popups.pop_front();
                    break;
                }
                _ => {}
            }
        }
        // the finished fight goes straight on to its report, no click (live A/B 2026-11-17, ship raid)
        if let Some(Popup::Battle(v)) = self.popups.front()
            && v.finished()
        {
            self.popups.pop_front();
            return Some(Next::Stay);
        }
        if let Some(Popup::Battle(v)) = self.popups.front()
            && v.live && !v.menu_open() && !v.overlay_open() && v.done() && !hotkeys.is_empty()
        {
            return Some(self.act(Action::Answer(0), ctx));
        }
        Some(Next::Stay)
    }

    /// A key while save slot `k`'s name is typed; `Some` ends the update.
    fn save_name_input(&mut self, ctx: &mut Ctx, e: Event, k: u8) -> Option<Next> {
        if self.entry.edit(e) {
            self.reopen(ctx.assets, Menu::Save);
            return None;
        }
        match e {
            Event::Key(Key::Enter) => {
                let name = std::mem::take(&mut self.entry.buf);
                self.save_edit = None;
                self.popups.pop_front();
                let _ = std::fs::create_dir_all(&ctx.assets.user_saves);
                let _ = std::fs::write(ctx.assets.user_saves.join(format!("GAME{k}.NAM")), &name);
                return Some(self.act(Action::Save(k), ctx));
            }
            Event::Key(Key::Escape) | Event::Right(..) => {
                (self.save_edit, self.entry.buf) = (None, vec![]);
                self.popups.pop_front();
            }
            _ => {}
        }
        None
    }

    /// A key while the child in `slot` is named.
    fn naming_input(&mut self, ctx: &mut Ctx, e: Event, slot: u8) {
        if self.timers.cry > 0 {
            return;
        }
        if self.entry.edit(e) {
            self.reopen(ctx.assets, Menu::Naming(slot));
            return;
        }
        if !matches!(e, Event::Key(Key::Enter)) || self.entry.buf.is_empty() {
            return;
        }
        let name: String = self.entry.buf.iter().filter_map(|&b| crate::input::from_cp437(b)).collect();
        self.st.set_name_str(slot as usize, &name);
        self.entry.buf.clear();
        // step 10: the second baby sound after the name
        if let Some(k) = self.cradles.iter().position(|c| c.slot == slot) {
            let [x, r] = self.cradles.remove(k).cry;
            if let Some(w) = ctx.assets.speech_wav(&format!("{:07}", 14 + (x + 1 + r) % 5)) {
                self.timers.cry = wav_ms(&w).max(1);
                ctx.audio.play_wav(w);
                return;
            }
        }
        self.cradle_done(ctx.assets);
    }

    /// An event for the popup in front; `Some` ends the update.
    fn popup_input(&mut self, ctx: &mut Ctx, e: Event) -> Option<Next> {
        let pos = match e {
            Event::Left(x, y) => (x, y),
            // A sim question must be answered; it cannot be closed.
            Event::Right(..) if let Some(a) = self.pending.as_ref().and_then(|p| right_click_answer(&p.ask, matches!(self.popups.front(), Some(Popup::Choice { menu: Some(Menu::Question), .. })))) => {
                return Some(self.act(Action::Answer(a), ctx));
            }
            Event::Right(..) | Event::Key(Key::Escape) if matches!(self.popups.front(), Some(Popup::Choice { menu: Some(Menu::Question), .. })) => return None,
            // the vote must be made: no way out of the election screen at a prompt (playtest report)
            Event::Right(..) | Event::Key(Key::Escape) if matches!(self.popups.front(), Some(Popup::Election(el)) if el.steps.get(el.pos).is_some_and(|st| st.ask)) => return None,
            // elsewhere on the election screen a right click turns the step like a left click
            Event::Right(x, y) if matches!(self.popups.front(), Some(Popup::Election(_))) => (x, y),
            Event::Right(..) | Event::Key(Key::Escape) => {
                self.popups.pop_front();
                return None;
            }
            _ => return None,
        };
        if let Some(&Popup::Map(plot)) = self.popups.front() {
            if let Some(l) = self.map_hit(ctx.assets, pos).filter(|&l| l <= 13) {
                self.reopen(ctx.assets, Menu::Tree(plot, l, false));
            }
            return None;
        }
        // ours (`prefs.skip_trial`): a click on a candidate line before the human's open prompt runs up to it
        // and votes at once (the original ends the candidate list or a vote with that click)
        if let Some(Popup::Election(el)) = self.popups.front()
            && ctx.assets.prefs.borrow().skip_trial
            && self.live_vote(el)
            && let Some(k) = el.line_at(pos)
        {
            // on the prompt, so the finished election goes on after it (`continue_with`)
            if let Some(Popup::Election(el)) = self.popups.front_mut() {
                el.pos = el.steps.len() - 1;
            }
            return Some(self.act(Action::Answer(k as u32), ctx));
        }
        let win = self.popups.front().and_then(|p| p.window(ctx.assets, &[]));
        let scrolled = matches!(self.popups.front(), Some(Popup::Report(_) | Popup::YearReport(_) | Popup::Chronicle(_))) && self.scroll_on(ctx.assets);
        match self.popups.front_mut() {
            Some(Popup::Election(el)) => {
                if el.steps.get(el.pos).is_some_and(|st| st.ask) {
                    // the human elector clicks a candidate line (step 4); the vote goes to the sim
                    let k = el.line_at(pos);
                    if let Some(k) = k.filter(|_| matches!(self.pending.as_ref().map(|p| &p.ask), Some(Ask::Vote { .. }))) {
                        return Some(self.act(Action::Answer(k as u32), ctx));
                    }
                    if self.pending.is_none() && !el.advance() {
                        self.popups.pop_front();
                    }
                } else if !el.advance() {
                    self.popups.pop_front();
                }
            }
            Some(Popup::Scene { pic, boxes } | Popup::Court { pic, boxes, .. }) => {
                if *pic == 0xD1
                    && let Some(fx) = self.duel_fx.pop_front()
                {
                    self.fx_due.extend(fx.into_iter().map(|(ms, id)| (ms as u32, id)));
                }
                boxes.remove(0);
                if boxes.is_empty() {
                    self.popups.pop_front();
                }
            }
            Some(Popup::Report(_) | Popup::YearReport(_) | Popup::Chronicle(_)) if scrolled => {}
            Some(Popup::Choice { acts, .. }) => {
                let acts = acts.clone();
                let n = self.click_form(ctx, win.as_ref().unwrap(), &acts, pos);
                if !matches!(n, Next::Stay) {
                    return Some(n);
                }
            }
            _ => drop(self.popups.pop_front()),
        }
        None
    }
}

impl Screen for Game {
    fn update(&mut self, ctx: &mut Ctx, input: &Input, dt_ms: u32) -> Next {
        self.release_held();
        ctx.audio.set_volumes(self.cfg.vol[1], self.cfg.vol[0]);
        self.scroll_sync(ctx.assets);
        let click = input.events.iter().find_map(|e| if let Event::Left(x, y) = e { Some((*x, *y)) } else { None });
        self.track_pointer(ctx.assets, input, click, dt_ms);
        if self.ertraege_reveal(input, dt_ms) {
            return Next::Stay;
        }
        self.tick_waits(ctx.assets, dt_ms);
        if self.film_update(ctx, input, dt_ms) {
            return Next::Stay;
        }
        self.tick_timers(dt_ms);
        if self.reveal_step(input) {
            return Next::Stay;
        }
        self.play_audio(ctx, input);
        if let Some(n) = self.battle_input(ctx, input) {
            return n;
        }
        // ours: an auto-repeat only steps number fields; whether other items repeat depends on handlers
        // that wait for release, documented only for the castle order editor (rules-26 §7)
        if let Some(n) = self.auction_input(ctx, input) {
            return n;
        }
        let rep = (input.repeat && self.repeatable(ctx.assets, input.mouse)).then_some(Event::Left(input.mouse.0, input.mouse.1));
        for e in input.events.iter().chain(rep.iter()) {
            if matches!(self.popups.front(), Some(Popup::Choice { menu: Some(Menu::Question), .. })) && matches!(self.pending.as_ref().map(|q| &q.ask), Some(Ask::AuctionCatalog { .. } | Ask::AuctionLine { .. } | Ask::AuctionRefused { .. })) {
                // a catalogue page, hall line or refusal box is turned by a click
                if matches!(e, Event::Left(..) | Event::Key(Key::Enter)) {
                    self.skip_lot = None;
                    return self.act(Action::Answer(0), ctx);
                }
                // ours (`prefs.skip_lot`): Tab on the lot's intro line skips the lot that follows
                if matches!(e, Event::Key(Key::Tab)) && ctx.assets.prefs.borrow().skip_lot && matches!(self.pending.as_ref().map(|q| &q.ask), Some(Ask::AuctionLine { step: 1, .. })) {
                    self.skip_lot = Some(0xFF);
                    return self.act(Action::Answer(0), ctx);
                }
                continue;
            }
            if let (Some(k), Some(Popup::Choice { menu: Some(Menu::Save), .. })) = (self.save_edit, self.popups.front()) {
                if let Some(n) = self.save_name_input(ctx, *e, k) {
                    return n;
                }
                continue;
            }
            if let Some(Popup::Choice { menu: Some(Menu::Naming(slot)), .. }) = self.popups.front() {
                let slot = *slot;
                self.naming_input(ctx, *e, slot);
                continue;
            }
            // the castle order strip is part of the castle screen, not a modal window: clicks outside it,
            // and a right click, go to the screen (A/B: Info, expansion, recruiting)
            if let (Some(Popup::Choice { rect, menu: Some(Menu::Orders(_)), .. }), true) = (self.popups.front(), self.popups.len() == 1) {
                let outside = match *e {
                    Event::Left(x, y) => !hit(*rect, (x, y)),
                    Event::Right(..) | Event::Key(Key::Escape) => true,
                    _ => false,
                };
                if outside {
                    // windows opened from the screen go in front of the strip; the seal ring toggles it
                    let n = self.handle_room_event(ctx, *e);
                    if !matches!(self.room, Some(Room::Burg(_))) {
                        self.popups.retain(|p| !matches!(p, Popup::Choice { menu: Some(Menu::Orders(_)), .. }));
                    } else if self.popups.len() > 1 && matches!(self.popups.front(), Some(Popup::Choice { menu: Some(Menu::Orders(_)), .. })) {
                        // a window queued behind the strip goes in front of it
                        let s = self.popups.pop_front().unwrap();
                        self.popups.insert(1, s);
                    }
                    if !matches!(n, Next::Stay) {
                        return n;
                    }
                    continue;
                }
            }
            // ours (`prefs.skip_trial`): Space drops the court's presentation up to the verdict
            if matches!(*e, Event::Key(Key::Char(b' '))) && ctx.assets.prefs.borrow().skip_trial && self.skip_scenes() {
                continue;
            }
            if let Some(Popup::Scene { boxes, .. } | Popup::Court { boxes, .. }) = self.popups.front()
                && hold_of(&boxes[0].1).is_some()
            {
                continue;
            }
            // ours (`prefs.shortcuts`): 1-9 click the n-th bullet of the open menu (number fields do not count)
            if let Event::Key(Key::Char(c @ b'1'..=b'9')) = *e
                && ctx.assets.prefs.borrow().shortcuts
                && let Some(Popup::Choice { acts, .. }) = self.popups.front()
            {
                let acts = acts.clone();
                let k = tips::nth_bullet(&acts, (c - b'1') as usize);
                if let Some(k) = k
                    && let Some(w) = self.popups.front().and_then(|p| p.window(ctx.assets, &[]))
                {
                    let r = w.item_rect(k);
                    let n = self.click_form(ctx, &w, &acts, (r.x + r.w / 2, r.y + r.h / 2));
                    if !matches!(n, Next::Stay) {
                        return n;
                    }
                }
                continue;
            }
            if !self.popups.is_empty() {
                if let Some(n) = self.popup_input(ctx, *e) {
                    return n;
                }
                continue;
            }
            let n = self.handle_room_event(ctx, *e);
            if !matches!(n, Next::Stay) {
                return n;
            }
        }
        // nobody left: the credits without the box and the save (0x4DA50, rules-38 §6)
        if self.me().is_none() && self.popups.is_empty() {
            return self.credits(ctx);
        }
        if self.kontor_left && self.room.is_none() && self.popups.is_empty() {
            (self.kontor_left, self.entered) = (false, false);
        }
        if self.popups.is_empty() && !self.entered {
            // §9.2: entering the Kontor rolls its song from the game RNG, at turn start and after every return from
            // the rooms of rules-39 §4
            self.entered = true;
            self.sim(ctx.assets, Command::KontorView);
        }
        Next::Stay
    }

    fn draw(&self, frame: &mut Frame, assets: &Assets, mouse: (i32, i32)) -> Option<Cursor> {
        let c = self.draw_screen(frame, assets, mouse);
        if self.room == Some(Room::Handel) && self.branch.is_none() && self.popups.is_empty() && assets.prefs.borrow().sell_all {
            // gold lettering on the sea, like the game's own hover labels
            let src = [b"$g$L".as_slice(), &t(assets.prefs.borrow().tr("Verkaufen", "Sell all"))].concat();
            let (x, y) = rooms::SELL_ALL_AT;
            text::draw(frame, &assets.font, &text::layout(&assets.font, &src, &[], &[], 640 - x, &[]), x - text::INSET, y - text::INSET);
        }
        if let Some(lines) = self.office_tip(assets, mouse) {
            tips::draw_lines(frame, assets, &lines, (mouse.0 + 14, mouse.1 + 22));
        } else if let Some(tip) = self.tooltip(assets, mouse) {
            if assets.prefs.borrow().tip_line {
                tips::draw_bar(frame, assets, &tip, mouse);
            } else {
                tips::draw_tip(frame, assets, &tip, mouse);
            }
        }
        // the wheel of wait_click: 16 frames, one per BIOS tick (~55 ms), restarted by every wait (rules-41 §3)
        match (c, self.timers.wait.key) {
            (Some(_), Some(_)) => Some(Cursor::Wheel((self.timers.wait.ms / 55 % 16) as u8)),
            _ => c,
        }
    }
}

/// The answer a right click gives question `q`, if any; `in_window`: its question window is in front.
fn right_click_answer(q: &Ask, in_window: bool) -> Option<u32> {
    use mad_sim::fight::Parley;
    match q {
        // a right click declines the lender's offer and the director candidates (live A/B 2026-11-14/15);
        // other questions need an answer
        Ask::LoanOffer { .. } => Some(1),
        Ask::PickDirector { .. } => Some(u8::MAX as u32),
        // the donation menu: a right click is "Nichts" (rules-38 §2.3 step 3, `choose` returns last + 1)
        Ask::Building { .. } => Some(5),
        // rules-52: a right click is "Niemals" (0), withdraw (1), "Genug" (0), stay out (2)
        Ask::PreFight { q, .. } if in_window => Some(match q { Parley::Attack { .. } => 1, Parley::Side { .. } => 2, _ => 0 }),
        _ => None,
    }
}
