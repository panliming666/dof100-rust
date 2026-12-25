use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey, native_posttutorial_rewards::TownRewardScope,
};
use dof100_server::native_completed_quest342::*;
use std::num::NonZeroU64;

fn scope() -> TownRewardScope {
    TownRewardScope {
        realm: NativeRealmKey::new(NonZeroU64::new(1).unwrap()),
        owner: AccountId::new(2).unwrap(),
        character: CharacterId::new(3).unwrap(),
        role_revision: 4,
        selection_generation: NonZeroU64::new(5).unwrap(),
    }
}

fn observed<'a>(
    ids: &'a [u32],
    answers: &'a [SavedCompletedQuestion],
) -> EffectiveCompletionSnapshot<'a> {
    EffectiveCompletionSnapshot {
        scope: scope(),
        complete: true,
        current_player: true,
        effective_completed: ids,
        faction_answers: answers,
    }
}

fn faction(quest: u16, answer: KnownQuestionAnswer) -> SavedCompletedQuestion {
    SavedCompletedQuestion {
        scope: scope(),
        quest,
        answer,
    }
}

#[test]
fn fixed_original_table_has_exact_header_and_early_completion_positions() {
    for ids in [&[][..], &[3145][..], &[4873, 3145][..]] {
        let projection = prepare_raw_completion342(observed(ids, &[]), scope()).unwrap();
        assert_eq!(projection.scope(), scope());
        let raw = projection.raw_table();
        assert_eq!(raw.len(), 30_004);
        assert_eq!(&raw[..4], &[0x30, 0x75, 0, 0]);
        for (slot, &flag) in raw[4..].iter().enumerate() {
            assert_eq!(flag, u8::from(ids.contains(&(slot as u32))));
        }
        assert_eq!(
            prepare_raw_completion342(observed(ids, &[]), scope()).unwrap(),
            projection
        );
    }
}

#[test]
fn confirmed_faction_choices_and_legacy_no_answer_have_source_flags() {
    // Independent marked-complete observations, not fabricated characters.
    for (quest, answer, expected) in [
        (3868, KnownQuestionAnswer::VerifiedLegacyNoAnswer, 1),
        (3868, KnownQuestionAnswer::VerifiedAnswer(0), 1),
        (3868, KnownQuestionAnswer::VerifiedAnswer(1), 2),
        (3868, KnownQuestionAnswer::VerifiedAnswer(2), 3),
        (3869, KnownQuestionAnswer::VerifiedLegacyNoAnswer, 1),
        (3869, KnownQuestionAnswer::VerifiedAnswer(0), 1),
        (3869, KnownQuestionAnswer::VerifiedAnswer(1), 2),
    ] {
        let ids = [3867, u32::from(quest)];
        let answers = [faction(quest, answer)];
        let view = prepare_raw_completion342(observed(&ids, &answers), scope()).unwrap();
        let raw = view.raw_table();
        assert_eq!(raw[4 + 3867], 1);
        assert_eq!(raw[4 + usize::from(quest)], expected);
        let other = if quest == 3868 { 3869 } else { 3868 };
        assert_eq!(raw[4 + other], 0);
        // A saved answer is not the completion of its branch.
        assert!(raw[4 + 3870..=4 + 3874].iter().all(|&flag| flag == 0));
    }
    let answers = [faction(3868, KnownQuestionAnswer::VerifiedAnswer(2))];
    let view =
        prepare_raw_completion342(observed(&[3867, 3868, 3873], &answers), scope()).unwrap();
    assert_eq!(view.raw_table()[4 + 3868], 3);
    assert_eq!(view.raw_table()[4 + 3873], 1);
}

#[test]
fn source_ignores_outside_indices_but_unknown_inside_is_not_partial_output() {
    let original = prepare_raw_completion342(observed(&[3145], &[]), scope()).unwrap();
    let outside = prepare_raw_completion342(
        observed(&[0, 3145, 30_000, u32::MAX], &[]),
        scope(),
    )
    .unwrap();
    assert_eq!(outside, original);
    assert_eq!(
        prepare_raw_completion342(observed(&[3145, 29999], &[]), scope()),
        Err(Completion342Error::UnsupportedCompletedQuest)
    );
    assert_eq!(
        prepare_raw_completion342(observed(&[3145, 3145], &[]), scope()),
        Err(Completion342Error::DuplicateCompletion)
    );
}

#[test]
fn missing_wrong_or_ambiguous_answer_does_not_become_legacy_ready() {
    assert_eq!(
        prepare_raw_completion342(observed(&[3868], &[]), scope()),
        Err(Completion342Error::MissingQuestionAnswer)
    );
    for (quest, bad) in [(3868, 3), (3869, 2)] {
        let ids = [u32::from(quest)];
        let answers = [faction(quest, KnownQuestionAnswer::VerifiedAnswer(bad))];
        assert_eq!(
            prepare_raw_completion342(observed(&ids, &answers), scope()),
            Err(Completion342Error::InvalidQuestionAnswer)
        );
    }
    let legacy = faction(3868, KnownQuestionAnswer::VerifiedLegacyNoAnswer);
    assert_eq!(
        prepare_raw_completion342(observed(&[], &[legacy]), scope()),
        Err(Completion342Error::UnexpectedQuestionAnswer)
    );
    assert_eq!(
        prepare_raw_completion342(observed(&[3868], &[legacy, legacy]), scope()),
        Err(Completion342Error::UnexpectedQuestionAnswer)
    );
    let wrong = faction(3870, KnownQuestionAnswer::VerifiedLegacyNoAnswer);
    assert_eq!(
        prepare_raw_completion342(observed(&[3870], &[wrong]), scope()),
        Err(Completion342Error::UnexpectedQuestionAnswer)
    );
}

#[test]
fn complete_current_scope_is_required_for_raw_table() {
    let base = observed(&[], &[]);
    for state in [
        EffectiveCompletionSnapshot {
            complete: false,
            ..base
        },
        EffectiveCompletionSnapshot {
            current_player: false,
            ..base
        },
    ] {
        assert_eq!(
            prepare_raw_completion342(state, scope()),
            Err(Completion342Error::IncompleteObservation)
        );
    }
    let stale = TownRewardScope {
        role_revision: 3,
        ..scope()
    };
    assert_eq!(
        prepare_raw_completion342(base, stale),
        Err(Completion342Error::WrongScope)
    );
    let old_answer = SavedCompletedQuestion {
        scope: stale,
        ..faction(3868, KnownQuestionAnswer::VerifiedAnswer(1))
    };
    assert_eq!(
        prepare_raw_completion342(observed(&[3868], &[old_answer]), scope()),
        Err(Completion342Error::WrongScope)
    );
}
