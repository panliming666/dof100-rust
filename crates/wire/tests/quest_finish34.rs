use dof100_wire::{
    ObservedOrdinaryQuestFinish34, PreparedOrdinaryQuestFinish34Body, QUEST_FINISH34_REPLY_KEY,
    QuestFinish34Refusal, QuestFinish34Request, WireError,
};

fn facts(quest_id: u16, receipt_experience: u32) -> ObservedOrdinaryQuestFinish34 {
    ObservedOrdinaryQuestFinish34 {
        quest_id,
        effective_choice: 0,
        receipt_experience,
        committed: true,
        expert_start_branch: false,
        pet_evolution_branch: false,
        grow_type_changed: false,
    }
}

#[test]
fn original_c34_prefix_choice_and_opaque_tail_are_not_interpreted_as_authority() {
    for body in [&[][..], &[34][..], &[34, 0][..], &[34, 0, 28][..]] {
        assert_eq!(
            QuestFinish34Request::decode(body),
            Err(WireError::InvalidBodyLength)
        );
    }
    for body in [&[99, 8, 28, 15][..], &[99, 8, 28, 15, 77][..]] {
        let request = QuestFinish34Request::decode(body).unwrap();
        assert_eq!(request.prefix(), [99, 8]);
        assert_eq!(request.quest_id(), 3868);
        assert_eq!(request.choice_field(), None);
        assert_eq!(request.effective_choice(), u16::MAX);
        assert_eq!(request.opaque_tail(), &body[4..]);
        assert_eq!(request.encode(), body);
    }
    let body = [34, 0, 28, 15, 255, 255, 7, 42];
    let request = QuestFinish34Request::decode(&body).unwrap();
    assert_eq!(request.choice_field(), Some(u16::MAX));
    assert_eq!(request.effective_choice(), u16::MAX);
    assert_eq!(request.opaque_tail(), &[7, 42]);
    assert_eq!(request.encode(), body);
    // Quest ID validation belongs to the actual business catalogue.
    assert_eq!(
        QuestFinish34Request::decode(&[34, 0, 0, 0])
            .unwrap()
            .quest_id(),
        0
    );
    let oversized = vec![0; dof100_wire::MAX_FRAME_LENGTH];
    assert_eq!(
        QuestFinish34Request::decode(&oversized),
        Err(WireError::FrameTooLarge)
    );
}

#[test]
fn source_derived_ordinary_rewards_match_actual_csharp_observed_length_and_exp() {
    // Actual isolated MySQL C# run 51731867659/job159922549806:
    // five ordinary faction hand-ins 3868/3869, each body=11,
    // DIAG experience=2841668; actual old 13609 encounter hand-in body=11,
    // DIAG exp=123365. Full raw ACK not logged; expected bytes independently
    // derived from exact Packets/FinishRegularQuestAsync source and actual
    // observed result fields. C# fixture request choice explicitly zero.
    for (id, exp, request, expected) in [
        (
            3868,
            2_841_668,
            [34, 0, 28, 15, 0, 0],
            [1, 28, 15, 0, 68, 92, 43, 0, 0, 0, 0],
        ),
        (
            3869,
            2_841_668,
            [34, 0, 29, 15, 0, 0],
            [1, 29, 15, 0, 68, 92, 43, 0, 0, 0, 0],
        ),
        (
            13609,
            123_365,
            [34, 0, 41, 53, 0, 0],
            [1, 41, 53, 0, 229, 225, 1, 0, 0, 0, 0],
        ),
    ] {
        let request = QuestFinish34Request::decode(&request).unwrap();
        assert_eq!(request.quest_id(), id);
        assert_eq!(request.choice_field(), Some(0));
        let body = PreparedOrdinaryQuestFinish34Body::new(request, Some(facts(id, exp))).unwrap();
        assert_eq!(body.encode_body(), expected);
        assert_eq!(body.body().len(), 11);
    }
    assert_eq!(QUEST_FINISH34_REPLY_KEY.class, 1);
    assert_eq!(QUEST_FINISH34_REPLY_KEY.opcode, 34);
    assert_eq!(QuestFinish34Refusal::Rejected7.encode_body(), [0, 7, 0]);
}

#[test]
fn unknown_uncommitted_wrong_choice_and_special_projection_are_rejected() {
    let request = QuestFinish34Request::decode(&[34, 0, 28, 15, 0, 0]).unwrap();
    let f = facts(3868, 2_841_668);
    assert_eq!(
        PreparedOrdinaryQuestFinish34Body::new(request, None),
        Err(WireError::InvalidBodyValue)
    );
    for bad in [
        ObservedOrdinaryQuestFinish34 {
            committed: false,
            ..f
        },
        ObservedOrdinaryQuestFinish34 {
            quest_id: 3869,
            ..f
        },
        ObservedOrdinaryQuestFinish34 {
            effective_choice: 1,
            ..f
        },
        ObservedOrdinaryQuestFinish34 {
            expert_start_branch: true,
            ..f
        },
        ObservedOrdinaryQuestFinish34 {
            pet_evolution_branch: true,
            ..f
        },
        ObservedOrdinaryQuestFinish34 {
            grow_type_changed: true,
            ..f
        },
    ] {
        assert_eq!(
            PreparedOrdinaryQuestFinish34Body::new(request, Some(bad)),
            Err(WireError::InvalidBodyValue)
        );
    }
    let no_choice = QuestFinish34Request::decode(&[34, 0, 28, 15, 0x7f]).unwrap();
    assert_eq!(
        PreparedOrdinaryQuestFinish34Body::new(no_choice, Some(f)),
        Err(WireError::InvalidBodyValue)
    );
    let explicit = ObservedOrdinaryQuestFinish34 {
        effective_choice: u16::MAX,
        receipt_experience: 0,
        ..f
    };
    // Synthetic observed zero-result boundary, not actual faction reward.
    assert_eq!(
        PreparedOrdinaryQuestFinish34Body::new(no_choice, Some(explicit))
            .unwrap()
            .encode_body(),
        [1, 28, 15, 0, 0, 0, 0, 0, 0, 0, 0]
    );
}
