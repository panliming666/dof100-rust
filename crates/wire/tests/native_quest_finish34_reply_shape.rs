use dof100_wire::{
    MessageKey, ObservedOrdinaryQuestFinish34, OrdinaryQuestFinish34ReplyShape,
    QUEST_FINISH34_REPLY_KEY, QuestFinish34Request, WireError,
};

const STORY: [u8; 6] = [0x22, 0, 0x49, 0x0c, 0xff, 0xff];
const NPC: [u8; 6] = [0x22, 0, 0x09, 0x13, 0xff, 0xff];
const STORY_REPLY: [u8; 11] = [1, 0x49, 0x0c, 0, 0x84, 0x06, 0, 0, 0, 0, 0];
const NPC_REPLY: [u8; 11] = [1, 0x09, 0x13, 0, 0x6a, 0x02, 0, 0, 0, 0, 0];

fn observed(id: u16, xp: u32) -> ObservedOrdinaryQuestFinish34 {
    ObservedOrdinaryQuestFinish34 {
        quest_id: id,
        effective_choice: u16::MAX,
        receipt_experience: xp,
        committed: true,
        expert_start_branch: false,
        pet_evolution_branch: false,
        grow_type_changed: false,
    }
}

#[test]
fn real_3145_and_4873_logged_experience_matches_original_ack_source() {
    // Original oracle 158 PASS, logged result.Experience=1668/618 and ACK body11.
    // The raw arrays are source-derived from that exact result, not packet capture.
    for (raw_request, raw_reply, id, xp) in [
        (STORY, STORY_REPLY, 3145, 1668),
        (NPC, NPC_REPLY, 4873, 618),
    ] {
        let request = QuestFinish34Request::decode(&raw_request).unwrap();
        let reply = OrdinaryQuestFinish34ReplyShape::decode(
            request,
            Some(observed(id, xp)),
            QUEST_FINISH34_REPLY_KEY,
            &raw_reply,
        )
        .unwrap();
        assert_eq!(
            reply,
            OrdinaryQuestFinish34ReplyShape::Success {
                raw: &raw_reply,
                receipt_experience: xp,
            }
        );
        assert_eq!(reply.raw(), &raw_reply);
    }
}

#[test]
fn original_fail7_is_only_an_observed_refusal_not_a_commit_or_retry_plan() {
    let request = QuestFinish34Request::decode(&STORY).unwrap();
    let raw = [0, 7, 0];
    let reply =
        OrdinaryQuestFinish34ReplyShape::decode(request, None, QUEST_FINISH34_REPLY_KEY, &raw)
            .unwrap();
    assert_eq!(
        reply,
        OrdinaryQuestFinish34ReplyShape::Rejected7 { raw: &raw }
    );
    assert_eq!(
        OrdinaryQuestFinish34ReplyShape::decode(
            request,
            Some(observed(3145, 1668)),
            QUEST_FINISH34_REPLY_KEY,
            &raw,
        ),
        Err(WireError::InvalidBodyValue)
    );
}

#[test]
fn rejects_mismatched_echo_experience_tail_special_branch_or_message() {
    let request = QuestFinish34Request::decode(&STORY).unwrap();
    let good = observed(3145, 1668);
    for unknown in [
        None,
        Some(observed(3145, 618)),
        Some(observed(4873, 1668)),
        Some(ObservedOrdinaryQuestFinish34 {
            committed: false,
            ..good
        }),
        Some(ObservedOrdinaryQuestFinish34 {
            expert_start_branch: true,
            ..good
        }),
    ] {
        assert_eq!(
            OrdinaryQuestFinish34ReplyShape::decode(
                request,
                unknown,
                QUEST_FINISH34_REPLY_KEY,
                &STORY_REPLY,
            ),
            Err(WireError::InvalidBodyValue)
        );
    }
    for index in 0..STORY_REPLY.len() {
        let mut bad = STORY_REPLY;
        bad[index] ^= 1;
        assert_eq!(
            OrdinaryQuestFinish34ReplyShape::decode(
                request,
                Some(good),
                QUEST_FINISH34_REPLY_KEY,
                &bad,
            ),
            Err(WireError::InvalidBodyValue)
        );
    }
    assert_eq!(
        OrdinaryQuestFinish34ReplyShape::decode(
            request,
            Some(good),
            MessageKey {
                class: 0,
                opcode: 34,
            },
            &STORY_REPLY,
        ),
        Err(WireError::UnsupportedMessage)
    );
    let with_choice = [0x22, 0, 0x49, 0x0c, 0, 0];
    assert_eq!(
        OrdinaryQuestFinish34ReplyShape::decode(
            QuestFinish34Request::decode(&with_choice).unwrap(),
            Some(good),
            QUEST_FINISH34_REPLY_KEY,
            &STORY_REPLY,
        ),
        Err(WireError::InvalidBodyValue)
    );
}
