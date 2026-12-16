//! Penjadwalan war: tahan credit, catat run, lalu spawn task sampai 00:00 GMT+8.

use std::sync::Arc;

use anyhow::{Result, bail};
use miwar_core::credit::WarStatus;
use miwar_core::time::{next_midnight_gmt8, war_date_gmt8};
use teloxide::prelude::*;

use crate::state::AppState;
use crate::store::accounts::Account;
use crate::war::runner;

/// Jadwalkan war untuk satu akun.
///
/// Mengembalikan `(run_id, tengah malam GMT+8)`. Task berjalan di background
/// dan mengirim hasil ke `chat_id`.
pub async fn schedule(
    bot: Bot,
    chat_id: ChatId,
    state: Arc<AppState>,
    account: Account,
    user_id: i64,
) -> Result<(i64, i64)> {
    let midnight_ms = next_midnight_gmt8(crate::store::now_ms());
    let war_date = war_date_gmt8(midnight_ms);

    if let Some(existing) = state.db.war_run(account.id, &war_date).await? {
        if existing.status == WarStatus::Failed.as_str() && existing.sent_at_ms.is_none() {
            // Percobaan sebelumnya gagal sebelum dikirim dan credit sudah
            // direfund; hapus agar bisa dijadwalkan ulang dengan hold baru.
            state.db.delete_war_run(existing.id).await?;
        } else if existing.status != WarStatus::Scheduled.as_str() {
            bail!(
                "Akun ini sudah dijadwalkan/diproses untuk {war_date} (status {}).",
                existing.status
            );
        }
    }

    let run_id = schedule_at(
        bot,
        chat_id,
        state,
        account,
        user_id,
        midnight_ms,
        &war_date,
    )
    .await?;
    Ok((run_id, midnight_ms))
}

/// Jalankan war ±15 detik dari sekarang untuk pengujian admin.
pub async fn schedule_now(
    bot: Bot,
    chat_id: ChatId,
    state: Arc<AppState>,
    account: Account,
    user_id: i64,
) -> Result<i64> {
    let now = crate::store::now_ms();
    let war_date = format!("test-{now}");
    schedule_at(
        bot,
        chat_id,
        state,
        account,
        user_id,
        now.saturating_add(15_000),
        &war_date,
    )
    .await
}

async fn schedule_at(
    bot: Bot,
    chat_id: ChatId,
    state: Arc<AppState>,
    account: Account,
    user_id: i64,
    midnight_ms: i64,
    war_date: &str,
) -> Result<i64> {
    let credits = i64::from(state.config.limits.credits_per_account_per_war);
    let run_id = state
        .db
        .upsert_war_run(account.id, war_date, account.send_offset_ms, credits)
        .await?;

    let hold_key = format!("war:{run_id}:hold");
    state.db.reserve(user_id, credits, &hold_key).await?;
    state
        .db
        .transition_war_run(run_id, WarStatus::Scheduled, WarStatus::Reserved)
        .await?;

    let task_state = Arc::clone(&state);
    let task_account = account.clone();
    let task_date = war_date.to_string();
    tokio::spawn(async move {
        let text = match runner::execute(
            &task_state,
            &task_account,
            user_id,
            run_id,
            midnight_ms,
            &task_date,
            credits,
        )
        .await
        {
            Ok(outcome) => outcome.render(),
            Err(error) => format!("War akun '{}' gagal: {error:#}", task_account.label),
        };
        let _ = bot.send_message(chat_id, text).await;
    });

    Ok(run_id)
}
