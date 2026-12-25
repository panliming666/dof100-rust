//! Closed original fresh auction-mailbox document only, not C# import or generic JSON storage.
use std::num::NonZeroU64;

const GENESIS: &[u8] = br#"{"NextId":1,"Listings":[],"Bids":[],"History":[],"Mails":[],"GmDeliveries":{},"StoryCardDeliveries":[],"DevilHelperDeliveries":{},"Level100Deliveries":[],"BladeSongDeliveries":{},"AssaultGiftDays":{},"Festivals":{},"BotGoldPool":5000000000,"BotDailySpent":0,"BotDailyDate":"","BotListedCount":0,"BotBoughtCount":0}"#;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum NativeSharedDocumentError {
    UnsupportedCanonicalDocument,
}

/// Descriptive document revision, not a repository-issued proof. FreshAbsent is only legitimate
/// when the repository actually owns a new closed no-legacy realm and has never saved the document.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum NativeSharedDocumentRevision {
    FreshAbsent,
    Present(NonZeroU64),
}

/// Source-proven fresh field values in our deliberately narrow canonical Rust schema.
/// Pending and LoginGiftLedger are omitted exactly as the source's default-ignore conditions.
/// This does not claim byte parity with a .NET serializer, or accept arbitrary JSON or imports.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct NativeFreshSharedDocument(());

impl NativeFreshSharedDocument {
    pub const fn genesis() -> Self {
        Self(())
    }

    pub const fn canonical_bytes(&self) -> &'static [u8] {
        GENESIS
    }

    pub fn validate_canonical(bytes: &[u8]) -> Result<Self, NativeSharedDocumentError> {
        if bytes == GENESIS {
            Ok(Self::genesis())
        } else {
            Err(NativeSharedDocumentError::UnsupportedCanonicalDocument)
        }
    }
}
