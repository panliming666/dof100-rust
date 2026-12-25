//! Closed trusted CharacterList -> pending C4 admission only. No final selection or ACK.
use crate::TrustedNativeCreation5Selection;
use dof100_domain::AccountId;
use dof100_storage::memory_native_birth::{
    MemoryNativeBirthRepository, MemoryNativePendingEntryError, MemoryNativeSelectionError,
    NativePinnedMemoryPendingEntryConnection, NativePinnedMemoryPendingEntryReservation,
    NativePinnedMemorySelectionAdmission, NativePinnedMemorySelectionList,
    NativePinnedMemorySharedDocumentObservation,
};
use dof100_wire::{NativeRoster2, NativeRoster2Row, NativeSelection4Request};

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum NativeSelection4Error {
    WrongSelection,
    StaleSelection,
    InvalidRequest,
    InvalidRoster,
    Storage(MemoryNativeSelectionError),
    Lease(MemoryNativePendingEntryError),
}

/// Original complete N2 body and the same repository's sealed list. Host may send the N2
/// body in an offline harness; no network dispatch or final selection performed here.
pub struct IssuedNativeSelection4List<'a> {
    list: NativePinnedMemorySelectionList<'a>,
    roster: NativeRoster2,
}

impl IssuedNativeSelection4List<'_> {
    pub fn roster(&self) -> &NativeRoster2 {
        &self.roster
    }

    pub fn list(&self) -> &NativePinnedMemorySelectionList<'_> {
        &self.list
    }
}

pub struct NativeSelection4Service<'a> {
    repository: &'a MemoryNativeBirthRepository,
}

impl<'a> NativeSelection4Service<'a> {
    pub fn new(repository: &'a MemoryNativeBirthRepository) -> Self {
        Self { repository }
    }

    pub fn issue_ordinary_character_list(
        &self,
        caller: AccountId,
        selected: &TrustedNativeCreation5Selection<'_>,
        trusted_channel_type: u8,
    ) -> Result<IssuedNativeSelection4List<'a>, NativeSelection4Error> {
        use NativeSelection4Error as E;
        if selected.account().owner() != caller || !selected.belongs_to(self.repository) {
            return Err(E::WrongSelection);
        }
        let list = self
            .repository
            .issue_ordinary_selection_list(
                selected.account().realm(),
                selected.account().profile().id(),
                caller,
                trusted_channel_type,
            )
            .map_err(E::Storage)?;
        if list.account() != selected.account() {
            return Err(E::StaleSelection);
        }
        let snapshot = list.snapshot();
        let rows = snapshot
            .rows
            .iter()
            .map(|row| {
                NativeRoster2Row::new(
                    row.identity.name.raw().to_vec(),
                    row.identity.birth_career.job(),
                    row.grow,
                    row.level,
                    row.worn.clone(),
                )
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| E::InvalidRoster)?;
        let roster = NativeRoster2::new(u16::from(snapshot.configured_slots), rows)
            .map_err(|_| E::InvalidRoster)?;
        Ok(IssuedNativeSelection4List { list, roster })
    }

    /// Parse only original index, not opaque trailing data. A successful Rust return means
    /// read-only pending admission; no actual C4 success, selected/online or Town state.
    pub fn observe_pending_admission(
        &self,
        caller: AccountId,
        issued: &IssuedNativeSelection4List<'a>,
        body: &[u8],
    ) -> Result<NativePinnedMemorySelectionAdmission<'a>, NativeSelection4Error> {
        let request = NativeSelection4Request::decode(body)
            .map_err(|_| NativeSelection4Error::InvalidRequest)?;
        self.repository
            .observe_selection_admission(caller, &issued.list, request.roster_index())
            .map_err(NativeSelection4Error::Storage)
    }

    /// The actual same-repository saved pristine document is checked with the full list and
    /// role under one lock. Still pending; no selected/online/Town or C4 ACK.
    pub fn observe_document_confirmed_pending_admission(
        &self,
        caller: AccountId,
        issued: &IssuedNativeSelection4List<'a>,
        body: &[u8],
        document: &NativePinnedMemorySharedDocumentObservation<'a>,
    ) -> Result<NativePinnedMemorySelectionAdmission<'a>, NativeSelection4Error> {
        let request = NativeSelection4Request::decode(body)
            .map_err(|_| NativeSelection4Error::InvalidRequest)?;
        self.repository
            .observe_document_confirmed_selection_admission(
                caller,
                &issued.list,
                request.roster_index(),
                document,
            )
            .map_err(NativeSelection4Error::Storage)
    }

    /// Distinct host-local connection capability bound to the already issued list.
    /// Neither authentication nor a selected role.
    pub fn open_pending_entry_connection(
        &self,
        caller: AccountId,
        issued: &IssuedNativeSelection4List<'a>,
    ) -> Result<NativePinnedMemoryPendingEntryConnection<'a>, NativeSelection4Error> {
        self.repository
            .open_pending_entry_connection(caller, &issued.list)
            .map_err(NativeSelection4Error::Lease)
    }

    /// A role reservation is shared by all services using this exact repository.
    /// No entry notification is produced until the actual remaining gates exist.
    pub fn reserve_pending_entry(
        &self,
        caller: AccountId,
        connection: &mut NativePinnedMemoryPendingEntryConnection<'a>,
        issued: &IssuedNativeSelection4List<'a>,
        admission: &NativePinnedMemorySelectionAdmission<'a>,
        document: &NativePinnedMemorySharedDocumentObservation<'a>,
    ) -> Result<NativePinnedMemoryPendingEntryReservation<'a>, NativeSelection4Error> {
        self.repository
            .reserve_pending_entry(caller, connection, &issued.list, admission, document)
            .map_err(NativeSelection4Error::Lease)
    }

    pub fn return_pending_entry_to_list(
        &self,
        caller: AccountId,
        connection: &mut NativePinnedMemoryPendingEntryConnection<'a>,
        reservation: &NativePinnedMemoryPendingEntryReservation<'a>,
    ) -> Result<(), NativeSelection4Error> {
        self.repository
            .return_pending_entry_to_list(caller, connection, reservation)
            .map_err(NativeSelection4Error::Lease)
    }

    pub fn close_pending_entry_connection(
        &self,
        caller: AccountId,
        connection: &mut NativePinnedMemoryPendingEntryConnection<'a>,
    ) -> Result<(), NativeSelection4Error> {
        self.repository
            .close_pending_entry_connection(caller, connection)
            .map_err(NativeSelection4Error::Lease)
    }
}
