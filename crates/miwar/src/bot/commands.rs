//! Perintah bot Telegram.

// Macro BotCommands menghasilkan `vec!` yang pada toolchain ini memicu
// unreachable_code dari ekspansi std internal.
#![allow(unreachable_code)]

use teloxide::utils::command::BotCommands;

#[derive(BotCommands, Clone, Debug)]
#[command(rename_rule = "lowercase", description = "Perintah yang tersedia:")]
pub enum Command {
    /// Mulai bot dan tampilkan ringkasan.
    #[command(aliases = ["menu"])]
    Start,
    /// Daftar akun Xiaomi Anda.
    Accounts,
    /// Jadwalkan war untuk akun: /war <label>
    War(String),
    /// Tambah akun: /add <label>
    Add(String),
    /// Hapus akun: /remove <label>
    Remove(String),
    /// Saldo credit Anda.
    Credits,
    /// Beli credit: /buy atau /buy <id_paket>
    Buy(String),
    /// Riwayat pembayaran Anda.
    MyOrders,
    /// Daftar semua paket (admin).
    Packages,
    /// Tambah paket (admin): /packageadd <nama> <credit> <harga>
    #[command(parse_with = "split")]
    PackageAdd {
        name: String,
        credits: i64,
        price_idr: i64,
    },
    /// Nonaktifkan paket (admin): /packagedisable <id>
    PackageDisable(i64),
    /// Buat kode pairing untuk mengirim sesi dari APK: /pair <label>
    Pair(String),
    /// Set proxy akun (admin): /proxy <id_akun> <url>
    #[command(parse_with = "split")]
    Proxy { id: i64, url: String },
    /// Hapus proxy akun (admin): /proxyclear <id_akun>
    ProxyClear(i64),
    /// Beri credit (admin): /grant <tg_id> <jumlah>
    #[command(parse_with = "split")]
    Grant { tg_id: i64, credits: i64 },
    /// Info klien aplikasi (admin): /clientinfo <kode_klien>
    ClientInfo(String),
    /// Beri credit ke klien aplikasi (admin): /grantclient <kode_klien> <jumlah>
    #[command(parse_with = "split")]
    GrantClient { code: String, credits: i64 },
    /// Jadwalkan war akun klien (admin): /warclient <kode_klien> <label>
    #[command(parse_with = "split")]
    WarClient { code: String, label: String },
    /// Tampilkan bantuan.
    Help,
}
