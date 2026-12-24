use dof100_wire::{
    MessageKey, QUEST_TRIGGER33_REPLY_KEY, QuestTrigger33Reply, QuestTrigger33Request, WireError,
};

#[test]
fn exact_original_request_preserves_both_opaque_tail_lengths() {
    for body in [
        &[33, 0, 137, 2, 0xab, 0xcd][..],
        &[33, 0, 137, 2, 0xab, 0xcd, 0xef][..],
    ] {
        let req = QuestTrigger33Request::decode(body).unwrap();
        assert_eq!(req.quest_id(), 649);
        assert_eq!(req.encode(), body);
    }
    for length in [0, 1, 2, 3, 4, 5, 8, 9] {
        assert_eq!(
            QuestTrigger33Request::decode(&vec![0; length]),
            Err(WireError::InvalidBodyLength)
        );
    }
    for body in [[32, 0, 137, 2, 0, 0], [33, 1, 137, 2, 0, 0]] {
        assert_eq!(
            QuestTrigger33Request::decode(&body),
            Err(WireError::InvalidBodyValue)
        );
    }
}

#[test]
fn success_and_known_fail7_have_independent_exact_shapes() {
    let success = QuestTrigger33Reply::Progress {
        quest_id: 649,
        progress: 0xaabb_ccdd,
    };
    let raw = [1, 137, 2, 221, 204, 187, 170];
    assert_eq!(success.encode(), raw);
    assert_eq!(
        QuestTrigger33Reply::decode(QUEST_TRIGGER33_REPLY_KEY, &raw),
        Ok(success)
    );
    assert_eq!(QuestTrigger33Reply::Rejected7.encode(), [0, 7, 0]);
    assert_eq!(
        QuestTrigger33Reply::decode(QUEST_TRIGGER33_REPLY_KEY, &[0, 7, 0]),
        Ok(QuestTrigger33Reply::Rejected7)
    );
    for body in [[0, 20, 0], [0, 7, 1], [1, 7, 0]] {
        assert_eq!(
            QuestTrigger33Reply::decode(QUEST_TRIGGER33_REPLY_KEY, &body),
            Err(WireError::InvalidBodyValue)
        );
    }
    assert_eq!(
        QuestTrigger33Reply::decode(QUEST_TRIGGER33_REPLY_KEY, &raw[..6]),
        Err(WireError::InvalidBodyLength)
    );
    assert_eq!(
        QuestTrigger33Reply::decode(
            MessageKey {
                class: 0,
                opcode: 33
            },
            &raw
        ),
        Err(WireError::UnsupportedMessage)
    );
}
