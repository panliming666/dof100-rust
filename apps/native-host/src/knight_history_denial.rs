//! Detached A051 source refusal projection only.
//! Fixed fd72 Activities03/GameServer.JoustWindow03.cs:40--55,252--270.
//! Current ordinary Lv1 refusal precedes any race/history read or creation.
//! This pure comparator is not an owner, endpoint, readiness or activity
//! authorization. A future caller must establish all those real facts
//! independently. No runtime registration, state, race, wager or reward.
use crate::{store::StoreError, town_entry::EntryPacket};

/// Future dedicated read-only refusal field on the already validated local
/// profile. This field must not participate in ordinary N108, activity
/// eligibility, any positive history/race action, or operator authority.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum KnightHistoryProfile {
    #[default]
    Unsupported,
    Closed,
    Active,
}
impl KnightHistoryProfile {
    pub(crate) fn from_snapshot(raw: &crate::activity_control::ActivitySnapshot) -> Self {
        let Some(entry) = raw.events.iter().find(|e| e.id == 2365) else {
            return Self::Unsupported;
        };
        if entry.start_utc.is_some()
            || entry.end_utc.is_some()
            || !raw.events.iter().any(|e| e.id == 2403 && !e.enabled)
            || raw.events.iter().any(|e| e.enabled && e.id != 2365)
        {
            return Self::Unsupported;
        }
        match (raw.master_enabled, entry.enabled) {
            (false, false) => Self::Closed,
            (true, true) => Self::Active,
            _ => Self::Unsupported,
        }
    }
}

const LOW_LEVEL: &str = "骑士大竞猜 · 角色达到 50 级后才可参与";
const MALFORMED: &str = "骑士大竞猜 · 请求格式不符，请重新打开活动";

/// Restrict this detached projection to exactly the planned genuine Lv1
/// fixture's six cases. The original ignores the 13-byte common segment,
/// but other contents, levels, opcodes or lengths are not claimed here.
/// This never approves a history lookup and has no database input/output.
pub(super) fn exact_lv1_history_refusal(
    level: u16,
    body: &[u8],
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    if level != 1 {
        return Ok(None);
    }
    let reason = if body.is_empty() || body == [0; 13] {
        LOW_LEVEL
    } else if body == [0] {
        MALFORMED
    } else {
        return Ok(None);
    };
    let mut packets = vec![EntryPacket {
        class: 1,
        opcode: 1287,
        body: vec![0, 1, 0],
        compressed: false,
    }];
    crate::ordinary3_entry::feedback(&mut packets, reason)?;
    Ok(Some(packets))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    #[test]
    fn exact_source_lv1_history_refusal_order_and_fixed_feedback() {
        let digest = |bytes: &[u8]| format!("{:x}", Sha256::digest(bytes));
        for (body, hashes) in [
            (
                vec![],
                [
                    "4bf388cc8f41e0f6d54ea32be467d4d2e9c2bbcde5448b6d92794faddd3dbfe5",
                    "13da3585713556e03cbce9d75e1c281a676fa868e4e364e51763dd046259eca9",
                ],
            ),
            (
                vec![0; 13],
                [
                    "4bf388cc8f41e0f6d54ea32be467d4d2e9c2bbcde5448b6d92794faddd3dbfe5",
                    "13da3585713556e03cbce9d75e1c281a676fa868e4e364e51763dd046259eca9",
                ],
            ),
            (
                vec![0],
                [
                    "f3b3ffb11662e982369e1beb75e28e6f1a55f8b43fa5c6615723858f7882a60e",
                    "53dfcc104c5f338b601c83bf9cefed0392478b37a91e6292aea6b6d46ed0aae4",
                ],
            ),
        ] {
            // Static independent CP54936 source-literal hashes, not actual
            // original or native transport evidence. Future actual receipt
            // and current authenticated owner tests remain required.
            let frames = exact_lv1_history_refusal(1, &body).unwrap().unwrap();
            assert_eq!(
                frames
                    .iter()
                    .map(|p| (p.class, p.opcode))
                    .collect::<Vec<_>>(),
                [(1, 1287), (0, 488), (0, 488)]
            );
            assert!(frames.iter().all(|p| !p.compressed));
            assert_eq!(frames[0].body, [0, 1, 0]);
            assert_eq!(digest(&frames[1].body), hashes[0]);
            assert_eq!(digest(&frames[2].body), hashes[1]);
        }
    }
    #[test]
    fn explicit_isolated_profile_only() {
        use crate::activity_control::ActivitySnapshot;
        let mut raw=ActivitySnapshot::parse(r#"{"Revision":1,"MasterEnabled":false,"Events":[{"Id":2365,"Name":"骑士大竞猜","Enabled":false},{"Id":2403,"Name":"黄金之沙","Enabled":false}]}"#).unwrap();
        assert_eq!(
            KnightHistoryProfile::from_snapshot(&raw),
            KnightHistoryProfile::Closed
        );
        raw.master_enabled = true;
        raw.events
            .iter_mut()
            .find(|e| e.id == 2365)
            .unwrap()
            .enabled = true;
        assert_eq!(
            KnightHistoryProfile::from_snapshot(&raw),
            KnightHistoryProfile::Active
        );
        let mut mixed = raw.clone();
        mixed
            .events
            .iter_mut()
            .find(|e| e.id == 2403)
            .unwrap()
            .enabled = true;
        assert_eq!(
            KnightHistoryProfile::from_snapshot(&mixed),
            KnightHistoryProfile::Unsupported
        );
        let mut absent = raw.clone();
        absent.events.retain(|e| e.id != 2403);
        assert_eq!(
            KnightHistoryProfile::from_snapshot(&absent),
            KnightHistoryProfile::Unsupported
        );
        raw.events
            .iter_mut()
            .find(|e| e.id == 2365)
            .unwrap()
            .start_utc = Some("2020-01-01T00:00:00Z".into());
        assert_eq!(
            KnightHistoryProfile::from_snapshot(&raw),
            KnightHistoryProfile::Unsupported
        );
    }

    #[test]
    fn refuses_other_unverified_levels_and_request_shapes() {
        for level in [0, 2, 49, 50, 100] {
            assert!(exact_lv1_history_refusal(level, &[]).unwrap().is_none());
        }
        for body in [vec![1], vec![0; 2], vec![0; 12], vec![1; 13], vec![0; 14]] {
            assert!(exact_lv1_history_refusal(1, &body).unwrap().is_none());
        }
    }
}
