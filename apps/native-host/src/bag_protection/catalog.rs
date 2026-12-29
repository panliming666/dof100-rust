//! Finite fixed-Source directories only; no default category for unknown IDs.
use crate::store::StoreError;
use serde::Deserialize;
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    source_sha256: String,
    directories: BTreeMap<String, usize>,
    entries: Vec<[i64; 3]>,
}
static CATALOG: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
static GIFTS: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
static SPECIAL_KINDS: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
static AVATAR_KINDS: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
static COLLECTIONS: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();

fn load(
    input: &str,
    directories: BTreeMap<String, usize>,
    count: usize,
    ranges: &[(i64, i64)],
) -> Result<Catalog, StoreError> {
    let data: Catalog = serde_json::from_str(input).map_err(|_| StoreError::InvalidRecord)?;
    if data.schema != 1
        || data.source_commit != "fd72e69992bcdf9cf46257469944832420df8a28"
        || data.source_sha256.len() != 64
        || !data.source_sha256.bytes().all(|b| b.is_ascii_hexdigit())
        || data.directories != directories
        || data.entries.len() != count
        || data.entries.iter().any(|row| {
            row[0] <= 0 || row[0] >= i64::from(u32::MAX) || !ranges.contains(&(row[1], row[2]))
        })
        || data.entries.windows(2).any(|rows| rows[0][0] >= rows[1][0])
    {
        return Err(StoreError::InvalidRecord);
    }
    Ok(data)
}
pub(super) fn lookup(item: i64) -> Result<Option<(i32, i32)>, StoreError> {
    let catalog = CATALOG
        .get_or_init(|| {
            load(
                include_str!("../../resources/native-entry/protection-category-catalog.json"),
                BTreeMap::from([
                    ("EnchantCards.Items".into(), 1239),
                    ("FatiguePotions.Available".into(), 33),
                    ("PremiumContracts.Rules".into(), 55),
                ]),
                1327,
                &[(65, 120), (233, 288)],
            )
        })
        .as_ref()
        .map_err(|_| StoreError::InvalidRecord)?;
    let base = catalog
        .entries
        .binary_search_by_key(&item, |row| row[0])
        .ok()
        .map(|index| {
            let row = catalog.entries[index];
            (row[1] as i32, row[2] as i32)
        });
    if base.is_some() {
        return Ok(base);
    }
    let gifts = GIFTS
        .get_or_init(|| {
            load(
                include_str!("../../resources/native-entry/protection-gift-definitions.json"),
                BTreeMap::from([("GiftCatalog.Definitions".into(), 23559)]),
                23559,
                &[(65, 120)],
            )
        })
        .as_ref()
        .map_err(|_| StoreError::InvalidRecord)?;
    let gift = gifts
        .entries
        .binary_search_by_key(&item, |row| row[0])
        .ok()
        .map(|index| {
            let row = gifts.entries[index];
            (row[1] as i32, row[2] as i32)
        });
    if gift.is_some() {
        return Ok(gift);
    }
    let kinds = SPECIAL_KINDS
        .get_or_init(|| {
            load(
                include_str!("../../resources/native-entry/protection-special-kinds.json"),
                BTreeMap::from([
                    ("GiftCatalog.Kinds/[artifact blue]".into(), 44),
                    ("GiftCatalog.Kinds/[artifact green]".into(), 42),
                    ("GiftCatalog.Kinds/[artifact red]".into(), 59),
                    ("GiftCatalog.Kinds/[creature]".into(), 938),
                    ("GiftCatalog.Kinds/[odd]".into(), 9),
                    ("GiftCatalog.Kinds/[talisman]".into(), 1071),
                ]),
                2163,
                &[(9, 64), (65, 120)],
            )
        })
        .as_ref()
        .map_err(|_| StoreError::InvalidRecord)?;
    let special = kinds
        .entries
        .binary_search_by_key(&item, |row| row[0])
        .ok()
        .map(|index| {
            let row = kinds.entries[index];
            (row[1] as i32, row[2] as i32)
        });
    if special.is_some() {
        return Ok(special);
    }
    let avatars = AVATAR_KINDS
        .get_or_init(|| {
            load(
                include_str!("../../resources/native-entry/protection-avatar-kinds.json"),
                BTreeMap::from([
                    ("GiftCatalog.Kinds/[hat avatar]".into(), 16944),
                    ("GiftCatalog.Kinds/[hair avatar]".into(), 14894),
                    ("GiftCatalog.Kinds/[face avatar]".into(), 13643),
                    ("GiftCatalog.Kinds/[coat avatar]".into(), 16275),
                    ("GiftCatalog.Kinds/[pants avatar]".into(), 15418),
                    ("GiftCatalog.Kinds/[shoes avatar]".into(), 15392),
                    ("GiftCatalog.Kinds/[breast avatar]".into(), 14679),
                    ("GiftCatalog.Kinds/[waist avatar]".into(), 13865),
                    ("GiftCatalog.Kinds/[skin avatar]".into(), 7708),
                    ("GiftCatalog.Kinds/[aurora avatar]".into(), 943),
                    ("GiftCatalog.Kinds/[weapon avatar]".into(), 2029),
                ]),
                131790,
                &[(9, 64), (65, 120)],
            )
        })
        .as_ref()
        .map_err(|_| StoreError::InvalidRecord)?;
    let avatar = avatars
        .entries
        .binary_search_by_key(&item, |row| row[0])
        .ok()
        .map(|index| {
            let row = avatars.entries[index];
            (row[1] as i32, row[2] as i32)
        });
    if avatar.is_some() {
        return Ok(avatar);
    }
    let collections = COLLECTIONS
        .get_or_init(|| {
            load(
                include_str!("../../resources/native-entry/protection-collection-catalog.json"),
                BTreeMap::from([
                    ("CharStore.AdditionalGiftEmblems".into(), 23),
                    ("CharStore.MailAvatarEmblemIds".into(), 1364),
                    ("MedalDaphne.Emblems".into(), 2117),
                    ("QuestCollectionDrops.Items".into(), 77),
                ]),
                2214,
                &[(177, 232), (289, 344)],
            )
        })
        .as_ref()
        .map_err(|_| StoreError::InvalidRecord)?;
    Ok(collections
        .entries
        .binary_search_by_key(&item, |row| row[0])
        .ok()
        .map(|index| {
            let row = collections.entries[index];
            (row[1] as i32, row[2] as i32)
        }))
}
