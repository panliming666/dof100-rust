//! Minimal, generated metadata for source-confirmed ordinary materials only.
//! A catalog row describes a stack's category and limit; it is not authority
//! to consume, grant, trade, or bypass a character's ownership or slot locks.
use std::{collections::BTreeMap, io::Read, sync::OnceLock};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PlainMaterial {
    pub start: i32,
    pub capacity: i64,
}

const SOURCE: &str = "source_commit=68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const MAX_UNCOMPRESSED: u64 = 8 * 1024 * 1024;

fn parse(raw: &str) -> Option<BTreeMap<i64, PlainMaterial>> {
    let mut lines = raw.lines();
    if lines.next()? != "schema=1"
        || lines.next()? != SOURCE
        || lines.next()? != "item\tstart\tcapacity"
    {
        return None;
    }
    let mut rows = BTreeMap::new();
    let mut previous = 0;
    for line in lines {
        let mut fields = line.split('\t');
        let item: i64 = fields.next()?.parse().ok()?;
        let start: i32 = fields.next()?.parse().ok()?;
        let capacity: i64 = fields.next()?.parse().ok()?;
        if fields.next().is_some()
            || item <= previous
            || item >= i64::from(u32::MAX)
            || !matches!(start, 121 | 233)
            || !(2..=i64::from(i32::MAX)).contains(&capacity)
        {
            return None;
        }
        rows.insert(item, PlainMaterial { start, capacity });
        previous = item;
    }
    if rows.is_empty() {
        return None;
    }
    Some(rows)
}
fn load() -> Option<BTreeMap<i64, PlainMaterial>> {
    let data = include_bytes!("../resources/native-entry/plain-material-catalog.tsv.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(data.as_slice())
        .take(MAX_UNCOMPRESSED + 1)
        .read_to_string(&mut text)
        .ok()?;
    if text.len() as u64 > MAX_UNCOMPRESSED {
        return None;
    }
    parse(&text)
}
pub(crate) fn lookup(item: i64) -> Option<PlainMaterial> {
    static DATA: OnceLock<Option<BTreeMap<i64, PlainMaterial>>> = OnceLock::new();
    DATA.get_or_init(load).as_ref()?.get(&item).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_catalog_contains_expected_source_plain_materials_only() {
        let table = load().expect("verified embedded material catalog");
        for item in [3027, 3028, 3030, 3142, 3151, 3156] {
            assert_eq!(
                table.get(&item),
                Some(&PlainMaterial {
                    start: 121,
                    capacity: i64::from(i32::MAX)
                })
            );
        }
        for item in [
            0,
            1065,
            6002,
            6004,
            3610,
            3619,
            10002610,
            10002617,
            10302653,
            i64::from(u32::MAX),
        ] {
            assert!(!table.contains_key(&item));
        }
        assert_eq!(table.len(), 842);
    }

    #[test]
    fn invalid_catalog_metadata_fails_closed() {
        let header = format!("schema=1\n{SOURCE}\nitem\tstart\tcapacity\n");
        for rows in [
            "",
            "10\t121\t0\n",
            "10\t65\t1000\n",
            "10\t121\t1000\n10\t121\t1000\n",
            "20\t121\t1000\n10\t233\t1000\n",
            "4294967295\t121\t1000\n",
            "10\t121\t2147483648\n",
        ] {
            assert!(parse(&(header.clone() + rows)).is_none());
        }
        assert!(parse(&(header + "10\t121\t1000\n20\t233\t20\n")).is_some());
    }
}
