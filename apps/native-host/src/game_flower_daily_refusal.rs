//! A057 exact default-own Flower daily refusal, original #680.
//! Private child of actual A055 delivery. No state mutation, new
//! qualification or reward. Only the actual current completed closed-ready
//! ordinary owner and exact original default image can emit this refusal.
use super::*;
use crate::town_entry::EntryPacket;

const DAILY_REQUEST: [u8; 4] = 2370u32.to_le_bytes();
const CLOSED_HINT: &[u8] = &[
    200, 252, 192, 246, 209, 199, 181, 196, 185, 229, 192, 246, 187, 168, 192, 186, 32, 161, 164,
    32, 187, 238, 182, 175, 206, 180, 191, 170, 198, 244, 161, 163,
];
const UNQUALIFIED_HINT: &[u8] = &[
    200, 252, 192, 246, 209, 199, 181, 196, 185, 229, 192, 246, 187, 168, 192, 186, 32, 161, 164,
    32, 199, 235, 211, 195, 32, 49, 55, 32, 188, 182, 210, 212, 201, 207, 181, 196, 189, 199, 201,
    171, 205, 168, 185, 216, 205, 198, 188, 246, 181, 216, 207, 194, 179, 199, 161, 163,
];

fn exact_request(class: u8, opcode: u16, request: &[u8]) -> bool {
    class == 1 && opcode == 681 && request == DAILY_REQUEST
}

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}

/// Pure original shape only. The default panel must have already been
/// proven from a fresh exact own current source image by the private caller.
/// It is not a gameplay acceptance/rejection decision by itself.
fn expected(kind: FlowerDefaultProfile, default_panel: [u8; 37]) -> Option<Vec<EntryPacket>> {
    let mut original_default = [0; 37];
    original_default[..4].copy_from_slice(&DAILY_REQUEST);
    if default_panel != original_default {
        return None;
    }
    let mut packets = Vec::with_capacity(4);
    let text = match kind {
        FlowerDefaultProfile::Closed => CLOSED_HINT,
        FlowerDefaultProfile::Active => {
            packets.push(packet(0, 1198, default_panel.to_vec()));
            UNQUALIFIED_HINT
        }
        FlowerDefaultProfile::Unsupported => return None,
    };
    for mode in [2, 3] {
        let mut body = vec![mode];
        body.extend_from_slice(&(text.len() as u32).to_le_bytes());
        body.extend_from_slice(text);
        packets.push(packet(0, 488, body));
    }
    let mut ack = vec![0; 47];
    ack[1..3].copy_from_slice(&19u16.to_le_bytes());
    ack[3..7].copy_from_slice(&DAILY_REQUEST);
    packets.push(packet(1, 681, ack));
    Some(packets)
}

/// Exact current-owner refusal, with the actual A055 ready witness and
/// current own default source fields. No new state, claim or write.
pub(in crate::game) fn try_default_daily_refusal(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    state: &State,
    key: MessageKey,
    request: &[u8],
) -> io::Result<bool> {
    if !exact_request(key.class, key.opcode, request) {
        return Ok(false);
    }
    let Some(identity) = state.ready.as_ref() else {
        return Ok(false);
    };
    let Some(initial) = capture_profile(services) else {
        return Ok(false);
    };
    let active = match initial.kind {
        FlowerDefaultProfile::Closed => false,
        FlowerDefaultProfile::Active => true,
        FlowerDefaultProfile::Unsupported => return Ok(false),
    };
    let ready =
        || state.visible_seen == active && current(session, services, &initial, identity, false);
    if !ready() {
        return Ok(false);
    }
    let shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("auction read lock"))?;
    let headers = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("mail header read lock"))?;
    if !headers.is_empty() || !ready() {
        return Ok(false);
    }
    let Some(own) = fresh_owner(session, services, identity) else {
        return Ok(false);
    };
    // Compare only the indexed owner's projected Festival field, not the
    // entire raw shared cache/document or any new credential projection.
    if let Some(cached) = shared.as_ref() {
        let owner_field = |doc: &crate::store::JourneyDocument| {
            doc.document
                .as_ref()
                .and_then(|v| v.get("Festivals"))
                .and_then(|v| v.get(&identity.binding.account))
                .cloned()
        };
        if cached.revision != own.own_document.revision
            || owner_field(cached) != owner_field(&own.own_document)
        {
            return Ok(false);
        }
    }
    let Some(panel) = flower_default_display::default_body(
        own.own_document.document.as_ref(),
        &identity.binding.account,
        identity.binding.character,
        identity.day,
    ) else {
        return Ok(false);
    };
    let Some(packets) = expected(initial.kind, panel) else {
        return Ok(false);
    };
    if fresh_owner(session, services, identity).as_ref() != Some(&own) || !ready() {
        return Ok(false);
    }
    for packet in packets {
        let sent = writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        );
        if packet.class == 0 && packet.opcode == 1198 {
            // Observe only the already-existing successful self panel.
            // The refusal, its guards and every outgoing byte stay intact.
            state.display_memory.after_panel(
                &identity.binding.account,
                identity.binding.character,
                identity.day,
                sent,
            )?;
        } else {
            sent?;
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_daily_refusal_type_link() {
        let _ = std::hint::black_box(try_default_daily_refusal);
    }

    #[test]
    fn exact_default_daily_refusal_shapes() {
        let mut default = [0; 37];
        default[..4].copy_from_slice(&DAILY_REQUEST);
        assert!(exact_request(1, 681, &DAILY_REQUEST));
        assert!(!exact_request(0, 681, &DAILY_REQUEST));
        assert!(!exact_request(1, 1288, &DAILY_REQUEST));
        assert!(!exact_request(1, 681, &[0; 4]));
        assert!(!exact_request(1, 681, &[0; 5]));
        for (profile, prefix, text) in [
            (FlowerDefaultProfile::Closed, 0, CLOSED_HINT),
            (FlowerDefaultProfile::Active, 1, UNQUALIFIED_HINT),
        ] {
            let packets = expected(profile, default).unwrap();
            assert_eq!(packets.len(), prefix + 3);
            if prefix == 1 {
                assert_eq!((packets[0].class, packets[0].opcode), (0, 1198));
                assert_eq!(packets[0].body, default);
            }
            for (i, mode) in [2, 3].into_iter().enumerate() {
                let p = &packets[prefix + i];
                assert_eq!((p.class, p.opcode), (0, 488));
                assert_eq!(p.body[0], mode);
                assert_eq!(p.body[1..5], (text.len() as u32).to_le_bytes());
                assert_eq!(&p.body[5..], text);
            }
            let ack = &packets[prefix + 2];
            assert_eq!((ack.class, ack.opcode, ack.body.len()), (1, 681, 47));
            assert_eq!(&ack.body[..7], &[0, 19, 0, 66, 9, 0, 0]);
            assert!(ack.body[7..].iter().all(|b| *b == 0));
            assert!(packets.iter().all(|p| !p.compressed));
        }
        assert!(expected(FlowerDefaultProfile::Unsupported, default).is_none());
        default[36] = 1;
        assert!(expected(FlowerDefaultProfile::Active, default).is_none());
    }
}
