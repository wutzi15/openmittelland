use super::*;

/// rules-73 §2: the debtors' tower waits for a mouse button only (Escape and other keys do nothing) and plays its
/// ambience once per 54.9 ms from the presentation generator: samples 0x54..0x57 at about 2 %, 0x85/0x86 at about
/// 1 % per tick, none from the game RNG.
#[test]
fn real_rules73_s2_tower_ambience() {
    let Some(assets) = test_assets() else { return };
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap() as u8;
    g.report(&assets, vec![SimEvent::Jury { person: h, guilty: 9, tower: true, last_branch: false, song: 0x0B }], vec![]);
    g.popups.pop_front();
    g.popups.pop_front();
    assert!(g.tower_waits());
    assert_eq!(g.scene_song(), Some(0x0B));
    let rng = g.st.rng;
    // 20 000 ticks of waiting (about 18 minutes) in uneven frame steps
    for k in 0..20_000 * 549 / 180 {
        g.tower_tick(17 + (k % 3) as u32);
    }
    let a = std::mem::take(&mut g.ambience);
    let short = a.iter().filter(|n| (0x54..=0x57).contains(*n)).count();
    let long = a.iter().filter(|n| (0x85..=0x86).contains(*n)).count();
    assert_eq!(short + long, a.len(), "{a:x?}");
    assert!((300..500).contains(&short) && (130..280).contains(&long), "{short} {long}");
    assert_eq!(g.st.rng, rng, "the game RNG is not drawn");
    // the wipe first (it takes no keys either)
    for _ in 0..1000 {
        g.update(&mut ctx, &Input::default(), 10);
    }
    assert!(g.reveal.is_none() && g.timers.tower.is_some());
    // keys do nothing; a mouse button ends the wait and the ambience
    for e in [Event::Key(Key::Escape), Event::Key(Key::Enter), Event::Key(Key::Char(b' '))] {
        g.update(&mut ctx, &Input { events: vec![e], ..Default::default() }, 10);
        assert!(g.tower_waits(), "{e:?}");
    }
    g.update(&mut ctx, &Input { events: vec![Event::Right(320, 240)], ..Default::default() }, 10);
    assert!(!g.tower_waits());
    g.update(&mut ctx, &Input::default(), 10);
    assert!(g.timers.tower.is_none());
}

/// The game-over words (0xBD5B0) are a caption menu with no item: the arrow, left clicks and keys do nothing, a
/// right click closes them; the bare dungeon picture then waits for a click with the wheel (live 2026-12-15,
/// `longrun/live-2026-12b/g2..g11.png`, `e1`, `e2`).
#[test]
fn real_game_over_caption_menu() {
    let Some(assets) = test_assets() else { return };
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    g.act(Action::GiveUp, &mut ctx);
    assert_eq!(g.popups.len(), 1, "the scene once");
    let boxes = |g: &Game| match g.popups.front() {
        Some(Popup::Scene { pic: 0xBA, boxes }) => boxes.len(),
        _ => 0,
    };
    let mut step = |g: &mut Game, e: Option<Event>| {
        g.update(&mut ctx, &Input { events: e.into_iter().collect(), ..Default::default() }, 10);
        g.draw(&mut crate::gfx::Frame::new(assets.palette), &assets, (300, 300))
    };
    for _ in 0..1000 {
        step(&mut g, None);
    }
    assert_eq!(boxes(&g), 2);
    assert!(matches!(step(&mut g, None), Some(Cursor::Arrow)));
    for e in [Event::Left(300, 300), Event::Left(300, 420), Event::Key(Key::Escape), Event::Key(Key::Enter), Event::Key(Key::Char(b' '))] {
        step(&mut g, Some(e));
        assert_eq!(boxes(&g), 2, "{e:?}");
    }
    step(&mut g, Some(Event::Right(300, 300)));
    assert_eq!(boxes(&g), 1);
    assert!(matches!(step(&mut g, None), Some(Cursor::Wheel(_))));
    step(&mut g, Some(Event::Key(Key::Escape)));
    assert_eq!(boxes(&g), 1);
    let n = g.update(&mut ctx, &Input { events: vec![Event::Left(300, 300)], ..Default::default() }, 10);
    assert_eq!(boxes(&g), 0);
    assert!(matches!(n, Next::Go(_)));
}

/// rules-56 §10: after a normal end the outro's last frame waits until speech 13 has run; a click does not wait.
#[test]
fn real_outro_waits_for_speech() {
    use crate::screens::Screen;
    let Some(assets) = test_assets() else { return };
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let Some(mut f) = crate::screens::film::Film::new(&assets, "OUTROB.FLC", |_| Next::Stay).map(|f| f.delay_cs(10)) else { return };
    f.hold_ms = 70_000; // longer than the film (588 frames at 100 ms)
    let none = crate::input::Input::default();
    let mut t = 0;
    while !f.done() && t < 100_000 {
        f.update(&mut ctx, &none, 1000);
        t += 1000;
    }
    assert_eq!(t, 70_000);
    let mut g = crate::screens::film::Film::new(&assets, "OUTROB.FLC", |_| Next::Stay).unwrap();
    g.hold_ms = 70_000;
    g.update(&mut ctx, &crate::input::Input { events: vec![Event::Key(crate::input::Key::Escape)], ..Default::default() }, 10);
    assert!(g.done());
}

/// A courtship year asks for a gift; refusing costs nothing (rules-05 §3).
#[test]
fn real_courtship_gift_dialog() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap();
    let (c, fee, w) = g.st.matchmaker_offer(h).expect("a candidate");
    g.st.start_courtship(h, c, fee, w);
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    g.act(Action::EndTurn, &mut ctx);
    let Some(Ask::Gift { target, .. }) = g.pending.as_ref().map(|p| p.ask.clone()) else { panic!("no gift question: {:?}", g.pending.as_ref().map(|p| &p.ask)) };
    assert_eq!(target as usize, c);
    // rules-63 §2: the turn-end lines so far come first (the bill), the menu follows in the report window
    assert!(matches!(g.popups.front(), Some(Popup::Bill(..))), "the bill before the gift menu");
    let k = g.popups.iter().position(|p| matches!(p, Popup::Choice { menu: Some(Menu::Question), .. })).expect("the gift menu");
    assert!(matches!(&g.popups[k], Popup::Choice { rect, acts, .. } if *rect == REPORT_BOX && acts.len() == 4));
    g.popups.drain(..k);
    shot(&g, &assets, "courtship_gift");
    g.act(Action::Answer(3), &mut ctx);
    // the turn-end window goes on with the menu on top (rules-63 §2; playtest: the answer vanished at once)
    assert!(matches!(g.popups.front(), Some(Popup::Report(l)) if l[0].contains("schenken") && l.len() >= 2), "{:?}", g.popups.iter().map(|p| match p { Popup::Report(l) => format!("Report {l:?}"), Popup::Choice { src, .. } => format!("Choice {}", plain(src)), Popup::Bill(..) => "Bill".into(), _ => "other".into() }).collect::<Vec<_>>());
    // its choices keep their gem bullets (playtest report)
    assert_eq!(g.popups.front().unwrap().window(&assets, &[]).unwrap().laid.items.len(), 4);
    // the chosen one stays lit (live A/B 2026-11-22)
    assert!(matches!(g.popups.front(), Some(Popup::Report(l)) if report_lit(l) == [3]));
    shot(&g, &assets, "courtship_gift_answered");
    let i = g.st.heap.find(30, h as u8, mad_sim::heap::ANY).expect("still courting");
    assert_eq!(mad_sim::heap::r32(&g.st.heap.recs[i], 4), 0, "refusing the gift is free");
}

/// The concert day is a picture with three caption boxes, each closed by a click.
#[test]
fn real_concert_scene() {
    use crate::input::Input;
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let c = (0..mad_sim::state::PERSONS).find(|&p| g.st.persons[p].used() && !g.st.persons[p].human()).unwrap() as i32;
    g.report(&assets, vec![SimEvent::PlotNote { kind: 36, id: 2, a: c, b: 300, c: 0 }], vec![]);
    assert!(matches!(g.popups.front(), Some(Popup::Scene { pic: 0xBB, boxes }) if boxes.len() == 3));
    shot(&g, &assets, "concert_scene");
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    for left in [2, 1] {
        g.update(&mut ctx, &Input { events: vec![Event::Left(10, 10)], ..Default::default() }, 0);
        assert!(matches!(g.popups.front(), Some(Popup::Scene { boxes, .. }) if boxes.len() == left));
    }
    g.update(&mut ctx, &Input { events: vec![Event::Left(10, 10)], ..Default::default() }, 0);
    assert!(g.popups.is_empty());
}

/// Death, bankruptcy, jury and wedding are picture scenes (screenshots with MAD_SHOT_DIR).
#[test]
fn real_event_scenes() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap() as u8;
    let c = (0..mad_sim::state::PERSONS).find(|&p| g.st.persons[p].used() && !g.st.persons[p].human()).unwrap() as u8;
    g.report(&assets, vec![SimEvent::Died { person: h, name: "Anna".into(), female: true, nw: 12345, epitaph: 3, heckles: vec![[1, 2, 0, 15, 1], [5, 0, 4, 1, 0]] }], vec![]);
    assert!(matches!(g.popups.pop_front(), Some(Popup::Film(_))), "the candle film comes first");
    assert!(matches!(g.popups.front(), Some(Popup::Scene { pic: 0xC7, .. })));
    shot(&g, &assets, "scene_gravestone");
    g.popups.pop_front();
    // five notary lines and the one heckle drawn after step 1 (centred, "Endlich!" in voice F, female)
    assert!(matches!(g.popups.front(), Some(Popup::Scene { pic: 0xC8, boxes }) if boxes.len() == 6 && boxes[2].0[1] == 451 && speech_of(&boxes[2].1).as_deref() == Some("F123000")));
    shot(&g, &assets, "scene_notary");
    // the notary's lines take no clicks and close by themselves (rules-17 §4.1)
    {
        let mut audio = crate::audio::Audio::new(false);
        let mut ctx = ctx_for(&assets, &mut audio);
        g.update(&mut ctx, &crate::input::Input { events: vec![Event::Left(320, 240)], ..Default::default() }, 10);
        assert!(matches!(g.popups.front(), Some(Popup::Scene { boxes, .. }) if boxes.len() == 6));
        g.update(&mut ctx, &crate::input::Input::default(), 60_000);
        assert!(matches!(g.popups.front(), Some(Popup::Scene { boxes, .. }) if boxes.len() == 5));
    }
    assert_eq!((hold_of(b"$12S$4000T$CText").map(|h| h.after), hold_of(b"$CText")), (Some(4000), None));
    // the mourners wait 2 s, then for the speech (rules-17 §4.3); the notary's last words 3.5 s without speech
    assert_eq!(hold_of(b"$2000U$0T").map(|h| (h.ms(0), h.ms(900), h.ms(2600))), Some((2000, 2000, 2600)));
    assert_eq!(hold_of(b"$3500I$2000T").map(|h| (h.ms(0), h.ms(900))), Some((5500, 2900)));
    // the testament heckle (step 5) follows the notary's last words, from the second table
    g.popups.clear();
    g.report(&assets, vec![SimEvent::Died { person: h, name: "Anna".into(), female: true, nw: 1, epitaph: 3, heckles: vec![[5, 0, 4, 1, 0]] }, SimEvent::Succession { person: h, kids: 2 }], vec![]);
    while !matches!(g.popups.front(), Some(Popup::Will(_))) {
        g.popups.pop_front().expect("the testament window");
    }
    shot(&g, &assets, "scene_will");
    let Some(Popup::Scene { boxes, .. }) = g.popups.back() else { panic!() };
    assert_eq!((boxes.len(), speech_of(&boxes[1].1).as_deref()), (2, Some("1023018")));
    g.popups.clear();
    g.report(&assets, vec![SimEvent::Trial { plaintiff: h, defendant: c, judges: [c, c, h], kind: 0, loc: 3, votes: [true, true, false] }], vec![]);
    assert!(matches!(g.popups.pop_front(), Some(Popup::Scene { pic: 0xC1, .. })));
    assert!(matches!(g.popups.front(), Some(Popup::Court { boxes, .. }) if boxes.len() == 6));
    shot(&g, &assets, "scene_court");
    if let Some(Popup::Court { boxes, .. }) = g.popups.front_mut() {
        boxes.drain(..3);
    }
    shot(&g, &assets, "scene_court_verdict");
    g.popups.pop_front();
    assert!(matches!(g.popups.front(), Some(Popup::Court { anim: Some((100, 133)), .. })));
    g.timers.court = 1800;
    shot(&g, &assets, "scene_court_anim");
    g.popups.clear();
    for (name, ask) in [
        ("auction_stairs", Ask::AuctionLine { step: 0, pic: 0xC1, kind: 0, seller: 0, winner: 0, a: 1620, b: 3, c: 0, d: 0 }),
        ("auction_catalog", Ask::AuctionCatalog { n: 0, kind: 12, pic: 0x15A, seller: h, a: 6, b: 0, c: 75, d: 0, price: 900 }),
    ] {
        g.pending = Some(Pending { cmd: None, answers: vec![], ask });
        g.open(&assets, Menu::Question);
        shot(&g, &assets, name);
        g.popups.clear();
    }
    for (name, ms) in [("auction_rest", 0), ("auction_hammer", 300)] {
        g.pending = Some(Pending { cmd: None, answers: vec![], ask: Ask::AuctionTick { lot: 0, price: 100, high: Some(1), pic: 0x160, strip: vec![(0xD6, 1, 19)], fresh: 0, blow: false, hammer: 0 } });
        g.timers.ask = ms;
        g.open(&assets, Menu::Question);
        shot(&g, &assets, name);
        g.popups.clear();
    }
    let talk = SimEvent::TrialTalk { witnesses: vec![(0, 3, 1, 2), (1, 9, 8, 7)], plea: [6, 5, 3, 2, 1, 1] };
    let charge = SimEvent::TrialCharge { evidence: 0b101 | 1 << 12, groups: vec![(0, 1, 0), (1, 2, 3)], plea: 6 };
    let money = SimEvent::TrialMoney { invested: vec![c], bribes: vec![(h, 500), (c, 0)] };
    for (level, name) in [(1, "cert2"), (2, "cert3")] {
        g.popups.clear();
        g.report(&assets, vec![SimEvent::Certificate { person: h, level }], vec![]);
        assert!(matches!(g.popups.front(), Some(Popup::Award(_))));
        shot(&g, &assets, name);
    }
    g.popups.clear();
    g.report(&assets, vec![SimEvent::TrialCosts { plaintiff: h, defendant: c, judges: [c, c, h], payer: c, amount: 240, insured: true }], vec![]);
    assert!(matches!(g.popups.front(), Some(Popup::Court { boxes, .. }) if boxes.len() == 2));
    shot(&g, &assets, "trial_costs");
    g.popups.clear();
    g.report(&assets, vec![money, charge, talk, SimEvent::Trial { plaintiff: h, defendant: c, judges: [c, c, h], kind: 0, loc: 3, votes: [true, true, false] }], vec![]);
    g.popups.pop_front();
    // charge part, one popup per witness (talking head, rules-18 §6), the rest up to the decision and verdicts
    let courts: Vec<&Popup> = g.popups.iter().collect();
    let total: usize = courts.iter().filter_map(|p| if let Popup::Court { boxes, .. } = p { Some(boxes.len()) } else { None }).sum();
    assert_eq!(total, 5 + 1 + 2 + 1 + 4 + 1 + 3 + 2 + 2 + 1 + 3 + 3 + 1);
    assert!(matches!(courts[1], Popup::Court { figures, anim: Some((0, 22)), .. } if figures.len() == 6));
    g.popups.pop_front();
    shot(&g, &assets, "scene_court_witness_charge");
    g.popups.pop_front();
    g.timers.court = 1000;
    shot(&g, &assets, "scene_court_witness");
    g.popups.clear();
    // rules-19 §4: lines before a scene are flushed ahead of it, lines after it come last
    g.report(&assets, vec![SimEvent::Fine { person: h, amount: 120 }, SimEvent::Duel { winner: c, loser: h, office_lost: true, scene: mad_sim::DuelScene { insulter: c, place: 3, answers: [0, 7], fog: 2, after: 1, taunts: vec![(0, 5, 100, 150), (1, 62, 200, 200)], fx: vec![vec![(150, 0x83), (250, 0x39)], vec![]] } }, SimEvent::Fine { person: h, amount: 120 }], vec![]);
    assert!(matches!(&g.popups[0], Popup::Report(l) if l.len() == 1));
    assert!(matches!(g.popups[3], Popup::Scene { pic: 0xD1, .. }));
    assert!(matches!(&g.popups[5], Popup::Report(l) if l.len() == 1));
    g.popups.clear();
    g.report(&assets, vec![SimEvent::Duel { winner: c, loser: h, office_lost: true, scene: mad_sim::DuelScene { insulter: c, place: 3, answers: [0, 7], fog: 2, after: 1, taunts: vec![(0, 5, 100, 150), (1, 62, 200, 200)], fx: vec![vec![(150, 0x83), (250, 0x39)], vec![]] } }], vec![]);
    // rules-22: fight bank with six captions, fog line over the animation, taunts + after-fog on the fog picture, result bank
    assert!(matches!(g.popups.front(), Some(Popup::Court { boxes, anim: None, .. }) if boxes.len() == 6));
    shot(&g, &assets, "scene_duel_open");
    g.popups.pop_front();
    assert!(matches!(g.popups.front(), Some(Popup::Court { boxes, anim: Some((0, 104)), .. }) if boxes.len() == 1));
    g.timers.court = 2000;
    shot(&g, &assets, "scene_duel_fight");
    g.popups.pop_front();
    assert!(matches!(g.popups.front(), Some(Popup::Scene { pic: 0xD1, boxes }) if boxes.len() == 3));
    assert_eq!(g.duel_fx.len(), 2, "one effect list per taunt box");
    shot(&g, &assets, "scene_duel");
    g.popups.pop_front();
    assert!(matches!(g.popups.front(), Some(Popup::Court { anim: Some((0, 18)), boxes, .. }) if boxes.len() == 2));
    g.timers.court = 1500;
    shot(&g, &assets, "scene_duel_result");
    g.popups.clear();
    g.report(&assets, vec![SimEvent::Disaster { city: 3, kind: 1, variant: 1, lost: 321, adj: 2 }, SimEvent::DisasterBranches { person: h, goods: true }, SimEvent::DisasterInsured { person: h, loss: 4000 }], vec![]);
    assert!(matches!(g.popups.front(), Some(Popup::Scene { pic: 0xC9, boxes }) if boxes.len() == 2));
    shot(&g, &assets, "scene_flood");
    g.popups.pop_front();
    assert!(matches!(g.popups.front(), Some(Popup::Scene { boxes, .. }) if String::from_utf8_lossy(&boxes[0].1).contains("321")));
    shot(&g, &assets, "scene_flood2");
    // the plague as captured on the battle save (2026-11-16): city 3 lost 1.710
    let saved = std::mem::take(&mut g.popups);
    g.report(&assets, vec![SimEvent::Disaster { city: 3, kind: 2, variant: 0, lost: 1710, adj: 0 }], vec![]);
    shot(&g, &assets, "ab_plague1");
    g.popups.pop_front();
    shot(&g, &assets, "ab_plague2");
    g.popups = saved;
    assert_eq!(g.popups.len(), 3);
    g.popups.clear();
    g.report(&assets, vec![SimEvent::Bankrupt { person: h, name: "Anna".into() }], vec![]);
    assert!(matches!(g.popups.front(), Some(Popup::Scene { pic: 0xBA, boxes }) if boxes.len() == 4));
    g.popups.clear();
    g.report(&assets, vec![SimEvent::Jury { person: h, guilty: 9, tower: true, last_branch: false, song: 0x0B }], vec![]);
    assert!(matches!(g.popups.front(), Some(Popup::Court { figures, .. }) if figures.len() == 12));
    shot(&g, &assets, "scene_jury");
    g.popups.pop_front();
    assert!(matches!(g.popups.front(), Some(Popup::Court { figures, .. }) if figures.len() <= 12));
    g.popups.pop_front();
    assert!(matches!(g.popups.front(), Some(Popup::Scene { pic: 0xB9, .. })));
    shot(&g, &assets, "scene_tower");
    g.popups.clear();
    g.report(&assets, vec![SimEvent::Feast { host: h, guests: 40, quality: 4, loc: 3, cost: 2500, food_short: false, drink_short: true }], vec![]);
    assert!(matches!(g.popups.front(), Some(Popup::Scene { pic: 0xBB, boxes }) if boxes.len() == 5));
    shot(&g, &assets, "scene_feast");
    g.popups.clear();
    // the church scenes come with the questions (rules-15 §7.1)
    g.church_before(&assets, &Ask::CanonVeto { canon: c, suitor: h, target: c });
    assert_eq!(g.popups.len(), 2, "portal, priest");
    assert!(matches!(g.popups.front(), Some(Popup::Scene { pic: 0xC0, .. })));
    g.church_after(&assets, &Ask::CanonVeto { canon: c, suitor: h, target: c }, 1);
    g.church_before(&assets, &Ask::Vows { suitor: h, target: c, canon: Some(c) });
    g.church_before(&assets, &Ask::Vows { suitor: h, target: c, canon: Some(c) });
    assert_eq!(g.popups.len(), 4, "portal, priest, no objection, priest's question once");
    assert!(matches!(g.popups.back(), Some(Popup::Scene { boxes, .. }) if boxes.len() == 1), "a declining human canon: no 0x9D1E8 (rules-57 §3)");
    g.church_before(&assets, &Ask::WeddingFeast { suitor: h, spouse: c, city: 3, prices: [4, 3, 2, 1], title: Some(3), song: 4 });
    assert!(matches!(g.popups.back(), Some(Popup::Scene { pic: 0xFF, .. })), "title line on the banquet");
    shot(&g, &assets, "scene_wedding");
    g.popups.clear();
    g.church = 0;
    // the feast verdict comes with the answer (rules-15 §7.1 step 9), the event adds nothing later
    g.church_after(&assets, &Ask::WeddingFeast { suitor: h, spouse: c, city: 3, prices: [4, 3, 2, 1], title: Some(3), song: 4 }, 0);
    assert!(matches!(g.popups.back(), Some(Popup::Scene { pic: 0xFF, boxes }) if boxes.len() == 1 && String::from_utf8_lossy(&boxes[0].1).contains("schönes Fest") || String::from_utf8_lossy(&boxes[0].1).contains("Fest")));
    let n = g.popups.len();
    g.report(&assets, vec![SimEvent::Wedding { person: h, spouse: c, title: Some(3), feast: true }], vec![]);
    assert_eq!(g.popups.len(), n, "no second feast screen after the year report");
    // no canon: the priest's call is followed by his question at once, no "Niemand scheint Einwände zu haben..."
    // (live 2026-12-15, `longrun/live-2026-12b/nm/x*.png`)
    g.popups.clear();
    g.church = 0;
    g.church_before(&assets, &Ask::Vows { suitor: h, target: c, canon: None });
    assert_eq!(g.popups.len(), 3, "portal, priest, his question");
    assert!(matches!(g.popups.back(), Some(Popup::Scene { boxes, .. }) if boxes.len() == 1));
}

/// Ours (pref `skip_trial`): Space drops the court's presentation up to the verdict; off, it does nothing.
/// The sim's state is never touched (the scene is only popups queued after the step ran).
#[test]
fn real_skip_trial() {
    let Some(assets) = test_assets() else { return };
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap() as u8;
    let c = (0..mad_sim::state::PERSONS).find(|&p| g.st.persons[p].used() && !g.st.persons[p].human()).unwrap() as u8;
    let talk = SimEvent::TrialTalk { witnesses: vec![(0, 3, 1, 2), (1, 9, 8, 7)], plea: [6, 5, 3, 2, 1, 1] };
    let charge = SimEvent::TrialCharge { evidence: 0b101 | 1 << 12, groups: vec![(0, 1, 0), (1, 2, 3)], plea: 6 };
    let money = SimEvent::TrialMoney { invested: vec![c], bribes: vec![(h, 500), (c, 0)] };
    let trial = SimEvent::Trial { plaintiff: h, defendant: c, judges: [c, c, h], kind: 0, loc: 3, votes: [true, true, false] };
    let costs = SimEvent::TrialCosts { plaintiff: h, defendant: c, judges: [c, c, h], payer: c, amount: 240, insured: true };
    let events = || vec![money.clone(), charge.clone(), talk.clone(), trial.clone(), costs.clone()];
    let space = Input { events: vec![Event::Key(Key::Char(b' '))], ..Default::default() };
    // off: Space is no click, the charge stays
    g.report(&assets, events(), vec![]);
    let before = g.st.clone();
    let n = g.popups.len();
    g.update(&mut ctx, &space, 10);
    assert!(matches!(g.popups.front(), Some(Popup::Scene { pic: 0xC1, .. })) && g.popups.len() == n);
    g.popups.clear();
    // on: the charge, the witnesses, the pleas and the votes go; the verdict animation and the costs stay
    assets.prefs.borrow_mut().skip_trial = true;
    g.report(&assets, events(), vec![]);
    shot(&g, &assets, "trial_skip_hint");
    g.update(&mut ctx, &space, 10);
    assert!(matches!(g.popups.front(), Some(Popup::Court { anim: Some((100, 133)), .. })), "{}", g.popups.len());
    assert_eq!(g.popups.len(), 2);
    assert!(matches!(g.popups.back(), Some(Popup::Court { figures, .. }) if figures.is_empty()));
    // a second Space does nothing on the verdict
    g.update(&mut ctx, &space, 10);
    assert_eq!(g.popups.len(), 2);
    assert_eq!(g.st, before);
    // the creditors' jury: wheels and seals go, the outcome stays
    g.popups.clear();
    g.report(&assets, vec![SimEvent::Jury { person: h, guilty: 9, tower: true, last_branch: false, song: 0x0B }], vec![]);
    g.update(&mut ctx, &space, 10);
    assert!(matches!(g.popups.front(), Some(Popup::Scene { pic: 0xB9, .. })) && g.popups.len() == 1);
    // the funeral: candle film, gravestone, mourners, testament and notary go; what follows stays
    g.popups.clear();
    g.popups.extend(Game::film_song(&assets, "KERZE.FLC", 9, 10));
    g.popups.push_back(Popup::Scene { pic: 0xC7, boxes: vec![([160, 150, 320, 200], b"$CHier ruht".to_vec())] });
    g.popups.push_back(Popup::Scene { pic: 0xC8, boxes: vec![([0, 0, 640, 60], b"$CNotar".to_vec())] });
    g.popups.push_back(Popup::Will(b"Testament".to_vec()));
    g.popups.push_back(Popup::Scene { pic: 0xB9, boxes: vec![([0, 400, 640, 80], b"$Cdanach".to_vec())] });
    g.update(&mut ctx, &space, 10);
    assert!(matches!(g.popups.front(), Some(Popup::Scene { pic: 0xB9, .. })) && g.popups.len() == 1);
    assets.prefs.borrow_mut().skip_trial = false;
}

/// Ours (pref `skip_lot`): Tab in the hall answers every tick of the lot at once with "nobody presses", the
/// answer a silent human gives by waiting. Two games through the same year end, one waiting the ticks out,
/// one skipping every lot, end in the same state after the same questions.
#[test]
fn real_skip_lot() {
    let Some(assets) = test_assets() else { return };
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let mut st = State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap();
    let h = st.current as usize;
    let b = st.props_of(h, mad_sim::state::KIND_BRANCH).next().unwrap();
    // an auction this year end with the human as a seller (so he attends) and a few lots
    st.heap.alloc(3, mad_sim::state::NOBODY, mad_sim::state::NONE, 0);
    st.props[b].set_trans(0, 20);
    st.props[b].set_cond(0, 90);
    st.lot_transporters(h, b, 0, 10);
    st.props[b].set_trans(1, 20);
    st.props[b].set_cond(1, 70);
    st.lot_transporters(h, b, 1, 5);
    let drive = |g: &mut Game, ctx: &mut Ctx, skip: bool| -> (Vec<Ask>, u32, u32) {
        g.sim(&assets, Command::EndTurn);
        let (mut asks, mut ticks, mut waited) = (vec![], 0, 0);
        let mut guard = 0;
        while let Some(q) = g.pending.as_ref().map(|p| p.ask.clone()) {
            guard += 1;
            assert!(guard < 5000, "{q:?}");
            while !matches!(g.popups.front(), Some(Popup::Choice { menu: Some(Menu::Question), .. })) {
                g.popups.pop_front().expect("the question window");
            }
            match q {
                Ask::AuctionTick { .. } => {
                    if asks.last() != Some(&q) {
                        asks.push(q.clone());
                    }
                    ticks += 1;
                    if skip && ticks == 1 {
                        shot(g, &assets, "auction_skip_item");
                    }
                    let input = if skip { Input { events: vec![Event::Key(Key::Tab)], ..Default::default() } } else { Input::default() };
                    let dt = if skip { 0 } else { 60_000 };
                    waited += dt;
                    g.update(ctx, &input, dt);
                }
                other => {
                    asks.push(other);
                    g.act(Action::Answer(0), ctx);
                }
            }
        }
        (asks, ticks, waited)
    };
    let mut a = Game::start(&assets, st.clone());
    a.popups.clear();
    let (asks_a, ticks_a, waited_a) = drive(&mut a, &mut ctx, false);
    assets.prefs.borrow_mut().skip_lot = true;
    let mut b = Game::start(&assets, st);
    b.popups.clear();
    let (asks_b, ticks_b, waited_b) = drive(&mut b, &mut ctx, true);
    assets.prefs.borrow_mut().skip_lot = false;
    assert!(ticks_a > 3, "{ticks_a} ticks");
    assert_eq!((ticks_a, asks_a), (ticks_b, asks_b));
    assert!(waited_a > 0 && waited_b == 0);
    assert_eq!(a.st, b.st);
    assert_eq!(a.st.rng, b.st.rng);
}

/// Divine events are message boxes (rules-12 §3.10), the tornado a larger one.
#[test]
fn real_divine_boxes() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    g.report(&assets, vec![SimEvent::Divine { kind: 0, city: 3, with: 0xFF, illness: 0 }, SimEvent::Tornado { a: 2, b: 5, n: 70, churches: [7, 4], museums: [6, 3], hospitals: [5, 2] }], vec![]);
    let rects: Vec<[i32; 4]> = g.popups.iter().filter_map(|p| if let Popup::Choice { rect, .. } = p { Some(*rect) } else { None }).collect();
    assert_eq!(rects, [[160, 100, 320, 280], [80, 80, 480, 320]]);
    assert!(!g.popups.iter().any(|p| matches!(p, Popup::Report(_) | Popup::YearReport(_))), "no report line twice");
}

/// A film inside the game plays and a click skips it.
#[test]
fn real_film_popup() {
    use crate::input::Input;
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    g.popups.extend(Game::film(&assets, "KERZE.FLC", 10));
    assert!(matches!(g.popups.front(), Some(Popup::Film(_))));
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    for _ in 0..5 {
        g.update(&mut ctx, &Input::default(), 100);
    }
    assert!(matches!(g.popups.front(), Some(Popup::Film(_))), "still playing after half a second");
    g.update(&mut ctx, &Input { events: vec![Event::Left(5, 5)], ..Default::default() }, 0);
    assert!(matches!(g.popups.front(), Some(Popup::Film(_))), "a click does not skip");
    g.update(&mut ctx, &Input { events: vec![Event::Key(crate::input::Key::Escape)], ..Default::default() }, 0);
    assert!(g.popups.is_empty());
}

/// rules-61: accepting the matchmaker's offer shows the candidate's portrait (no draw) under two click captions,
/// "Dies ist …" and the gift advice; the farewell belongs to declining only.
#[test]
fn real_matchmaker_follow_up() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    g.act(Action::Sim(Command::Matchmaker, None), &mut ctx);
    let Some(Ask::Match { target, .. }) = g.pending.as_ref().map(|p| p.ask.clone()) else { panic!("no offer") };
    g.popups.clear();
    g.act(Action::Answer(0), &mut ctx);
    shot(&g, &assets, "kupplerin_this_is");
    let Some(Popup::Court { pic: 0xBD, figures, boxes, .. }) = g.popups.front() else { panic!("{}", g.popups.len()) };
    let c = target as u16;
    let want = if g.st.persons[target as usize].gender() == 0 { 0x18B + c % 3 } else { 0x186 + c % 5 };
    assert_eq!(figures.as_slice(), &[(want, 20, 390)]);
    let texts: Vec<String> = boxes.iter().map(|b| String::from_utf8_lossy(&b.1).into_owned()).collect();
    assert_eq!((boxes[0].0, boxes[1].0), ([100, 390, 540, 90], [100, 360, 540, 120]));
    assert!(texts[0].contains("bsch, nicht wahr"), "{}", texts[0]);
    assert!(texts[1].contains("Geschenke") && !texts[1].contains("%s") && !texts[1].contains("%o"), "{}", texts[1]);
    assert_eq!(texts.len(), 2, "no farewell after accepting");
    assert!(g.st.heap.has(30, g.me().unwrap() as u8) && g.st.persons[target as usize].used());
}
