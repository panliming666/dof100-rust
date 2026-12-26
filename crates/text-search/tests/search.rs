use dof100_text_search::{Rank, SearchError, SearchQuery};

fn rank(query: &str, name: &str, id: i32) -> Option<Rank> {
    SearchQuery::new(query).unwrap().rank(id, name).unwrap()
}

#[test]
fn accepted_csharp_text_search_21_cases() {
    use Rank::*;
    let cases = [
        ("#137", "中文测试", Some(NumberExact)),
        ("13", "中文测试", Some(NumberPrefix)),
        ("＃１３７", "中文测试", Some(NumberExact)),
        ("BlueSky", "bluesky", Some(NameExact)),
        ("Blue", "BlueSky", Some(NamePrefix)),
        ("色 天", "蓝色天空", Some(AllWords)),
        ("zwcs", "中文测试", Some(InitialsPrefix)),
        ("wcs", "中文测试", Some(InitialsInside)),
        ("ＺＷＣＳ", "中文测试", Some(InitialsPrefix)),
        ("bs", "BlueSky", Some(InitialsPrefix)),
        ("bs", "Blue-Sky", Some(InitialsPrefix)),
        ("bs", "-BlueSky", Some(InitialsInside)),
        ("zw", "中1文", None),
        ("zw", "中龘文", None),
        ("zw", "龘中文", Some(InitialsInside)),
        ("zw", "中😀文", None),
        ("zzw", "中中中文", Some(InitialsInside)),
        ("z", "中文", None),
        ("sky", "BlueSky", Some(AllWords)),
        ("z文", "中文", None),
        ("bs", "BLUESKY", None),
    ];
    for (query, name, expected) in cases {
        assert_eq!(rank(query, name, 137), expected, "{query} / {name}");
    }
}

#[test]
fn explicit_domain_rejects_unverified_case_and_normalization() {
    for text in ["é", "K", "ß", "e\u{301}", "\u{fb01}", "𠮷", "日本の"] {
        assert!(matches!(
            SearchQuery::new(text),
            Err(SearchError::UnsupportedQuery(_))
        ));
        assert!(matches!(
            SearchQuery::new("abc").unwrap().rank(137, text),
            Err(SearchError::UnsupportedName(_))
        ));
    }
    assert_eq!(
        SearchQuery::new("#137").unwrap().rank(137, "É"),
        Err(SearchError::UnsupportedName('É'))
    );
}

#[test]
fn length_is_utf16_after_supported_normalization() {
    for empty in ["", "　 \t", "\u{00a0}\u{2000}"] {
        assert!(matches!(
            SearchQuery::new(empty),
            Err(SearchError::QueryLength)
        ));
    }
    assert!(SearchQuery::new(&"Ａ".repeat(60)).is_ok());
    assert!(SearchQuery::new(&"😀".repeat(30)).is_ok());
    assert!(matches!(
        SearchQuery::new(&"😀".repeat(31)),
        Err(SearchError::QueryLength)
    ));
    assert!(matches!(
        SearchQuery::new(&"A".repeat(61)),
        Err(SearchError::QueryLength)
    ));
}

#[test]
fn numeric_rank_and_raw_name_are_separate() {
    use Rank::*;
    assert_eq!(rank("##137", "137", 137), Some(NumberExact));
    assert_eq!(rank("13", "13", 137), Some(NumberPrefix));
    assert_eq!(rank("137", "137", 135), Some(NameExact));
    assert_eq!(rank("GM", "ＧＭ", 137), None);
    assert_eq!(rank("gm", "中文GM", 137), Some(AllWords));
    assert_eq!(rank("2147483647", "name", i32::MAX), Some(NumberExact));
    for id in [0, -1, i32::MIN] {
        assert_eq!(
            SearchQuery::new("test").unwrap().rank(id, "test"),
            Err(SearchError::InvalidId)
        );
    }
}

#[test]
fn punctuation_is_not_the_same_as_symbol() {
    use Rank::*;
    assert_eq!(rank("zw", "中-文", 137), Some(InitialsPrefix));
    assert_eq!(rank("zw", "中－文", 137), Some(InitialsPrefix));
    assert_eq!(rank("zw", "中+文", 137), None);
    assert_eq!(rank("zw", "中＋文", 137), None);
    assert_eq!(rank("zw", "中　文", 137), Some(InitialsPrefix));
    assert_eq!(rank("色\u{2003}天", "蓝色天空", 137), Some(AllWords));
    assert_eq!(rank("zw", "　中文", 137), Some(InitialsInside));
}

#[test]
fn verified_thirteen_cjk_punctuation_points_match_the_original_oracle() {
    use Rank::*;
    let points = [
        '\u{3001}', '\u{3002}', '\u{3008}', '\u{3009}', '\u{300a}', '\u{300b}', '\u{300c}',
        '\u{300d}', '\u{300e}', '\u{300f}', '\u{3010}', '\u{3011}', '\u{00b7}',
    ];
    for c in points {
        let text = format!("中{c}文");
        assert_eq!(rank("zw", &text, 137), Some(InitialsPrefix));
        assert_eq!(rank("zw", &format!("{c}中文"), 137), Some(InitialsInside));
        assert_eq!(rank(&text, &text, 137), Some(NameExact));
        assert_eq!(rank(&text, &format!("{text}尾"), 137), Some(NamePrefix));
        assert_eq!(rank("中 文", &text, 137), Some(AllWords));
        assert_eq!(
            rank(&format!("A{c}"), &format!("a{c}"), 137),
            Some(NameExact)
        );
        assert_eq!(rank(&format!("A{c}"), "a+", 137), None);
    }
    assert_eq!(rank("zw", "中+文", 137), None);
    assert_eq!(rank("中。文", "中+文", 137), None);
}

#[test]
fn nearby_unverified_code_points_remain_unsupported() {
    for c in ['\u{3003}', '\u{3007}', '\u{3012}', '\u{ff61}'] {
        let text = format!("中{c}文");
        assert!(matches!(
            SearchQuery::new(&text),
            Err(SearchError::UnsupportedQuery(value)) if value == c
        ));
        assert!(matches!(
            SearchQuery::new("zw").unwrap().rank(137, &text),
            Err(SearchError::UnsupportedName(value)) if value == c
        ));
    }
}

#[test]
fn four_additional_verified_punctuation_points_match_original_rank() {
    use Rank::*;
    for (c, normalized) in [
        ('\u{2026}', "..."),
        ('\u{2014}', "—"),
        ('\u{3014}', "〔"),
        ('\u{3015}', "〕"),
    ] {
        let raw = format!("中{c}文");
        let literal = format!("中{normalized}文");
        assert_eq!(rank("zw", &raw, 137), Some(InitialsPrefix));
        assert_eq!(rank("zw", &format!("{c}中文"), 137), Some(InitialsInside));
        assert_eq!(rank(&raw, &literal, 137), Some(NameExact));
        assert_eq!(rank(&raw, &format!("{literal}尾"), 137), Some(NamePrefix));
        assert_eq!(rank("中 文", &raw, 137), Some(AllWords));
        assert_eq!(
            rank(&format!("A{c}"), &format!("a{normalized}"), 137),
            Some(NameExact)
        );
        assert_eq!(
            rank(&format!("A{c}"), &format!("a{c}"), 137),
            if c == '\u{2026}' {
                None
            } else {
                Some(NameExact)
            }
        );
    }
    assert_eq!(rank("zw", "中+文", 137), None);
    assert_eq!(rank("中…文", "中+文", 137), None);
}

#[test]
fn ellipsis_normalizes_query_only_and_expansion_counts_utf16() {
    use Rank::*;
    assert_eq!(rank("中…文", "中…文", 137), None);
    assert_eq!(rank("中…文", "中...文", 137), Some(NameExact));
    assert_eq!(rank("…", "...", 137), Some(NameExact));
    assert_eq!(rank("…", "…", 137), None);
    assert_eq!(rank(&"…".repeat(20), &".".repeat(60), 137), Some(NameExact));
    assert!(matches!(
        SearchQuery::new(&"…".repeat(21)),
        Err(SearchError::QueryLength)
    ));
}

#[test]
fn adjacent_unverified_punctuation_remains_unsupported() {
    for c in ['\u{2013}', '\u{2025}', '\u{3013}', '\u{3016}'] {
        let raw = format!("中{c}文");
        assert!(matches!(
            SearchQuery::new(&raw),
            Err(SearchError::UnsupportedQuery(value)) if value == c
        ));
        assert!(matches!(
            SearchQuery::new("zw").unwrap().rank(137, &raw),
            Err(SearchError::UnsupportedName(value)) if value == c
        ));
    }
}
