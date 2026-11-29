use attract_rs::{create, step_session};

#[test]
fn test_oracle_1800_frames_matches_js() {
    let mut s = create(Some(20260915));
    for _ in 0..1800 {
        step_session(&mut s, None);
    }
    // With 0.35s cancelable door dwell active, attract bot deterministically advances through 2 rooms
    assert_eq!(s.state.stats.rooms, 2);
    assert!(s.state.stats.kills >= 8);
    assert!(!s.state.victory);
    assert!(!s.state.defeat);
}
