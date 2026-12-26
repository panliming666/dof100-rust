use dof100_domain::{
    native_title_history_display::{
        ObservedTitleHistoryDisplay, TitleHistoryDisplay, TitleHistoryDisplayError,
        observe_title_history_display,
    },
    native_title_history_metadata::title_history_source_rows,
};

#[test]
fn all_68_original_remaining_values_follow_the_exact_source_pair() {
    let unrelated = [3145];
    assert_eq!(title_history_source_rows().len(), 68);
    for &original in title_history_source_rows() {
        assert_ne!(original.prior_quest, unrelated[0]);
        let minimum = original.source_minimum_level;
        let prior = [original.prior_quest];
        let mixed = [3145, original.prior_quest];
        let untouched = mixed;
        for (level, flags, display_remaining) in [
            (minimum, &[][..], 1),
            (minimum, &unrelated[..], 1),
            (minimum - 1, &prior[..], 1),
            (minimum, &prior[..], 0),
            (100, &mixed[..], 0),
        ] {
            let observation = ObservedTitleHistoryDisplay {
                title_quest: original.title_quest,
                observed_level: Some(level),
                complete_observed_prior_flags: Some(flags),
            };
            let before = observation;
            assert_eq!(
                observe_title_history_display(observation),
                Ok(TitleHistoryDisplay {
                    original,
                    observed_level: level,
                    display_remaining,
                })
            );
            assert_eq!(observation, before);
        }
        assert_eq!(mixed, untouched);
    }
}

#[test]
fn unknown_removed_or_incomplete_observations_are_not_display_numbers() {
    use TitleHistoryDisplayError as E;
    let known = ObservedTitleHistoryDisplay {
        title_quest: 6501,
        observed_level: Some(10),
        complete_observed_prior_flags: Some(&[]),
    };
    for removed in [6511, 6514, 6538] {
        assert_eq!(
            observe_title_history_display(ObservedTitleHistoryDisplay {
                title_quest: removed,
                ..known
            }),
            Err(E::RemovedSlot)
        );
    }
    for unknown in [0, 6500, 6531, 6777, u32::MAX] {
        assert_eq!(
            observe_title_history_display(ObservedTitleHistoryDisplay {
                title_quest: unknown,
                ..known
            }),
            Err(E::UnknownTitleHistory)
        );
    }
    assert_eq!(
        observe_title_history_display(ObservedTitleHistoryDisplay {
            observed_level: None,
            ..known
        }),
        Err(E::UnknownLevel)
    );
    for invalid in [0, 101, u8::MAX] {
        assert_eq!(
            observe_title_history_display(ObservedTitleHistoryDisplay {
                observed_level: Some(invalid),
                ..known
            }),
            Err(E::InvalidLevel)
        );
    }
    assert_eq!(
        observe_title_history_display(ObservedTitleHistoryDisplay {
            complete_observed_prior_flags: None,
            ..known
        }),
        Err(E::UnknownPriorFlags)
    );
    assert_eq!(
        observe_title_history_display(known)
            .unwrap()
            .display_remaining,
        1
    );
}
