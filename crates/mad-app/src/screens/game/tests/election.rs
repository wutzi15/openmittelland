use super::*;

/// rules-15 §3.4 step 4: a human elector votes on the election screen (playtest report: "this should be in one
/// screen"): the computer vote before him plays, his prompt waits for a candidate line, and the finished election
/// goes on in the same screen after his vote.
#[test]
fn real_election_human_vote_in_screen() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap() as u8;
    let mut comp = (0..mad_sim::state::PERSONS).filter(|&p| g.st.persons[p].used() && !g.st.persons[p].human()).map(|p| p as u8);
    let (c, e) = (comp.next().unwrap(), comp.next().unwrap());
    let cands = [c, h];
    let mut el = g.election_screen(&assets, (3, 6), 0xC1, &cands, &[0xFF, 0xFF], false, &[(e, c)], None, Some((h, 0xFF)));
    assert_eq!(el.steps.iter().map(|st| (st.coin, st.timed, st.ask)).collect::<Vec<_>>(), vec![(None, false, false), (None, true, false), (Some(0), true, false), (None, false, true)]);
    el.pos = 3;
    assert_eq!(el.line_at((200, 150 + 24)), Some(1), "the second candidate's line");
    let done = g.election_screen(&assets, (3, 6), 0xC1, &cands, &[0xFF, 0xFF], false, &[(e, c), (h, h)], Some((h, 1)), None);
    el.continue_with(done);
    assert_eq!(el.pos, 4, "past the human's prompt, on his vote");
    assert_eq!((el.steps[4].coin, el.coins()), (Some(1), vec![1, 1]));
}

/// Elections and dismissals are place pictures with caption boxes (screenshot with MAD_SHOT_DIR).
/// A human who wins an election keeps his old office in the banner and the candidate lines until the election
/// screen has gone (playtest: the banner showed the new office before the vote).
#[test]
fn real_election_result_after_scene() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap();
    let before = g.st.persons.clone();
    g.st.appoint(h, 3, 6);
    let c = g.st.computers().next().unwrap() as u8;
    g.before = Some(before);
    g.report(&assets, vec![SimEvent::Election { loc: 3, seat: 6, candidates: vec![c, h as u8], votes: vec![(c, h as u8)], winner: h as u8, kind: 0, rivals: vec![0xFF, 0xFF], privileged: false, religion: 1 }], vec![]);
    g.before = None;
    assert!(g.popups.iter().any(|p| matches!(p, Popup::Election(_))));
    assert_eq!(g.rank(h), "ohne Amt");
    g.popups.clear();
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    g.update(&mut ctx, &crate::input::Input::default(), 10);
    assert_ne!(g.rank(h), "ohne Amt");
}

/// Ours (`prefs.skip_trial`): Space skips a finished election and a dismissal, never the human's vote prompt.
#[test]
fn real_skip_election() {
    let Some(assets) = test_assets() else { return };
    assets.prefs.borrow_mut().skip_trial = true;
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap() as u8;
    let comp: Vec<u8> = g.st.computers().map(|p| p as u8).collect();
    let (c, e) = (comp[0], comp[1]);
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let space = Input { events: vec![Event::Key(Key::Char(b' '))], ..Default::default() };
    // a live vote: Space runs up to the prompt, which stays
    let vote = g.election_screen(&assets, (3, 6), 0xC1, &[c, h], &[0xFF, 0xFF], false, &[(e, c)], None, Some((h, 0xFF)));
    g.popups.push_back(Popup::Election(Box::new(vote)));
    g.pending = Some(Pending { cmd: None, answers: vec![], ask: Ask::Vote { elector: h, candidates: vec![c, h], for_: 0xFF, loc: 3, seat: 6, religion: 0, rivals: vec![0xFF, 0xFF], privileged: false, votes: vec![(e, c)] } });
    assert!(g.live_vote(match g.popups.front() { Some(Popup::Election(el)) => el, _ => unreachable!() }));
    g.update(&mut ctx, &space, 0);
    assert!(matches!(g.popups.front(), Some(Popup::Election(el)) if el.pos == 3), "on the prompt");
    g.update(&mut ctx, &space, 0);
    assert!(matches!(g.popups.front(), Some(Popup::Election(el)) if el.pos == 3), "the prompt stays");
    // a click on a candidate line during the list votes at once
    let Some(Popup::Election(el)) = g.popups.front_mut() else { unreachable!() };
    el.pos = 0;
    g.update(&mut ctx, &Input { events: vec![Event::Left(200, 150 + 24)], ..Default::default() }, 0);
    assert!(!matches!(g.pending.as_ref().map(|p| &p.ask), Some(Ask::Vote { .. })), "the vote was answered");
    g.popups.clear();
    g.pending = None;
    // a finished election with the human's answered vote in it goes
    let done = g.election_screen(&assets, (3, 6), 0xC1, &[c, h], &[0xFF, 0xFF], false, &[(e, c), (h, h)], Some((h, 1)), None);
    g.popups.push_back(Popup::Election(Box::new(done)));
    g.update(&mut ctx, &space, 0);
    assert!(g.popups.is_empty(), "the answered vote does not hold the screen");
    g.report(&assets, vec![SimEvent::Election { loc: 3, seat: 6, candidates: vec![c, h], votes: vec![(c, h)], winner: c, kind: 0, rivals: vec![0xFF, 0xFF], privileged: false, religion: 1 }], vec![]);
    g.report(&assets, vec![SimEvent::Dismissed { person: e, by: vec![c], loc: 3, idx: 6, rival: 0xFF }], vec![]);
    assert!(g.popups.iter().any(|p| matches!(p, Popup::Election(_))));
    g.update(&mut ctx, &Input { events: vec![Event::Left(10, 10)], ..Default::default() }, 0);
    g.update(&mut ctx, &Input::default(), Elect::TIMEOUT_MS);
    shot(&g, &assets, "election_skip");
    g.update(&mut ctx, &space, 0);
    assert!(!g.popups.iter().any(|p| matches!(p, Popup::Election(_) | Popup::Scene { .. })), "both scenes skipped");
}

#[test]
fn real_office_scenes() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap() as u8;
    let c = (0..mad_sim::state::PERSONS).find(|&p| g.st.persons[p].used() && !g.st.persons[p].human() && g.st.persons[p].idx() != 15).unwrap() as u8;
    g.report(&assets, vec![SimEvent::Election { loc: 3, seat: 6, candidates: vec![c, h], votes: vec![(c, h)], winner: h, kind: 0, rivals: vec![h, 0xFF], privileged: false, religion: 1 }], vec![]);
    // rules-15 §3.4: the candidate lines, then each computer vote in two timed strip lines (the coin with the
    // second), then the result waiting for a click
    let Some(Popup::Election(el)) = g.popups.front() else { panic!("the election screen") };
    assert_eq!((el.pic, el.names.len(), el.steps.len()), (0xC1, 2, 4));
    assert_eq!(el.steps.iter().map(|st| (st.coin, st.timed)).collect::<Vec<_>>(), vec![(None, false), (None, true), (Some(1), true), (None, false)]);
    shot(&g, &assets, "election_scene");
    // a privileged candidate: his line 0xC183C under the single candidate line, no gem, one click (rules-44 §3)
    let mut g2 = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g2.popups.clear();
    g2.report(&assets, vec![SimEvent::Election { loc: 13, seat: 8, candidates: vec![c], votes: vec![(h, c)], winner: c, kind: 0, rivals: vec![0xFF], privileged: true, religion: 0 }], vec![]);
    let Some(Popup::Election(el)) = g2.popups.front() else { panic!("the election screen") };
    assert!(el.names.len() == 1 && el.steps.len() == 4 && !el.steps[1].strip.starts_with(b"$N") && plain(&el.note).contains("Privilegs"), "{}", plain(&el.note));
    shot(&g2, &assets, "election_privileged");
    // no election (kind 3, a human's rival won unseen): 0xC1978 alone on line 8 of the place picture (step 6)
    g2.popups.clear();
    g2.report(&assets, vec![SimEvent::Election { loc: 3, seat: 6, candidates: vec![c], votes: vec![], winner: c, kind: 3, rivals: vec![h], privileged: false, religion: 0 }], vec![]);
    let Some(Popup::Scene { pic: 0xC1, boxes }) = g2.popups.front() else { panic!("the place picture: {:?}", g2.popups.front().map(|p| matches!(p, Popup::Scene { .. }))) };
    assert!(boxes.len() == 1 && boxes[0].0 == FULL && boxes[0].1.starts_with(b"$8H$C$g") && plain(&boxes[0].1).contains("wird"), "{}", String::from_utf8_lossy(&boxes[0].1));
    shot(&g2, &assets, "election_none");
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    // the candidate lines wait for a click, then the votes run timed
    g.update(&mut ctx, &Input::default(), 10 * Elect::TIMEOUT_MS);
    assert!(matches!(g.popups.front(), Some(Popup::Election(el)) if el.pos == 0));
    g.update(&mut ctx, &Input { events: vec![Event::Left(10, 10)], ..Default::default() }, 0);
    g.update(&mut ctx, &Input::default(), Elect::TIMEOUT_MS);
    assert!(matches!(g.popups.front(), Some(Popup::Election(el)) if el.pos == 2 && el.coins() == vec![0, 1]));
    shot(&g, &assets, "election_vote");
    g.update(&mut ctx, &Input::default(), Elect::TIMEOUT_MS);
    g.update(&mut ctx, &Input::default(), 10 * Elect::TIMEOUT_MS);
    assert!(matches!(g.popups.front(), Some(Popup::Election(el)) if el.pos == 3), "the result waits for a click");
    g.update(&mut ctx, &Input { events: vec![Event::Left(10, 10)], ..Default::default() }, 0);
    assert!(g.popups.is_empty());
    g.popups.clear();
    g.report(&assets, vec![SimEvent::Dismissed { person: h, by: vec![c], loc: 12, idx: 3, rival: 0xFF }], vec![]);
    // a dismissed human gets the church variant of the place picture (live A/B 2026-11-22), by religion in a county
    assert!(matches!(g.popups.front(), Some(Popup::Scene { pic: 0xC2 | 0xC3, .. })));
    shot(&g, &assets, "dismissal_scene");
}
