//! Exact read-only reward document comparison for the existing trusted store read.
//! Only typed fixed row times leave SQL; canonical whole equality and digest
//! must succeed. No mailbox grant, generic query or session authority.
use super::*;
use crate::growth_welcome_first::level20_archive::Tier;

pub(super) fn document_read_rewarded(
    tx: &mut mysql::Transaction<'_>,
    row: &CharacterRecord,
    tier: Tier,
    registered: i64,
    now: i64,
) -> Result<(JourneyDocument, Option<String>), StoreError> {
    let count: u64 = tx
        .query_first("SELECT COUNT(*) FROM cn100_documents")
        .map_err(|_| StoreError::Unavailable)?
        .ok_or_else(invalid)?;
    if count != 1 {
        return Err(StoreError::RevisionConflict);
    }
    // No raw mailbox payload is read into the host. Exactly two or
    // three source-owned fixed rows; full canonical equality below
    // checks all non-time fields, including owner, mail, receipts.
    type Stamps = (
        String,
        String,
        String,
        String,
        Option<String>,
        Option<String>,
    );
    let stamps: Option<Stamps> = tx.exec_first(r#"
        SELECT JSON_UNQUOTE(JSON_EXTRACT(payload,'$.Mails[0].CreatedAt')),
               JSON_UNQUOTE(JSON_EXTRACT(payload,'$.Mails[0].ExpiresAt')),
               JSON_UNQUOTE(JSON_EXTRACT(payload,'$.Mails[1].CreatedAt')),
               JSON_UNQUOTE(JSON_EXTRACT(payload,'$.Mails[1].ExpiresAt')),
               JSON_UNQUOTE(JSON_EXTRACT(payload,'$.Mails[2].CreatedAt')),
               JSON_UNQUOTE(JSON_EXTRACT(payload,'$.Mails[2].ExpiresAt'))
          FROM cn100_documents
         WHERE document_key='auction-mailbox'
           AND BINARY document_key=BINARY 'auction-mailbox'
           AND revision>0 AND OCTET_LENGTH(payload)<=33554432
           AND JSON_TYPE(payload)='OBJECT'
           AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails'))='ARRAY'
           AND JSON_LENGTH(JSON_EXTRACT(payload,'$.Mails'))=:count
           AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].CreatedAt')) IN ('INTEGER','UNSIGNED INTEGER')
           AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[0].ExpiresAt')) IN ('INTEGER','UNSIGNED INTEGER')
           AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[1].CreatedAt')) IN ('INTEGER','UNSIGNED INTEGER')
           AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[1].ExpiresAt')) IN ('INTEGER','UNSIGNED INTEGER')
           AND (:count=2 OR (
               JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[2].CreatedAt')) IN ('INTEGER','UNSIGNED INTEGER')
               AND JSON_TYPE(JSON_EXTRACT(payload,'$.Mails[2].ExpiresAt')) IN ('INTEGER','UNSIGNED INTEGER')))
    "#, params!{"count"=>tier.count()}).map_err(|_| StoreError::Unavailable)?;
    let Some((c0, e0, c1, e1, c2, e2)) = stamps else {
        return Err(StoreError::RevisionConflict);
    };
    let parse = |value: &str| value.parse::<i64>().map_err(|_| invalid());
    let mut times = vec![(parse(&c0)?, parse(&e0)?), (parse(&c1)?, parse(&e1)?)];
    match (tier.count(), c2, e2) {
        (2, None, None) => {}
        (3, Some(created), Some(expires)) => times.push((parse(&created)?, parse(&expires)?)),
        _ => return Err(StoreError::RevisionConflict),
    }
    let Some(expected) = tier.expected_archive(row, registered, &times, now)? else {
        return Err(StoreError::RevisionConflict);
    };

    let json = crate::source_state_json::state(&expected)?;
    let (revision, hash): (i64, String) = tx
        .exec_first(
            r#"
        SELECT revision,LOWER(SHA2(CAST(payload AS BINARY),256)) FROM cn100_documents
          WHERE document_key='auction-mailbox' AND BINARY document_key=BINARY 'auction-mailbox'
            AND revision>0 AND OCTET_LENGTH(payload)<=33554432
            AND JSON_TYPE(payload)='OBJECT' AND CAST(payload AS JSON)=CAST(:expected AS JSON)
    "#,
            params! {"expected"=>json},
        )
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::RevisionConflict)?;
    if revision <= 0 || !digest(&hash) {
        return Err(StoreError::RevisionConflict);
    }
    Ok((
        JourneyDocument {
            revision,
            document: Some(expected),
        },
        Some(hash),
    ))
}
