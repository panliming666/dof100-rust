use dof100_wire::{
    LEGACY_PC_LOGIN1505_KEY, LEGACY_PC_RENTAL1740_KEY, LEGACY_PC_RENTALBOX1627_KEY,
    LegacyPcClaimScope, ObservedLegacyPcClaims, OrdinaryLegacyPcClaimFacts,
    PreparedLegacyPcClaimStatus, WireError,
};

fn observed(role_id: u64) -> OrdinaryLegacyPcClaimFacts {
    // The account number is a synthetic host-local scope marker, not a
    // claim about the C# fixture's underlying account string.
    let scope = LegacyPcClaimScope {
        account_id: 73,
        role_id,
        day_ordinal: 20_812,
    };
    OrdinaryLegacyPcClaimFacts {
        current_scope: scope,
        observed_perks: Some((2, false)),
        observed_claims: Some(ObservedLegacyPcClaims {
            scope,
            account_login_claimed: false,
            selected_role_effectively_rented: false,
        }),
    }
}

#[test]
fn two_actual_entry_oracle_legacy_unclaimed_bodies() {
    // Real isolated synthetic MySQL C# run51716557836/job159872911173.
    // Both CRC/ISIZE-verified gzip entry traces, zero-based idx85..87,
    // job9 role1 and job10 role2. Literal raw original bodies.
    for role in [1, 2] {
        let status = PreparedLegacyPcClaimStatus::new(Some(observed(role))).unwrap();
        assert_eq!(status.login1505(), &[0, 0, 0, 0, 0]);
        assert_eq!(status.rentalbox1627(), &[0]);
        assert_eq!(status.rental1740(), &[1]);
    }
    assert_eq!(LEGACY_PC_LOGIN1505_KEY.class, 0);
    assert_eq!(LEGACY_PC_LOGIN1505_KEY.opcode, 1505);
    assert_eq!(LEGACY_PC_RENTALBOX1627_KEY.class, 0);
    assert_eq!(LEGACY_PC_RENTALBOX1627_KEY.opcode, 1627);
    assert_eq!(LEGACY_PC_RENTAL1740_KEY.class, 0);
    assert_eq!(LEGACY_PC_RENTAL1740_KEY.opcode, 1740);
}

#[test]
fn synthetic_claim_flags_keep_account_login_and_role_rental_separate() {
    // Source-backed projection of already observed states; these true
    // flags are synthetic, not captured after an actual C# claim.
    let mut f = observed(1);
    for (login, rental) in [(false, false), (true, false), (false, true), (true, true)] {
        f.observed_claims = Some(ObservedLegacyPcClaims {
            scope: f.current_scope,
            account_login_claimed: login,
            selected_role_effectively_rented: rental,
        });
        let status = PreparedLegacyPcClaimStatus::new(Some(f)).unwrap();
        assert_eq!(status.login1505(), &[0, 0, 0, 0, u8::from(login)]);
        assert_eq!(status.rentalbox1627(), &[u8::from(rental)]);
        assert_eq!(status.rental1740(), &[1]);
    }
    // Same account login observed claimed; a different role's independent
    // effective rental remains unclaimed. No implicit shared rental flag.
    let mut other = observed(2);
    other.observed_claims = Some(ObservedLegacyPcClaims {
        scope: other.current_scope,
        account_login_claimed: true,
        selected_role_effectively_rented: false,
    });
    let status = PreparedLegacyPcClaimStatus::new(Some(other)).unwrap();
    assert_eq!(status.login1505(), &[0, 0, 0, 0, 1]);
    assert_eq!(status.rentalbox1627(), &[0]);
}

#[test]
fn unknown_or_mismatched_role_account_day_and_perks_fail_closed() {
    let f = observed(1);
    let claims = f.observed_claims.unwrap();
    let scope = f.current_scope;
    assert_eq!(
        PreparedLegacyPcClaimStatus::new(None),
        Err(WireError::InvalidBodyValue)
    );
    for bad in [
        OrdinaryLegacyPcClaimFacts {
            observed_claims: None,
            ..f
        },
        OrdinaryLegacyPcClaimFacts {
            observed_perks: None,
            ..f
        },
        OrdinaryLegacyPcClaimFacts {
            observed_perks: Some((1, false)),
            ..f
        },
        OrdinaryLegacyPcClaimFacts {
            observed_perks: Some((2, true)),
            ..f
        },
        OrdinaryLegacyPcClaimFacts {
            observed_perks: Some((0, false)),
            ..f
        },
    ] {
        assert_eq!(
            PreparedLegacyPcClaimStatus::new(Some(bad)),
            Err(WireError::InvalidBodyValue)
        );
    }
    for wrong in [
        LegacyPcClaimScope {
            account_id: 74,
            ..scope
        },
        LegacyPcClaimScope {
            role_id: 2,
            ..scope
        },
        LegacyPcClaimScope {
            day_ordinal: scope.day_ordinal - 1,
            ..scope
        },
        LegacyPcClaimScope {
            day_ordinal: scope.day_ordinal + 1,
            ..scope
        },
    ] {
        let bad = OrdinaryLegacyPcClaimFacts {
            observed_claims: Some(ObservedLegacyPcClaims {
                scope: wrong,
                ..claims
            }),
            ..f
        };
        assert_eq!(
            PreparedLegacyPcClaimStatus::new(Some(bad)),
            Err(WireError::InvalidBodyValue)
        );
    }
    // Identical claims/current scope do not make invalid identity or
    // unsupported clock ordinals legitimate.
    for invalid in [
        LegacyPcClaimScope {
            account_id: 0,
            ..scope
        },
        LegacyPcClaimScope {
            role_id: 0,
            ..scope
        },
        LegacyPcClaimScope {
            role_id: 65536,
            ..scope
        },
        LegacyPcClaimScope {
            day_ordinal: -1,
            ..scope
        },
        LegacyPcClaimScope {
            day_ordinal: i64::MAX,
            ..scope
        },
    ] {
        assert_eq!(
            PreparedLegacyPcClaimStatus::new(Some(OrdinaryLegacyPcClaimFacts {
                current_scope: invalid,
                observed_claims: Some(ObservedLegacyPcClaims {
                    scope: invalid,
                    ..claims
                }),
                ..f
            })),
            Err(WireError::InvalidBodyValue)
        );
    }
}
