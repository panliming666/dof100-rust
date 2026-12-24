use dof100_domain::{
    AccountId, Character, CharacterId,
    native_faction_question::{
        AnswerProposal, AnswerState, BranchVisibility, FactionQuestionError, FactionQuestionState,
        QuestionRequest, branch, branch_visibility, completed_flag, plan_answer, question_ready,
    },
};
use dof100_server::{ErrorCode, FactionQuestionService, TrustedFactionQuestionState};
use dof100_storage::{CharacterRepository, CharacterVersion, MemoryCharacterRepository};

fn state<'a>(job: u8, active: &'a [u16], completed: &'a [u16]) -> FactionQuestionState<'a> {
    FactionQuestionState {
        job,
        level: 85,
        current_player: true,
        in_town: true,
        town: 22,
        area: 3,
        active,
        completed,
        prior_choice: None,
        question_3868: AnswerState::default(),
        question_3869: AnswerState::default(),
    }
}
fn request(question: u16, answer: u8) -> QuestionRequest {
    QuestionRequest { question, answer }
}
fn body(question: u16, answer: u8) -> [u8; 6] {
    let [a, b] = question.to_le_bytes();
    [33, 0, a, b, 0, answer]
}
fn with_answer(
    mut s: FactionQuestionState<'_>,
    question: u16,
    answer: u8,
    ready: bool,
) -> FactionQuestionState<'_> {
    let saved = AnswerState {
        answer: Some(answer),
        ready,
    };
    if question == 3868 {
        s.question_3868 = saved;
    } else {
        s.question_3869 = saved;
    }
    s
}

#[test]
fn all_five_exact_native_choices_and_completion_flags() {
    for (job, question, answer, successor) in [
        (0, 3868, 0, 3870),
        (0, 3868, 1, 3871),
        (0, 3868, 2, 3873),
        (11, 3869, 0, 3872),
        (11, 3869, 1, 3874),
    ] {
        let active = [question];
        let original = state(job, &active, &[3867]);
        assert_eq!(branch(question, answer), Some(successor));
        assert_eq!(
            QuestionRequest::decode(&body(question, answer)),
            Ok(request(question, answer))
        );
        assert_eq!(
            plan_answer(original, request(question, answer)),
            Ok(AnswerProposal::Record { question, answer })
        );
        assert!(!question_ready(original, question));
        let saved = with_answer(original, question, answer, true);
        assert!(question_ready(saved, question));
        assert_eq!(completed_flag(saved, question), Ok(0));
        assert_eq!(
            plan_answer(saved, request(question, answer)),
            Ok(AnswerProposal::Replay)
        );
        let alternate = (answer + 1) % if question == 3868 { 3 } else { 2 };
        assert_eq!(
            plan_answer(saved, request(question, alternate)),
            Err(FactionQuestionError::ConflictingChoice)
        );
        let completed = [3867, question];
        let done = with_answer(state(job, &[], &completed), question, answer, false);
        assert_eq!(completed_flag(done, question), Ok(answer + 1));
        assert_eq!(
            branch_visibility(done),
            Ok(BranchVisibility::Chosen(successor))
        );
        assert_eq!(
            plan_answer(done, request(question, answer)),
            Ok(AnswerProposal::Replay)
        );
        assert_eq!(
            plan_answer(done, request(question, alternate)),
            Err(FactionQuestionError::ConflictingChoice)
        );
    }
}

#[test]
fn strict_native_question_body_shape_and_invalid_choices() {
    assert_eq!(
        QuestionRequest::decode(&[33, 0, 0x1c, 0x0f, 0, 2]),
        Ok(request(3868, 2))
    );
    for data in [
        vec![],
        body(3868, 0)[..5].to_vec(),
        [body(3868, 0).as_slice(), &[0]].concat(),
        vec![34, 0, 0x1c, 0x0f, 0, 1],
        vec![33, 0, 0x1c, 0x0f, 1, 1],
    ] {
        assert_eq!(
            QuestionRequest::decode(&data),
            Err(FactionQuestionError::InvalidBody)
        );
    }
    for data in [body(3868, 3), body(3869, 2), body(3870, 0)] {
        assert_eq!(
            QuestionRequest::decode(&data),
            Err(FactionQuestionError::InvalidChoice)
        );
    }
}

#[test]
fn original_job_location_prerequisite_and_conflict_rules() {
    let s = state(0, &[3868], &[3867]);
    for invalid in [
        FactionQuestionState { town: 23, ..s },
        FactionQuestionState { area: 2, ..s },
        FactionQuestionState {
            in_town: false,
            ..s
        },
        FactionQuestionState {
            current_player: false,
            ..s
        },
    ] {
        assert_eq!(
            plan_answer(invalid, request(3868, 1)),
            Err(FactionQuestionError::WrongLocation)
        );
    }
    for invalid in [
        FactionQuestionState { job: 11, ..s },
        FactionQuestionState { job: 16, ..s },
    ] {
        assert_eq!(
            plan_answer(invalid, request(3868, 1)),
            Err(FactionQuestionError::WrongJob)
        );
    }
    for invalid in [
        FactionQuestionState { level: 84, ..s },
        FactionQuestionState {
            completed: &[],
            ..s
        },
        FactionQuestionState { active: &[], ..s },
        FactionQuestionState {
            prior_choice: Some(3870),
            ..s
        },
        FactionQuestionState {
            active: &[3868, 3870],
            ..s
        },
        FactionQuestionState {
            completed: &[3867, 3871],
            ..s
        },
        FactionQuestionState {
            active: &[3868, 3869],
            ..s
        },
        FactionQuestionState {
            completed: &[3867, 3869],
            ..s
        },
    ] {
        assert_eq!(
            plan_answer(invalid, request(3868, 1)),
            Err(FactionQuestionError::Ineligible)
        );
    }
    assert_eq!(
        plan_answer(state(0, &[3869], &[3867]), request(3869, 0)),
        Err(FactionQuestionError::WrongJob)
    );
}

#[test]
fn legacy_missing_answer_flag_never_invents_history() {
    let legacy = FactionQuestionState {
        prior_choice: Some(3871),
        ..state(0, &[3871], &[3867, 3868])
    };
    assert_eq!(completed_flag(legacy, 3868), Ok(1));
    assert_eq!(
        branch_visibility(legacy),
        Ok(BranchVisibility::Chosen(3871))
    );
    assert_eq!(
        plan_answer(legacy, request(3868, 1)),
        Err(FactionQuestionError::ConflictingChoice)
    );
    let missing = state(0, &[], &[3867, 3868]);
    assert_eq!(
        branch_visibility(missing),
        Ok(BranchVisibility::Unrestricted)
    );
    assert_eq!(completed_flag(missing, 3868), Ok(1));
    assert_eq!(
        plan_answer(missing, request(3868, 0)),
        Err(FactionQuestionError::ConflictingChoice)
    );
}

#[test]
fn actual_prior_branch_visibility_precedes_other_answers() {
    let s = with_answer(state(0, &[3870], &[3867, 3868]), 3868, 2, true);
    assert_eq!(branch_visibility(s), Ok(BranchVisibility::Chosen(3870)));
    let explicit = FactionQuestionState {
        prior_choice: Some(3871),
        ..s
    };
    assert_eq!(
        branch_visibility(explicit),
        Ok(BranchVisibility::Chosen(3871))
    );
    let done = FactionQuestionState {
        completed: &[3867, 3868, 3873],
        ..explicit
    };
    assert_eq!(branch_visibility(done), Ok(BranchVisibility::Chosen(3873)));
}

#[test]
fn no_ready_flag_or_invalid_saved_answer_cannot_repeat() {
    let s = state(0, &[3868], &[3867]);
    let incomplete = with_answer(s, 3868, 1, false);
    assert!(!question_ready(incomplete, 3868));
    assert_eq!(
        plan_answer(incomplete, request(3868, 1)),
        Err(FactionQuestionError::ConflictingChoice)
    );
    let invalid = with_answer(s, 3868, 3, true);
    assert_eq!(
        plan_answer(invalid, request(3868, 0)),
        Err(FactionQuestionError::InvalidSavedState)
    );
    assert_eq!(
        completed_flag(invalid, 3868),
        Err(FactionQuestionError::InvalidSavedState)
    );
}

#[test]
fn completed_replay_never_marks_ready_again_and_uses_actual_job() {
    let done = with_answer(state(0, &[], &[3868]), 3868, 0, false);
    assert!(!question_ready(done, 3868));
    assert_eq!(
        plan_answer(FactionQuestionState { level: 84, ..done }, request(3868, 0)),
        Ok(AnswerProposal::Replay)
    );
    assert_eq!(
        plan_answer(FactionQuestionState { job: 11, ..done }, request(3868, 0)),
        Err(FactionQuestionError::WrongJob)
    );
}

#[test]
fn real_memory_repository_read_service_checks_level_owner_revision_without_save() {
    let owner = AccountId::new(1).unwrap();
    let id = CharacterId::new(2).unwrap();
    let store = MemoryCharacterRepository::default();
    let row = store
        .create(Character::restore(id, owner, "合成阵营".into(), 85, 200).unwrap())
        .unwrap();
    let version = CharacterVersion {
        owner,
        id,
        revision: row.revision,
    };
    let trusted = TrustedFactionQuestionState {
        version,
        original: state(0, &[3868], &[3867]),
    };
    let svc = FactionQuestionService::new(&store);
    let report = svc
        .plan_trusted(owner, version, trusted, &body(3868, 1))
        .unwrap();
    assert_eq!(report.version, version);
    assert_eq!(
        report.proposal,
        AnswerProposal::Record {
            question: 3868,
            answer: 1
        }
    );
    assert_eq!(store.load(owner, id).unwrap(), row);
    assert_eq!(
        svc.plan_trusted(AccountId::new(9).unwrap(), version, trusted, &body(3868, 1)),
        Err(ErrorCode::CharacterUnavailable)
    );
    let wrong = TrustedFactionQuestionState {
        version: CharacterVersion {
            id: CharacterId::new(9).unwrap(),
            ..version
        },
        ..trusted
    };
    assert_eq!(
        svc.plan_trusted(owner, version, wrong, &body(3868, 1)),
        Err(ErrorCode::CharacterUnavailable)
    );

    let updated = store.save(row.revision, row.state.clone()).unwrap();
    assert_eq!(
        svc.plan_trusted(owner, version, trusted, &body(3868, 1)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(store.load(owner, id).unwrap(), updated);
    let low_id = CharacterId::new(3).unwrap();
    let low = store
        .create(Character::restore(low_id, owner, "低等级合成".into(), 84, 200).unwrap())
        .unwrap();
    let low_version = CharacterVersion {
        owner,
        id: low_id,
        revision: low.revision,
    };
    let low_trust = TrustedFactionQuestionState {
        version: low_version,
        original: state(0, &[3868], &[3867]),
    };
    assert_eq!(
        svc.plan_trusted(owner, low_version, low_trust, &body(3868, 1)),
        Err(ErrorCode::EligibilityRequired)
    );
    assert_eq!(store.load(owner, low_id).unwrap(), low);
}
