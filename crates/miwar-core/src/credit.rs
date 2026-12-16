//! State machine war dan aksi credit yang menyertainya.
//!
//! Satu hold credit dibuat saat war masuk `Reserved`. Hold itu lalu menjadi
//! `Consume` bila sukses atau `Refund` bila gagal. Status `Unknown` harus
//! direkonsiliasi ke `Success`/`Failed` sebelum credit diputuskan.

/// Status satu percobaan war untuk satu akun pada satu tanggal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarStatus {
    Scheduled,
    Reserved,
    Sent,
    Success,
    Failed,
    Unknown,
}

impl WarStatus {
    #[must_use]
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Success | Self::Failed)
    }

    /// Representasi untuk disimpan di database/log.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Scheduled => "scheduled",
            Self::Reserved => "reserved",
            Self::Sent => "sent",
            Self::Success => "success",
            Self::Failed => "failed",
            Self::Unknown => "unknown",
        }
    }

    /// Kebalikan dari [`Self::as_str`].
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "scheduled" => Self::Scheduled,
            "reserved" => Self::Reserved,
            "sent" => Self::Sent,
            "success" => Self::Success,
            "failed" => Self::Failed,
            "unknown" => Self::Unknown,
            _ => return None,
        })
    }
}

/// Aksi terhadap credit yang ditahan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreditAction {
    /// Tahan satu credit.
    Hold,
    /// Credit hangus karena war sukses.
    Consume,
    /// Credit dikembalikan karena war gagal.
    Refund,
}

/// Apakah transisi status diizinkan.
#[must_use]
pub fn can_transition(from: WarStatus, to: WarStatus) -> bool {
    use WarStatus::{Failed, Reserved, Scheduled, Sent, Success, Unknown};
    matches!(
        (from, to),
        (Scheduled, Reserved)
            | (Reserved, Sent)
            | (Reserved, Failed)
            | (Sent, Success)
            | (Sent, Failed)
            | (Sent, Unknown)
            | (Unknown, Success)
            | (Unknown, Failed)
    )
}

/// Aksi credit untuk transisi yang valid.
///
/// `None` berarti tidak ada aksi credit baru (hold sudah ada atau belum perlu).
#[must_use]
pub fn credit_action(from: WarStatus, to: WarStatus) -> Option<CreditAction> {
    if !can_transition(from, to) {
        return None;
    }
    match to {
        WarStatus::Reserved => Some(CreditAction::Hold),
        WarStatus::Success => Some(CreditAction::Consume),
        WarStatus::Failed => Some(CreditAction::Refund),
        WarStatus::Scheduled | WarStatus::Sent | WarStatus::Unknown => None,
    }
}

/// Aksi credit saat status akhir sudah diketahui (mis. setelah rekonsiliasi).
#[must_use]
pub fn settlement_action(status: WarStatus) -> Option<CreditAction> {
    match status {
        WarStatus::Success => Some(CreditAction::Consume),
        WarStatus::Failed => Some(CreditAction::Refund),
        WarStatus::Scheduled | WarStatus::Reserved | WarStatus::Sent | WarStatus::Unknown => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use WarStatus::{Failed, Reserved, Scheduled, Sent, Success, Unknown};

    #[test]
    fn happy_path_consumes_credit() {
        assert_eq!(credit_action(Scheduled, Reserved), Some(CreditAction::Hold));
        assert_eq!(credit_action(Reserved, Sent), None);
        assert_eq!(credit_action(Sent, Success), Some(CreditAction::Consume));
    }

    #[test]
    fn failure_refunds_credit_including_before_send() {
        assert_eq!(credit_action(Sent, Failed), Some(CreditAction::Refund));
        assert_eq!(credit_action(Reserved, Failed), Some(CreditAction::Refund));
        assert_eq!(credit_action(Unknown, Failed), Some(CreditAction::Refund));
    }

    #[test]
    fn unknown_is_reconciled_before_settlement() {
        assert_eq!(credit_action(Sent, Unknown), None);
        assert_eq!(settlement_action(Unknown), None);
        assert_eq!(credit_action(Unknown, Success), Some(CreditAction::Consume));
        assert_eq!(settlement_action(Success), Some(CreditAction::Consume));
        assert_eq!(settlement_action(Failed), Some(CreditAction::Refund));
    }

    #[test]
    fn success_cannot_be_refunded() {
        assert!(!can_transition(Success, Failed));
        assert!(!can_transition(Success, Unknown));
        assert_eq!(credit_action(Success, Failed), None);
        assert!(Success.is_terminal());
        assert!(Failed.is_terminal());
    }

    #[test]
    fn invalid_transitions_are_rejected() {
        assert!(!can_transition(Scheduled, Sent));
        assert!(!can_transition(Reserved, Success));
        assert!(!can_transition(Failed, Reserved));
    }

    #[test]
    fn string_roundtrip() {
        for status in [Scheduled, Reserved, Sent, Success, Failed, Unknown] {
            assert_eq!(WarStatus::parse(status.as_str()), Some(status));
        }
        assert_eq!(WarStatus::parse("bogus"), None);
    }
}
