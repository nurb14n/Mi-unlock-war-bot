//! Aritmetika waktu GMT+8 tanpa library waktu.
//!
//! GMT+8 tidak memakai DST, jadi semua perhitungan cukup integer epoch
//! milidetik.

pub const GMT8_OFFSET_MS: i64 = 8 * 60 * 60 * 1000;
pub const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// Tengah malam GMT+8 berikutnya setelah `now_ms` (selalu di masa depan).
#[must_use]
pub fn next_midnight_gmt8(now_ms: i64) -> i64 {
    let local = now_ms.saturating_add(GMT8_OFFSET_MS);
    let next_day = local.div_euclid(DAY_MS).saturating_add(1);
    next_day
        .saturating_mul(DAY_MS)
        .saturating_sub(GMT8_OFFSET_MS)
}

/// Tanggal kalender GMT+8 sebagai `(tahun, bulan, hari)`.
#[must_use]
pub fn date_gmt8(epoch_ms: i64) -> (i32, u32, u32) {
    let days = epoch_ms.saturating_add(GMT8_OFFSET_MS).div_euclid(DAY_MS);
    civil_from_days(days)
}

/// Tanggal GMT+8 dalam format `YYYY-MM-DD`.
#[must_use]
pub fn war_date_gmt8(epoch_ms: i64) -> String {
    let (year, month, day) = date_gmt8(epoch_ms);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Format waktu GMT+8 yang mudah dibaca, mis. `2026-12-16 23:59:59.850 GMT+8`.
#[must_use]
pub fn format_gmt8(epoch_ms: i64) -> String {
    let (year, month, day) = date_gmt8(epoch_ms);
    let day_ms = epoch_ms.saturating_add(GMT8_OFFSET_MS).rem_euclid(DAY_MS);
    let hour = day_ms / 3_600_000;
    let minute = day_ms % 3_600_000 / 60_000;
    let second = day_ms % 60_000 / 1000;
    let millis = day_ms % 1000;
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}.{millis:03} GMT+8")
}

/// Algoritma `civil_from_days` Howard Hinnant (hari sejak 1970-01-01).
fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    (
        i32::try_from(year).unwrap_or(i32::MAX),
        u32::try_from(month).unwrap_or(1),
        u32::try_from(day).unwrap_or(1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEC17: i64 = 1_797_436_800_000;
    const DEC18: i64 = 1_797_523_200_000;

    #[test]
    fn next_midnight_is_strictly_in_the_future() {
        assert_eq!(next_midnight_gmt8(1_797_393_600_000), DEC17); // 12:00
        assert_eq!(next_midnight_gmt8(1_797_436_799_999), DEC17); // 23:59:59.999
        assert_eq!(next_midnight_gmt8(DEC17), DEC18); // tepat tengah malam
        assert_eq!(next_midnight_gmt8(1_797_350_400_001), DEC17); // 00:00:00.001
    }

    #[test]
    fn dates_use_gmt8() {
        assert_eq!(war_date_gmt8(DEC17), "2026-12-17");
        assert_eq!(date_gmt8(0), (1970, 1, 1));
        assert_eq!(war_date_gmt8(DEC17 - 1), "2026-12-16");
    }

    #[test]
    fn formats_time_of_day() {
        assert_eq!(
            format_gmt8(DEC17 + 23 * 3_600_000 + 59 * 60_000 + 59_850),
            "2026-12-17 23:59:59.850 GMT+8"
        );
        assert_eq!(format_gmt8(DEC17), "2026-12-17 00:00:00.000 GMT+8");
    }
}
