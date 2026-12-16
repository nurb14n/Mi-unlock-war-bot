//! Handler perintah. Logika berat ada di `miwar-core` dan `store`.

use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use migate::{LoginBundle, SessionCipher};
use miwar_core::time::format_gmt8;
use teloxide::prelude::*;
use teloxide::types::{CallbackQuery, InputFile, ParseMode};

use crate::bot::Command;
use crate::bot::views::{self, View};
use crate::payments::midtrans::{ChargeInput, new_order_id};
use crate::state::AppState;
use crate::store::StoreError;

type HandlerResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

const SESSION_PREFIX: &str = "MISESSION:";

fn sender_id(msg: &Message) -> Option<i64> {
    msg.from
        .as_ref()
        .and_then(|from| i64::try_from(from.id.0).ok())
}

fn authorize(state: &AppState, tg_id: i64) -> bool {
    state.config.security.admin_user_ids.contains(&tg_id)
        || state.config.security.allowed_user_ids.contains(&tg_id)
}

fn is_admin(state: &AppState, tg_id: i64) -> bool {
    state.config.security.admin_user_ids.contains(&tg_id)
}

async fn upsert_user(state: &AppState, msg: &Message, tg_id: i64) -> Result<i64, sqlx::Error> {
    let username = msg
        .from
        .as_ref()
        .and_then(|from| from.username.as_deref())
        .unwrap_or("");
    state.db.upsert_user(tg_id, username).await
}

async fn main_menu_view(state: &AppState, user_id: i64, admin: bool) -> Result<View, sqlx::Error> {
    let accounts = state.db.count_accounts(user_id).await?;
    let credits = state.db.balance(user_id).await?;
    Ok(views::main_menu(accounts, credits, admin))
}

async fn send_view(bot: &Bot, chat_id: ChatId, view: View) -> HandlerResult {
    bot.send_message(chat_id, view.text)
        .parse_mode(ParseMode::Html)
        .reply_markup(view.markup)
        .await?;
    Ok(())
}

async fn edit_view(bot: &Bot, query: &CallbackQuery, view: View) -> HandlerResult {
    if let Some(message) = &query.message {
        let _ = bot
            .edit_message_text(message.chat().id, message.id(), view.text)
            .parse_mode(ParseMode::Html)
            .reply_markup(view.markup)
            .await;
    }
    Ok(())
}

pub async fn handle_command(
    bot: Bot,
    msg: Message,
    cmd: Command,
    state: Arc<AppState>,
) -> HandlerResult {
    if !msg.chat.is_private() {
        bot.send_message(msg.chat.id, "Gunakan bot ini di chat pribadi.")
            .await?;
        return Ok(());
    }
    let Some(tg_id) = sender_id(&msg) else {
        bot.send_message(msg.chat.id, "Pengirim tidak dikenali.")
            .await?;
        return Ok(());
    };
    if !authorize(&state, tg_id) {
        bot.send_message(msg.chat.id, "Akses ditolak.").await?;
        return Ok(());
    }

    let user_id = upsert_user(&state, &msg, tg_id).await?;

    match cmd {
        Command::Start => {
            let view = main_menu_view(&state, user_id, is_admin(&state, tg_id)).await?;
            send_view(&bot, msg.chat.id, view).await?;
        }
        Command::Help => {
            send_view(&bot, msg.chat.id, views::help(is_admin(&state, tg_id))).await?;
        }
        Command::Accounts => {
            let accounts = state.db.list_accounts(user_id).await?;
            send_view(&bot, msg.chat.id, views::accounts(&accounts)).await?;
        }
        Command::War(label) => {
            let active = state.db.count_active_war_runs(user_id).await?;
            if active >= i64::from(state.config.limits.max_concurrent_wars) {
                bot.send_message(
                    msg.chat.id,
                    "Batas war aktif tercapai; tunggu war lain selesai.",
                )
                .await?;
            } else if let Some(account) = state.db.account_by_label(user_id, label.trim()).await? {
                match crate::war::scheduler::schedule(
                    bot.clone(),
                    msg.chat.id,
                    Arc::clone(&state),
                    account,
                    user_id,
                )
                .await
                {
                    Ok((_, midnight_ms)) => {
                        bot.send_message(
                            msg.chat.id,
                            format!("War dijadwalkan pada {}.", format_gmt8(midnight_ms)),
                        )
                        .await?;
                    }
                    Err(error) => {
                        bot.send_message(msg.chat.id, format!("Gagal menjadwalkan war: {error}"))
                            .await?;
                    }
                }
            } else {
                bot.send_message(msg.chat.id, "Akun tidak ditemukan.")
                    .await?;
            }
        }
        Command::WarCheck(label) => {
            if let Some(account) = state.db.account_by_label(user_id, label.trim()).await? {
                match crate::war::runner::check(&state, &account).await {
                    Ok(text) => {
                        bot.send_message(msg.chat.id, text).await?;
                    }
                    Err(error) => {
                        bot.send_message(msg.chat.id, format!("Cek gagal: {error:#}"))
                            .await?;
                    }
                }
            } else {
                bot.send_message(msg.chat.id, "Akun tidak ditemukan.")
                    .await?;
            }
        }
        Command::WarNow(label) => {
            if !is_admin(&state, tg_id) {
                bot.send_message(msg.chat.id, "Hanya admin.").await?;
            } else if state.db.count_active_war_runs(user_id).await?
                >= i64::from(state.config.limits.max_concurrent_wars)
            {
                bot.send_message(msg.chat.id, "Batas war aktif tercapai.")
                    .await?;
            } else if let Some(account) = state.db.account_by_label(user_id, label.trim()).await? {
                match crate::war::scheduler::schedule_now(
                    bot.clone(),
                    msg.chat.id,
                    Arc::clone(&state),
                    account,
                    user_id,
                )
                .await
                {
                    Ok(_) => {
                        bot.send_message(
                            msg.chat.id,
                            "War uji dijalankan (±15 detik); hasil dikirim ke chat ini.",
                        )
                        .await?;
                    }
                    Err(error) => {
                        bot.send_message(
                            msg.chat.id,
                            format!("Gagal menjalankan war uji: {error}"),
                        )
                        .await?;
                    }
                }
            } else {
                bot.send_message(msg.chat.id, "Akun tidak ditemukan.")
                    .await?;
            }
        }
        Command::Add(label) => {
            let label = label.trim();
            if label.is_empty() || label.chars().count() > 32 {
                bot.send_message(msg.chat.id, "Label harus 1-32 karakter.")
                    .await?;
            } else if state.db.count_accounts(user_id).await?
                >= i64::from(state.config.limits.max_accounts_per_user)
            {
                bot.send_message(msg.chat.id, "Batas jumlah akun tercapai.")
                    .await?;
            } else {
                match state.db.add_account(user_id, label).await {
                    Ok(_) => {
                        bot.send_message(
                            msg.chat.id,
                            format!(
                                "Akun '{label}' ditambahkan. Login lewat APK, lalu kirim sesinya dengan /pair."
                            ),
                        )
                        .await?;
                    }
                    Err(StoreError::DuplicateLabel) => {
                        bot.send_message(msg.chat.id, "Label sudah dipakai.")
                            .await?;
                    }
                    Err(error) => return Err(error.into()),
                }
            }
        }
        Command::Remove(label) => {
            let label = label.trim();
            if let Some(account) = state.db.account_by_label(user_id, label).await? {
                state.db.remove_account(user_id, label).await?;
                let _ = state.sessions.remove(&account.id.to_string());
                bot.send_message(msg.chat.id, format!("Akun '{label}' dihapus."))
                    .await?;
            } else {
                bot.send_message(msg.chat.id, "Akun tidak ditemukan.")
                    .await?;
            }
        }
        Command::Credits => {
            let credits = state.db.balance(user_id).await?;
            send_view(&bot, msg.chat.id, views::credits(credits)).await?;
        }
        Command::Buy(arg) => {
            if arg.trim().is_empty() {
                let packages = state.db.list_active_packages().await?;
                send_view(&bot, msg.chat.id, views::buy(&packages)).await?;
            } else {
                handle_buy(
                    &bot,
                    msg.chat.id,
                    msg.from.as_ref().and_then(|user| user.username.as_deref()),
                    &state,
                    user_id,
                    tg_id,
                    arg.trim(),
                )
                .await?;
            }
        }
        Command::MyOrders => {
            let payments = state.db.recent_payments(user_id, 10).await?;
            let text = if payments.is_empty() {
                "Belum ada pembayaran.".to_string()
            } else {
                payments
                    .iter()
                    .map(|payment| {
                        format!(
                            "#{} {} credit - Rp{} - {} ({})",
                            payment.id,
                            payment.credits,
                            payment.amount_idr,
                            payment.status,
                            payment.provider_order_id
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            bot.send_message(msg.chat.id, text).await?;
        }
        Command::Packages => {
            if !is_admin(&state, tg_id) {
                bot.send_message(msg.chat.id, "Hanya admin.").await?;
            } else {
                let packages = state.db.list_all_packages().await?;
                send_view(&bot, msg.chat.id, views::packages(&packages)).await?;
            }
        }
        Command::PackageAdd {
            name,
            credits,
            price_idr,
        } => {
            if !is_admin(&state, tg_id) {
                bot.send_message(msg.chat.id, "Hanya admin.").await?;
            } else if name.trim().is_empty() || name.chars().count() > 32 {
                bot.send_message(msg.chat.id, "Nama paket harus 1-32 karakter.")
                    .await?;
            } else {
                match state
                    .db
                    .add_credit_package(name.trim(), credits, price_idr)
                    .await
                {
                    Ok(id) => {
                        bot.send_message(msg.chat.id, format!("Paket #{id} ditambahkan."))
                            .await?;
                    }
                    Err(StoreError::InvalidAmount) => {
                        bot.send_message(msg.chat.id, "Credit dan harga harus lebih dari 0.")
                            .await?;
                    }
                    Err(error) => return Err(error.into()),
                }
            }
        }
        Command::PackageDisable(id) => {
            if !is_admin(&state, tg_id) {
                bot.send_message(msg.chat.id, "Hanya admin.").await?;
            } else if state.db.set_package_active(id, false).await? {
                bot.send_message(msg.chat.id, format!("Paket #{id} dinonaktifkan."))
                    .await?;
            } else {
                bot.send_message(msg.chat.id, "Paket tidak ditemukan.")
                    .await?;
            }
        }
        Command::Pair(label) => {
            let account = if label.trim().is_empty() {
                None
            } else {
                match state.db.account_by_label(user_id, label.trim()).await? {
                    Some(account) => Some(account),
                    None => {
                        bot.send_message(msg.chat.id, "Akun tidak ditemukan.")
                            .await?;
                        return Ok(());
                    }
                }
            };
            let target = account
                .as_ref()
                .map(|account| format!(" untuk akun '{}'", account.label))
                .unwrap_or_default();
            let account_id = account.map(|account| account.id);
            let (_, code) = state.pairings.create(tg_id, account_id);
            bot.send_message(
                msg.chat.id,
                format!(
                    "Kode pairing{target} (berlaku 10 menit):\n{code}\n\n\
                     Masukkan kode ini di APK MiWar Login, login akun Mi, lalu kirim sesinya ke bot ini."
                ),
            )
            .await?;
        }
        Command::Proxy { id, url } => {
            if !is_admin(&state, tg_id) {
                bot.send_message(msg.chat.id, "Hanya admin yang bisa mengatur proxy.")
                    .await?;
            } else if let Some(account) = state.db.account_by_id(id).await? {
                match crate::http::build_client(Some(url.trim())) {
                    Ok(_) => {
                        state.db.set_account_proxy(id, url.trim()).await?;
                        bot.send_message(
                            msg.chat.id,
                            format!(
                                "Proxy akun #{} ({}) diset ke {}.",
                                account.id,
                                account.label,
                                crate::http::mask_proxy(url.trim())
                            ),
                        )
                        .await?;
                    }
                    Err(error) => {
                        bot.send_message(msg.chat.id, format!("Proxy tidak valid: {error}"))
                            .await?;
                    }
                }
            } else {
                bot.send_message(msg.chat.id, "Akun tidak ditemukan.")
                    .await?;
            }
        }
        Command::ProxyClear(id) => {
            if !is_admin(&state, tg_id) {
                bot.send_message(msg.chat.id, "Hanya admin yang bisa mengatur proxy.")
                    .await?;
            } else if let Some(account) = state.db.account_by_id(id).await? {
                state.db.set_account_proxy(id, "").await?;
                bot.send_message(
                    msg.chat.id,
                    format!("Proxy akun #{} ({}) dihapus.", account.id, account.label),
                )
                .await?;
            } else {
                bot.send_message(msg.chat.id, "Akun tidak ditemukan.")
                    .await?;
            }
        }
        Command::Grant { tg_id, credits } => {
            if !is_admin(&state, tg_id) {
                bot.send_message(msg.chat.id, "Hanya admin yang bisa memakai /grant.")
                    .await?;
            } else if credits <= 0 {
                bot.send_message(msg.chat.id, "Jumlah credit harus lebih dari 0.")
                    .await?;
            } else {
                let target = state.db.upsert_user(tg_id, "").await?;
                let key = format!("admin-grant:{}:{}:{tg_id}", msg.chat.id, msg.id);
                state
                    .db
                    .grant(
                        target,
                        credits,
                        "admin_grant",
                        &format!("admin:{tg_id}"),
                        &key,
                    )
                    .await?;
                let balance = state.db.balance(target).await?;
                bot.send_message(
                    msg.chat.id,
                    format!("{credits} credit dikirim ke {tg_id}. Saldo target: {balance}"),
                )
                .await?;
            }
        }
    }
    Ok(())
}

async fn handle_buy(
    bot: &Bot,
    chat_id: ChatId,
    username: Option<&str>,
    state: &AppState,
    user_id: i64,
    tg_id: i64,
    arg: &str,
) -> HandlerResult {
    let Ok(package_id) = arg.parse::<i64>() else {
        bot.send_message(chat_id, "ID paket tidak valid.").await?;
        return Ok(());
    };
    let Some(package) = state.db.package_by_id(package_id).await? else {
        bot.send_message(chat_id, "Paket tidak ditemukan.").await?;
        return Ok(());
    };
    if !package.active {
        bot.send_message(chat_id, "Paket sudah tidak aktif.")
            .await?;
        return Ok(());
    }
    if state.db.pending_payment_for_user(user_id).await?.is_some() {
        bot.send_message(
            chat_id,
            "Masih ada pembayaran pending. Selesaikan dulu atau tunggu kedaluwarsa.",
        )
        .await?;
        return Ok(());
    }

    let order_id = new_order_id(tg_id);
    let expires_at_ms =
        crate::store::now_ms() + i64::from(state.config.payments.expiry_minutes) * 60_000;
    let payment_id = state
        .db
        .create_payment(user_id, &package, &order_id, expires_at_ms)
        .await?;

    let charge = state
        .midtrans
        .charge(&ChargeInput {
            order_id: order_id.clone(),
            amount_idr: package.price_idr,
            item_name: format!("{} credit", package.credits),
            customer_name: username.unwrap_or("User").to_string(),
            expiry_minutes: state.config.payments.expiry_minutes,
        })
        .await;

    match charge {
        Ok(charge) => {
            state
                .db
                .set_payment_charge(payment_id, &charge.transaction_id, &charge.qr_url)
                .await?;
            let caption = format!(
                "QRIS {} credit - Rp{}\nOrder: {}\nBerlaku {} menit. Credit masuk otomatis setelah pembayaran.",
                package.credits, package.price_idr, order_id, state.config.payments.expiry_minutes
            );
            match state.midtrans.fetch_qr(&charge.qr_url).await {
                Ok(bytes) => {
                    bot.send_photo(chat_id, InputFile::memory(bytes).file_name("qris.png"))
                        .caption(caption)
                        .await?;
                }
                Err(_) => {
                    bot.send_message(chat_id, format!("{caption}\nQR: {}", charge.qr_url))
                        .await?;
                }
            }
        }
        Err(error) => {
            state.db.set_payment_failed(payment_id).await?;
            let _ = state.midtrans.cancel(&order_id).await;
            bot.send_message(chat_id, format!("Gagal membuat QRIS: {error}"))
                .await?;
        }
    }
    Ok(())
}

pub async fn handle_plain(bot: Bot, msg: Message, state: Arc<AppState>) -> HandlerResult {
    if !msg.chat.is_private() {
        return Ok(());
    }
    let Some(text) = msg.text() else {
        return Ok(());
    };

    if let Some((pair_id, payload)) = parse_session_upload(text) {
        handle_session_upload(&bot, &msg, &state, pair_id, payload).await?;
    } else {
        bot.send_message(msg.chat.id, "Gunakan /help untuk daftar perintah.")
            .await?;
    }
    Ok(())
}

fn parse_session_upload(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix(SESSION_PREFIX)?;
    let (pair_id, payload) = rest.split_once(':')?;
    if pair_id.is_empty() || payload.is_empty() {
        return None;
    }
    Some((pair_id, payload))
}

async fn handle_session_upload(
    bot: &Bot,
    msg: &Message,
    state: &AppState,
    pair_id: &str,
    payload: &str,
) -> HandlerResult {
    let Some(tg_id) = sender_id(msg) else {
        bot.send_message(msg.chat.id, "Pengirim tidak dikenali.")
            .await?;
        return Ok(());
    };
    if !authorize(state, tg_id) {
        bot.send_message(msg.chat.id, "Akses ditolak.").await?;
        return Ok(());
    }

    let Some(pairing) = state.pairings.lookup(pair_id, tg_id) else {
        bot.send_message(
            msg.chat.id,
            "Kode pairing tidak valid atau kedaluwarsa. Jalankan /pair lagi.",
        )
        .await?;
        return Ok(());
    };

    let Ok(bytes) = STANDARD.decode(payload) else {
        bot.send_message(msg.chat.id, "Payload sesi bukan base64 valid.")
            .await?;
        return Ok(());
    };
    let Ok(bundle) = SessionCipher::new(&pairing.key).decrypt::<LoginBundle>(&bytes) else {
        bot.send_message(
            msg.chat.id,
            "Gagal mendekripsi sesi. Pastikan kode pairing yang dimasukkan benar.",
        )
        .await?;
        return Ok(());
    };
    let session = bundle.session.clone();

    let user_id = upsert_user(state, msg, tg_id).await?;

    let account = if let Some(account_id) = pairing.account_id {
        state.db.account_by_id(account_id).await?
    } else if let Some(account) = state
        .db
        .account_by_xiaomi_user_id(user_id, &session.user_id)
        .await?
    {
        Some(account)
    } else {
        let unlinked = state.db.unlinked_accounts(user_id).await?;
        if unlinked.len() == 1 {
            unlinked.into_iter().next()
        } else {
            None
        }
    };

    let Some(account) = account else {
        bot.send_message(
            msg.chat.id,
            format!(
                "Tidak bisa menentukan akun untuk Xiaomi user ID {}. Gunakan /pair <label> \
                 atau pastikan hanya ada satu akun yang belum tertaut.",
                session.user_id
            ),
        )
        .await?;
        return Ok(());
    };

    if let Some(existing) = &account.xiaomi_user_id {
        if existing != &session.user_id {
            bot.send_message(
                msg.chat.id,
                format!(
                    "Akun '{}' sudah tertaut ke Xiaomi user ID {existing}, bukan {}.",
                    account.label, session.user_id
                ),
            )
            .await?;
            return Ok(());
        }
    }

    if let Err(error) = state
        .db
        .set_account_identity(account.id, &session.user_id, &session.device_id)
        .await
    {
        if crate::store::is_unique_violation(&error) {
            bot.send_message(
                msg.chat.id,
                format!(
                    "Xiaomi user ID {} sudah tertaut ke akun lain.",
                    session.user_id
                ),
            )
            .await?;
            return Ok(());
        }
        return Err(error.into());
    }

    state.sessions.save(&account.id.to_string(), &session)?;
    let mut service_note = " Service token tidak ada; login ulang lewat APK saat diperlukan.";
    if let Some(token) = bundle.service_token() {
        state
            .sessions
            .save_service_token(&account.id.to_string(), &token)?;
        service_note = " Service token disimpan.";
    }
    state.pairings.remove(pair_id);

    bot.send_message(
        msg.chat.id,
        format!(
            "Sesi akun '{}' berhasil disimpan.{service_note}",
            account.label
        ),
    )
    .await?;
    Ok(())
}

pub async fn handle_callback(
    bot: Bot,
    query: CallbackQuery,
    state: Arc<AppState>,
) -> HandlerResult {
    let _ = bot.answer_callback_query(query.id.clone()).await;

    let Some(message) = query.message.as_ref() else {
        return Ok(());
    };
    if !message.chat().is_private() {
        return Ok(());
    }
    let Ok(tg_id) = i64::try_from(query.from.id.0) else {
        return Ok(());
    };
    if !authorize(&state, tg_id) {
        return Ok(());
    }
    let user_id = state
        .db
        .upsert_user(tg_id, query.from.username.as_deref().unwrap_or(""))
        .await?;
    let admin = is_admin(&state, tg_id);
    let data = query.data.as_deref().unwrap_or("");

    match data {
        "menu:main" => {
            let view = main_menu_view(&state, user_id, admin).await?;
            edit_view(&bot, &query, view).await?;
        }
        "menu:accounts" => {
            let accounts = state.db.list_accounts(user_id).await?;
            edit_view(&bot, &query, views::accounts(&accounts)).await?;
        }
        "menu:add" => edit_view(&bot, &query, views::add_help()).await?,
        "menu:credits" => {
            let credits = state.db.balance(user_id).await?;
            edit_view(&bot, &query, views::credits(credits)).await?;
        }
        "menu:buy" => {
            let packages = state.db.list_active_packages().await?;
            edit_view(&bot, &query, views::buy(&packages)).await?;
        }
        "menu:help" => edit_view(&bot, &query, views::help(admin)).await?,
        "admin:packages" if admin => {
            let packages = state.db.list_all_packages().await?;
            edit_view(&bot, &query, views::packages(&packages)).await?;
        }
        _ => {
            if let Some(raw) = data.strip_prefix("pair:") {
                if let Ok(id) = raw.parse::<i64>() {
                    if let Some(account) = state.db.account_by_id_for_user(id, user_id).await? {
                        let (_, code) = state.pairings.create(tg_id, Some(account.id));
                        edit_view(&bot, &query, views::pairing(&account.label, &code)).await?;
                    }
                }
            } else if let Some(raw) = data.strip_prefix("rm:") {
                if let Ok(id) = raw.parse::<i64>() {
                    if let Some(account) = state.db.account_by_id_for_user(id, user_id).await? {
                        edit_view(&bot, &query, views::confirm_remove(&account)).await?;
                    }
                }
            } else if let Some(raw) = data.strip_prefix("rmyes:") {
                if let Ok(id) = raw.parse::<i64>() {
                    if let Some(account) = state.db.account_by_id_for_user(id, user_id).await? {
                        state.db.remove_account(user_id, &account.label).await?;
                        let _ = state.sessions.remove(&account.id.to_string());
                        let accounts = state.db.list_accounts(user_id).await?;
                        edit_view(&bot, &query, views::accounts(&accounts)).await?;
                    }
                }
            } else if let Some(raw) = data.strip_prefix("buy:") {
                if let Ok(id) = raw.parse::<i64>() {
                    handle_buy(
                        &bot,
                        message.chat().id,
                        query.from.username.as_deref(),
                        &state,
                        user_id,
                        tg_id,
                        &id.to_string(),
                    )
                    .await?;
                }
            } else {
                edit_view(&bot, &query, views::notice("Aksi tidak dikenal.")).await?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_session_upload() {
        assert_eq!(
            parse_session_upload("MISESSION:ABC123:AAAA"),
            Some(("ABC123", "AAAA"))
        );
        assert_eq!(parse_session_upload("MISESSION:ABC123:"), None);
        assert_eq!(parse_session_upload("MISESSION::AAAA"), None);
        assert_eq!(parse_session_upload("halo"), None);
        assert_eq!(parse_session_upload("MISESSION:ABC123"), None);
    }
}
