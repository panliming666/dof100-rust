use dof100_domain::{AccountId, CharacterId, NativeRealmKey, native_adventure_progress::*};
use std::num::NonZeroU64;

fn scope() -> AdventureProgressScope {
    AdventureProgressScope {
        realm: NativeRealmKey::new(NonZeroU64::new(1).unwrap()),
        owner: AccountId::new(2).unwrap(),
        world_revision: 54,
        roster_revision: 3,
        account_revision: 4,
    }
}

fn materials(values: [i32; 30]) -> ObservedAdventureMaterials {
    ObservedAdventureMaterials {
        event_ticket: values[0],
        special_ticket: values[1],
        ticket: values[2],
        gem: values[3],
        other_gem: values[4],
        undying: values[5],
        compass_a: values[6],
        compass_s: values[7],
        compass_ss: values[8],
        compass_sss: values[9],
        festival: ObservedFestivalMaterials {
            leaves: values[10],
            opal: values[11],
            emerald: values[12],
            topaz: values[13],
            sapphire: values[14],
            ruby: values[15],
            amethyst: values[16],
            diamond: values[17],
            danjin_coin: values[18],
            pixel_pieces: values[19],
            anniversary_seals: values[20],
            chaos_seals: values[21],
            panda_coin: values[22],
            bamboo_coin: values[23],
            jar_fragment: values[24],
            sanctuary_mark: values[25],
            destiny_owned: values[26],
            world_tree_fruit: values[27],
            neo_essence: values[28],
            neo_fragments: values[29],
        },
    }
}

fn fields() -> ObservedAdventureProgressFields {
    // The source oracle's already normalized progression operands.
    // Explicit observation values, not an account constructor.
    ObservedAdventureProgressFields {
        retired: 0,
        extra: 0,
        redeemed: 0,
        capsule: 0,
        settled: 0,
        crystals: 0,
        glory: 0,
        coins: 0,
        materials: materials([0; 30]),
    }
}

fn member(role: u64, xp: u64) -> ObservedAdventureMember {
    ObservedAdventureMember {
        scope: scope(),
        role: CharacterId::new(role).unwrap(),
        role_revision: 5,
        cumulative_experience: xp,
    }
}
fn observation<'a>(
    account: &'a ObservedAdventureProgressFields,
    roster: &'a [ObservedAdventureMember],
) -> CompleteAdventureProgressObservation<'a> {
    CompleteAdventureProgressObservation {
        scope: scope(),
        account_fields_complete: true,
        service_period_normalized: true,
        account_fields: Some(account),
        roster_complete: true,
        members: Some(roster),
    }
}
fn project(
    account: &ObservedAdventureProgressFields,
    roster: &[ObservedAdventureMember],
) -> ProjectedAdventureProgress {
    project_adventure_progress(scope(), observation(account, roster)).unwrap()
}

#[test]
fn four_actual_original_ordinary_team_xp_observations() {
    let account = fields();
    // Actual C# 51776314820 / job160065171839: before/after C46,
    // C34 3145, C34 4873. C42 challenge/wallet changes do not add
    // character XP; its repeated 7972 observation stays at 2391.
    for (xp, expected) in [
        (6604, 1981),
        (7972, 2391),
        (7972, 2391),
        (9640, 2892),
        (10258, 3077),
    ] {
        let team = project(&account, &[member(9, xp)]);
        assert_eq!(
            team,
            ProjectedAdventureProgress {
                level: 1,
                experience: expected,
                next: 500_000_000,
                capsule: 0,
                points: 0,
                point_units: 0,
                glory: 0,
                coins: 0,
                materials: materials([0; 30]),
            }
        );
    }
}

#[test]
fn whole_roster_plus_retired_and_extra_minus_redeemed() {
    let account = ObservedAdventureProgressFields {
        retired: 1000,
        extra: 499,
        redeemed: 500,
        ..fields()
    };
    let roster = [member(9, 10258), member(10, 7005)];
    let result = project(&account, &roster);
    assert_eq!(result.experience, 5478);
    assert_eq!(project(&account, &[roster[1], roster[0]]), result);
    assert_ne!(project(&account, &[roster[0]]), result);
    assert_eq!(project(&account, &[]).experience, 299);
    assert_eq!(
        project(
            &ObservedAdventureProgressFields {
                redeemed: u64::MAX,
                ..account
            },
            &roster
        )
        .experience,
        0
    );
}

#[test]
fn exact_first_threshold_and_saturating_level40() {
    let a = fields();
    let immediately_below = project(&a, &[member(9, 1_666_666_666)]);
    assert_eq!(
        (
            immediately_below.level,
            immediately_below.experience,
            immediately_below.next
        ),
        (1, 499_999_999, 500_000_000)
    );
    let crossed = project(&a, &[member(9, 1_666_666_667)]);
    assert_eq!(
        (crossed.level, crossed.experience, crossed.next),
        (2, 0, 530_000_000)
    );
    let capped = project(
        &ObservedAdventureProgressFields {
            retired: u64::MAX - 1,
            extra: 10,
            ..a
        },
        &[member(9, u64::MAX)],
    );
    let exact_units = (u64::MAX / 100 * 30 + u64::MAX % 100 * 30 / 100) / ADVENTURE_POINT_INTERVAL;
    assert_eq!((capped.level, capped.experience, capped.next), (40, 0, 0));
    assert_eq!(capped.point_units, exact_units);
    assert_eq!(capped.points, 250);
}

#[test]
fn all_level_table_thresholds_are_indexed_by_level_entered() {
    let a = fields();
    let mut sum = 0_u64;
    for (level, required) in ADVENTURE_REQUIRED.iter().copied().enumerate().skip(2) {
        sum += required;
        let boundary = (sum * 100).div_ceil(30);
        let before = project(&a, &[member(9, boundary - 1)]);
        let reached = project(&a, &[member(9, boundary)]);
        assert_eq!(usize::from(before.level), level - 1);
        assert_eq!(before.experience, required - 1);
        assert_eq!(usize::from(reached.level), level);
        assert_eq!(reached.experience, 0);
        assert_eq!(
            reached.next,
            ADVENTURE_REQUIRED.get(level + 1).copied().unwrap_or(0)
        );
    }
}

#[test]
fn settled_units_do_not_refill_spent_points_at_cap() {
    let roster = [member(9, 500_000_000)]; // 150m balance / 15m = 10 units
    let a = ObservedAdventureProgressFields {
        settled: 7,
        crystals: 249,
        capsule: u64::MAX,
        ..fields()
    };
    let p = project(&a, &roster);
    assert_eq!(
        (p.points, p.point_units, p.capsule),
        (250, 10, ADVENTURE_CAPSULE_CAP)
    );
    assert_eq!(
        project(
            &ObservedAdventureProgressFields {
                settled: 10,
                crystals: 1,
                ..a
            },
            &roster
        )
        .points,
        1
    );
    let old = project(
        &ObservedAdventureProgressFields {
            settled: 15,
            crystals: 1,
            ..a
        },
        &roster,
    );
    assert_eq!((old.points, old.point_units), (1, 15));
}

#[test]
fn all_material_fields_and_other_projection_scalars_are_preserved_without_mutation() {
    let v = materials(std::array::from_fn(|i| i32::try_from(i).unwrap() - 10));
    let a = ObservedAdventureProgressFields {
        materials: v,
        glory: 91,
        coins: 13,
        capsule: 740,
        ..fields()
    };
    let before = a;
    let p = project(&a, &[member(9, 6604)]);
    assert_eq!(p.materials, v);
    assert_eq!((p.glory, p.coins, p.capsule), (91, 13, 740));
    assert_eq!(a, before);
}

#[test]
fn missing_incomplete_stale_foreign_duplicate_or_unnormalized_observation_fails_closed() {
    use AdventureProgressError as E;
    let a = fields();
    let row = member(9, 6604);
    let rows = [row];
    let obs = observation(&a, &rows);
    fn check(
        candidate: CompleteAdventureProgressObservation<'_>,
    ) -> Result<ProjectedAdventureProgress, AdventureProgressError> {
        project_adventure_progress(scope(), candidate)
    }
    assert_eq!(
        check(CompleteAdventureProgressObservation {
            account_fields_complete: false,
            ..obs
        }),
        Err(E::UnknownAccountFields)
    );
    assert_eq!(
        check(CompleteAdventureProgressObservation {
            account_fields: None,
            ..obs
        }),
        Err(E::UnknownAccountFields)
    );
    assert_eq!(
        check(CompleteAdventureProgressObservation {
            roster_complete: false,
            ..obs
        }),
        Err(E::UnknownRoster)
    );
    assert_eq!(
        check(CompleteAdventureProgressObservation {
            members: None,
            ..obs
        }),
        Err(E::UnknownRoster)
    );
    assert_eq!(
        check(CompleteAdventureProgressObservation {
            service_period_normalized: false,
            ..obs
        }),
        Err(E::UnnormalizedPeriod)
    );
    let stale = AdventureProgressScope {
        world_revision: 53,
        ..scope()
    };
    assert_eq!(
        check(CompleteAdventureProgressObservation {
            scope: stale,
            ..obs
        }),
        Err(E::WrongScope)
    );
    for wrong in [
        stale,
        AdventureProgressScope {
            owner: AccountId::new(3).unwrap(),
            ..scope()
        },
        AdventureProgressScope {
            realm: NativeRealmKey::new(NonZeroU64::new(2).unwrap()),
            ..scope()
        },
        AdventureProgressScope {
            roster_revision: 2,
            ..scope()
        },
        AdventureProgressScope {
            account_revision: 3,
            ..scope()
        },
    ] {
        let mixed = [
            row,
            ObservedAdventureMember {
                role: CharacterId::new(10).unwrap(),
                scope: wrong,
                ..row
            },
        ];
        assert_eq!(check(observation(&a, &mixed)), Err(E::WrongScope));
    }
    assert_eq!(check(observation(&a, &[row, row])), Err(E::DuplicateRole));
    for crystals in [-1, 251] {
        let corrupt = ObservedAdventureProgressFields { crystals, ..a };
        assert_eq!(
            check(observation(&corrupt, &rows)),
            Err(E::InvalidHeldCrystals)
        );
    }
}
