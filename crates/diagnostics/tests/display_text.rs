use dof100_diagnostics::display_text::clip_display_text;
use std::borrow::Cow;

#[test]
fn empty_text_unchanged() {
    assert!(matches!(clip_display_text(""), Cow::Borrowed("")));
}

#[test]
fn short_text_unchanged() {
    let actual = clip_display_text("短文本");
    assert!(matches!(actual, Cow::Borrowed("短文本")));
}

#[test]
fn exact_ascii_limit_is_borrowed() {
    let ordinary = "a".repeat(1800);
    let actual = clip_display_text(&ordinary);
    assert!(matches!(actual, Cow::Borrowed(s) if s == ordinary));
}

#[test]
fn extra_ascii_character_is_clipped() {
    let ordinary = "a".repeat(1800);
    let text = format!("{ordinary}b");
    let expected = format!("{ordinary}…");
    let actual = clip_display_text(&text);
    assert!(matches!(&actual, Cow::Owned(_)));
    assert_eq!(actual.as_ref(), expected.as_str());
    assert_eq!(actual.encode_utf16().count(), 1801);
}

#[test]
fn ordinary_chinese_uses_original_unit_boundary() {
    let chinese = "中".repeat(1800);
    let text = format!("{chinese}文");
    let expected = format!("{chinese}…");
    let actual = clip_display_text(&text);
    assert_eq!(actual.as_ref(), expected.as_str());
}

#[test]
fn previous_utf16_slice_splits_a_valid_pair() {
    let crossing = format!("{}🙂b", "a".repeat(1799));
    let old_prefix: Vec<_> = crossing.encode_utf16().take(1800).collect();
    assert_eq!(old_prefix.len(), 1800);
    assert!(String::from_utf16(&old_prefix).is_err());
}

#[test]
fn crossing_pair_is_omitted_as_one_scalar() {
    let prefix = "a".repeat(1799);
    let crossing = format!("{prefix}🙂b");
    let actual = clip_display_text(&crossing);
    assert_eq!(actual.as_ref(), format!("{prefix}…").as_str());
    assert_eq!(actual.encode_utf16().count(), 1800);
}

#[test]
fn complete_pair_exactly_at_limit_is_borrowed() {
    let fitting = format!("{}🙂", "a".repeat(1798));
    assert_eq!(fitting.encode_utf16().count(), 1800);
    let actual = clip_display_text(&fitting);
    assert!(matches!(actual, Cow::Borrowed(s) if s == fitting));
}

#[test]
fn complete_pair_before_cut_is_retained() {
    let fitting = format!("{}🙂", "a".repeat(1798));
    let text = format!("{fitting}b");
    let expected = format!("{fitting}…");
    assert_eq!(clip_display_text(&text).as_ref(), expected.as_str());
}

#[test]
fn complete_pair_after_cut_is_omitted() {
    let ordinary = "a".repeat(1800);
    let after = format!("{ordinary}🙂b");
    let expected = format!("{ordinary}…");
    assert_eq!(clip_display_text(&after).as_ref(), expected.as_str());
}

#[test]
fn does_not_claim_grapheme_cluster_clipping() {
    let prefix = "a".repeat(1799);
    let text = format!("{prefix}e\u{301}");
    let expected = format!("{prefix}e…");
    assert_eq!(clip_display_text(&text).as_ref(), expected.as_str());
}
