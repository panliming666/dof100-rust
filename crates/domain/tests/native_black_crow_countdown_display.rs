use dof100_domain::black_crow_reset::black_crow_remaining_display_seconds as remaining;

const TICKS_PER_SECOND: i64 = 10_000_000;
const LIMIT_TICKS: i64 = 15_000_000_000;

#[test]
fn original_countdown_ceiling_matches_every_second_and_adjacent_tick() {
    // Direct C# RemainingSeconds formula over synthetic elapsed ticks.
    fn original(elapsed_ticks: i64) -> u32 {
        (1500.0 - elapsed_ticks as f64 / 10_000_000.0)
            .ceil()
            .clamp(0.0, 1500.0) as u32
    }
    for second in 0..=1500_i64 {
        let tick = second * TICKS_PER_SECOND;
        for elapsed in [tick - 1, tick, tick + 1] {
            assert_eq!(remaining(elapsed), original(elapsed), "tick {elapsed}");
        }
    }
    assert_eq!(remaining(1), 1500);
    assert_eq!(remaining(TICKS_PER_SECOND - 1), 1500);
    assert_eq!(remaining(TICKS_PER_SECOND), 1499);
    assert_eq!(remaining(LIMIT_TICKS - 1), 1);
    assert_eq!(remaining(LIMIT_TICKS), 0);
    assert_eq!(remaining(LIMIT_TICKS + 1), 0);
}

#[test]
fn elapsed_display_clamps_extrema_without_overflow_or_clock_state() {
    for elapsed in [i64::MIN, -TICKS_PER_SECOND, -1, 0] {
        assert_eq!(remaining(elapsed), 1500);
    }
    for elapsed in [LIMIT_TICKS, LIMIT_TICKS + TICKS_PER_SECOND, i64::MAX] {
        assert_eq!(remaining(elapsed), 0);
    }
}
