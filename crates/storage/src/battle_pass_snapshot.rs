//! 独立普通战令账号快照 envelope，只适用于合成仓储；不是角色V4或C#格式。
use crate::{SnapshotError, VersionedBattlePass, snapshot::crc32};
use dof100_domain::{
    AccountId,
    battle_pass::{
        BattlePass, ORDINARY_BATTLE_PASS_BODY_BYTES, ORDINARY_BATTLE_PASS_CATALOG_GENERATION,
    },
};
use std::num::NonZeroU64;

const MAGIC: &[u8; 4] = b"DBP1";
const VERSION: u16 = 1;
const HEADER_BYTES: usize = 34;
const CRC_BYTES: usize = 4;
pub const MAX_BATTLE_PASS_SNAPSHOT_BYTES: usize =
    HEADER_BYTES + ORDINARY_BATTLE_PASS_BODY_BYTES + CRC_BYTES;

pub struct BattlePassSnapshotCodec {
    generation: NonZeroU64,
}

impl BattlePassSnapshotCodec {
    pub fn new(generation: NonZeroU64) -> Self {
        Self { generation }
    }

    pub fn encode(&self, row: &VersionedBattlePass) -> Result<Vec<u8>, SnapshotError> {
        let body = row
            .state
            .encode_ordinary_body()
            .map_err(|_| SnapshotError::InvalidState)?;
        if (body.as_slice() == [0]) != (row.revision == 0) {
            return Err(SnapshotError::InvalidState);
        }
        let mut out = Vec::with_capacity(HEADER_BYTES + body.len() + CRC_BYTES);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&ORDINARY_BATTLE_PASS_CATALOG_GENERATION.to_le_bytes());
        out.extend_from_slice(&self.generation.get().to_le_bytes());
        out.extend_from_slice(&row.state.owner().get().to_le_bytes());
        out.extend_from_slice(&row.revision.to_le_bytes());
        let size = u16::try_from(body.len()).map_err(|_| SnapshotError::TooLarge)?;
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&body);
        let checksum = crc32(&out);
        out.extend_from_slice(&checksum.to_le_bytes());
        Ok(out)
    }

    /// 严格限定预期账号；失败不推断为空记录或迁移数据。
    pub fn decode(
        &self,
        owner: AccountId,
        bytes: &[u8],
    ) -> Result<VersionedBattlePass, SnapshotError> {
        if bytes.len() > MAX_BATTLE_PASS_SNAPSHOT_BYTES {
            return Err(SnapshotError::TooLarge);
        }
        if bytes.len() < HEADER_BYTES + 1 + CRC_BYTES {
            return Err(SnapshotError::Truncated);
        }
        let payload_end = bytes.len() - CRC_BYTES;
        let get_u16 = |offset: usize| -> Result<u16, SnapshotError> {
            Ok(u16::from_le_bytes(
                bytes[offset..offset + 2]
                    .try_into()
                    .map_err(|_| SnapshotError::Truncated)?,
            ))
        };
        let get_u64 = |offset: usize| -> Result<u64, SnapshotError> {
            Ok(u64::from_le_bytes(
                bytes[offset..offset + 8]
                    .try_into()
                    .map_err(|_| SnapshotError::Truncated)?,
            ))
        };
        let saved_crc = u32::from_le_bytes(
            bytes[payload_end..]
                .try_into()
                .map_err(|_| SnapshotError::Truncated)?,
        );
        if crc32(&bytes[..payload_end]) != saved_crc {
            return Err(SnapshotError::ChecksumMismatch);
        }
        if &bytes[..4] != MAGIC {
            return Err(SnapshotError::InvalidMagic);
        }
        if get_u16(4)? != VERSION {
            return Err(SnapshotError::UnsupportedVersion);
        }
        if get_u16(6)? != ORDINARY_BATTLE_PASS_CATALOG_GENERATION
            || get_u64(8)? != self.generation.get()
        {
            return Err(SnapshotError::RulesMismatch);
        }
        if get_u64(16)? != owner.get() {
            return Err(SnapshotError::InvalidState);
        }
        let revision = get_u64(24)?;
        let size = usize::from(get_u16(32)?);
        if size != payload_end - HEADER_BYTES
            || !matches!(size, 1 | ORDINARY_BATTLE_PASS_BODY_BYTES)
        {
            return Err(SnapshotError::InvalidState);
        }
        let body = &bytes[HEADER_BYTES..payload_end];
        if (body == [0]) != (revision == 0) {
            return Err(SnapshotError::InvalidState);
        }
        let state = BattlePass::decode_ordinary_body(owner, body)
            .map_err(|_| SnapshotError::InvalidState)?;
        Ok(VersionedBattlePass { state, revision })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dof100_domain::battle_pass::{BattlePassContext, MissionCategory};

    fn codec(generation: u64) -> BattlePassSnapshotCodec {
        BattlePassSnapshotCodec::new(NonZeroU64::new(generation).unwrap())
    }
    fn owner() -> AccountId {
        AccountId::new(117).unwrap()
    }
    fn sample() -> VersionedBattlePass {
        let mut state = BattlePass::new(owner());
        let context = BattlePassContext {
            owner: owner(),
            unix_seconds: 7000 * 86400 - 7200,
            activity_open: true,
        };
        state.record_shop_visit(context, 2, 1, 0).unwrap();
        state
            .claim_mission(context, MissionCategory::Daily, 2, 1)
            .unwrap();
        VersionedBattlePass { state, revision: 2 }
    }

    fn fix_crc(bytes: &mut [u8]) {
        let end = bytes.len() - 4;
        let crc = crc32(&bytes[..end]);
        bytes[end..].copy_from_slice(&crc.to_le_bytes());
    }

    #[test]
    fn separate_account_envelope_roundtrips_deterministically() {
        let codec = codec(1);
        let empty = VersionedBattlePass {
            state: BattlePass::new(owner()),
            revision: 0,
        };
        let bytes = codec.encode(&empty).unwrap();
        assert_eq!(bytes.len(), 39);
        assert_eq!(codec.decode(owner(), &bytes).unwrap(), empty);
        let row = sample();
        let first = codec.encode(&row).unwrap();
        assert_eq!(first.len(), MAX_BATTLE_PASS_SNAPSHOT_BYTES);
        assert_eq!(codec.encode(&row).unwrap(), first);
        assert_eq!(codec.decode(owner(), &first).unwrap(), row);
    }

    #[test]
    fn invalid_header_identity_bounds_and_checksums_never_restore() {
        let row = sample();
        let c = codec(1);
        let bytes = c.encode(&row).unwrap();
        assert_eq!(
            codec(2).decode(owner(), &bytes),
            Err(SnapshotError::RulesMismatch)
        );
        assert_eq!(
            c.decode(AccountId::new(118).unwrap(), &bytes),
            Err(SnapshotError::InvalidState)
        );
        for (offset, expected) in [
            (0, SnapshotError::InvalidMagic),
            (4, SnapshotError::UnsupportedVersion),
            (6, SnapshotError::RulesMismatch),
            (8, SnapshotError::RulesMismatch),
            (16, SnapshotError::InvalidState),
            (32, SnapshotError::InvalidState),
            (HEADER_BYTES + 1, SnapshotError::InvalidState),
        ] {
            let mut corrupt = bytes.clone();
            let mask = if offset == HEADER_BYTES + 1 {
                corrupt[offset]
            } else {
                1
            };
            corrupt[offset] ^= mask;
            assert_eq!(
                c.decode(owner(), &corrupt),
                Err(SnapshotError::ChecksumMismatch)
            );
            fix_crc(&mut corrupt);
            assert_eq!(c.decode(owner(), &corrupt), Err(expected));
        }
        assert_eq!(
            c.decode(owner(), &bytes[..20]),
            Err(SnapshotError::Truncated)
        );
        let mut extra = bytes;
        extra.push(0);
        assert_eq!(c.decode(owner(), &extra), Err(SnapshotError::TooLarge));
    }

    #[test]
    fn empty_and_initialized_revision_cannot_be_forged_or_swapped() {
        let c = codec(1);
        let empty = VersionedBattlePass {
            state: BattlePass::new(owner()),
            revision: 1,
        };
        assert_eq!(c.encode(&empty), Err(SnapshotError::InvalidState));
        let mut row = sample();
        row.revision = 0;
        assert_eq!(c.encode(&row), Err(SnapshotError::InvalidState));
        row.revision = 2;
        let mut bytes = c.encode(&row).unwrap();
        bytes[24..32].fill(0);
        fix_crc(&mut bytes);
        assert_eq!(c.decode(owner(), &bytes), Err(SnapshotError::InvalidState));
    }
}
