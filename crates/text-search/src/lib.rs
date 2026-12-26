//! Closed-domain text ranking. This module has no catalog or application authority.

use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Rank {
    NumberExact = 0,
    NumberPrefix = 1,
    NameExact = 2,
    NamePrefix = 3,
    AllWords = 4,
    InitialsPrefix = 5,
    InitialsInside = 6,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchError {
    QueryLength,
    UnsupportedQuery(char),
    UnsupportedName(char),
    InvalidId,
}

#[derive(Debug, Clone)]
pub struct SearchQuery {
    normalized: String,
    digits: Option<String>,
    words: Vec<String>,
    initials: Vec<u8>,
    prefix: Vec<usize>,
}

impl SearchQuery {
    /// Normalize only the documented, supported character domain. The length
    /// limit is counted in UTF-16 units, as in the C# text search entry.
    pub fn new(raw: &str) -> Result<Self, SearchError> {
        let mut normalized = String::new();
        if let Some(c) = raw.chars().find(|&c| !supported(c)) {
            return Err(SearchError::UnsupportedQuery(c));
        }
        for c in raw.trim_matches(dotnet_space).chars() {
            if c == '\u{2026}' {
                // The verified FormKC mapping expands the query only.
                normalized.push_str("...");
            } else {
                normalized.push(query_character(c));
            }
        }
        if !(1..=60).contains(&normalized.encode_utf16().count()) {
            return Err(SearchError::QueryLength);
        }
        let digits = normalized.trim_start_matches('#');
        let digits = (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
            .then(|| digits.to_owned());
        let normalized = fold_literal(&normalized);
        let words = normalized
            .split(dotnet_space)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        let initials =
            if normalized.len() >= 2 && normalized.bytes().all(|b| b.is_ascii_alphabetic()) {
                normalized.as_bytes().to_vec()
            } else {
                Vec::new()
            };
        let mut prefix = vec![0; initials.len()];
        let mut matched = 0;
        for i in 1..initials.len() {
            while matched > 0 && initials[i] != initials[matched] {
                matched = prefix[matched - 1];
            }
            if initials[i] == initials[matched] {
                matched += 1;
            }
            prefix[i] = matched;
        }
        Ok(Self {
            normalized,
            digits,
            words,
            initials,
            prefix,
        })
    }

    /// Compare an explicitly supplied positive signed-32-bit ID and display
    /// name. An unsupported name is an error, not an inferred non-match.
    pub fn rank(&self, id: i32, name: &str) -> Result<Option<Rank>, SearchError> {
        if id <= 0 {
            return Err(SearchError::InvalidId);
        }
        if let Some(c) = name.chars().find(|&c| !supported(c)) {
            return Err(SearchError::UnsupportedName(c));
        }
        if let Some(digits) = &self.digits {
            let decimal = id.to_string();
            if decimal == *digits {
                return Ok(Some(Rank::NumberExact));
            }
            if decimal.starts_with(digits.as_str()) {
                return Ok(Some(Rank::NumberPrefix));
            }
        }
        let folded = fold_literal(name);
        if folded == self.normalized {
            return Ok(Some(Rank::NameExact));
        }
        if folded.starts_with(self.normalized.as_str()) {
            return Ok(Some(Rank::NamePrefix));
        }
        if self.words.iter().all(|word| folded.contains(word.as_str())) {
            return Ok(Some(Rank::AllWords));
        }
        Ok(self.initials_rank(name))
    }

    fn initials_rank(&self, name: &str) -> Option<Rank> {
        if self.initials.is_empty() {
            return None;
        }
        let mut matched = 0;
        let mut consumed = 0;
        let mut first_at_start = false;
        let mut previous: Option<char> = None;
        for (index, c) in name.chars().enumerate() {
            let prev = previous.replace(c);
            let token = if c.is_ascii_alphabetic() {
                if prev.is_some_and(|p| {
                    p.is_ascii_alphabetic() && !(p.is_ascii_lowercase() && c.is_ascii_uppercase())
                }) {
                    continue;
                }
                c.to_ascii_uppercase() as u8
            } else if dotnet_space(c) || punctuation(c) {
                continue;
            } else {
                han_initials().get(&c).copied().unwrap_or(0)
            };
            if consumed == 0 {
                first_at_start = index == 0;
            }
            consumed += 1;
            while matched > 0 && token != self.initials[matched] {
                matched = self.prefix[matched - 1];
            }
            if token == self.initials[matched] {
                matched += 1;
            }
            if matched == self.initials.len() {
                return Some(if first_at_start && consumed == self.initials.len() {
                    Rank::InitialsPrefix
                } else {
                    Rank::InitialsInside
                });
            }
        }
        None
    }
}

// No generic Unicode case folding or normalization is attempted.
fn supported(c: char) -> bool {
    c.is_ascii()
        || ('\u{ff01}'..='\u{ff5e}').contains(&c)
        || ('\u{4e00}'..='\u{9fff}').contains(&c)
        || c == '\u{1f600}'
        || dotnet_space(c)
        || verified_cjk_punctuation(c)
}

fn dotnet_space(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'..='\u{000d}'
            | ' '
            | '\u{0085}'
            | '\u{00a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

fn query_character(c: char) -> char {
    if ('\u{ff01}'..='\u{ff5e}').contains(&c) {
        // The entire supported full-width ASCII interval has this mapping.
        char::from_u32(u32::from(c) - 0xfee0).expect("ASCII width conversion")
    } else if matches!(
        c,
        '\u{00a0}' | '\u{2000}'..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
    ) {
        ' '
    } else {
        c
    }
}

fn fold_literal(text: &str) -> String {
    // Unlike the query, the candidate name is never width-normalized.
    text.chars()
        .map(|c| {
            if ('\u{ff41}'..='\u{ff5a}').contains(&c) {
                char::from_u32(u32::from(c) - 32).expect("full-width ASCII case conversion")
            } else {
                c.to_ascii_uppercase()
            }
        })
        .collect()
}

// Exact finite punctuation set checked with the original helper on
// .NET SDK 10.0.404 (17 code points, no general category inference).
fn verified_cjk_punctuation(c: char) -> bool {
    matches!(
        c,
        '\u{00b7}' | '\u{3001}' | '\u{3002}' | '\u{3008}'..='\u{3011}'
    ) || matches!(c, '\u{2014}' | '\u{2026}' | '\u{3014}' | '\u{3015}')
}

fn punctuation(c: char) -> bool {
    // .NET distinguishes punctuation from symbols: e.g. '+' is a break.
    const ASCII_PUNCTUATION: &str = "!\"#%&'()*,-./:;?@[\\]_{}";
    ASCII_PUNCTUATION.contains(query_character(c)) || verified_cjk_punctuation(c)
}

static HAN: OnceLock<BTreeMap<char, u8>> = OnceLock::new();

fn han_initials() -> &'static BTreeMap<char, u8> {
    HAN.get_or_init(|| {
        let mut map = BTreeMap::new();
        for line in include_str!("../data/gb2312_initials.txt").lines() {
            let (initial, chars) = line.split_once(':').expect("generated group");
            let initial = initial.as_bytes()[0];
            for c in chars.chars() {
                map.insert(c, initial);
            }
        }
        map
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frozen_standard_map() {
        let mut hash = 0xcbf29ce484222325_u64;
        let mut groups = String::new();
        let mut counts = Vec::new();
        for line in include_str!("../data/gb2312_initials.txt").lines() {
            let (initial, chars) = line.split_once(':').unwrap();
            assert_eq!(initial.len(), 1);
            groups.push_str(initial);
            counts.push(chars.chars().count());
            for c in chars.chars() {
                for b in (u32::from(c) as u16)
                    .to_le_bytes()
                    .into_iter()
                    .chain(initial.bytes())
                {
                    hash = (hash ^ u64::from(b)).wrapping_mul(0x100000001b3);
                }
                assert_eq!(han_initials().get(&c), Some(&initial.as_bytes()[0]));
            }
        }
        assert_eq!(han_initials().len(), 3755);
        assert_eq!(groups, "ABCDEFGHJKLMNOPQRSTWXYZ");
        assert_eq!(
            counts,
            [
                36, 184, 233, 184, 22, 125, 155, 181, 295, 100, 248, 151, 81, 8, 122, 157, 59, 286,
                156, 120, 223, 306, 323
            ]
        );
        assert_eq!(hash, 0xd9e4ad26c4268292);
    }
}
