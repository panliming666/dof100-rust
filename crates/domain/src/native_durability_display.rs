//! Original read-only durability display conversion.
//! C# Packets.cs 95d9ca89 ApplyDurability153; RepairCatalog.cs c2801673.
//! No repair, cost, item use, equipment change or message.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedCurrentDurability {
    /// Complete observation confirms no explicit current durability record.
    KnownAbsent,
    Recorded(i32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedDurabilityDisplay {
    pub item_template: Option<i64>,
    /// Original already-observed template field, not a generated default.
    pub template_display: Option<u16>,
    /// Explicitly observed original maximum; known zero is distinct from
    /// unknown item metadata.
    pub maximum: Option<i32>,
    /// Complete observation at this item row; None is unknown.
    pub current: Option<ObservedCurrentDurability>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DurabilityDisplaySource {
    TemplateUnchanged,
    ObservedMaximum,
    ClampedRecord,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DurabilityDisplay {
    pub item_template: i32,
    pub template_display: u16,
    pub observed_maximum: u16,
    pub display_value: u16,
    pub source: DurabilityDisplaySource,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DurabilityDisplayError {
    UnknownTemplate,
    InvalidTemplate,
    UnknownTemplateDisplay,
    UnknownMaximum,
    InvalidMaximum,
    UnknownCurrent,
}

/// Convert known source display fields without changing the original.
/// Maximum zero is the source's no-write case. For a positive maximum,
/// a known absent current record displays maximum, and an explicitly
/// observed record is clamped to the inclusive interval 0..maximum.
/// Unknown or out-of-width source values cannot become a plausible display.
pub fn observe_durability_display(
    observed: ObservedDurabilityDisplay,
) -> Result<DurabilityDisplay, DurabilityDisplayError> {
    use DurabilityDisplayError as E;
    let item_template = observed.item_template.ok_or(E::UnknownTemplate)?;
    let item_template = i32::try_from(item_template).map_err(|_| E::InvalidTemplate)?;
    if item_template <= 0 {
        return Err(E::InvalidTemplate);
    }
    let template_display = observed.template_display.ok_or(E::UnknownTemplateDisplay)?;
    let maximum = observed.maximum.ok_or(E::UnknownMaximum)?;
    let observed_maximum = u16::try_from(maximum).map_err(|_| E::InvalidMaximum)?;
    let current = observed.current.ok_or(E::UnknownCurrent)?;
    let (display_value, source) = if observed_maximum == 0 {
        (template_display, DurabilityDisplaySource::TemplateUnchanged)
    } else {
        match current {
            ObservedCurrentDurability::KnownAbsent => {
                (observed_maximum, DurabilityDisplaySource::ObservedMaximum)
            }
            ObservedCurrentDurability::Recorded(value) => (
                value.clamp(0, maximum) as u16,
                DurabilityDisplaySource::ClampedRecord,
            ),
        }
    };
    Ok(DurabilityDisplay {
        item_template,
        template_display,
        observed_maximum,
        display_value,
        source,
    })
}
