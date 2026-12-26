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
