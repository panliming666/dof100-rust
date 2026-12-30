use dof100_domain::{
    AccountId, CharacterId,
    native_destiny_profile_observation::{
        DestinyChapterActiveObservation, DestinyChapterReadContext, DestinyChapterReadPlan,
        DestinyProfileObservation, DestinyReadContext, DestinyRole, DestinySchoolObservation,
        DestinyStoryObservation, ExistingDestinyBook, ExistingDestinySeat,
        ExistingDestinyStoryBook, ExistingDestinyTripObservation, observe_existing_destiny_profile,
        observe_existing_destiny_school, observe_existing_destiny_sin_rate,
        observe_existing_destiny_story, observe_existing_destiny_traits, observe_f220_context,
        plan_existing_destiny_chapter_read,
    },
};

const EMPTY: [i32; 7] = [0; 7];
const MAX_BLESS: [i32; 7] = [5, 5, 5, 3, 5, 5, 5];
const MAX_SINS: [i32; 7] = [5, 5, 5, 1, 1, 3, 3];

fn owner(id: u64) -> AccountId {
    AccountId::new(id).unwrap()
}
fn context() -> DestinyReadContext {
    DestinyReadContext {
        selected: Some(DestinyRole {
            account: owner(1),
            character: CharacterId::new(1).unwrap(),
            level: 100,
        }),
        current_role: Some(true),
        activity_visible: Some(true),
        supported_store: Some(true),
        ordinary_town: Some(true),
        completed_8884: Some(true),
        at_chapel: Some(true),
    }
}
fn book() -> ExistingDestinyBook<'static> {
    // Independent input for a pure observer, not an acquired account ledger.
    ExistingDestinyBook {
        owner: owner(1),
        angel: 130_000,
        paid: 31,
        bless: &MAX_BLESS,
        sins: &MAX_SINS,
        final_cleared: true,
        chapters: 6,
        story_viewed: 6,
    }
}

#[test]
fn original_read_and_f220_context_have_distinct_gates() {
    let original = book();
    let result = Some(DestinyProfileObservation {
        blessing_total: 130_000,
        blessing_spent: 130_000,
        blessing_remaining: 0,
        sin_total: 77_000,
    });
    let valid = context();
    assert_eq!(
        observe_existing_destiny_profile(valid, Some(original)),
        result
    );
    assert_eq!(observe_f220_context(valid, Some(original)), result);
    assert_eq!(original, book());
    for c in [
        DestinyReadContext {
            ordinary_town: Some(false),
            ..valid
        },
        DestinyReadContext {
            completed_8884: Some(false),
            ..valid
        },
        DestinyReadContext {
            at_chapel: Some(false),
            ..valid
        },
        DestinyReadContext {
            ordinary_town: None,
            completed_8884: None,
            at_chapel: None,
            ..valid
        },
    ] {
        assert_eq!(observe_existing_destiny_profile(c, Some(original)), result);
        assert_eq!(observe_f220_context(c, Some(original)), None);
    }
    for c in [
        DestinyReadContext {
            current_role: None,
            ..valid
        },
        DestinyReadContext {
            current_role: Some(false),
            ..valid
        },
        DestinyReadContext {
            activity_visible: None,
            ..valid
        },
        DestinyReadContext {
            activity_visible: Some(false),
            ..valid
        },
        DestinyReadContext {
            supported_store: Some(false),
            ..valid
        },
        DestinyReadContext {
            selected: None,
            ..valid
        },
        DestinyReadContext {
            selected: Some(DestinyRole {
                level: 99,
                ..valid.selected.unwrap()
            }),
            ..valid
        },
        DestinyReadContext {
            selected: Some(DestinyRole {
                account: owner(2),
                ..valid.selected.unwrap()
            }),
            ..valid
        },
    ] {
        assert_eq!(observe_existing_destiny_profile(c, Some(original)), None);
        assert_eq!(observe_f220_context(c, Some(original)), None);
    }
    assert_eq!(observe_existing_destiny_profile(valid, None), None);
}

#[test]
fn source_book_caps_costs_and_validity_are_readonly() {
    let valid = context();
    let original = book();
    let empty = ExistingDestinyBook {
        angel: 0,
        paid: 0,
        bless: &EMPTY,
        sins: &EMPTY,
        final_cleared: false,
        chapters: 0,
        story_viewed: 0,
        ..original
    };
    assert_eq!(
        observe_existing_destiny_profile(valid, Some(empty)),
        Some(DestinyProfileObservation {
            blessing_total: 0,
            blessing_spent: 0,
            blessing_remaining: 0,
            sin_total: 0,
        })
    );
    let bless_cost = [5000, 6000, 3000, 5000, 3000, 3000, 3000];
    let sin_value = [2000, 3000, 3000, 5000, 5000, 5000, 4000];
    for i in 0..7 {
        let mut bless = EMPTY;
        let mut sins = EMPTY;
        bless[i] = 1;
        sins[i] = 1;
        let observed = ExistingDestinyBook {
            angel: 20_000,
            bless: &bless,
            sins: &sins,
            ..original
        };
        assert_eq!(
            observe_existing_destiny_profile(valid, Some(observed)),
            Some(DestinyProfileObservation {
                blessing_total: 20_000,
                blessing_spent: bless_cost[i],
                blessing_remaining: 20_000 - bless_cost[i],
                sin_total: sin_value[i],
            })
        );
        let mut invalid_bless = MAX_BLESS;
        invalid_bless[i] += 1;
        let mut invalid_sins = MAX_SINS;
        invalid_sins[i] += 1;
        assert_eq!(
            observe_existing_destiny_profile(
                valid,
                Some(ExistingDestinyBook {
                    bless: &invalid_bless,
                    ..original
                })
            ),
            None
        );
        assert_eq!(
            observe_existing_destiny_profile(
                valid,
                Some(ExistingDestinyBook {
                    sins: &invalid_sins,
                    ..original
                })
            ),
            None
        );
    }
    for malformed in [
        ExistingDestinyBook {
            angel: -1,
            ..original
        },
        ExistingDestinyBook {
            angel: 130_001,
            ..original
        },
        ExistingDestinyBook {
            angel: 129_999,
            ..original
        },
        ExistingDestinyBook {
            paid: -1,
            ..original
        },
        ExistingDestinyBook {
            paid: 32,
            ..original
        },
        ExistingDestinyBook {
            chapters: 7,
            ..original
        },
        ExistingDestinyBook {
            chapters: -1,
            ..original
        },
        ExistingDestinyBook {
            story_viewed: 7,
            ..original
        },
        ExistingDestinyBook {
            story_viewed: -1,
            ..original
        },
        ExistingDestinyBook {
            final_cleared: false,
            ..original
        },
        ExistingDestinyBook {
            bless: &[-1, 0, 0, 0, 0, 0, 0],
            ..original
        },
        ExistingDestinyBook {
            sins: &[-1, 0, 0, 0, 0, 0, 0],
            ..original
        },
        ExistingDestinyBook {
            bless: &[],
            ..original
        },
        ExistingDestinyBook {
            sins: &[0; 8],
            ..original
        },
    ] {
        assert_eq!(
            observe_existing_destiny_profile(valid, Some(malformed)),
            None
        );
    }
    assert_eq!(original, book());
}

#[test]
fn original_trait_ids_and_existing_levels_are_read_in_order() {
    let read_context = DestinyReadContext {
        ordinary_town: Some(false),
        completed_8884: Some(false),
        at_chapel: Some(false),
        ..context()
    };
    let blessing = [1, 2, 3, 1, 5, 4, 0];
    let sins = [5, 4, 3, 1, 0, 2, 1];
    let original = ExistingDestinyBook {
        bless: &blessing,
        sins: &sins,
        ..book()
    };
    let observed = observe_existing_destiny_traits(read_context, Some(original)).unwrap();
    assert_eq!(
        observed.traits.map(|row| row.native_id),
        [1, 2, 3, 4, 5, 6, 7]
    );
    assert_eq!(observed.traits.map(|row| row.blessing_level), blessing);
    assert_eq!(observed.traits.map(|row| row.sin_level), sins);
    assert_eq!(
        observed.totals,
        observe_existing_destiny_profile(read_context, Some(original)).unwrap()
    );
    assert!(observed.final_cleared);
    assert_eq!(original.bless, blessing);
    assert_eq!(original.sins, sins);
    // Existing read gate still applies, and a malformed book is not projected.
    assert!(
        observe_existing_destiny_traits(
            DestinyReadContext {
                activity_visible: Some(false),
                ..read_context
            },
            Some(original)
        )
        .is_none()
    );
    assert!(
        observe_existing_destiny_traits(
            read_context,
            Some(ExistingDestinyBook {
                final_cleared: false,
                ..original
            })
        )
        .is_none()
    );
}

#[test]
fn existing_school_is_role_local_and_does_not_create_or_reselect() {
    let context = context();
    let book = book();
    let selected = context.selected.unwrap();
    let seat = ExistingDestinySeat {
        account: selected.account,
        character: selected.character,
        same_current_session_seat: Some(true),
        school: -1,
    };
    for (school, expected) in [
        (-1, Some(DestinySchoolObservation::Unselected)),
        (0, Some(DestinySchoolObservation::Basilica)),
        (1, Some(DestinySchoolObservation::Cappella)),
        (-2, None),
        (2, None),
    ] {
        let prior = ExistingDestinySeat { school, ..seat };
        assert_eq!(
            observe_existing_destiny_school(context, Some(book), Some(prior)),
            expected
        );
        assert_eq!(prior.school, school);
    }
    let existing = ExistingDestinySeat { school: 1, ..seat };
    for retired in [
        ExistingDestinySeat {
            account: owner(2),
            ..existing
        },
        ExistingDestinySeat {
            character: CharacterId::new(2).unwrap(),
            ..existing
        },
    ] {
        assert!(observe_existing_destiny_school(context, Some(book), Some(retired)).is_none());
        assert_eq!(retired.school, 1);
    }
    // A prior or unverified GameSession seat cannot leak an old choice even
    // for the same otherwise legitimate account and character.
    for same_current_session_seat in [Some(false), None] {
        let stale = ExistingDestinySeat {
            same_current_session_seat,
            ..existing
        };
        assert!(observe_existing_destiny_school(context, Some(book), Some(stale)).is_none());
        assert_eq!(stale.school, 1);
    }
    assert!(observe_existing_destiny_school(context, Some(book), None).is_none());
    assert!(observe_existing_destiny_school(context, None, Some(existing)).is_none());
    assert!(
        observe_existing_destiny_school(
            DestinyReadContext {
                completed_8884: Some(false),
                ..context
            },
            Some(book),
            Some(existing)
        )
        .is_none()
    );
    assert!(
        observe_existing_destiny_school(
            DestinyReadContext {
                at_chapel: Some(false),
                ..context
            },
            Some(book),
            Some(existing)
        )
        .is_none()
    );
    assert!(
        observe_existing_destiny_school(
            DestinyReadContext {
                activity_visible: Some(false),
                ..context
            },
            Some(book),
            Some(existing)
        )
        .is_none()
    );
    assert_eq!(existing.school, 1);
}

#[test]
fn original_additional_percent_from_valid_matching_existing_trip() {
    // Independent pure observations, not constructed production trips.
    let read = DestinyReadContext {
        ordinary_town: Some(false),
        at_chapel: Some(false),
        ..context()
    };
    let role = read.selected.unwrap();
    let original = book();
    for (sins, sum, percent) in [
        ([0, 0, 0, 0, 0, 0, 0], 0, 0),
        ([0, 0, 0, 0, 0, 1, 1], 9_000, 0),
        ([0, 0, 0, 0, 0, 2, 0], 10_000, 10),
        ([0, 0, 0, 0, 0, 2, 1], 14_000, 10),
        ([0, 0, 0, 0, 0, 3, 0], 15_000, 20),
        ([0, 0, 0, 1, 1, 3, 1], 29_000, 20),
        ([0, 0, 1, 0, 0, 3, 3], 30_000, 30),
        ([0, 0, 4, 0, 1, 3, 3], 44_000, 30),
        ([0, 0, 4, 1, 1, 3, 2], 45_000, 40),
        ([0, 4, 5, 0, 1, 3, 3], 59_000, 40),
        ([0, 4, 5, 1, 1, 3, 2], 60_000, 50),
        (MAX_SINS, 77_000, 50),
    ] {
        let current = ExistingDestinyBook {
            sins: &sins,
            ..original
        };
        let trip = ExistingDestinyTripObservation {
            account: role.account,
            character: role.character,
            same_current_session_trip: Some(true),
            source_active_trip: Some(true),
            alive: Some(true),
            ended: Some(false),
            sins: sum,
            bless: current.bless,
        };
        assert_eq!(
            observe_existing_destiny_sin_rate(read, Some(current), Some(trip)),
            Some(percent)
        );
        assert_eq!(current.sins, sins);
        assert_eq!(trip.sins, sum);
        assert_eq!(trip.bless, original.bless);
    }
    assert_eq!(original, book());
}

#[test]
fn sin_rate_does_not_invent_an_active_trip_or_change_a_snapshot() {
    let read = DestinyReadContext {
        ordinary_town: Some(false),
        at_chapel: Some(false),
        ..context()
    };
    let role = read.selected.unwrap();
    let current = book();
    let trip = ExistingDestinyTripObservation {
        account: role.account,
        character: role.character,
        same_current_session_trip: Some(true),
        source_active_trip: Some(true),
        alive: Some(true),
        ended: Some(false),
        sins: 77_000,
        bless: current.bless,
    };
    for not_current in [
        ExistingDestinyTripObservation {
            account: owner(2),
            ..trip
        },
        ExistingDestinyTripObservation {
            character: CharacterId::new(2).unwrap(),
            ..trip
        },
        ExistingDestinyTripObservation {
            same_current_session_trip: Some(false),
            ..trip
        },
        ExistingDestinyTripObservation {
            same_current_session_trip: None,
            ..trip
        },
        ExistingDestinyTripObservation {
            source_active_trip: Some(false),
            ..trip
        },
        ExistingDestinyTripObservation {
            source_active_trip: None,
            ..trip
        },
        ExistingDestinyTripObservation {
            alive: Some(false),
            ..trip
        },
        ExistingDestinyTripObservation {
            alive: None,
            ..trip
        },
        ExistingDestinyTripObservation {
            ended: Some(true),
            ..trip
        },
        ExistingDestinyTripObservation {
            ended: None,
            ..trip
        },
        ExistingDestinyTripObservation {
            sins: 76_000,
            ..trip
        },
        ExistingDestinyTripObservation {
            bless: &EMPTY,
            ..trip
        },
        ExistingDestinyTripObservation { bless: &[], ..trip },
    ] {
        assert_eq!(
            observe_existing_destiny_sin_rate(read, Some(current), Some(not_current)),
            None
        );
    }
    for ordinary_town in [Some(true), None] {
        assert_eq!(
            observe_existing_destiny_sin_rate(
                DestinyReadContext {
                    ordinary_town,
                    ..read
                },
                Some(current),
                Some(trip)
            ),
            None
        );
    }
    assert_eq!(
        observe_existing_destiny_sin_rate(read, Some(current), None),
        None
    );
    assert_eq!(
        observe_existing_destiny_sin_rate(read, None, Some(trip)),
        None
    );
    assert_eq!(
        observe_existing_destiny_sin_rate(
            DestinyReadContext {
                activity_visible: Some(false),
                ..read
            },
            Some(current),
            Some(trip)
        ),
        None
    );
    assert_eq!(
        observe_existing_destiny_sin_rate(
            read,
            Some(ExistingDestinyBook {
                final_cleared: false,
                ..current
            }),
            Some(trip)
        ),
        None
    );
    assert_eq!(trip.sins, 77_000);
    assert_eq!(current, book());
}

#[test]
fn story_display_does_not_change_locked_chapters_or_the_book_paid_flag() {
    // Existing valid profile observations, not rewards acquired by the test.
    let read = DestinyReadContext {
        ordinary_town: Some(false),
        completed_8884: Some(false),
        at_chapel: Some(false),
        ..context()
    };
    for chapters in 0..=6 {
        for story_viewed in 0..=chapters {
            for book_paid in [false, true] {
                let story = ExistingDestinyStoryBook {
                    book: ExistingDestinyBook {
                        chapters,
                        story_viewed,
                        ..book()
                    },
                    book_paid,
                };
                assert_eq!(
                    observe_existing_destiny_story(read, Some(story)),
                    Some(DestinyStoryObservation {
                        final_book_read: book_paid && story_viewed == 6,
                        all_available_read: story_viewed == chapters,
                        last_available_index: (chapters - 1).clamp(0, 5),
                        unlocked_chapters: std::array::from_fn(|i| (i as i32) < chapters),
                    })
                );
                assert_eq!(story.book.chapters, chapters);
                assert_eq!(story.book.story_viewed, story_viewed);
                assert_eq!(story.book_paid, book_paid);
            }
        }
    }
    assert!(observe_existing_destiny_story(read, None).is_none());
}

#[test]
fn chapter_plan_marks_only_last_available_and_already_read_needs_no_write() {
    let profile = DestinyReadContext {
        // The source's chapter action is not restricted to Chapel.
        at_chapel: Some(false),
        ..context()
    };
    let read = DestinyChapterReadContext {
        profile,
        same_current_selection: Some(true),
        active_trip: None,
    };
    for chapters in 0..=6 {
        for story_viewed in 0..=chapters {
            let story = ExistingDestinyStoryBook {
                book: ExistingDestinyBook {
                    chapters,
                    story_viewed,
                    ..book()
                },
                book_paid: chapters == 6,
            };
            let plan = plan_existing_destiny_chapter_read(read, Some(story)).unwrap();
            assert_eq!(
                plan,
                if story_viewed == chapters {
                    DestinyChapterReadPlan::AlreadyRead
                } else {
                    DestinyChapterReadPlan::MarkReadThrough(chapters)
                }
            );
            // Detached plan: the physical inputs have not changed.
            assert_eq!(story.book.chapters, chapters);
            assert_eq!(story.book.story_viewed, story_viewed);
            assert_eq!(story.book_paid, chapters == 6);
        }
    }
}

#[test]
fn chapter_plan_requires_genuine_current_town_or_matching_active_trip() {
    let profile = DestinyReadContext {
        ordinary_town: Some(false),
        completed_8884: Some(false),
        at_chapel: Some(false),
        ..context()
    };
    let role = profile.selected.unwrap();
    let trip = DestinyChapterActiveObservation {
        account: role.account,
        character: role.character,
        same_current_session_trip: Some(true),
        source_active_trip: Some(true),
    };
    let read = DestinyChapterReadContext {
        profile,
        same_current_selection: Some(true),
        active_trip: Some(trip),
    };
    let story = ExistingDestinyStoryBook {
        book: ExistingDestinyBook {
            chapters: 3,
            story_viewed: 1,
            ..book()
        },
        book_paid: false,
    };
    assert_eq!(
        plan_existing_destiny_chapter_read(read, Some(story)),
        Some(DestinyChapterReadPlan::MarkReadThrough(3))
    );
    for active_trip in [
        None,
        Some(DestinyChapterActiveObservation {
            account: owner(2),
            ..trip
        }),
        Some(DestinyChapterActiveObservation {
            character: CharacterId::new(2).unwrap(),
            ..trip
        }),
        Some(DestinyChapterActiveObservation {
            same_current_session_trip: Some(false),
            ..trip
        }),
        Some(DestinyChapterActiveObservation {
            same_current_session_trip: None,
            ..trip
        }),
        Some(DestinyChapterActiveObservation {
            source_active_trip: Some(false),
            ..trip
        }),
        Some(DestinyChapterActiveObservation {
            source_active_trip: None,
            ..trip
        }),
    ] {
        assert!(
            plan_existing_destiny_chapter_read(
                DestinyChapterReadContext {
                    active_trip,
                    ..read
                },
                Some(story),
            )
            .is_none()
        );
    }
    for ordinary_town in [Some(true), None] {
        assert!(
            plan_existing_destiny_chapter_read(
                DestinyChapterReadContext {
                    profile: DestinyReadContext {
                        ordinary_town,
                        ..profile
                    },
                    ..read
                },
                Some(story),
            )
            .is_none()
        );
    }
    for same_current_selection in [Some(false), None] {
        assert!(
            plan_existing_destiny_chapter_read(
                DestinyChapterReadContext {
                    same_current_selection,
                    ..read
                },
                Some(story),
            )
            .is_none()
        );
    }
    assert_eq!(story.book.story_viewed, 1);
}

#[test]
fn story_and_read_plan_preserve_source_profile_gate_and_validity() {
    let profile = context();
    let read = DestinyChapterReadContext {
        profile,
        same_current_selection: Some(true),
        active_trip: None,
    };
    let story = ExistingDestinyStoryBook {
        book: ExistingDestinyBook {
            chapters: 3,
            story_viewed: 1,
            ..book()
        },
        book_paid: false,
    };
    for profile in [
        DestinyReadContext {
            selected: None,
            ..profile
        },
        DestinyReadContext {
            selected: Some(DestinyRole {
                account: owner(2),
                ..profile.selected.unwrap()
            }),
            ..profile
        },
        DestinyReadContext {
            selected: Some(DestinyRole {
                level: 99,
                ..profile.selected.unwrap()
            }),
            ..profile
        },
        DestinyReadContext {
            current_role: Some(false),
            ..profile
        },
        DestinyReadContext {
            current_role: None,
            ..profile
        },
        DestinyReadContext {
            supported_store: None,
            ..profile
        },
        DestinyReadContext {
            supported_store: Some(false),
            ..profile
        },
        DestinyReadContext {
            activity_visible: Some(false),
            ..profile
        },
        DestinyReadContext {
            activity_visible: None,
            ..profile
        },
    ] {
        assert!(observe_existing_destiny_story(profile, Some(story)).is_none());
        assert!(
            plan_existing_destiny_chapter_read(
                DestinyChapterReadContext { profile, ..read },
                Some(story),
            )
            .is_none()
        );
    }
    for book in [
        ExistingDestinyBook {
            chapters: -1,
            ..story.book
        },
        ExistingDestinyBook {
            chapters: 7,
            ..story.book
        },
        ExistingDestinyBook {
            story_viewed: -1,
            ..story.book
        },
        ExistingDestinyBook {
            story_viewed: 4,
            ..story.book
        },
        ExistingDestinyBook {
            bless: &[],
            ..story.book
        },
        ExistingDestinyBook {
            final_cleared: false,
            ..story.book
        },
    ] {
        let malformed = ExistingDestinyStoryBook { book, ..story };
        assert!(observe_existing_destiny_story(profile, Some(malformed)).is_none());
        assert!(plan_existing_destiny_chapter_read(read, Some(malformed)).is_none());
    }
    assert!(plan_existing_destiny_chapter_read(read, None).is_none());
}
