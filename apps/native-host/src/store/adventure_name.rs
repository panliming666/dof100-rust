//! Original account team name registration under the world revision.
use super::*;
use dof100_domain::{
    FatigueDay,
    native_encoded_name::{VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Availability {
    Existing,
    Available,
    Refused,
}

fn profile() -> Result<VerifiedNativeNameProfile, StoreError> {
    VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| StoreError::InvalidRecord)
}

fn validate(name: &str) -> Result<VerifiedNativeNameProfile, StoreError> {
    let profile = profile()?;
    let raw = profile
        .encode_text(name)
        .map_err(|_| StoreError::InvalidRecord)?;
    if profile
        .decode_nonblank_text(&raw, 16)
        .map_err(|_| StoreError::InvalidRecord)?
        != name
    {
        return Err(StoreError::InvalidRecord);
    }
    Ok(profile)
}

fn availability(
    groups: &Value,
    owner: &str,
    name: &str,
    codec: VerifiedNativeNameProfile,
) -> Result<Availability, StoreError> {
    let groups = groups.as_object().ok_or(StoreError::InvalidRecord)?;
    if let Some(current) = groups.get(owner) {
        let current = current.as_str().ok_or(StoreError::InvalidRecord)?;
        // Unsupported nonempty legacy values are not a rename authority.
        if !current.is_empty() {
            return Ok(if current == name {
                Availability::Existing
            } else {
                Availability::Refused
            });
        }
    }
    for (account, other) in groups {
        let other = other.as_str().ok_or(StoreError::InvalidRecord)?;
        if account != owner
            && codec
                .ordinal_ignore_case_equal(other, name)
                .map_err(|_| StoreError::InvalidRecord)?
        {
            return Ok(Availability::Refused);
        }
    }
    Ok(Availability::Available)
}

impl NativeMysqlStore {
    /// The caller owns an authenticated normal list session. Confirmation
    /// rechecks uniqueness under the durable world transaction.
    pub(crate) fn adventure_name(
        &self,
        owner: &str,
        name: &str,
        preview: bool,
        now: i64,
    ) -> Result<bool, StoreError> {
        if owner.is_empty() || !(0..=253_402_250_399).contains(&now) {
            return Err(StoreError::InvalidRecord);
        }
        let codec = validate(name)?;
        let mut connection = Self::connection(&self.config)?;
        Self::require_schema(&mut connection)?;
        let mut tx = connection
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;
        let world: Option<(i64, String)> = tx
            .query_first(if preview {
                "SELECT revision,globals_json FROM cn100_world WHERE singleton=1"
            } else {
                "SELECT revision,globals_json FROM cn100_world WHERE singleton=1 FOR UPDATE"
            })
            .map_err(|_| StoreError::Unavailable)?;
        let (revision, raw) = world.ok_or(StoreError::InvalidRecord)?;
        let actual: Option<u8> = tx
            .exec_first(
                "SELECT 1 FROM cn100_accounts WHERE account_id=:owner",
                params! {"owner"=>owner},
            )
            .map_err(|_| StoreError::Unavailable)?;
        if actual.is_none() {
            return Ok(false);
        }
        let mut globals: Value =
            serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        match availability(&globals["AdventureGroups"], owner, name, codec)? {
            Availability::Refused => return Ok(false),
            Availability::Existing => return Ok(true),
            Availability::Available if preview => return Ok(true),
            Availability::Available => {}
        }
        let original = globals.clone();
        let accounts = globals["AdventureAccounts"]
            .as_object()
            .ok_or(StoreError::InvalidRecord)?;
        let previous = accounts.get(owner);
        let mut data = crate::adventure_account::normalized_account(previous, now)?;
        // Naming is not a new period migration or a wallet edit. Require
        // a fresh account or an already normalized record.
        if previous.is_some_and(|old| *old != data) {
            return Ok(false);
        }
        let date = fatigue_day(FatigueDay::from_unix_seconds(now + 6 * 3600).ordinal())
            .parse::<i32>()
            .map_err(|_| StoreError::InvalidRecord)?;
        data["CreatedDate"] = json!(date);
        let data = crate::adventure_account::account_challenges(previous, &data, now)?;
        globals["AdventureAccounts"]
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .insert(owner.into(), data);
        globals["AdventureGroups"]
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .insert(owner.into(), json!(name));
        crate::legacy_fixed::preserve_globals(&original, &globals)?;
        let next = revision.checked_add(1).ok_or(StoreError::InvalidRecord)?;
        tx.exec_drop(
            "UPDATE cn100_world SET revision=:next,globals_json=:globals WHERE singleton=1 AND revision=:old",
            params! {"next"=>next,"old"=>revision,"globals"=>globals.to_string()},
        )
        .map_err(|_| StoreError::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(StoreError::RevisionConflict);
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_existing_name_and_pinned_other_owner_uniqueness() {
        let codec = profile().unwrap();
        let groups = json!({"a":"Team星团","b":"另一个团"});
        for (owner, name, expected) in [
            ("a", "Team星团", Availability::Existing),
            ("a", "team星团", Availability::Refused),
            ("c", "team星团", Availability::Refused),
            ("c", "TEAM星团", Availability::Refused),
            ("c", "新星团", Availability::Available),
        ] {
            assert_eq!(availability(&groups, owner, name, codec).unwrap(), expected);
        }
    }
}
