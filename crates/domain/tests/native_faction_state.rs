use dof100_domain::{
    AccountId, Character, CharacterId,
    native_faction_question::{AnswerState, FactionQuestionError, QuestionRequest, completed_flag},
    native_faction_state::{
        NativeFactionError, NativeFactionLocation, NativeFactionSnapshot, NativeFactionState,
        NativeFactionTransition,
    },
};

fn owner() -> AccountId {
    AccountId::new(1).unwrap()
}
fn character() -> CharacterId {
    CharacterId::new(2).unwrap()
}

fn fixture() -> NativeFactionSnapshot {
    NativeFactionSnapshot {
        owner: owner(),
        character: character(),
        job: 0,
        grow_type: 1,
        accepted: vec![3868, 1],
        completed: vec![3867, 2],
        prior_choice: None,
        question_3868: AnswerState::default(),
        question_3869: AnswerState::default(),
    }
}

fn town() -> NativeFactionLocation {
    NativeFactionLocation {
        current_player: true,
        in_town: true,
        town: 22,
        area: 3,
    }
}

#[test]
fn explicit_role_binding_and_no_automatic_state() {
    let mut role = Character::new(character(), owner(), "A".into()).unwrap();
    assert_eq!(role.native_faction(), None);
    let foreign = NativeFactionState::restore(NativeFactionSnapshot {
        character: CharacterId::new(9).unwrap(),
        ..fixture()
    })
    .unwrap();
    assert_eq!(
        role.initialize_native_faction(foreign),
        Err(NativeFactionError::WrongCharacter)
    );
    assert_eq!(role.native_faction(), None);
    let state = NativeFactionState::restore(fixture()).unwrap();
    role.initialize_native_faction(state.clone()).unwrap();
    assert_eq!(role.native_faction(), Some(&state));
    assert_eq!(
        role.initialize_native_faction(state),
        Err(NativeFactionError::AlreadyInitialized)
    );
}

#[test]
fn strict_lists_valid_branch_choices_and_saved_answers_without_guessing_legacy() {
    for invalid in [
        NativeFactionSnapshot {
            job: 16,
            ..fixture()
        },
        NativeFactionSnapshot {
            accepted: vec![0],
            ..fixture()
        },
        NativeFactionSnapshot {
            completed: vec![30000],
            ..fixture()
        },
        NativeFactionSnapshot {
            accepted: vec![3868, 3868],
            ..fixture()
        },
        NativeFactionSnapshot {
            completed: vec![3867, 3867],
            ..fixture()
        },
        NativeFactionSnapshot {
            prior_choice: Some(3868),
            ..fixture()
        },
        NativeFactionSnapshot {
            question_3868: AnswerState {
                answer: Some(3),
                ready: true,
            },
            ..fixture()
        },
        NativeFactionSnapshot {
            question_3869: AnswerState {
                answer: Some(2),
                ready: false,
            },
            ..fixture()
        },
    ] {
        assert_eq!(
            NativeFactionState::restore(invalid),
            Err(NativeFactionError::InvalidState)
        );
    }
    let legacy = NativeFactionSnapshot {
        grow_type: 255,
        accepted: vec![3868, 2, 1],
        completed: vec![2, 3868, 3867],
        question_3868: AnswerState {
            answer: None,
            ready: true,
        },
        question_3869: AnswerState {
            answer: Some(1),
            ready: false,
        },
        ..fixture()
    };
    let state = NativeFactionState::restore(legacy.clone()).unwrap();
    assert_eq!(state.snapshot(), &legacy);
    assert_eq!(completed_flag(state.projection(85, town()), 3868), Ok(1));
    assert_eq!(
        state.plan(
            85,
            town(),
            QuestionRequest {
                question: 3868,
                answer: 1
            }
        ),
        Err(FactionQuestionError::ConflictingChoice)
    );
}

#[test]
fn original_answer_and_ready_candidate_preserves_all_other_history() {
    for (job, question, answer) in [
        (0, 3868, 0),
        (0, 3868, 1),
        (0, 3868, 2),
        (11, 3869, 0),
        (11, 3869, 1),
    ] {
        let original = NativeFactionSnapshot {
            job,
            accepted: vec![question, 1],
            ..fixture()
        };
        let state = NativeFactionState::restore(original.clone()).unwrap();
        let request = QuestionRequest { question, answer };
        let NativeFactionTransition::Record(next) = state.plan(85, town(), request).unwrap() else {
            panic!("first legitimate answer must propose a detached candidate");
        };
        let mut expected = original.clone();
        let selected = if question == 3868 {
            &mut expected.question_3868
        } else {
            &mut expected.question_3869
        };
        *selected = AnswerState {
            answer: Some(answer),
            ready: true,
        };
        assert_eq!(state.snapshot(), &original);
        assert_eq!(next.snapshot(), &expected);
        assert_eq!(
            next.plan(85, town(), request),
            Ok(NativeFactionTransition::Replay)
        );
        let other = QuestionRequest {
            question,
            answer: if answer == 0 { 1 } else { 0 },
        };
        assert_eq!(
            next.plan(85, town(), other),
            Err(FactionQuestionError::ConflictingChoice)
        );
        assert_eq!(
            next.plan(85, NativeFactionLocation { area: 4, ..town() }, request),
            Err(FactionQuestionError::WrongLocation)
        );
    }
}

#[test]
fn wrong_role_job_actual_level_predecessor_and_legacy_replay_rules() {
    let request = QuestionRequest {
        question: 3868,
        answer: 1,
    };
    let state = NativeFactionState::restore(fixture()).unwrap();
    assert_eq!(
        state.plan(84, town(), request),
        Err(FactionQuestionError::Ineligible)
    );
    let wrong_job = NativeFactionState::restore(NativeFactionSnapshot {
        job: 11,
        ..fixture()
    })
    .unwrap();
    assert_eq!(
        wrong_job.plan(85, town(), request),
        Err(FactionQuestionError::WrongJob)
    );
    for wrong in [
        NativeFactionSnapshot {
            completed: vec![],
            ..fixture()
        },
        NativeFactionSnapshot {
            accepted: vec![1],
            ..fixture()
        },
        NativeFactionSnapshot {
            prior_choice: Some(3871),
            ..fixture()
        },
        NativeFactionSnapshot {
            accepted: vec![3868, 3869],
            ..fixture()
        },
    ] {
        assert_eq!(
            NativeFactionState::restore(wrong)
                .unwrap()
                .plan(85, town(), request),
            Err(FactionQuestionError::Ineligible)
        );
    }
    let completed = NativeFactionState::restore(NativeFactionSnapshot {
        accepted: vec![],
        completed: vec![3868],
        question_3868: AnswerState {
            answer: Some(1),
            ready: false,
        },
        ..fixture()
    })
    .unwrap();
    assert_eq!(
        completed.plan(84, town(), request),
        Ok(NativeFactionTransition::Replay)
    );
}
