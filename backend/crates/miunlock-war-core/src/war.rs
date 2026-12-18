//! Klasifikasi hasil pengajuan war.

use crate::offset::OffsetOutcome;

/// Hasil pengajuan yang sudah dinormalisasi dari kode `micommunity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyResult {
    Success,
    AccountError,
    QuotaReached,
    RetrySoon,
    ApiError,
    Unknown,
}

/// Petakan kode hasil `apply()` Mi Community.
///
/// `micommunity::parsers::apply` menghasilkan kode 1 sukses, 2 account error,
/// 3 kuota habis, 4-6 kegagalan sementara, dan -1 untuk error API.
#[must_use]
pub fn classify_apply(code: i64) -> ApplyResult {
    match code {
        1 => ApplyResult::Success,
        2 => ApplyResult::AccountError,
        3 => ApplyResult::QuotaReached,
        4..=6 => ApplyResult::RetrySoon,
        -1 => ApplyResult::ApiError,
        _ => ApplyResult::Unknown,
    }
}

/// Ubah hasil pengajuan menjadi hasil offset.
#[must_use]
pub fn offset_outcome(
    result: ApplyResult,
    response_after_midnight: bool,
    response_delay_ms: i64,
) -> OffsetOutcome {
    match result {
        ApplyResult::Success => OffsetOutcome::Success,
        ApplyResult::QuotaReached => OffsetOutcome::QuotaReached {
            response_after_midnight,
            response_delay_ms,
        },
        ApplyResult::RetrySoon => OffsetOutcome::Transient,
        ApplyResult::AccountError => OffsetOutcome::AccountError,
        ApplyResult::ApiError | ApplyResult::Unknown => OffsetOutcome::Unknown,
    }
}

/// Apakah proses harus berhenti setelah hasil ini.
#[must_use]
pub fn should_stop(result: ApplyResult, stop_on_account_error: bool) -> bool {
    matches!(result, ApplyResult::Success)
        || (stop_on_account_error && matches!(result, ApplyResult::AccountError))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_all_known_codes() {
        assert_eq!(classify_apply(1), ApplyResult::Success);
        assert_eq!(classify_apply(2), ApplyResult::AccountError);
        assert_eq!(classify_apply(3), ApplyResult::QuotaReached);
        for code in 4..=6 {
            assert_eq!(classify_apply(code), ApplyResult::RetrySoon);
        }
        assert_eq!(classify_apply(-1), ApplyResult::ApiError);
        assert_eq!(classify_apply(99), ApplyResult::Unknown);
    }

    #[test]
    fn maps_to_offset_outcomes() {
        assert_eq!(
            offset_outcome(ApplyResult::Success, false, 0),
            OffsetOutcome::Success
        );
        assert_eq!(
            offset_outcome(ApplyResult::QuotaReached, true, 3_000),
            OffsetOutcome::QuotaReached {
                response_after_midnight: true,
                response_delay_ms: 3_000
            }
        );
        assert_eq!(
            offset_outcome(ApplyResult::RetrySoon, false, 0),
            OffsetOutcome::Transient
        );
        assert_eq!(
            offset_outcome(ApplyResult::AccountError, false, 0),
            OffsetOutcome::AccountError
        );
        assert_eq!(
            offset_outcome(ApplyResult::Unknown, false, 0),
            OffsetOutcome::Unknown
        );
    }

    #[test]
    fn stops_on_success_or_account_error() {
        assert!(should_stop(ApplyResult::Success, false));
        assert!(should_stop(ApplyResult::AccountError, true));
        assert!(!should_stop(ApplyResult::AccountError, false));
        assert!(!should_stop(ApplyResult::QuotaReached, true));
    }
}
