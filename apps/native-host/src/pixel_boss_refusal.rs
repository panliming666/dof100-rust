//! Detached A097 exact original current-owner first boss-unqualified
//! refusal shape. Original #682 source actual52757683909/job163290170925.
//! A pure expected packet sequence only; no writer, boss, reward, asset,
//! current-owner proof, runtime registration or generic C680 support.
use crate::{
    mailbox, pixel_entry,
    store::{JourneyDocument, StoreError},
    town_entry::EntryPacket,
};

pub(crate) fn exact_request(body: &[u8]) -> bool {
    body.len() == 12
        && body
            .chunks_exact(4)
            .zip([601i32, 1, 0])
            .all(|(a, b)| a == b.to_le_bytes())
}

fn feedback(active: bool, mode: u8) -> Vec<u8> {
    // Fixed source CodePage54936: exact literal private text only.
    let text: &[u8] = if active {
        &[
            207, 241, 203, 216, 211, 194, 202, 191, 180, 243, 180, 180, 212, 236, 32, 161, 164, 32,
            199, 235, 207, 200, 205, 234, 179, 201, 182, 212, 211, 166, 204, 214, 183, 165, 163,
            172, 195, 191, 183, 221, 210, 209, 193, 236, 200, 161, 181, 196, 189, 177, 192, 248,
            178, 187, 196, 220, 214, 216, 184, 180, 193, 236, 200, 161, 161, 163,
        ]
    } else {
        &[
            207, 241, 203, 216, 211, 194, 202, 191, 180, 243, 180, 180, 212, 236, 32, 161, 164, 32,
            187, 238, 182, 175, 206, 180, 191, 170, 198, 244, 161, 163,
        ]
    };
    let mut body = vec![mode];
    body.extend((text.len() as u32).to_le_bytes());
    body.extend(text);
    body
}

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}

/// Closed canonical default or exact first-entry archive only. Active
/// original refusal is admitted solely for exact canonical Version1 with
/// no trip, boss wins, owed reward or other state; projection checks the
/// entire native own expected document, not a request-supplied actor.
pub(crate) fn refusal_packets(
    document: &JourneyDocument,
    owner: &str,
    day: i32,
    active: bool,
    body: &[u8],
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    if !exact_request(body) {
        return Ok(None);
    }
    let Some(panel) = pixel_entry::projection(document, owner, day)? else {
        return Ok(None);
    };
    let base = mailbox::default_document();
    let version = if document.document.as_ref().is_none_or(|v| v == &base) {
        0
    } else {
        let Some(version) = document
            .document
            .as_ref()
            .and_then(|d| d["Festivals"][owner]["Town601"]["Version"].as_i64())
        else {
            return Ok(None);
        };
        version
    };
    if (active && version != 1) || (!active && !matches!(version, 0 | 1)) {
        return Ok(None);
    }
    let mut packets = vec![packet(1, 680, vec![0, 19, 0, 0x59, 2, 0, 0])];
    if active {
        packets.push(packet(0, 1940, panel));
    }
    packets.push(packet(0, 488, feedback(active, 2)));
    packets.push(packet(0, 488, feedback(active, 3)));
    Ok(Some(packets))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::festival::NativeFestivalCatalog;
    use serde_json::json;

    #[test]
    fn fixed_closed_and_unqualified_expected_only() -> Result<(), StoreError> {
        let owner = "pure-boss-refusal";
        let day = 700000;
        let input = [601i32, 1, 0]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect::<Vec<_>>();
        let absent = JourneyDocument {
            revision: 0,
            document: None,
        };
        let closed = refusal_packets(&absent, owner, day, false, &input)?
            .ok_or(StoreError::InvalidRecord)?;
        assert_eq!(
            closed
                .iter()
                .map(|p| (p.class, p.opcode))
                .collect::<Vec<_>>(),
            vec![(1, 680), (0, 488), (0, 488)]
        );
        assert_eq!(closed[0].body, [0, 19, 0, 0x59, 2, 0, 0]);
        assert!(refusal_packets(&absent, owner, day, true, &input)?.is_none());
        let mut book = NativeFestivalCatalog::pinned()?.normalize_account(None)?;
        book["Town601"]["Version"] = json!(1);
        book["Pixel"]["Day"] = json!(day);
        book["Pixel"]["Revision"] = json!(1);
        book["Pixel"]["LastConnect"] = json!(day);
        book["Pixel"]["PixelBossMask"] = json!(0);
        book["Pixel"]["Today"] = json!({"0":1,"3":0});
        book["Pixel"]["Total"] = json!({"0":1,"1":1,"2":1,"17":0});
        let mut doc = mailbox::default_document();
        doc["Festivals"][owner] = book;
        let actual = JourneyDocument {
            revision: 1,
            document: Some(doc),
        };
        let retained = actual.clone();
        let active =
            refusal_packets(&actual, owner, day, true, &input)?.ok_or(StoreError::InvalidRecord)?;
        assert_eq!(
            active
                .iter()
                .map(|p| (p.class, p.opcode))
                .collect::<Vec<_>>(),
            vec![(1, 680), (0, 1940), (0, 488), (0, 488)]
        );
        assert_eq!(active[2].body[0], 2);
        assert_eq!(active[3].body[0], 3);
        assert_eq!(actual, retained);
        assert!(refusal_packets(&actual, "other", day, true, &input)?.is_none());
        assert!(refusal_packets(&actual, owner, day + 1, true, &input)?.is_none());
        let wrong = [601i32, 2, 0]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect::<Vec<_>>();
        assert!(refusal_packets(&actual, owner, day, true, &wrong)?.is_none());
        let mut mixed = actual.clone();
        mixed.document.as_mut().ok_or(StoreError::InvalidRecord)?["Festivals"][owner]["Town601"]
            ["BossWins"] = json!([0]);
        assert!(refusal_packets(&mixed, owner, day, true, &input)?.is_none());
        Ok(())
    }
}
