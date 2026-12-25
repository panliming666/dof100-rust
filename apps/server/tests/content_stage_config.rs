use dof100_domain::content_stage::{ContentStage, ContentStageError};
use dof100_server::{CONTENT_STAGE_ENV, HostContentStageConfig, HostContentStageError};
use std::ffi::OsStr;

fn config(value: &str) -> HostContentStageConfig {
    HostContentStageConfig::parse(Some(OsStr::new(value))).unwrap()
}

#[test]
fn absent_setting_preserves_cn100_and_only_exact_values_parse() {
    assert_eq!(CONTENT_STAGE_ENV, "DOF100_CONTENT_STAGE");
    let default = HostContentStageConfig::parse(None).unwrap();
    assert_eq!(default, HostContentStageConfig::default());
    assert_eq!(default.requested(), ContentStage::Level100);
    assert_eq!(default.requested_policy().max_level(), 100);
    for (value, stage) in [
        ("86", ContentStage::Level86),
        ("90", ContentStage::Level90),
        ("95", ContentStage::Level95),
        ("100", ContentStage::Level100),
    ] {
        let requested = config(value);
        assert_eq!(requested.requested(), stage);
        assert_eq!(requested.requested_policy().max_level(), stage.max_level());
    }
    for invalid in [
        "", "85", "87", "99", "101", "086", " 86", "86 ", "86\n", "+90", "cn100",
    ] {
        assert_eq!(
            HostContentStageConfig::parse(Some(OsStr::new(invalid))),
            Err(HostContentStageError::InvalidSetting(
                ContentStageError::UnsupportedStage
            ))
        );
    }
}

#[cfg(unix)]
#[test]
fn nonunicode_setting_is_not_a_default() {
    use std::os::unix::ffi::OsStrExt;
    assert_eq!(
        HostContentStageConfig::parse(Some(OsStr::from_bytes(&[0xff]))),
        Err(HostContentStageError::NonUnicode)
    );
}

#[test]
fn all_stage_pairs_require_exact_stored_stage() {
    let stages = [
        ("86", ContentStage::Level86),
        ("90", ContentStage::Level90),
        ("95", ContentStage::Level95),
        ("100", ContentStage::Level100),
    ];
    for (_, authoritative) in stages {
        for (value, requested) in stages {
            let settings = config(value);
            let expected = if requested < authoritative {
                Err(HostContentStageError::DowngradeForbidden {
                    authoritative,
                    requested,
                })
            } else if requested > authoritative {
                Err(HostContentStageError::ExplicitUpgradeRequired {
                    authoritative,
                    requested,
                })
            } else {
                Ok(())
            };
            assert_eq!(settings.check_authoritative_stage(authoritative), expected);
        }
    }
}

#[test]
fn historical_cn100_cannot_be_reinterpreted_as_an_earlier_stage() {
    assert_eq!(config("100").check_historical_cn100(), Ok(()));
    for (value, requested) in [
        ("86", ContentStage::Level86),
        ("90", ContentStage::Level90),
        ("95", ContentStage::Level95),
    ] {
        assert_eq!(
            config(value).check_historical_cn100(),
            Err(HostContentStageError::DowngradeForbidden {
                authoritative: ContentStage::Level100,
                requested,
            })
        );
    }
}
