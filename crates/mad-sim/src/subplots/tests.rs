use super::*;
use crate::world::HumanSetup;

/// Every starter and handler runs with `Auto` answers for decades without panicking.
#[test]
fn rules06_s5_all_subplots_run() {
    let mut st = State::new_game(5, 3, &[HumanSetup::test(4), HumanSetup::test(5)]).unwrap();
    st.year = 1640;
    let h = st.current as usize;
    let camp = (0..PROPS).find(|&p| st.props[p].kind() == KIND_CAMP).unwrap();
    st.props[camp].set_owner(h as u8);
    st.persons[h].set_certificate(2);
    let mut ev = vec![];
    for k in 0..17 {
        st.subplot_start(h, k, &mut crate::Auto, &mut ev);
    }
    for _ in 0..10 {
        for i in 0..st.heap.recs.len() {
            let live = st.heap.live(i);
            let r = &mut st.heap.recs[i];
            if live && (32..=49).contains(&r[0]) && r[1] as usize == h {
                r[3] = r[3].wrapping_sub(1);
                st.subplot_tick(i, &mut crate::Auto, &mut ev);
            }
        }
    }
    assert!(ev.iter().filter(|e| matches!(e, Event::SubPlot { step: 0xFF, .. })).count() >= 8);
}

/// rules-06 §5.2 type 47: a sales contract pays the penalty when too little was sold.
#[test]
fn rules06_s5_sales_contract_penalty() {
    let mut st = State::new_game(5, 3, &[HumanSetup::test(4)]).unwrap();
    let h = st.current as usize;
    let i = st.heap.alloc(47, h as u8, NONE, 1).unwrap();
    st.heap.recs[i][4] = 2;
    st.heap.recs[i][5] = 0;
    heap::w16(&mut st.heap.recs[i], 6, 300);
    heap::w32(&mut st.heap.recs[i], 12, 5000);
    let cash = st.persons[h].cash();
    let mut ev = vec![];
    st.subplot_tick(i, &mut crate::Auto, &mut ev);
    assert_eq!(st.persons[h].cash(), cash - 5000);
    assert!(!st.heap.live(i));
}

/// Peasant revolt with two castles of 150 men in one slot: the record's troop byte saturates instead of overflowing.
#[test]
fn revolt_troops_saturate() {
    struct Max;
    impl Choices for Max {
        fn ask(&mut self, q: &Ask) -> u32 {
            if matches!(q, Ask::Plot { kind: 46, step: 10, .. }) { u32::MAX } else { 0 }
        }
    }
    let mut st = State::new_game(5, 3, &[HumanSetup::test(6)]).unwrap();
    let h = st.current as usize;
    for c in (0..PROPS).filter(|&p| st.props[p].kind() == KIND_CASTLE).take(2).collect::<Vec<_>>() {
        st.props[c].set_owner(h as u8);
        st.props[c].set_b4(150);
        for k in 0..4 {
            st.props[c].set_troops(k, if k == 0 { 150 } else { 0 });
        }
    }
    let x = st.computers().next().unwrap();
    let i = st.heap.alloc(46, h as u8, NONE, 3).unwrap();
    st.heap.recs[i][4] = x as u8;
    st.subplot_tick(i, &mut Max, &mut vec![]);
    assert!(st.heap.live(i));
    assert_eq!(st.heap.recs[i][8], 255);
}
