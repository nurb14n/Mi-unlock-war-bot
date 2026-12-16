//! Perhitungan waktu kirim dan aturan offset adaptif.
//!
//! `offset_ms` bersifat relatif terhadap 00:00 GMT+8: negatif berarti kirim
//! lebih awal dari perkiraan tiba tepat waktu, positif berarti lebih telat.

/// Batas dan langkah penyesuaian offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffsetPolicy {
    pub min_ms: i64,
    pub max_ms: i64,
    pub step_ms: i64,
}

impl Default for OffsetPolicy {
    fn default() -> Self {
        Self {
            min_ms: -400,
            max_ms: 100,
            step_ms: 25,
        }
    }
}

impl OffsetPolicy {
    #[must_use]
    pub fn clamp(&self, value: i64) -> i64 {
        value.clamp(self.min_ms, self.max_ms)
    }
}

/// Hasil satu percobaan war yang relevan untuk penyesuaian offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffsetOutcome {
    /// Pengajuan berhasil; offset dipertahankan.
    Success,
    /// Kuota habis; arah penyesuaian bergantung pada perkiraan waktu tiba.
    QuotaReached { arrived_before_midnight: bool },
    /// Kegagalan sementara (kode 4-6); offset tidak diubah.
    Transient,
    /// Akun kena batas; offset tidak diubah.
    AccountError,
    /// Hasil tidak diketahui; offset tidak diubah sampai rekonsiliasi.
    Unknown,
}

/// Hitung offset berikutnya dari hasil percobaan terakhir.
#[must_use]
pub fn next_offset(current_ms: i64, outcome: OffsetOutcome, policy: OffsetPolicy) -> i64 {
    match outcome {
        OffsetOutcome::QuotaReached {
            arrived_before_midnight: true,
        } => policy.clamp(current_ms + policy.step_ms),
        OffsetOutcome::QuotaReached {
            arrived_before_midnight: false,
        } => policy.clamp(current_ms - policy.step_ms),
        OffsetOutcome::Success
        | OffsetOutcome::Transient
        | OffsetOutcome::AccountError
        | OffsetOutcome::Unknown => policy.clamp(current_ms),
    }
}

/// Waktu kirim yang diinginkan dalam epoch milidetik.
#[must_use]
pub fn target_send_ms(midnight_ms: i64, one_way_ms: i64, offset_ms: i64) -> i64 {
    midnight_ms - one_way_ms + offset_ms
}

/// Perkiraan waktu request tiba di server.
#[must_use]
pub fn estimated_arrival_ms(send_ms: i64, one_way_ms: i64) -> i64 {
    send_ms + one_way_ms
}

/// Apakah request diperkirakan tiba sebelum tengah malam GMT+8.
#[must_use]
pub fn arrived_before_midnight(send_ms: i64, one_way_ms: i64, midnight_ms: i64) -> bool {
    estimated_arrival_ms(send_ms, one_way_ms) < midnight_ms
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIDNIGHT: i64 = 1_000_000;

    #[test]
    fn default_policy_matches_agreed_values() {
        let policy = OffsetPolicy::default();
        assert_eq!(
            (policy.min_ms, policy.max_ms, policy.step_ms),
            (-400, 100, 25)
        );
    }

    #[test]
    fn target_accounts_for_one_way_and_offset() {
        assert_eq!(target_send_ms(MIDNIGHT, 80, -50), MIDNIGHT - 130);
        assert_eq!(target_send_ms(MIDNIGHT, 80, 0), MIDNIGHT - 80);
    }

    #[test]
    fn arrival_estimation() {
        assert_eq!(estimated_arrival_ms(MIDNIGHT - 80, 80), MIDNIGHT);
        assert!(arrived_before_midnight(MIDNIGHT - 100, 80, MIDNIGHT));
        assert!(!arrived_before_midnight(MIDNIGHT - 50, 80, MIDNIGHT));
    }

    #[test]
    fn quota_before_midnight_sends_later() {
        let policy = OffsetPolicy::default();
        let next = next_offset(
            -100,
            OffsetOutcome::QuotaReached {
                arrived_before_midnight: true,
            },
            policy,
        );
        assert_eq!(next, -75);
    }

    #[test]
    fn quota_after_midnight_sends_earlier() {
        let policy = OffsetPolicy::default();
        let next = next_offset(
            -100,
            OffsetOutcome::QuotaReached {
                arrived_before_midnight: false,
            },
            policy,
        );
        assert_eq!(next, -125);
    }

    #[test]
    fn offsets_are_clamped() {
        let policy = OffsetPolicy::default();
        assert_eq!(
            next_offset(
                100,
                OffsetOutcome::QuotaReached {
                    arrived_before_midnight: true
                },
                policy
            ),
            100
        );
        assert_eq!(
            next_offset(
                -400,
                OffsetOutcome::QuotaReached {
                    arrived_before_midnight: false
                },
                policy
            ),
            -400
        );
    }

    #[test]
    fn non_quota_outcomes_keep_offset() {
        let policy = OffsetPolicy::default();
        for outcome in [
            OffsetOutcome::Success,
            OffsetOutcome::Transient,
            OffsetOutcome::AccountError,
            OffsetOutcome::Unknown,
        ] {
            assert_eq!(next_offset(-50, outcome, policy), -50);
        }
    }
}
