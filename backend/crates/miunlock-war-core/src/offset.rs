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
            min_ms: -5_000,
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
    /// Kuota habis. `response_after_midnight` menandakan respons Xiaomi datang
    /// setelah 00:00 GMT+8, dan `response_delay_ms` adalah jeda kirim ke respons.
    QuotaReached {
        response_after_midnight: bool,
        response_delay_ms: i64,
    },
    /// Kegagalan sementara (kode 4-6); offset tidak diubah.
    Transient,
    /// Akun kena batas; offset tidak diubah.
    AccountError,
    /// Hasil tidak diketahui; offset tidak diubah sampai rekonsiliasi.
    Unknown,
}

/// Hitung offset berikutnya dari hasil percobaan terakhir.
///
/// Jika respons datang setelah tengah malam, pengiriman digeser lebih awal
/// sebesar jeda respons agar pemrosesan jatuh tepat 00:00:00. Jika respons
/// datang sebelum tengah malam, pengajuan dianggap masuk kuota hari lama
/// sehingga pengiriman digeser lebih telat satu langkah.
#[must_use]
pub fn next_offset(current_ms: i64, outcome: OffsetOutcome, policy: OffsetPolicy) -> i64 {
    match outcome {
        OffsetOutcome::QuotaReached {
            response_after_midnight: true,
            response_delay_ms,
        } => policy.clamp(current_ms - response_delay_ms.max(policy.step_ms)),
        OffsetOutcome::QuotaReached {
            response_after_midnight: false,
            ..
        } => policy.clamp(current_ms + policy.step_ms),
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
            (-5_000, 100, 25)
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
    fn quota_response_before_midnight_sends_later() {
        let policy = OffsetPolicy::default();
        let next = next_offset(
            -100,
            OffsetOutcome::QuotaReached {
                response_after_midnight: false,
                response_delay_ms: 3_000,
            },
            policy,
        );
        assert_eq!(next, -75);
    }

    #[test]
    fn quota_response_after_midnight_shifts_by_response_delay() {
        let policy = OffsetPolicy::default();
        // Respons 3 detik setelah tengah malam -> kirim 3 detik lebih awal.
        let next = next_offset(
            -25,
            OffsetOutcome::QuotaReached {
                response_after_midnight: true,
                response_delay_ms: 3_035,
            },
            policy,
        );
        assert_eq!(next, -3_060);
    }

    #[test]
    fn tiny_response_delay_still_uses_one_step() {
        let policy = OffsetPolicy::default();
        let next = next_offset(
            -100,
            OffsetOutcome::QuotaReached {
                response_after_midnight: true,
                response_delay_ms: 0,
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
                    response_after_midnight: false,
                    response_delay_ms: 3_000
                },
                policy
            ),
            100
        );
        assert_eq!(
            next_offset(
                -4_900,
                OffsetOutcome::QuotaReached {
                    response_after_midnight: true,
                    response_delay_ms: 3_000
                },
                policy
            ),
            -5_000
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
