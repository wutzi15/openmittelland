use super::*;

/// Every question dialog builds, has its answers as items, and the amount digits feed the
/// answer (`Ask` values are made up; reachability is covered by the replay test).
#[test]
fn real_question_dialogs() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(4, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    let h = g.me().unwrap() as u8;
    use mad_sim::fight::Parley;
    let pre = |q| Ask::PreFight { code: 4, colours: [0, 1, 0, 0], song: 0x10, frames: vec![], lines: vec![], q };
    // rules-52: (name, question, items, the spinner's answer item, the EXE wording)
    for (name, q, n, k, words) in [
        ("ransom", pre(Parley::Ransom { defender: h, attacker: 3 }), 7, Some((0, 200)), &["einige Taler zukommen lassen", " Taler.", "Niemals, ich gewinne!"][..]),
        ("accept", pre(Parley::Attack { attacker: h }), 2, None, &["soll der Angriff stattfinden?", "Gewiss, he he!", "Ich lasse Gnade vor Recht ergehen."]),
        // the briber's own troops (row 1) have no item
        ("bribe_helper", pre(Parley::Bribe { briber: h, helpers: vec![(3, 0), (h, 1)] }), 7, Some((0, 1 + 200)), &["Ihr k", "Taler f", "Genug bestochen!"]),
        ("helper_side", pre(Parley::Side { helper: h, attacker: 3, defender: 5 }), 3, None, &["Mit wem wollt Ihr k", "Ich schaue lieber zu."]),
        ("occupy", Ask::OccupyCastle { code: 4, attacker: 1, defender: 2, loc: 14, verdict: 1 }, 2, None, &[]),
    ] {
        g.popups.clear();
        g.pending = Some(Pending { cmd: None, answers: vec![], ask: q });
        g.amts = [0; 4];
        g.step(&assets, Field::Amt(0, 99_999), 200);
        g.open(&assets, Menu::Question);
        let Some(Popup::Choice { acts, src, .. }) = g.popups.front() else { panic!("{name}") };
        assert_eq!(acts.len(), n, "{name}");
        if let Some((i, a)) = k {
            assert!(matches!(acts[i], Action::Answer(x) if x == a), "{name}: {:?}", acts[i]);
        }
        let text = String::from_utf8_lossy(src);
        assert!(words.iter().all(|w| text.contains(w)) && !text.contains("%s") && !text.contains("N0"), "{name}: {text}");
        shot(&g, &assets, name);
    }
}

/// Every courtship/siege/vote question builds a dialog with one item per answer.
#[test]
fn real_new_question_dialogs() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    let h = g.me().unwrap() as u8;
    let c = (0..mad_sim::state::PERSONS).find(|&p| g.st.persons[p].used() && !g.st.persons[p].human()).unwrap() as u8;
    let qs = [
        (Ask::GiveUpCourtship { target: c, city: 3 }, 2),
        (Ask::Vows { suitor: h, target: c, canon: None }, 3),
        (Ask::WeddingFeast { suitor: h, spouse: c, city: 3, prices: [900, 600, 300, 100], title: None, song: 4 }, 5),
        (Ask::BlackmailCanon { by: h, canon: c, suitor: h, target: c }, 2),
        (Ask::CanonVeto { canon: c, suitor: h, target: c }, 2),
        (Ask::ContinueSiege { city: 3, cost: 500 }, 2),
        (Ask::SiegeWon { city: 3 }, 3),
        (Ask::Vote { elector: h, candidates: vec![c, h], for_: 0xFF, loc: 3, seat: 6, religion: 0, rivals: vec![0xFF, 0xFF], privileged: false, votes: vec![] }, 2),
        (Ask::Vote { elector: h, candidates: vec![c, h], for_: c, loc: 3, seat: 6, religion: 0, rivals: vec![0xFF, 0xFF], privileged: false, votes: vec![] }, 2),
        (Ask::LeaderLost { person: h }, 1),
        (Ask::AttendAuction { person: h }, 2),
        (Ask::Plea, 2),
        (Ask::AuctionLine { step: 0, pic: 0xC1, kind: 0, seller: 0, winner: 0, a: 1620, b: 3, c: 0, d: 0 }, 0),
        (Ask::AuctionLine { step: 1, pic: 0x15A, kind: 12, seller: h, winner: 0, a: 3, b: 0, c: 0, d: 0 }, 0),
        (Ask::AuctionLine { step: 2, pic: 0x160, kind: 14, seller: h, winner: h, a: 5 | 60 << 8, b: 0, c: 3, d: 800 }, 0),
        (Ask::AuctionLine { step: 3, pic: 0x160, kind: 14, seller: h, winner: 0, a: 0, b: 0, c: 0, d: 0 }, 0),
        (Ask::AuctionLine { step: 4, pic: 0xC1, kind: 0, seller: 0, winner: 0, a: 1, b: 0, c: 0, d: 0 }, 0),
        (Ask::AuctionCatalog { n: 0, kind: 12, pic: 0x15A, seller: h, a: 3, b: 0, c: 80, d: 0, price: 120 }, 0),
        (Ask::AuctionCatalog { n: 1, kind: 14, pic: 0x162, seller: h, a: 2 | 60 << 8, b: 3, c: 0, d: 0, price: 800 }, 0),
        (Ask::AuctionCatalog { n: 2, kind: 16, pic: 0x15C, seller: h, a: 2, b: 14, c: 40, d: 30, price: 3000 }, 0),
        (Ask::BlackmailVerdict { by: h, judge: c }, 2),
        (Ask::BuyCastle { prop: 0, price: 4000 }, 2),
        (Ask::LoanOffer { lender: 0, amount: 5000, rate: 8, years: 3 }, 2),
        (Ask::ResidenceSwap { branch: 0, new_word: 5 | 80 << 8 }, 2),
        (Ask::AuctionTick { lot: 0, price: 120, high: None, pic: 0x15A, strip: vec![], fresh: 0, blow: false, hammer: 0 }, 0),
        (Ask::AuctionTick { lot: 0, price: 150, high: Some(h), pic: 0x160, strip: vec![], fresh: 0, blow: false, hammer: 0 }, 0),
        (Ask::AuctionRefused { person: h, text: 0xBABB0, city: 3 }, 0),
        (Ask::FencingLesson { cost: 300 }, 2),
        (Ask::Plot { kind: 32, step: 0, arg: 3, arg2: 0 }, 3),
        (Ask::Plot { kind: 32, step: 1, arg: 0, arg2: 0 }, 2),
        (Ask::Plot { kind: 32, step: 2, arg: 0, arg2: 0 }, 2),
        (Ask::Plot { kind: 32, step: 3, arg: 0, arg2: 0 }, 2),
        (Ask::Plot { kind: 32, step: 10, arg: 0, arg2: 0 }, 2),
        (Ask::Plot { kind: 41, step: 0, arg: 800, arg2: 0 }, 2),
        (Ask::Plot { kind: 42, step: 0, arg: 90, arg2: 0x123 }, 2),
        (Ask::Plot { kind: 48, step: 0, arg: 400, arg2: 5 | 1 << 8 }, 2),
        (Ask::Plot { kind: 49, step: 0, arg: 4, arg2: 0 }, 2),
        (Ask::Plot { kind: 49, step: 10, arg: c as i32, arg2: 3 }, 1 + 4),
        (Ask::Plot { kind: 34, step: 10, arg: 7, arg2: 2 | 30 << 4 | 90 << 14 }, 3 + 4 + 1),
        (Ask::Plot { kind: 39, step: 0, arg: 3 | 1 << 4 | 2 << 6, arg2: 0 }, 2),
        (Ask::Plot { kind: 39, step: 1, arg: 300, arg2: 0 }, 4),
        (Ask::Plot { kind: 40, step: 0, arg: 2 | 1 << 4 | 3 << 5 | 4 << 9 | 5 << 13 | 9 << 16, arg2: 0 }, 2),
        (Ask::Plot { kind: 40, step: 10, arg: 0, arg2: 0 }, 3),
        (Ask::Plot { kind: 40, step: 11, arg: 3, arg2: 0 }, 2),
        (Ask::Plot { kind: 40, step: 12, arg: 900, arg2: 3 }, 6),
        (Ask::Plot { kind: 37, step: 0, arg: 120, arg2: 3 | 1 << 5 | 2 << 8 | 4 << 11 | 1 << 14 | 2 << 16 | 4 << 18 | 3 << 22 }, 2),
        (Ask::Plot { kind: 33, step: 0, arg: 5 | 3 << 7 | 1 << 12 | 2 << 13, arg2: 0 }, 2),
        (Ask::Plot { kind: 33, step: 1, arg: 300, arg2: 4 | 2 << 6 | 1 << 10 | 5 << 11 }, 2),
        (Ask::Plot { kind: 33, step: 10, arg: 1 | 6 << 4 | 15 << 8, arg2: 4 | 2 << 6 }, 3),
        (Ask::Plot { kind: 33, step: 11, arg: 6, arg2: 4 }, 3 + 1),
        (Ask::Plot { kind: 38, step: 0, arg: 5 | 1 << 8, arg2: 0 }, 2),
        (Ask::Plot { kind: 38, step: 1, arg: 0, arg2: 0 }, 7),
        (Ask::Plot { kind: 38, step: 10, arg: 40, arg2: 9 }, 2 + 1),
        (Ask::Plot { kind: 38, step: 11, arg: 0, arg2: 0 }, 2),
        (Ask::Plot { kind: 36, step: 0, arg: 5 | 20 << 8 | 18 << 16 | 3 << 22, arg2: 0 }, 2),
        (Ask::Plot { kind: 36, step: 10, arg: 20 | 25 << 7 | 30 << 14 | 5 << 21, arg2: 10 | 12 << 5 | 8 << 10 | 1 << 15 | 2 << 19 | 3 << 23 }, 3),
        (Ask::Plot { kind: 46, step: 0, arg: 5 | 1 << 8, arg2: 0 }, 2),
        (Ask::Plot { kind: 46, step: 10, arg: 120, arg2: 5 | 1 << 8 }, 4),
        (Ask::Plot { kind: 45, step: 0, arg: 10 << 8, arg2: 0 }, 2),
        (Ask::Plot { kind: 45, step: 10, arg: 150 | 200 << 9 | 300 << 18, arg2: 5 << 8 }, 3),
        (Ask::Plot { kind: 44, step: 0, arg: 5000, arg2: 0 }, 2),
        (Ask::Plot { kind: 47, step: 0, arg: 3000, arg2: 2 | 3 << 3 | 1 << 7 | 5 << 11 | 1 << 18 | 400 << 20 }, 2),
        (Ask::Plot { kind: 43, step: 10, arg: 4, arg2: 1 << 8 }, 6),
        (Ask::Plot { kind: 43, step: 11, arg: 15, arg2: 0 }, 2),
        (Ask::Plot { kind: 43, step: 12, arg: 1, arg2: 0 }, 2),
        (Ask::Plot { kind: 49, step: 1, arg: 0, arg2: 0 }, 2),
        (Ask::Plot { kind: 49, step: 2, arg: 0, arg2: 0 }, 2),
        (Ask::Plot { kind: 41, step: 10, arg: 3, arg2: 0 }, 2),
        (Ask::Plot { kind: 41, step: 11, arg: 800, arg2: 3 }, 2),
        (Ask::Plot { kind: 41, step: 11, arg: 800, arg2: -1 }, 2),
        (Ask::Plot { kind: 32, step: 11, arg: 700, arg2: 0 }, 2),
        (Ask::Plot { kind: 40, step: 10, arg: 5, arg2: 2 | 1 << 4 | 3 << 5 | 4 << 9 | 1 << 13 }, 3),
        (Ask::Plot { kind: 41, step: 11, arg: 800, arg2: 3 | 1 << 4 }, 2),
        (Ask::ContestEntry { person: h, fee: 300, goods: [0, 3, 6, 9, 12], paper: 1 }, 6),
        (Ask::JudgeVote { judge: h }, 2),
        (Ask::Sentence { defendant: c }, 2),
        (Ask::JuryBribe { person: h, county: 11 }, 1 + 4),
        (Ask::TrialWitnesses { person: h }, 5 + 5 + 1),
        (Ask::ContinueAfterMission { person: h, song: 0 }, 2),
    ];
    for (k, (q, n)) in qs.into_iter().enumerate() {
        g.popups.clear();
        g.pending = Some(Pending { cmd: None, answers: vec![], ask: q.clone() });
        g.open(&assets, Menu::Question);
        let Some(Popup::Choice { acts, .. }) = g.popups.back() else { panic!("{q:?}: no dialog") };
        assert_eq!(acts.len(), n, "{q:?}");
        shot(&g, &assets, &format!("question_new{k}"));
    }
    // the lead-in texts (rules-13 §2.8, §2.9) and the contest lines (§3.1) are filled
    for (q, want) in [
        (Ask::Plot { kind: 40, step: 10, arg: 5, arg2: 2 | 1 << 4 | 3 << 5 | 4 << 9 }, "Stunden"),
        (Ask::Plot { kind: 40, step: 10, arg: 5, arg2: 1 << 13 }, "gähnen"),
        (Ask::Plot { kind: 41, step: 11, arg: 800, arg2: 3 }, "beeindruckt"),
        (Ask::Plot { kind: 41, step: 11, arg: 800, arg2: 3 | 1 << 4 }, "Reichtum"),
        (Ask::ContestEntry { person: h, fee: 300, goods: [0, 3, 6, 9, 12], paper: 1 }, "Fertig"),
    ] {
        g.popups.clear();
        g.pending = Some(Pending { cmd: None, answers: vec![], ask: q.clone() });
        g.open(&assets, Menu::Question);
        let Some(Popup::Choice { src, items, .. }) = g.popups.back() else { panic!("{q:?}: no dialog") };
        let all = [plain(src), items.iter().map(|i| plain(i)).collect::<Vec<_>>().join(" ")].join(" ");
        assert!(all.contains(want) && !all.contains("%s") && !all.contains("%d") && !all.contains("$|"), "{q:?}: {all}");
    }
}

/// The wedding caption menus as seen live 2026-12-15 (`longrun/live-2026-12b/vows-*.png`, `feast1*.png`): the vows
/// name both by first name only (`%1N0`, `%4N0`: "anna, willst Du Astrid zu..."), the feast the bride by `%2N0`
/// ("Gunst von Astrids Freunden"), and a caption menu's text starts at its box y + 2 like a caption (the vows' first
/// text row at 182 in the box at y 180; ours was 192).
#[test]
fn real_wedding_caption_menus() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    let h = g.me().unwrap() as u8;
    let c = (0..mad_sim::state::PERSONS).find(|&p| g.st.persons[p].used() && !g.st.persons[p].human() && g.st.persons[p].title() > 0).unwrap() as u8;
    let open = |g: &mut Game, q: Ask| {
        g.popups.clear();
        g.pending = Some(Pending { cmd: None, answers: vec![], ask: q });
        g.open(&assets, Menu::Question);
        let Some(Popup::Choice { src, .. }) = g.popups.back() else { panic!("no dialog") };
        plain(src)
    };
    let vows = open(&mut g, Ask::Vows { suitor: h, target: c, canon: None });
    let want = format!("{}, willst Du {} zu", g.first_name(h as usize), g.first_name(c as usize));
    assert!(vows.contains(&want), "{vows}");
    // the first row of gold text (the font's fill colour 255,181,24) inside the box
    let rgb = {
        let mut f = crate::gfx::Frame::new(assets.palette);
        g.draw(&mut f, &assets, (630, 470));
        f.to_rgb()
    };
    let top = (170..300).find(|&y| (80..560).any(|x| rgb[(y * 640 + x) * 3..][..3] == [255, 181, 24]));
    assert_eq!(top, Some(182));
    let feast = open(&mut g, Ask::WeddingFeast { suitor: h, spouse: c, city: 3, prices: [900, 600, 300, 100], title: None, song: 4 });
    let want = format!("Gunst von {} Freunden", genitive(&g.first_name(c as usize)));
    assert!(feast.contains(&want), "{feast}");
}

/// rules-18 §4, §10: the cycling plea wraps both ways, the sentence skips "Entzug des Titels" when asked to.
#[test]
fn real_choice_cycles() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(4, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.amount = 7;
    g.step(&assets, Field::Choice(9, false), 1);
    g.step(&assets, Field::Choice(9, false), 1);
    assert_eq!(g.amount, 0);
    g.step(&assets, Field::Choice(9, false), -1);
    assert_eq!(g.amount, 8);
    g.amount = 2;
    g.step(&assets, Field::Choice(7, true), 1);
    assert_eq!(g.amount, 4);
    g.step(&assets, Field::Choice(7, true), -1);
    assert_eq!(g.amount, 2);
    g.step(&assets, Field::Choice(7, false), 1);
    assert_eq!(g.amount, 3);
}

/// A newborn child of a human gets a naming window; typed letters and Enter write the name.
#[test]
fn real_child_naming() {
    use crate::input::{Input, Key};
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap();
    g.st.names[7][0] = b'?';
    g.report(&assets, vec![SimEvent::ChildBorn { parent: h as u8, slot: 7, female: false, cry: [4, 3] }], vec![]);
    // no report line (rules-56 §2): the naming window on the cradle
    assert_eq!(g.scene_song(), Some(0x16));
    assert!(matches!(g.popups.front(), Some(Popup::Choice { menu: Some(Menu::Naming(7)), .. })));
    shot(&g, &assets, "child_naming");
    // a year-end window waits behind the cradle; a typed letter keeps the cradle in front (playtest report)
    g.popups.push_back(Popup::Report(vec!["Jahresende".into()]));
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    g.update(&mut ctx, &Input { events: vec![Event::Key(Key::Char(b'X')), Event::Key(Key::Backspace)], ..Default::default() }, 0);
    assert!(matches!(g.popups.front(), Some(Popup::Choice { menu: Some(Menu::Naming(7)), .. })), "the cradle went behind the waiting window");
    let input = Input { events: vec![Event::Key(Key::Char(b'H')), Event::Key(Key::Char(b'a')), Event::Key(Key::Char(b'n')), Event::Key(Key::Char(b's')), Event::Key(Key::Backspace), Event::Key(Key::Char(b'z')), Event::Key(Key::Enter)], ..Default::default() };
    g.update(&mut ctx, &input, 0);
    assert_eq!(g.st.name_str(7), "Hanz");
    // the cradle stays while the second cry plays
    assert!(g.timers.cry > 0 && !g.popups.is_empty());
    g.update(&mut ctx, &Input::default(), 5000);
    assert!(matches!(g.popups.front(), Some(Popup::Report(_))) && g.popups.len() == 1);
}

/// Aid: lists the report lines that still fall back to Rust debug text over a few years.
#[test]
#[ignore]
fn real_debug_fallbacks() {
    let Some(assets) = test_assets() else { return };
    let mut seen = std::collections::BTreeSet::new();
    for seed in 1..6 {
        let mut st = State::new_game(seed, 3, &[mad_sim::world::HumanSetup::test(4), mad_sim::world::HumanSetup::test(5)]).unwrap();
        st.szenario = assets.read("SZENARIO.DAT").unwrap();
        let mut g = Game::start(&assets, st);
        let mut audio = crate::audio::Audio::new(false);
        let mut ctx = ctx_for(&assets, &mut audio);
        for _ in 0..40 {
            g.popups.clear();
            g.act(Action::EndTurn, &mut ctx);
            while g.pending.is_some() {
                g.popups.clear();
                g.act(Action::Answer(0), &mut ctx);
            }
            if g.me().is_none() {
                break;
            }
            for p in &g.popups {
                if let Popup::Report(l) | Popup::YearReport(l) = p {
                    for line in l {
                        if line.contains(" { ") || line.contains("(Frage") || line.starts_with("Schicksal") {
                            seen.insert(if line.starts_with("Schicksal") || line.starts_with("Fate") { line.clone() } else { line.split_whitespace().take(2).collect::<Vec<_>>().join(" ") });
                        }
                    }
                }
            }
        }
        eprintln!("seed {seed}: year {}", g.st.year);
    }
    eprintln!("{seen:#?}");
}

/// The contest entry toggles one discipline per click and answers the mask.
#[test]
fn real_contest_entry_toggle() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap() as u8;
    g.pending = Some(Pending { cmd: None, answers: vec![], ask: Ask::ContestEntry { person: h, fee: 40, goods: [0, 4, 7, 9, 12], paper: 1 } });
    g.amount = 0;
    g.open(&assets, Menu::Question);
    let Some(Popup::Choice { acts, .. }) = g.popups.back() else { panic!("no dialog") };
    assert_eq!(acts.len(), 6);
    shot(&g, &assets, "contest_entry");
    // goods 10..14 have no superlative in the original; ours names them with `contest_names`
    assert_eq!((Game::superlative(&assets, 1), Game::superlative(&assets, 11)), ("Der größte".to_string(), String::new()));
    assets.prefs.borrow_mut().contest_names = true;
    assert_eq!(Game::superlative(&assets, 11), "Das feinste");
    g.step(&assets, Field::Mask, 1 << 2);
    g.step(&assets, Field::Mask, 1 << 4);
    g.step(&assets, Field::Mask, 1 << 2);
    assert_eq!(g.amount, 1 << 4);
}

/// The lender's offer waits for the player (it used to be accepted automatically).
#[test]
fn real_loan_offer_waits() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap();
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let loans = |g: &Game| g.st.heap.all(56, h as u8, mad_sim::heap::ANY).len();
    for _ in 0..8 {
        g.act(Action::Sim(Command::AskLender, None), &mut ctx);
        if g.pending.is_some() {
            break;
        }
    }
    if let Some(Pending { ask: Ask::LoanOffer { .. }, .. }) = &g.pending {
        assert_eq!(loans(&g), 0, "nothing is signed before the answer");
        g.act(Action::Answer(1), &mut ctx);
        assert_eq!(loans(&g), 0, "declined");
    }
}

/// Sim refusals a human can reach are answered the original way, never with our "Nicht möglich" line:
/// mistress (rules-12 §5), the city info's Lager line (rules-23 §7.1, formats §11.2), a build order of 0 (rules-34 §4).
#[test]
fn refusals_use_exe_messages() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap();
    g.st.persons[h].set_cash_raw(5_000_000);
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let nicht = |g: &Game| g.popups.iter().any(|p| matches!(p, Popup::Report(l) if l.iter().any(|s| s.contains("Nicht möglich"))));
    let front = |g: &Game| match g.popups.front() { Some(Popup::Choice { src, .. }) => String::from_utf8_lossy(src).into_owned(), _ => String::new() };
    // the first one: the sim takes her, then box 2407 (rules-12 §3.8)
    g.st.persons[h].set_spouse(0);
    let a = g.priv_action(&assets, h, 4);
    g.act(a, &mut ctx);
    assert!(g.st.heap.has(29, h as u8));
    assert!(g.popups.iter().any(|p| matches!(p, Popup::Choice { src, .. } if String::from_utf8_lossy(src).contains("Ansehen"))));
    g.popups.clear();
    // a second mistress: box 2404 instead of the sim's refusal
    let a = g.priv_action(&assets, h, 4);
    assert!(matches!(&a, Action::Boxed(_, [160, 140, 320, 200])), "{a:?}");
    g.act(a, &mut ctx);
    assert!(front(&g).contains("wohl") && !front(&g).contains('%'), "{}", front(&g));
    g.popups.clear();
    // the only branch: line 0xBE4D4, no sell item
    let c = g.st.props[g.st.props_of(h, mad_sim::state::KIND_BRANCH).next().unwrap()].loc();
    g.open(&assets, Menu::City(c));
    assert!(front(&g).contains("einziges Lager"), "{}", front(&g));
    // with a second branch: the close item asks 0xBE58C, Ja sells
    let other = (0..10u8).find(|&x| x != c && g.st.rights_holder(x as usize).is_none()).unwrap();
    // ours (`prefs.warnings`): a purchase leaving less than the orders cost asks first (playtest: the new branch was seized)
    let cash = g.st.persons[h].cash();
    let price = g.st.branch_price(other as usize);
    g.st.persons[h].set_cash_raw(price + 1);
    assets.prefs.borrow_mut().warnings = true;
    g.popups.clear();
    g.open(&assets, Menu::City(other));
    let Some(Popup::Choice { acts, .. }) = g.popups.front() else { panic!() };
    assert!(acts.iter().any(|a| matches!(a, Action::YesNo(..))), "{acts:?}");
    g.act(acts.iter().find(|a| matches!(a, Action::YesNo(..))).unwrap().clone(), &mut ctx);
    shot(&g, &assets, "buy_branch_warning");
    assets.prefs.borrow_mut().warnings = false;
    g.popups.clear();
    g.st.persons[h].set_cash_raw(cash);
    g.act(Action::Sim(Command::BuyBranch { city: other }, None), &mut ctx);
    g.popups.clear();
    g.open(&assets, Menu::City(c));
    let Some(Popup::Choice { acts, .. }) = g.popups.front() else { panic!() };
    let sell = acts[0].clone();
    g.act(sell, &mut ctx);
    assert!(front(&g).contains("wirklich"), "{}", front(&g));
    let Some(Popup::Choice { acts, .. }) = g.popups.front() else { panic!() };
    let yes = acts[0].clone();
    g.act(yes, &mut ctx);
    assert_eq!(g.st.branches(h), 1);
    // a build order of 0 transporters does nothing
    let b = g.st.props_of(h, mad_sim::state::KIND_BRANCH).next().unwrap();
    g.act(Action::Sim(Command::BuildTransporters { branch: b as u8, t: 0, n: 0 }, None), &mut ctx);
    assert!(!nicht(&g));
}
