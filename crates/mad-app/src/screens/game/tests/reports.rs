use super::*;
use super::super::report::pack_pages;

/// rules-55 §10: at a turn start the certificate charter follows the Erträge window.
#[test]
fn real_certificate_after_ertraege() {
    let Some(assets) = test_assets() else { return };
    let ps: Vec<_> = [3].map(mad_sim::world::HumanSetup::test).into_iter().collect();
    let mut g = Game::start(&assets, State::new_game(7, 3, &ps).unwrap());
    let h = g.me().unwrap() as u8;
    g.popups.clear();
    g.report(&assets, vec![SimEvent::TurnStart { person: h, year: 1601 }, SimEvent::Certificate { person: h, level: 1 }], vec![]);
    let at = |f: fn(&Popup) -> bool| g.popups.iter().position(f).unwrap();
    assert!(at(|p| matches!(p, Popup::Ertraege { .. })) < at(|p| matches!(p, Popup::Award(_))));
}

/// Mission success replays the first history entry per code, each on its picture, then congratulates.
#[test]
fn real_mission_success_scenes() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    let h = g.me().unwrap();
    g.st.history(h, 4, 1, 0);
    g.st.history(h, 6, 3, 0);
    g.st.history(h, 5, 16, 10);
    let scenes = g.mission_success_scenes(&assets, h);
    let pics: Vec<u16> = scenes.iter().map(|s| if let Popup::Scene { pic, .. } = s { *pic } else { 0 }).collect();
    assert_eq!(pics, vec![0xBB, 0xCE, 0x193 + 10, 0xCA, 0xBB, 0]);
    if let Popup::Scene { boxes, .. } = &scenes[2] {
        let s = String::from_utf8_lossy(&boxes[0].1).into_owned();
        assert!(!s.contains("%s") && !s.contains("%o") && s.contains("Kanzler von"), "{s}");
    }
    assert!(matches!(scenes.last(), Some(Popup::Film(f)) if f.song.is_none() && f.voice.as_deref() == Some("0000013")), "the outro ends it, spoken");
}

/// The banner of the turn-end windows before a question shows the title awarded at the start of the settlement
/// (rules-19 §4 step 1; live A/B 2026-11-22 "Bürger anna"), although the state is still the old one.
#[test]
fn real_early_title_in_banner() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap();
    g.st.year = 1601; // rules-03 §2.1: title 1 comes in 1601
    let (c, fee, w) = g.st.matchmaker_offer(h).expect("a candidate");
    g.st.start_courtship(h, c, fee, w);
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    assert!(g.person_name(h as u8).starts_with("Herr "), "{}", g.person_name(h as u8));
    g.act(Action::EndTurn, &mut ctx);
    assert!(matches!(g.pending.as_ref().map(|p| &p.ask), Some(Ask::Gift { .. })), "{:?}", g.pending.as_ref().map(|p| &p.ask));
    assert_eq!(g.st.persons[h].title(), 0, "the state is still the old one");
    assert!(g.person_name(h as u8).starts_with("Bürger "), "{}", g.person_name(h as u8));
    let banner = g.banner_text(b"Ereignisse");
    assert!(banner.windows(7).any(|w| w == b"B\x81rger "), "{}", String::from_utf8_lossy(&banner));
    g.act(Action::Answer(3), &mut ctx);
    if g.pending.is_none() {
        assert!(g.turn_end.early_title.is_none());
        assert_eq!(g.st.persons[h].title(), 1);
    }
    assert!(g.person_name(h as u8).starts_with("Bürger "), "{}", g.person_name(h as u8));
}

/// rules-21 §2.2 (live A/B 2026-11-22): the continue question of a human's siege is printed into the turn-end
/// window and its answer line follows under it.
#[test]
fn real_siege_continue_in_report() {
    let Some(assets) = test_assets() else { return };
    for seed in 1..40 {
        let mut st = State::new_game(seed, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap();
        let h = st.current as usize;
        let army = st.cities[4].population() / 5 + 1;
        let i = st.heap.alloc(25, h as u8, mad_sim::state::NONE, 3).unwrap();
        st.heap.recs[i][4] = 4;
        mad_sim::heap::w16(&mut st.heap.recs[i], 5, army as u16);
        let mut g = Game::start(&assets, st);
        g.popups.clear();
        let mut audio = crate::audio::Audio::new(false);
        let mut ctx = ctx_for(&assets, &mut audio);
        g.act(Action::EndTurn, &mut ctx);
        if !matches!(g.pending.as_ref().map(|p| &p.ask), Some(Ask::ContinueSiege { .. })) {
            continue;
        }
        let k = g.popups.iter().position(|p| matches!(p, Popup::Choice { rect, .. } if *rect == REPORT_BOX)).expect("question in the report window");
        g.popups.drain(..k);
        g.act(Action::Answer(0), &mut ctx);
        assert!(matches!(g.popups.front(), Some(Popup::Report(l)) if report_lit(l) == [0] && l.iter().any(|x| x.contains("fortgesetzt"))));
        return;
    }
    panic!("no seed asked the continue question");
}

/// A sub-plot question after the gift in one turn end (rules-13, rules-63 §2): the gift reaction is shown before
/// the plot dialog, the dialog sits in the report window, and its answer prints under the dialog (playtest report:
/// the answer landed under the gift menu).
#[test]
fn real_subplot_after_gift_keeps_order() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap();
    let (c, fee, w) = g.st.matchmaker_offer(h).expect("a candidate");
    g.st.start_courtship(h, c, fee, w);
    // the inventor (type 32) asks at counter 3; allocated after the courtship, it comes later in the record pass
    g.st.heap.alloc(32, h as u8, mad_sim::state::NONE, 4).unwrap();
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    g.act(Action::EndTurn, &mut ctx);
    assert!(matches!(g.pending.as_ref().map(|p| &p.ask), Some(Ask::Gift { .. })));
    let k = g.popups.iter().position(|p| matches!(p, Popup::Choice { menu: Some(Menu::Question), .. })).unwrap();
    g.popups.drain(..k);
    g.act(Action::Answer(0), &mut ctx);
    assert!(matches!(g.pending.as_ref().map(|p| &p.ask), Some(Ask::Plot { kind: 32, .. })), "{:?}", g.pending.as_ref().map(|p| &p.ask));
    // first the window with the gift menu and its reaction, then the plot dialog in the report window
    let text = |p: &Popup| match p { Popup::Report(l) => l.iter().map(|x| plain(&report_src(std::slice::from_ref(x)))).collect::<Vec<_>>().join("|"), Popup::Choice { src, .. } => plain(src), _ => String::new() };
    let shown: Vec<String> = g.popups.iter().map(text).collect();
    let gift = shown.iter().position(|s| s.contains("schenken")).expect("gift window");
    let plot = g.popups.iter().position(|p| matches!(p, Popup::Choice { rect, menu: Some(Menu::Question), .. } if *rect == REPORT_BOX)).expect("plot dialog in the report window");
    assert!(gift < plot && shown[gift].contains(" ist "), "{shown:?}");
    let dialog = shown[plot].clone();
    g.popups.drain(..plot);
    shot(&g, &assets, "subplot_question");
    // a dialog longer than the window shows its last choice (rules-63 §2.3; playtest: it sat under the roll)
    let w = g.popups[0].window(&assets, &[]).unwrap();
    let last = w.item_rect(w.laid.items.len() - 1);
    assert!(last.y + last.h <= REPORT_BOX[1] + REPORT_BOX[3], "last choice at {}", last.y);
    g.act(Action::Answer(1), &mut ctx);
    // one turn-end window: gift menu, reaction, the inventor's dialog, the refusal (0xAA202) under it
    let after: Vec<String> = g.popups.iter().map(text).collect();
    let refusal = plain(&assets.text(0xAA202));
    let r = after.iter().find(|s| s.contains(&refusal[..20])).expect("refusal line");
    let at = |x: &str| r.find(x).unwrap_or_else(|| panic!("{x} missing in {r}"));
    assert!(dialog.contains("schenken") && at("schenken") < at(" ist ") && at(" ist ") < at("Erfinder") && at("Erfinder") < at(&refusal[..20]), "{r}");
    let k = g.popups.iter().position(|p| text(p).contains(&refusal[..20])).unwrap();
    g.popups.drain(..k);
    // it opens where the dialog's window ended, not at the top
    g.scroll_sync(&assets);
    assert!(g.scroll.s > 0, "continued window starts at the top");
    shot(&g, &assets, "subplot_after_gift");
}

/// The year-end chronicle popup (option Geschichtsschreibung) quotes the year's EXE entry.
#[test]
fn real_chronicle_table() {
    let Some(assets) = test_assets() else { return };
    let g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    let text = |y: usize| String::from_utf8_lossy(&assets.text(g.tables.chronicle[y - 1600])).into_owned();
    assert!(text(1600).contains("Ostindische"), "{}", text(1600));
    assert!(text(1603).contains("Elisabeth"), "{}", text(1603));
    assert!(text(1699).contains("Karlowitz"), "{}", text(1699));
}

/// rules-42 §1: a long report scrolls (no paging): a click lets the next window of lines in, scrolled up 8 px a step;
/// clicks during the scroll do nothing; the last click closes it.
#[test]
fn real_report_scrolls() {
    use crate::input::Input;
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    g.popups.push_back(Popup::Report((0..30).map(|i| format!("Zeile {i} des Berichts.")).collect()));
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let click = Input { events: vec![Event::Left(300, 300)], ..Default::default() };
    g.update(&mut ctx, &Input::default(), 10);
    assert_eq!((g.scroll.s, g.scroll.target), (0, 0));
    g.update(&mut ctx, &click, 0);
    assert!(g.scroll.target > 0 && g.scroll.s == 0);
    g.update(&mut ctx, &Input::default(), 3 * SCROLL_MS);
    assert_eq!(g.scroll.s, 3 * SCROLL_STEPS[g.cfg.text_speed as usize]);
    shot(&g, &assets, "report_scrolling");
    g.update(&mut ctx, &click, 0);
    assert_eq!(g.scroll.s, 3 * SCROLL_STEPS[g.cfg.text_speed as usize], "a click while scrolling is ignored");
    let mut n = 0;
    while !g.popups.is_empty() {
        g.update(&mut ctx, &Input::default(), 10_000);
        g.update(&mut ctx, &click, 0);
        n += 1;
        assert!(n < 10);
    }
    assert_eq!(n, 2, "30 lines: three views (11, 23, 30 lines), then close");
}

/// Exit events carry the player's name (the person is cleared by then) and use the EXE texts.
#[test]
fn real_exit_lines() {
    let Some(assets) = test_assets() else { return };
    let g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    let line = |e: &SimEvent| g.describe(&assets, e).unwrap().replace(HL, "");
    let line_none = |e: &SimEvent| g.describe(&assets, e).is_none();
    let cards = line(&SimEvent::Cards { mine: 18, theirs: 20, x: 5 });
    assert!(cards.contains("18") && cards.contains("20") && cards.contains("verloren"), "{cards}");
    let sg = line(&SimEvent::SiegeGoesOn { city: 3, besieger: g.me().unwrap() as u8 });
    assert!(sg.contains("Belagerung") && !sg.contains('%'), "{sg}");
    let me = g.me().unwrap() as u8;
    let ill = line(&SimEvent::Fate { person: me, kind: 19, amount: 0, city: 0xFF, aux: [3, 0xFF], with: 0xFF });
    assert!(ill.contains("Krankheit") && !ill.contains('%'), "{ill}");
    let sur = line(&SimEvent::BranchSurcharge { emperor: 2, percent: 14, amount: 9000 });
    assert!(sur.contains("Ferdinand II.") && sur.contains("14%") && sur.contains("9.000"), "{sur}");
    let bl = line(&SimEvent::BlackmailEnded { by: me });
    assert!(bl.contains("erpressen") && !bl.contains("%1"), "{bl}");
    // a markup line (`RAW`, then the lit mark): back to text
    let won = plain(&line(&SimEvent::SiegeWon { besieger: me, city: 3, choice: 2, tribute: (1500, 4) }).chars().skip(2).map(|c| c as u8).collect::<Vec<_>>());
    assert!(won.contains("Lösegeld") && won.contains("3.000") && won.contains("1.500") && won.contains("aufgelöst") && !won.contains('%'), "{won}");
    let lost = line(&SimEvent::TransporterLost { owner: me, kind: 1, dest: 3 });
    assert!(lost.contains("Riff") && !lost.contains('%'), "{lost}");
    let off = line(&SimEvent::OffCourse { owner: me, kind: 2, old: 1, new: 4 });
    assert!(off.contains("Winde") && !off.contains('%'), "{off}");
    let doc = line(&SimEvent::Health { level: 11 });
    assert!(doc.contains("Testament") && doc.contains("Arzt") && !doc.contains('%'), "{doc}");
    let built = line(&SimEvent::ResidenceOrdered { branch: 0, cost: 900, kind: 0, word: 0x5003, years: 2 });
    assert!(built.contains("errichtet") && !built.contains('%'), "{built}");
    let sb = line(&SimEvent::SeizedBranch { prop: 0, city: 2, redirect: Some(4) });
    assert!(sb.contains("Niederlassung") && sb.contains("zurückkehren") && !sb.contains('%'), "{sb}");
    let sr = line(&SimEvent::SeizedResidence { city: 2, word: 0x5003, site: true });
    assert!(sr.contains("Baustelle") && !sr.contains('%'), "{sr}");
    let arr = line(&SimEvent::SiegeArrives { city: 3, besieger: me, army: 1234 });
    assert!(arr.contains("1.234") && arr.contains("Toren") && !arr.contains('%'), "{arr}");
    let spy = line(&SimEvent::SpyNotified { owner: me, target: me, film: false });
    assert!(spy.contains("Beweise") && !spy.contains('%'), "{spy}");
    let rl = line(&SimEvent::Relief { city: 3, ok: true, besieger: g.me().unwrap() as u8, owner: g.me().unwrap() as u8, pop: 4000, song: 7 });
    assert!(rl.contains("Aufeinandertreffen") && rl.contains("4.000") && !rl.contains('%'), "{rl}");
    let tor = line(&SimEvent::Tornado { a: 2, b: 5, n: 70, churches: [7, 4], museums: [6, 3], hospitals: [5, 2] });
    assert!(!tor.contains('%') && tor.contains("36") && tor.len() > 60, "{tor}");
    for (k, i) in [(45u8, 0u8), (45, 1), (45, 2), (38, 0), (38, 1), (38, 2), (37, 0), (37, 1), (37, 2), (46, 0), (46, 1), (46, 2), (46, 3), (46, 4), (34, 0), (34, 1), (34, 2), (34, 3), (33, 0), (33, 1), (33, 2), (49, 0), (49, 1), (49, 2), (49, 3), (40, 0), (44, 0), (44, 1), (44, 2), (44, 3), (32, 0), (39, 0), (47, 0), (47, 1), (48, 0), (48, 1), (48, 2), (48, 3)] {
        let n = line(&SimEvent::PlotNote { kind: k, id: i, a: 3, b: 2 | 300 << 8, c: 1 });
        assert!(!n.contains('%') && n.len() > 15, "{k}/{i}: {n}");
    }
    // answer reactions and follow-ups (rules-13 §2, §3.1): each id has its own text, none falls back to Debug
    let mut seen = std::collections::HashSet::new();
    for (k, i) in [
        (4u8, 0u8), (4, 1), (32, 1), (32, 2), (32, 3), (32, 4), (32, 5), (32, 6), (32, 7), (33, 3), (33, 4), (33, 5), (33, 6),
        (34, 4), (34, 5), (34, 6), (34, 7), (36, 3), (36, 4), (36, 5), (37, 3), (37, 4), (38, 3), (38, 4), (38, 5), (38, 6), (38, 7),
        (38, 8), (38, 9), (38, 10), (38, 11), (38, 12), (39, 1), (39, 2), (39, 3), (40, 1), (40, 2), (40, 3), (40, 4), (42, 0), (42, 1),
        (42, 2), (42, 3), (42, 4), (42, 5), (42, 6), (43, 0), (43, 1), (43, 2), (43, 3), (44, 4), (44, 5), (45, 3), (45, 4), (45, 5), (46, 5),
        (46, 6), (46, 7), (46, 8), (47, 2), (47, 3), (48, 4), (49, 4), (49, 5), (49, 6), (49, 7),
    ] {
        let n = line(&SimEvent::PlotNote { kind: k, id: i, a: 3, b: 2, c: 1 });
        assert!(!n.contains('%') && !n.contains("PlotNote") && n.len() > 15, "{k}/{i}: {n}");
        assert!(seen.insert(n.clone()), "{k}/{i} repeats: {n}");
    }
    let deal = line(&SimEvent::PlotNote { kind: 43, id: 2, a: 3, b: 2, c: 0 });
    assert!(deal.contains("2 weitere") && deal.contains("zufrieden"), "{deal}");
    let built = line(&SimEvent::PlotNote { kind: 32, id: 7, a: 3, b: 2, c: 0 });
    assert!(built.contains("3 Flugmaschinen. Eine Flugmaschine"), "{built}");
    assert!(line(&SimEvent::SubPlot { person: 0, kind: 41, step: 0xFF }).contains("Grabung"));
    assert!(line_none(&SimEvent::SubPlot { person: 0, kind: 41, step: 3 }));
    assert!(line(&SimEvent::PlayerOut { person: 0, name: "Anna".into(), no_kids: true }).contains("keine Kinder"));
    assert!(line(&SimEvent::PlayerOut { person: 0, name: "Anna".into(), no_kids: false }).contains("Erzbistum"));
    assert!(line_none(&SimEvent::AllPlayersOut));
    let h = g.me().unwrap() as u8;
    assert!(line(&SimEvent::Tip { kind: 1, a: 0, b: 0, loc: 0 }).contains("Wohnsitz"));
    assert!(line(&SimEvent::Tip { kind: 4, a: 2, b: 0, loc: 3 }).contains("Füßen"));
    let f = line(&SimEvent::Fate { person: 0, kind: 9, amount: 321, city: 0xFF, aux: [0xFF; 2], with: 0xFF });
    assert!(f.contains("321") && !f.contains('%'), "{f}");
    let f = line(&SimEvent::Fate { person: 0, kind: 31, amount: 0, city: 3, aux: [0xFF; 2], with: 0xFF });
    assert!(f.contains("Dach") && !f.contains('%'), "{f}");
    let f = line(&SimEvent::Fate { person: 0, kind: 45, amount: 0, city: 0xFF, aux: [2, 3], with: 0xFF });
    assert!(!f.contains('%') && f.contains('>'), "{f}");
    for (k, a) in [(0, [2, 0]), (1, [2, 0]), (2, [3, 0]), (3, [3, 0]), (4, [3, 5]), (4, [3, 0x85])] {
        let w = line(&SimEvent::WorldFate { kind: k, aux: a });
        assert!(!w.contains('%') && w.len() > 20, "{w}");
    }
    assert_eq!(g.wform(&assets, 1, 5 | (100 << 8) | 0x20), "Eure prächtige Villa mit Park");
    for k in [85, 86, 94, 95] {
        let f = line(&SimEvent::Fate { person: 0, kind: k, amount: 0, city: 15, aux: [0xFF; 2], with: g.me().unwrap() as u8 });
        assert!(!f.contains('%') && f.len() > 20, "{k}: {f}");
    }
    for k in [65, 72, 73, 77] {
        let f = line(&SimEvent::Fate { person: 0, kind: k, amount: 90, city: 0xFF, aux: [3, 2], with: 0xFF });
        assert!(!f.contains('%') && f.len() > 20, "{k}: {f}");
    }
    for k in [21, 50, 54] {
        let f = line(&SimEvent::Fate { person: 0, kind: k, amount: 90, city: 4, aux: [1, 0], with: 0xFF });
        assert!(!f.contains('%') && f.len() > 20, "{k}: {f}");
    }
    for k in [5, 25, 35] {
        let f = line(&SimEvent::Fate { person: 0, kind: k, amount: 40, city: 3, aux: [4, 1], with: 0xFF });
        assert!(!f.contains('%') && f.len() > 20, "{k}: {f}");
    }
    let f = line(&SimEvent::Fate { person: 0, kind: 64, amount: g.me().unwrap() as i32, city: 3, aux: [2, 0], with: 1 });
    assert!(!f.contains('%') && f.contains("durch"), "{f}");
    for k in [82, 87, 98, 99, 17, 18] {
        let f = line(&SimEvent::Fate { person: 0, kind: k, amount: 9, city: 15, aux: [1, 2], with: 0xFF });
        assert!(!f.contains('%') && f.len() > 20, "{k}: {f}");
    }
    for k in [56, 61, 62, 63, 66, 67, 68] {
        let f = line(&SimEvent::Fate { person: 0, kind: k, amount: 4, city: 2, aux: [3, 0], with: 1 });
        assert!(!f.contains('%') && f.len() > 20, "{k}: {f}");
    }
    assert_eq!(g.transporters(&assets, 4, 3, 0), "Eure 3 Karren");
    let c = (0..mad_sim::state::PERSONS).find(|&p| g.st.persons[p].used() && !g.st.persons[p].human() && g.st.persons[p].idx() != 15).unwrap() as u8;
    for k in [0, 1, 2, 4, 5, 6, 7, 9, 10] {
        let d = line(&SimEvent::Divine { kind: k, city: 3, with: 0xFF, illness: 2 });
        assert!(!d.contains('%') && d.len() > 15, "{k}: {d}");
    }
    let d = line(&SimEvent::Divine { kind: 3, city: 3, with: c, illness: 0 });
    assert!(d.contains("Umnachtung") && !d.contains('%'), "{d}");
    for k in [4, 24, 32, 47, 51, 57, 75] {
        let f = line(&SimEvent::Fate { person: 0, kind: k, amount: 50, city: 3, aux: [0xFF; 2], with: g.me().unwrap() as u8 });
        assert!(!f.contains('%') && f.len() > 20, "{k}: {f}");
    }
    let c1 = line(&SimEvent::Contest { discipline: 0, good: 3, fee: 40, winners: vec![c, g.me().unwrap() as u8], city: 2, judge: c, first: true, last: true });
    assert!(c1.contains("Platz") && c1.contains("160") && !c1.contains('%'), "{c1}");
    assert!(line(&SimEvent::ContestStart { city: 0, judge: 0, cancelled: true }).contains("abgesagt"));
    assert!(line(&SimEvent::ContestStart { city: 2, judge: g.me().unwrap() as u8, cancelled: false }).contains("Wertungsrichter"));
    let c2 = line(&SimEvent::Contest { discipline: 1, good: 3, fee: 40, winners: vec![], city: 2, judge: c, first: false, last: false });
    assert!(c2.contains("nicht ausreichend"), "{c2}");
    let m = line(&SimEvent::MistressDemand { person: g.me().unwrap() as u8, amount: 55 });
    assert!(m.contains("55") && (m.contains("tresse") || m.contains("Geliebter")) && !m.contains('%'), "{m}");
    let gs = line(&SimEvent::Gossip { person: c, text: 1 });
    assert!(gs.contains("Geliebten") && !gs.contains('%'), "{gs}");
    let sab = line(&SimEvent::Sabotage { saboteur: c, target: h, kind: 2, loc: 14, damage: 777, film: false, rival: false });
    assert!(sab.contains("Saboteure") && sab.contains("777") && !sab.contains('%'), "{sab}");
    let sab = line(&SimEvent::Sabotage { saboteur: c, target: h, kind: 0, loc: 3, damage: 777, film: false, rival: true });
    assert!(sab.contains("Gegenspieler, gelingt") && !sab.contains('%'), "{sab}");
    for (sentence, word) in [(0u8, "7 Stunden"), (5, "Amt")] {
        let v = line(&SimEvent::Verdict { defendant: c, guilty: true, sentence, fine: 0, office: (3, 6) });
        assert!(v.contains(word) && !v.contains('%'), "{v}");
    }
    let ins = line(&SimEvent::Insulted { insulter: h, target: c, rolls: [3, 1, 2, 5] });
    assert!(ins.contains("Satisfaktion") && ins.contains("Markt") && !ins.contains('%'), "{ins}");
    let gr = line(&SimEvent::GiftReaction { target: c, word: 10 });
    assert!(gr.contains("ernst meint") && !gr.contains('%'), "{gr}");
    for (taken, joined) in [(9, 4), (5, 0), (2, 1)] {
        let castle = (0..mad_sim::state::PROPS).find(|&p| g.st.props[p].kind() == mad_sim::state::KIND_CASTLE).unwrap() as u8;
        let pl = line(&SimEvent::Prisoners { person: h, prop: castle, taken, joined });
        assert!(!pl.contains('%') && pl.contains("Burg"), "{pl}");
    }
    let el = line(&SimEvent::Election { loc: 13, seat: 8, candidates: vec![c], votes: vec![], winner: c, kind: 2, rivals: vec![0xFF], privileged: true, religion: 0 });
    assert!(el.contains("Privilegs") && !el.contains('%'), "{el}");
    let sab = line(&SimEvent::Sabotage { saboteur: c, target: h, kind: 0, loc: 3, damage: 777, film: false, rival: false });
    assert!(sab.contains("Saboteuren gelingt") && !sab.contains('%'), "{sab}");
    let toll = line(&SimEvent::CastleIncome { castle: 0, amount: 600, gross: 1000, share: 250, vogt: 150, vogt_by: c });
    assert!(toll.contains("1.000") && toll.contains("250") && toll.contains("150") && !toll.contains('%'), "{toll}");
    let due = line(&SimEvent::LoanDue { lender: c, amount: 4321 });
    assert!(due.contains("4.321") && (due.contains("seinen") || due.contains("ihren")) && !due.contains('%'), "{due}");
    // converted lines: EXE texts, no `%` and no Debug text (rules-12 §3.7, rules-05, rules-04b §3.6)
    let el = line(&SimEvent::Election { loc: 3, seat: 6, candidates: vec![c, h], votes: vec![(c, h)], winner: h, kind: 0, rivals: vec![h, 0xFF], privileged: false, religion: 0 });
    assert!(el.contains("stimmt für...") && el.contains("Gegenspieler") && !el.contains('%') && !el.contains('{'), "{el}");
    for e in [
        SimEvent::Fine { person: h, amount: 50 },
        SimEvent::ChildDied { parent: h, age: 3, name: "Hans".into(), female: false },
        SimEvent::CourtshipFailed { person: h, target: c, reason: 1 },
        SimEvent::OfficeIncome { amount: 5 },
    ] {
        let l = line(&e);
        assert!(!l.contains('%') && !l.contains('{') && l.len() > 15, "{l}");
    }
    // shown elsewhere or not at all (rules-23 §1, rules-27 §2, rules-12 §3.9, rules-16)
    for e in [
        SimEvent::Arrived { branch: 0, good: 1, qty: 5 },
        SimEvent::Produced { branch: 0, good: 1, amount: 5 },
        SimEvent::Title { person: c, title: 2, city: 1, song: 0, awarder: 0xFF },
        SimEvent::Wedding { person: c, spouse: h, title: None, feast: false },
        SimEvent::Certificate { person: h, level: 1 },
        SimEvent::Fate { person: h, kind: 14, amount: 0, city: 3, aux: [0; 2], with: 0xFF },
        SimEvent::Fate { person: h, kind: 41, amount: 0, city: 3, aux: [0; 2], with: 0xFF },
    ] {
        assert!(line_none(&e), "{e:?}");
    }
    // plain spaces inside person references: the original breaks lines there (live A/B)
    assert!(g.pref(c, 5, 5).contains(" in ") && !g.pref(c, 5, 5).contains('\u{a0}'), "{}", g.pref(c, 1, 5));
}

/// A report is drawn on the desk background with the "Ereignisse" banner (screenshot with MAD_SHOT_DIR).
#[test]
fn real_report_window() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    g.popups.push_back(Popup::Report(vec!["Ihr zahlt Eure jährliche Geldstrafe von 120 Talern.".into(), "Euer Sohn Hans ist verstorben.".into()]));
    shot(&g, &assets, "report_window");
    // consecutive events are separated by a blank line: their texts end with `$N$N` (live A/B 2026-11-22)
    g.popups.clear();
    let me = g.me().unwrap() as u8;
    g.report(&assets, vec![SimEvent::Fine { person: me, amount: 120 }, SimEvent::Fine { person: me, amount: 130 }, SimEvent::BlackmailEnded { by: me }], vec![]);
    assert!(matches!(g.popups.front(), Some(Popup::Report(l)) if l.len() == 3 && l[0].ends_with(&format!("{NL}{NL}"))), "{:?}", g.popups.front().map(|p| matches!(p, Popup::Report(_))));
    shot(&g, &assets, "report_blank_lines");
    g.popups.clear();
    g.report(&assets, vec![SimEvent::Bill { wages: 0, troops: 0, robbers: 0, means: 0, transport: 0, toll: 0, directors: 0, tax: 0, tithe: 0, spies: 0, saboteurs: 0, interest: 0, insurance: 0, cash: 0 }], vec![]);
    shot(&g, &assets, "report_nothing");
    g.popups.clear();
    let mut body = assets.text(0x89AB8);
    body.truncate(body.len() - 4);
    let head = assets.text(0xBA880)[4..].to_vec();
    g.popups.push_back(Popup::Chronicle([head, b"$C".to_vec(), body].concat()));
    shot(&g, &assets, "chronicle1");
    assert!(g.scroll_on(&assets), "the 1600 chronicle overflows the window");
    g.scroll.s = g.scroll.target;
    assert!(g.scroll.s > 0);
    shot(&g, &assets, "chronicle2");
    // rules-44 §3: the next-year list, plural for the seat groups, singular otherwise
    let src = g.next_elections(&assets, &[(13, 8), (4, 7), (4, 5), (4, 0)]);
    let txt = plain(&src);
    assert!(txt.contains("neu gew") && txt.contains("Priester in") && txt.contains("Ratsherren in") && txt.contains("Der "), "{txt}");
    g.popups.clear();
    g.popups.push_back(Popup::Chronicle(src));
    shot(&g, &assets, "next_elections");
    g.popups.clear();
    g.report(&assets, vec![SimEvent::Herald { song: 0x0E }], vec![]);
    shot(&g, &assets, "herald");
    assert_eq!(g.scene_song(), Some(0x0E));
    g.herald_song = None;
    let me = g.me().unwrap() as u8;
    for (title, name) in [(1, "award1"), (2, "award2"), (5, "award5")] {
        g.popups.clear();
        g.report(&assets, vec![SimEvent::Title { person: me, title, city: 3, song: 7, awarder: 0xFF }], vec![]);
        assert!(matches!(g.popups.front(), Some(Popup::Award(_))), "{:?}", g.popups.iter().map(|p| match p { Popup::Report(l) => l.join("|"), Popup::Bill(..) => "bill".into(), Popup::Award(_) => "award".into(), _ => "other".into() }).collect::<Vec<_>>());
        shot(&g, &assets, name);
    }
    // shown before a question (`early_title` already set, the state not yet committed) the certificate still names
    // the person with the old title (live 2026-12-15: "dass Ihr, Herr anna, Euch fortan >Bürger< nennen dürft")
    g.popups.clear();
    assert_eq!(g.st.persons[me as usize].title(), 0);
    let old = g.pref(me, 1, 1);
    g.turn_end.early_title = Some((me as usize, 1));
    assert_ne!(g.pref(me, 1, 1), old);
    g.report(&assets, vec![SimEvent::Title { person: me, title: 1, city: 3, song: 7, awarder: 0xFF }], vec![]);
    let Some(Popup::Award(src)) = g.popups.front() else { panic!("no certificate") };
    assert!(plain(src).contains(&format!("Ihr, {old},")), "{}", plain(src));
    assert_eq!(g.turn_end.early_title, Some((me as usize, 1)));
    g.turn_end.early_title = None;
    g.popups.clear();
    g.popups.clear();
    g.report(&assets, vec![SimEvent::YearEnd { year: 1601 }], vec![]);
    shot(&g, &assets, "year_nothing");
    g.popups.clear();
    g.report(&assets, vec![SimEvent::Bill { wages: 281, troops: 0, robbers: 0, means: 412, transport: 0, toll: 0, directors: 0, tax: 0, tithe: 0, spies: 0, saboteurs: 0, interest: 0, insurance: 0, cash: 0 }], vec![]);
    assert!(matches!(g.popups.front(), Some(Popup::Bill(..))));
    shot(&g, &assets, "bill_page");
    g.popups.clear();
    g.popups.push_back(Popup::YearReport(vec!["Im Frieden von Karlowitz findet der große Türkenkrieg sein Ende.".into()]));
    shot(&g, &assets, "year_report_window");
    assert!(matches!(g.popups.front(), Some(Popup::YearReport(_))));
    // rules-45 §1: the denunciation, actor and victim highlighted (live A/B: red on the parchment)
    let me = g.me().unwrap() as u8;
    let cs: Vec<u8> = (0..mad_sim::state::PERSONS as u8).filter(|&p| g.st.persons[p as usize].used() && !g.st.persons[p as usize].human() && g.st.persons[p as usize].has_office()).take(2).collect();
    let den = g.describe(&assets, &SimEvent::WorldText { text: 0xBFCFC, args: vec![mad_sim::WArg::P(cs[0]), mad_sim::WArg::P(me), mad_sim::WArg::P(cs[1])] }).unwrap();
    assert!(den.starts_with(HL) && den.matches(HL).count() == 2 && den.contains("schw"), "{den:?}");
    g.popups.clear();
    g.popups.push_back(Popup::YearReport(vec![den]));
    shot(&g, &assets, "year_denounce");
}

/// rules-42 §1 step 3, rules-63 §2.3: the report lines before a question wait for a click only once they and the
/// menu overflow the window; a short window goes straight on to the menu.
#[test]
fn real_short_window_before_question() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    let gift = Ask::Gift { target: 1, prices: [100, 200, 300], names: [0, 1, 2] };
    for (n, kept) in [(2, false), (30, true)] {
        g.popups.clear();
        g.turn_end.window = (0..n).map(|i| format!("Zeile {i} vor der Frage.")).collect();
        g.popups.push_back(Popup::Report(g.turn_end.window.clone()));
        g.pending = Some(Pending { cmd: None, answers: vec![], ask: gift.clone() });
        g.open(&assets, Menu::Question);
        assert_eq!(g.popups.iter().any(|p| matches!(p, Popup::Report(_))), kept, "{n} lines");
        assert!(matches!(g.popups.back(), Some(Popup::Choice { rect, .. }) if *rect == REPORT_BOX));
        if !kept {
            shot(&g, &assets, "short_window_question");
        }
    }
}

/// The Produktion page with more goods than rows (rules-38 §8): 8 rows left, 5 right, then "Weiteres".
#[test]
fn real_ertraege_overflow() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let prod: Vec<(u8, u32)> = (0..15u8).map(|k| (k, 100 + 37 * k as u32)).collect();
    g.popups.push_back(Popup::Ertraege { prod, exports: Some(12345), given: 0 });
    g.ert_reveal = (99, 0);
    shot(&g, &assets, "ertraege_full");
    // live A/B (1601 Erträge of the 1600 capture): 174 Wolle, nothing exported
    g.popups.clear();
    g.popups.push_back(Popup::Ertraege { prod: vec![(3, 174)], exports: None, given: 0 });
    g.ert_reveal = (0, 0);
    shot(&g, &assets, "ertraege_harvest");
    // rules-50 §3: the harvest line waits 1.5 s, then the row replaces it
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    g.update(&mut ctx, &crate::input::Input::default(), 1000);
    assert_eq!(g.ert_reveal, (0, 1000));
    g.update(&mut ctx, &crate::input::Input::default(), 600);
    assert_eq!(g.ert_reveal.0, 1);
    shot(&g, &assets, "ertraege_ab");
}

/// Ours: the Chronik pages pack entries of varying height greedily, one entry at least per page.
#[test]
fn log_pages_pack() {
    assert_eq!(pack_pages([1, 2, 3, 1, 5, 1].into_iter(), 4), vec![0..2, 2..4, 4..5, 5..6]);
    assert_eq!(pack_pages([9].into_iter(), 4), vec![0..1]);
    assert!(pack_pages(std::iter::empty(), 4).is_empty());
}

/// Kreditbuch lines per formats §10.2: the EXE sentence, the year highlighted with at most 2 years left.
#[test]
fn real_kreditbuch_lines() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap();
    let c = (0..mad_sim::state::PERSONS).find(|&p| g.st.persons[p].used() && !g.st.persons[p].human()).unwrap() as u8;
    for (years, amount) in [(5u8, 12000u32), (2, 3000), (7, 450), (4, 80000)] {
        let i = g.st.heap.alloc(56, h as u8, 0xFF, years).unwrap();
        let r = &mut g.st.heap.recs[i];
        r[4] = c;
        mad_sim::heap::w32(r, 5, amount);
        r[9] = 8;
    }
    g.room = Some(Room::Kreditbuch);
    shot(&g, &assets, "kreditbuch");
    let d = g.room_def(&assets, Room::Kreditbuch);
    assert!(rooms::kreditbuch_ok(&d));
    // four loans: two per page, all "Kredit tilgen" icons on the book
    let xs: Vec<i32> = d.hots.iter().map(|h| h.rect[0]).collect();
    assert!(xs.len() == 4 && xs[..2].iter().all(|&x| x < 320) && xs[2..].iter().all(|&x| x > 320) && d.hots.iter().all(|h| h.rect[1] + h.rect[3] <= 480), "{:?}", d.hots.iter().map(|h| h.rect).collect::<Vec<_>>());
}

/// Hot seat: the rest of a turn-end report after a question keeps the ended turn's player in the banner and his
/// cash after the bill; the next player's windows show the next player.
#[test]
fn real_report_banner_follows_owner() {
    let Some(assets) = test_assets() else { return };
    let ps = [mad_sim::world::HumanSetup { name: "Hinz".into(), ..mad_sim::world::HumanSetup::test(3) }, mad_sim::world::HumanSetup { name: "Kunz".into(), hotkey: b'b', ..mad_sim::world::HumanSetup::test(4) }];
    let mut g = Game::start(&assets, State::new_game(7, 3, &ps).unwrap());
    let a = g.me().unwrap();
    let b = (0..g.st.persons.len()).find(|&p| p != a && g.st.persons[p].human()).unwrap();
    g.popups.clear();
    (g.turn_of, g.st.current, g.turn_end.pending_cash) = (Some(a), b as u8, Some(1234));
    g.report(&assets, vec![SimEvent::Fine { person: a as u8, amount: 120 }, SimEvent::TurnStart { person: b as u8, year: 1600 }], vec![]);
    (g.turn_of, g.turn_end.pending_cash) = (None, None);
    assert!(matches!(g.popups.front(), Some(Popup::Report(_))));
    let banner = plain(&g.banner_text(b"x"));
    assert!(banner.contains("Hinz") && plain(&g.gold_text()).contains("1.234"), "{banner}");
    shot(&g, &assets, "owner_report");
    g.popups.pop_front();
    g.release_held();
    assert!(plain(&g.banner_text(b"x")).contains("Kunz") && g.owned.is_empty());
}

/// A bankrupt player's bill, seizure lines and dungeon scene name him, not whoever the cleared slot reads as.
#[test]
fn real_bankrupt_names_player() {
    let Some(assets) = test_assets() else { return };
    let ps = [mad_sim::world::HumanSetup { name: "Hinz".into(), ..mad_sim::world::HumanSetup::test(3) }];
    let mut g = Game::start(&assets, State::new_game(7, 3, &ps).unwrap());
    let h = g.me().unwrap();
    let old = g.st.clone();
    mad_sim::family::person_clear(&mut g.st, h);
    g.popups.clear();
    (g.before, g.turn_of) = (Some(old.persons), Some(h));
    let bill = SimEvent::Bill { wages: 100, troops: 0, robbers: 0, means: 0, transport: 0, toll: 0, directors: 0, tax: 0, tithe: 0, spies: 0, saboteurs: 0, interest: 0, insurance: 0, cash: -500 };
    g.report(&assets, vec![bill, SimEvent::Seized { person: h as u8, goods: 5, transporters: 0, storage: 0 }, SimEvent::Bankrupt { person: h as u8, name: "Hinz".into() }], vec![]);
    (g.before, g.turn_of) = (None, None);
    g.release_held();
    assert!(matches!(g.popups.front(), Some(Popup::Bill(..))));
    assert!(plain(&g.banner_text(b"x")).contains("Hinz"), "{}", plain(&g.banner_text(b"x")));
    shot(&g, &assets, "bankrupt_bill");
    g.popups.pop_front();
    let Some(Popup::Report(l)) = g.popups.front() else { panic!("{:?}", g.popups.len()) };
    assert!(l[0].contains("Hinz") && !l[0].contains("Agnes"), "{}", l[0]);
    assert!(matches!(g.popups.get(1), Some(Popup::Scene { pic: 0xBA, .. })));
    g.popups.clear();
    g.release_held();
    assert!(g.gone.is_empty());
}

/// Ours (`prefs.debt_mercy`): the debt warning does not threaten the last branch the house rule keeps.
#[test]
fn real_debt_warning_mercy() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(1, 3, &[mad_sim::world::HumanSetup::test(1)]).unwrap());
    let h = g.me().unwrap();
    g.st.persons[h].set_cash_raw(-1_000_000);
    let lines = |g: &Game| g.warning_lines(&assets, h).join(" ");
    assert!(lines(&g).contains("letzte Niederlassung verloren"), "{}", lines(&g));
    g.st.house.debt_mercy = true;
    assert!(!lines(&g).contains("verloren") && lines(&g).contains("Geschworenen"), "{}", lines(&g));
}
