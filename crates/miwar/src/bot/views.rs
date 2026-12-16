//! Tampilan pesan bot: teks HTML + inline keyboard.
//!
//! Gaya mengikuti bot Mockara: `parse_mode=HTML`, escape `& < >`, dan tombol
//! callback pendek.

use teloxide::types::{CopyTextButton, InlineKeyboardButton, InlineKeyboardMarkup};

use crate::store::accounts::Account;
use crate::store::payments::{CreditPackage, Payment};

#[derive(Debug, Clone)]
pub struct View {
    pub text: String,
    pub markup: InlineKeyboardMarkup,
}

impl View {
    fn new(text: impl Into<String>, rows: Vec<Vec<InlineKeyboardButton>>) -> Self {
        Self {
            text: text.into(),
            markup: InlineKeyboardMarkup::new(rows),
        }
    }
}

fn button(text: impl Into<String>, data: impl Into<String>) -> InlineKeyboardButton {
    InlineKeyboardButton::callback(text, data)
}

fn back_to_main() -> Vec<InlineKeyboardButton> {
    vec![button("⬅️ Menu", "menu:main")]
}

/// Escape `&`, `<`, `>` untuk parse_mode HTML Telegram.
#[must_use]
pub fn escape_html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Format ribuan rupiah: `30000` -> `Rp30.000`.
#[must_use]
pub fn format_rupiah(value: i64) -> String {
    let negative = value < 0;
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    if negative {
        format!("Rp-{out}")
    } else {
        format!("Rp{out}")
    }
}

pub fn main_menu(accounts: i64, credits: i64, admin: bool) -> View {
    let mut rows = vec![
        vec![
            button("👤 Akun", "menu:accounts"),
            button("💳 Credit", "menu:credits"),
        ],
        vec![
            button("🛒 Beli Credit", "menu:buy"),
            button("❓ Bantuan", "menu:help"),
        ],
    ];
    if admin {
        rows.push(vec![button("📦 Paket", "admin:packages")]);
    }
    View::new(
        format!("<b>Mi Unlock War</b>\nAkun Xiaomi: {accounts} · Credit: {credits}\n\nPilih menu:"),
        rows,
    )
}

pub fn accounts(accounts: &[Account]) -> View {
    let mut text = String::from("<b>Akun Xiaomi</b>");
    let mut rows = Vec::new();

    if accounts.is_empty() {
        text.push_str("\n\nBelum ada akun.");
    } else {
        text.push_str("\n\nPilih akun untuk pairing atau hapus:");
        for account in accounts {
            text.push_str(&format!(
                "\n\n#{} <b>{}</b> · offset {} ms",
                account.id,
                escape_html(&account.label),
                account.send_offset_ms
            ));
            if account.xiaomi_user_id.is_some() {
                text.push_str(" · tertaut");
            }
            if !account.proxy_url.is_empty() {
                text.push_str(" · proxy");
            }
            rows.push(vec![
                button(
                    format!("🔑 {}", account.label),
                    format!("pair:{}", account.id),
                ),
                button("🗑", format!("rm:{}", account.id)),
            ]);
        }
    }

    rows.push(vec![
        button("➕ Tambah", "menu:add"),
        button("⬅️ Menu", "menu:main"),
    ]);
    View::new(text, rows)
}

pub fn add_help() -> View {
    View::new(
        "<b>Tambah akun</b>\n\nKirim:\n<code>/add &lt;label&gt;</code>\n\nContoh: <code>/add utama</code>",
        vec![vec![button("⬅️ Akun", "menu:accounts")]],
    )
}

pub fn pairing(label: Option<&str>, code: &str) -> View {
    let title = match label {
        Some(label) => format!("Pairing untuk '{}'", escape_html(label)),
        None => "Pairing akun".to_string(),
    };
    View::new(
        format!(
            "<b>{title}</b>\n\nKode (berlaku 10 menit):\n<code>{}</code>\n\n\
             Buka APK MiWar Login, masukkan kode, login akun Mi, lalu kirim sesinya ke bot.",
            escape_html(code)
        ),
        vec![
            vec![InlineKeyboardButton::copy_text_button(
                "📋 Salin kode",
                CopyTextButton {
                    text: code.to_string(),
                },
            )],
            vec![button("⬅️ Akun", "menu:accounts")],
        ],
    )
}

pub fn import_success(label: &str, service_token: bool) -> View {
    let token_line = if service_token {
        "Service token disimpan."
    } else {
        "Service token tidak ada; login ulang lewat APK saat diperlukan."
    };
    View::new(
        format!(
            "<b>Sesi akun '{}' berhasil disimpan.</b>\n{token_line}\n\n\
             Langkah berikutnya:\n\
             1. Pastikan credit cukup (/credits)\n\
             2. Jadwalkan war: <code>/war {}</code>",
            escape_html(label),
            escape_html(label)
        ),
        vec![
            vec![
                button("👤 Akun", "menu:accounts"),
                button("💳 Credit", "menu:credits"),
            ],
            vec![button("🏠 Menu", "menu:main")],
        ],
    )
}

pub fn confirm_remove(account: &Account) -> View {
    View::new(
        format!(
            "<b>Hapus akun '{}'?</b>\nSesi dan riwayat war akun ini ikut dihapus.",
            escape_html(&account.label)
        ),
        vec![vec![
            button("✅ Ya, hapus", format!("rmyes:{}", account.id)),
            button("❌ Batal", "menu:accounts"),
        ]],
    )
}

pub fn credits(balance: i64) -> View {
    View::new(
        format!(
            "<b>Credit</b>\n\nSaldo: <b>{balance}</b> credit\n1 credit = 1 percobaan war per akun."
        ),
        vec![vec![button("🛒 Beli Credit", "menu:buy")], back_to_main()],
    )
}

pub fn buy(packages: &[CreditPackage]) -> View {
    let mut text = String::from("<b>Beli Credit</b>\n\nPilih paket:");
    let mut rows = Vec::new();

    if packages.is_empty() {
        text.push_str("\nBelum ada paket aktif.");
    }
    for package in packages {
        rows.push(vec![button(
            format!(
                "{} credit · {}",
                package.credits,
                format_rupiah(package.price_idr)
            ),
            format!("buy:{}", package.id),
        )]);
    }
    rows.push(back_to_main());
    View::new(text, rows)
}

pub fn help(admin: bool) -> View {
    let mut text = String::from(
        "<b>Bantuan</b>\n\n\
         /start - menu utama\n\
         /add &lt;label&gt; - tambah akun\n\
         /accounts - daftar akun\n\
         /pair &lt;label&gt; - kode kirim sesi dari APK\n\
         /war &lt;label&gt; - jadwalkan war 00:00 GMT+8\n\
         /credits - saldo credit\n\
         /buy &lt;id&gt; - beli credit\n\
         /myorders - riwayat pembayaran\n",
    );
    if admin {
        text.push_str(
            "\n<b>Admin</b>\n\
             /packages - semua paket\n\
             /packageadd &lt;nama&gt; &lt;credit&gt; &lt;harga&gt;\n\
             /packagedisable &lt;id&gt;\n\
             /grant &lt;tg_id&gt; &lt;jumlah&gt;\n\
             /proxy &lt;id_akun&gt; &lt;url&gt;\n\
             /proxyclear &lt;id_akun&gt;\n",
        );
    }
    View::new(text, vec![back_to_main()])
}

pub fn packages(packages: &[CreditPackage]) -> View {
    let mut text = String::from("<b>Paket Credit</b>");
    if packages.is_empty() {
        text.push_str("\n\nBelum ada paket.");
    }
    for package in packages {
        text.push_str(&format!(
            "\n\n#{} <b>{}</b>\n{} credit · {} · {}",
            package.id,
            escape_html(&package.name),
            package.credits,
            format_rupiah(package.price_idr),
            if package.active { "aktif" } else { "nonaktif" }
        ));
    }
    View::new(text, vec![back_to_main()])
}

pub fn notice(text: impl Into<String>) -> View {
    View::new(text, vec![back_to_main()])
}

/// Tombol yang menempel pada foto QRIS.
#[must_use]
pub fn qr_markup() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![vec![
        button("💳 Credit", "menu:credits"),
        button("🏠 Menu", "menu:main"),
    ]])
}

/// Kartu hasil war yang dikirim scheduler.
pub fn war_result(label: &str, success: bool, message: &str, details: &[String]) -> View {
    let icon = if success { "✅" } else { "❌" };
    let mut text = format!(
        "{icon} <b>War akun '{}'</b>\n{}",
        escape_html(label),
        escape_html(message)
    );
    for line in details {
        text.push_str("\n<i>");
        text.push_str(&escape_html(line));
        text.push_str("</i>");
    }
    View::new(
        text,
        vec![vec![
            button("👤 Akun", "menu:accounts"),
            button("🏠 Menu", "menu:main"),
        ]],
    )
}

#[must_use]
pub fn payment_status_label(status: &str) -> &'static str {
    match status {
        "pending" => "⏳ menunggu",
        "paid" => "✅ lunas",
        "expired" => "⌛ kedaluwarsa",
        "failed" => "❌ gagal",
        "refunded" => "↩️ refund",
        _ => "•",
    }
}

pub fn orders(payments: &[Payment]) -> View {
    let mut text = String::from("<b>Riwayat Pembayaran</b>");
    if payments.is_empty() {
        text.push_str("\n\nBelum ada pembayaran.");
    }
    for payment in payments {
        text.push_str(&format!(
            "\n\n#{} <b>{} credit</b> · {}\n{} · <code>{}</code>",
            payment.id,
            payment.credits,
            format_rupiah(payment.amount_idr),
            payment_status_label(&payment.status),
            escape_html(&payment.provider_order_id)
        ));
    }
    View::new(
        text,
        vec![vec![button("🛒 Beli Credit", "menu:buy")], back_to_main()],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_html() {
        assert_eq!(escape_html("a<&>b"), "a&lt;&amp;&gt;b");
        assert_eq!(escape_html("coba"), "coba");
    }

    #[test]
    fn formats_rupiah() {
        assert_eq!(format_rupiah(0), "Rp0");
        assert_eq!(format_rupiah(1_000), "Rp1.000");
        assert_eq!(format_rupiah(1_234_567), "Rp1.234.567");
        assert_eq!(format_rupiah(-5_000), "Rp-5.000");
    }

    #[test]
    fn orders_view_labels_status_and_amount() {
        let payment = crate::store::payments::Payment {
            id: 1,
            tg_user_id: 1,
            package_id: 1,
            credits: 10,
            amount_idr: 10_000,
            provider_order_id: "MIW-1".to_string(),
            transaction_id: None,
            qr_url: None,
            status: "paid".to_string(),
            expires_at_ms: 0,
            paid_at_ms: None,
        };
        let view = orders(&[payment]);
        assert!(view.text.contains("✅ lunas"));
        assert!(view.text.contains("Rp10.000"));
        assert!(view.text.contains("MIW-1"));
    }

    #[test]
    fn main_menu_has_expected_buttons() {
        let view = main_menu(2, 5, true);
        let data: Vec<&str> = view
            .markup
            .inline_keyboard
            .iter()
            .flatten()
            .filter_map(|button| match &button.kind {
                teloxide::types::InlineKeyboardButtonKind::CallbackData(data) => {
                    Some(data.as_str())
                }
                _ => None,
            })
            .collect();
        assert!(data.contains(&"menu:accounts"));
        assert!(data.contains(&"menu:buy"));
        assert!(data.contains(&"admin:packages"));
        assert!(view.text.contains("Credit: 5"));
    }
}
