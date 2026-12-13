use super::*;

/// rules-73 §4: the trade map is built again after a branch screen and rolls its music group 0x19 (one `rand(9)`)
/// each time; leaving a branch opened from elsewhere draws nothing.
#[test]
fn real_rules73_s4_map_rebuild_music() {
    let Some(assets) = test_assets() else { return };
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let b = g.st.props_of(g.me().unwrap(), mad_sim::state::KIND_BRANCH).next().unwrap();
    let esc = Input { events: vec![Event::Key(Key::Escape)], ..Default::default() };
    for (room, draws) in [(Some(Room::Handel), 1), (None, 0)] {
        (g.room, g.branch) = (room, Some(b));
        g.update(&mut ctx, &Input::default(), 10);
        let mut want = g.st.rng;
        for _ in 0..draws {
            want.n(9);
        }
        g.update(&mut ctx, &esc, 10);
        assert_eq!((g.branch, g.room, g.st.rng), (None, room, want));
    }
}

/// rules-73 §3.3: the defender pressed first, the attacker second in the same activation (questions 7 and 6): the
/// defender's menu is answered first and held back, the attacker's question is asked next, then both answers go to
/// the sim in its own order.
#[test]
fn real_rules73_s3_3_press_order() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.tactic_back = Some(6);
    let mut answers = vec![0, 0, 0, 0, 0, 0, 0, 0x21];
    g.tactic_answer(&mut answers);
    assert_eq!((answers.len(), g.tactic_stop.clone(), g.tactic_held), (6, vec![6], Some(0x21)));
    answers.push(0x13);
    g.tactic_answer(&mut answers);
    assert_eq!(answers[6..], [0x13, 0x21]);
    assert_eq!((g.tactic_back, g.tactic_held), (None, None));
    // nothing queued: the answer stands alone
    g.tactic_answer(&mut answers);
    assert_eq!(answers.len(), 8);
}

/// rules-50 §1.1: raid captions (codes 0..3) name the shipment's two places in line 1 and leave no `%`.
#[test]
fn raid_intro_captions() {
    let Some(assets) = test_assets() else { return };
    let g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    let intro = mad_sim::fight::Intro { loc: 0, to: 7, attacker: 1, defender: 2, troop: 1, called_off: false };
    for code in 0..4 {
        let caps: Vec<String> = g.battle_captions(&assets, code, intro).iter().map(|c| String::from_utf8_lossy(&c.1).into_owned()).collect();
        assert_eq!(caps.len(), 4);
        assert!(caps.iter().all(|c| !c.contains('%')), "{caps:#?}");
        assert!(caps[0].contains("zwischen") && caps[0].contains("Waldstein"), "{caps:#?}");
        assert!(caps[3].contains("uber"), "troop word: {caps:#?}");
    }
}

/// rules-56 §7: 0xBBA98 has no `$W`; the next `$P` clears it unseen.
#[test]
fn prefight_page_without_wait_is_dropped() {
    let Some(assets) = test_assets() else { return };
    let g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    let p = mad_sim::WArg::P(g.me().unwrap() as u8);
    let (pages, rest) = g.prefight_pages(&assets, &[(0xBBA98, vec![p.clone()]), (0xBBAE0, vec![p])]);
    let all: Vec<u8> = pages.iter().flat_map(|c| c.1.clone()).chain(rest).collect();
    let s = String::from_utf8_lossy(&all);
    assert!(!s.contains("freut sich") && s.contains("eilen"), "{s}");
}

/// Live A/B of the battle intro on the `mkbattle … fight` save (`MAD_BATTLE_SAVE`; skipped without it): the end of
/// the turn opens the castle field with intro line 1 over the defenders.
#[test]
fn real_battle_save_intro() {
    let Some(assets) = test_assets() else { return };
    let Some(data) = std::env::var_os("MAD_BATTLE_SAVE").and_then(|p| std::fs::read(p).ok()) else { return };
    let mut st = State::from_game_dat(&data, 1).unwrap();
    st.szenario = assets.read("SZENARIO.DAT").unwrap();
    let mut g = Game::start(&assets, st);
    g.popups.clear();
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    g.act(Action::EndTurn, &mut ctx);
    assert!(matches!(g.pending.as_ref().map(|p| &p.ask), Some(Ask::BattleIntro { .. })));
    shot_at(&g, &assets, "bs_intro1", (320, 300));
    // click through the four captions, then the ransom offer and the attack question follow (capture f5..f7)
    for k in 0..12 {
        if !matches!(g.pending.as_ref().map(|p| &p.ask), Some(Ask::BattleIntro { .. })) {
            break;
        }
        g.update(&mut ctx, &crate::input::Input { events: vec![Event::Left(320, 300)], ..Default::default() }, 0);
        if k == 0 {
            shot_at(&g, &assets, "bs_intro2", (320, 300));
        }
    }
    shot_at(&g, &assets, "bs_after_intro", (320, 300));
}

/// A human camp attacks every castle and camp at turn end (rules-07 §4 type-51 orders). Each
/// sim question parks the command; answering re-runs it from the saved state until it
/// completes, and every fight ends in a battle report.
#[test]
fn real_battle_questions_replay() {
    use mad_sim::state::{KIND_CAMP, KIND_CASTLE, PROPS};
    let Some(assets) = test_assets() else { return };
    let mut st = State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap();
    st.szenario = assets.read("SZENARIO.DAT").unwrap();
    let mut g = Game::start(&assets, st);
    g.popups.clear();
    let h = g.me().unwrap();
    let camp = (0..PROPS).find(|&p| g.st.props[p].kind() == KIND_CAMP).unwrap();
    g.st.props[camp].set_owner(h as u8);
    let targets: Vec<usize> = (0..PROPS).filter(|&p| matches!(g.st.props[p].kind(), KIND_CASTLE | KIND_CAMP) && p != camp).collect();
    // the first attack is always called off (rules-50 §2: rand(200) <= 199)
    g.st.props[targets[0]].set_b3(199);
    for &tp in &targets {
        let r = g.st.heap.alloc(51, h as u8, camp as u8, 1).unwrap();
        g.st.heap.recs[r][4] = g.st.props[tp].loc() - 14;
        g.st.heap.recs[r][5..9].fill(250);
    }
    // the player must survive the turn end (troop bill, life) to watch the fights
    g.st.persons[h].set_cash_raw(50_000_000);
    g.st.persons[h].set_life(60);
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    g.act(Action::EndTurn, &mut ctx);
    let (mut asked, mut tactics, mut intros, mut called_off, mut prefights) = (0, 0, 0, 0, 0);
    while let Some(p) = &g.pending {
        assert!(has_dialog(&p.ask));
        if let Ask::BattleIntro { code, intro, .. } = p.ask {
            // rules-50 §1: four captions over the defender-only field, which does not play on under them
            intros += 1;
            let Some(Popup::Battle(v)) = g.popups.front() else { panic!("the field opens with the captions") };
            let (caps, pos) = v.captions();
            let caps: Vec<String> = caps.iter().map(|c| plain(c).replace([NL, HALF], "")).collect();
            assert_eq!((caps.len(), pos), (4, 0), "{caps:#?}");
            assert!(caps.iter().all(|c| !c.contains('%')), "{caps:#?}");
            let place = g.loc(intro.loc).to_string();
            assert_eq!(caps[0], format!("{}{place}...", if code == 4 { "Burg " } else { "Räuberlager " }));
            let last = match (code, intro.called_off) {
                (4, true) => "von einem Angriff abzusehen.",
                (_, true) => "das Räubernest bleibt verborgen.",
                (4, false) => "greifen an...",
                _ => "wird angegriffen!",
            };
            assert!(caps[3].ends_with(last) && (intro.called_off || caps[3].contains("Räuber")), "{caps:#?}");
            called_off += intro.called_off as usize;
            if intros == 1 {
                shot(&g, &assets, "battle_intro");
            }
            for k in 0..4 {
                for _ in 0..20 {
                    g.update(&mut ctx, &Input::default(), 10);
                }
                let Some(Popup::Battle(v)) = g.popups.front() else { unreachable!() };
                assert_eq!((v.captions().0.len(), v.captions().1), (4 - k, 0), "caption {k} waits for a click");
                g.update(&mut ctx, &Input { events: vec![Event::Left(320, 240)], ..Default::default() }, 0);
            }
            assert!(!matches!(&g.pending, Some(p) if matches!(p.ask, Ask::BattleIntro { .. }) && p.answers.len() < intros), "the last click answers");
            continue;
        }
        if let Ask::Tactics { .. } = p.ask {
            // the tactic menu is the battlefield and opens only on the hotkey (rules-44 §2): pressed during the
            // first activation, it opens when that activation ends; the menu is shot, then everyone keeps his tactic
            tactics += 1;
            assert_eq!(matches!(g.popups.front(), Some(Popup::Battle(v)) if v.menu_open()), tactics == 2, "ask {tactics}");
            if tactics == 1 {
                // the hotkey while the first activation is on screen: the fight is computed again up to its end
                let Ask::Tactics { part, .. } = p.ask else { unreachable!() };
                g.battle_hotkey(&assets, part);
                continue;
            }
            if tactics == 2 {
                shot(&g, &assets, "tactic_intro");
                let Some(Popup::Battle(v)) = g.popups.front_mut() else { unreachable!() };
                assert!(v.overlay_open(), "the first menu opens with the message box");
                assert!(matches!(v.click_overlay(&assets, (10, 10)), battle::Overlaid::None) && !v.overlay_open());
                // right click with the confirmation on asks "Seid Ihr zufrieden?"; Nein returns to the menu
                v.confirm = true;
                assert!(matches!(v.finish_menu(), battle::Overlaid::None) && v.overlay_open());
                shot(&g, &assets, "tactic_satisfied");
                let Some(Popup::Battle(v)) = g.popups.front_mut() else { unreachable!() };
                v.dismiss_overlay();
                v.confirm = false;
                assert!(matches!(v.finish_menu(), battle::Overlaid::Submit));
                shot(&g, &assets, "tactic_menu");
                // a click on the first group moves it to its next allowed tactic; the answer says so
                let Some(Popup::Battle(v)) = g.popups.front_mut() else { unreachable!() };
                let before = v.answer();
                v.click(v.group_pos(0));
                assert_ne!(v.answer(), before, "click cycles the tactic");
                let mut frame = crate::gfx::Frame::new(assets.palette);
                let pos = v.group_pos(0);
                v.draw(&mut frame, &assets, pos);
                if let Ok(dir) = std::env::var("MAD_SHOT_DIR") {
                    crate::gfx::write_screenshot(&format!("{dir}/tactic_hover.png"), &frame).unwrap();
                }
                v.click(v.group_pos(0)); // cycle on; tactics 0 -> next -> ... answer stays valid
                v.close_menu();
            }
            g.act(Action::Answer(0), &mut ctx);
            continue;
        }
        if let Ask::PreFight { q, .. } = &p.ask {
            // rules-52: the pages wait for clicks over the field, then the question comes up in the window
            let (q, at) = (q.clone(), p.answers.len());
            prefights += 1;
            let mut pages = vec![];
            while g.pending.as_ref().is_some_and(|p| p.answers.len() == at)
                && let Some(Popup::Battle(v)) = g.popups.front()
                && v.caption_open()
            {
                pages.push(plain(&v.captions().0[0]));
                if prefights == 1 {
                    shot(&g, &assets, "prefight_page");
                }
                g.update(&mut ctx, &Input { events: vec![Event::Left(320, 240)], ..Default::default() }, 0);
            }
            if prefights == 1 {
                // a computer defender's first line (2882/2883/2886) before 3069
                assert!(pages.first().is_some_and(|p| ["bietet Euch", "lacht höhnisch", "letzte Anweisungen"].iter().any(|w| p.contains(w))), "{pages:#?}");
                assert!(matches!(q, mad_sim::fight::Parley::Attack { .. }), "{q:?}");
            }
            if q != mad_sim::fight::Parley::None {
                let Some(Popup::Choice { src, menu: Some(Menu::Question), .. }) = g.popups.front() else { panic!("the question after the pages") };
                if let mad_sim::fight::Parley::Attack { .. } = q {
                    assert!(plain(src).contains("soll der Angriff stattfinden?"), "{}", plain(src));
                }
                shot(&g, &assets, &format!("prefight{prefights}"));
                // 0: fight, "Genug", the attacker's side
                g.act(Action::Answer(0), &mut ctx);
            }
            continue;
        }
        // the occupy question comes after the report's first page over the field (rules-59 §2)
        if let Some(Ask::OccupyCastle { .. }) = g.pending.as_ref().map(|p| &p.ask)
            && let Some(Popup::Battle(v)) = g.popups.front()
        {
            assert!(v.caption_open() && plain(&v.captions().0[0]).contains("Nach einer langen Schlacht"));
            g.update(&mut ctx, &Input { events: vec![Event::Left(320, 240)], ..Default::default() }, 0);
        }
        // the open dialog is the question and cannot be skipped
        assert!(matches!(g.popups.front(), Some(Popup::Choice { menu: Some(Menu::Question), .. })));
        asked += 1;
        shot(&g, &assets, &format!("question{asked}"));
        g.act(Action::Answer(0), &mut ctx);
    }
    let texts: Vec<String> = g.popups.iter().map(|p| match p { Popup::Report(l) | Popup::YearReport(l) => l.join(" | "), Popup::Choice { src, .. } => String::from_utf8_lossy(src).into_owned(), _ => "<screen>".into() }).collect();
    assert!(intros >= 2 && called_off >= 1 && prefights >= 1, "{intros} intros, {called_off} called off, {prefights} pre-fight");
    assert!(tactics >= 3, "hotkey stop, menu, then the held last question: {tactics}");
    assert!(asked >= 1, "an overwhelming attack conquers and asks to occupy: {texts:#?}");
    // the report pages wait in the finished battle views (rules-59 §0)
    let reports = g.popups.iter().filter(|p| matches!(p, Popup::Battle(v) if v.report_pages().iter().any(|s| s.windows(9).any(|w| w == b"Bezahlung")))).count();
    assert!(reports >= 1, "battle reports: {reports}, questions: {asked}");
    shot(&g, &assets, "battle_report");
    let mut views = 0;
    while let Some(Popup::Battle(v)) = g.popups.iter_mut().find(|p| matches!(p, Popup::Battle(_))) {
        views += 1;
        v.seek(0);
        let sounds = v.all_sounds();
        assert!(sounds.iter().all(|&n| (0x31..=0x5F).contains(&n)), "{sounds:?}");
        assert!(!sounds.is_empty(), "a fight makes some noise");
        let n = v.frames();
        for k in [0, n / 4, n / 2, n - 1] {
            v.seek(k);
            let mut frame = crate::gfx::Frame::new(assets.palette);
            v.draw(&mut frame, &assets, (630, 470));
            if let Ok(dir) = std::env::var("MAD_SHOT_DIR") {
                crate::gfx::write_screenshot(&format!("{dir}/fight{views}_{k}.png"), &frame).unwrap();
            }
        }
        let i = g.popups.iter().position(|p| matches!(p, Popup::Battle(_))).unwrap();
        g.popups.remove(i);
    }
    assert!(views >= 1 && tactics >= 1, "a human battle brings its playback and its tactic menu: {views} {tactics} {asked}");
    std::fs::remove_dir_all(&assets.user_saves).ok();
}
