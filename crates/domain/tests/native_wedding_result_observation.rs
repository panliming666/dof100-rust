use dof100_domain::native_wedding_result_observation::{
    ObservedWeddingClear as Seen, ObservedWeddingClearSave as Save,
    observe_wedding_result as display,
};

#[test]
fn observed_wedding_clear_text_reports_only_actual_saved_increase_or_failure() {
    // Synthetic comparisons of observed source text only; no actual clear.
    let saved = |prior, after| {
        display(Some(Seen {
            raw_prior_wins: prior,
            save: Save::Saved {
                raw_after_wins: after,
            },
        }))
    };
    assert_eq!(
        saved(1, 2).as_deref(),
        Some("大司祭 · 单人挑战 2/5 已保存。")
    );
    assert_eq!(
        saved(4, 5).as_deref(),
        Some("大司祭 · 单人挑战 5/5 已保存。请回赫顿玛尔广场找我交付。")
    );
    assert_eq!(saved(4, 6), saved(4, 5)); // original display clamp, not a sixth win
    assert_eq!(saved(-1, 1), saved(0, 1));
    assert_eq!(saved(2, 2), None);
    assert_eq!(saved(3, 2), None);
    assert_eq!(saved(5, 6), None);
    assert_eq!(
        display(Some(Seen {
            raw_prior_wins: 2,
            save: Save::Failed,
        }))
        .as_deref(),
        Some("大司祭 · 本次考验未能保存，次数未增加。")
    );
    assert_eq!(display(None), None);
}
