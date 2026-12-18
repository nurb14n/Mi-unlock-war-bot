//! Penjadwalan war: tahan credit, catat run, lalu spawn task sampai 00:00 GMT+8.

use std::sync::Arc;

use anyhow::{Result, bail};
use miunlock_war_core::credit::WarStatus;
use miunlock_war_core::time::{next_midnight_gmt8, war_date_gmt8};
use teloxide::prelude::*;
use teloxide::types::ParseMode;

use crate::state::AppState;
use crate::store::accounts::Account;
use crate::war::runner;

/// Tujuan notifikasi hasil war (bot admin).
type Notify = (Bot, ChatId);

/// Jadwalkan war dan kirim hasilnya ke chat Telegram.
pub async fn schedule(
    bot: Bot,
    chat_id: ChatId,
    state: Arc<AppState>,
    account: Account,
    user_id: i64,
) -> Result<(i64, i64)> {
    let (midnight_ms, war_date) = next_target();
    prepare_run(&state, &account, &war_date).await?;
    let run_id = schedule_at(
        Some((bot, chat_id)),
        state,
        account,
        user_id,
        midnight_ms,
        &war_date,
    )
    .await?;
    Ok((run_id, midnight_ms))
}

/// Seperti [`schedule`] tetapi tanpa notifikasi Telegram; hasil disimpan di
/// `war_runs` untuk dibaca APK klien.
pub async fn schedule_silent(
    state: Arc<AppState>,
    account: Account,
    user_id: i64,
) -> Result<(i64, i64)> {
    let (midnight_ms, war_date) = next_target();
    prepare_run(&state, &account, &war_date).await?;
    let run_id = schedule_at(None, state, account, user_id, midnight_ms, &war_date).await?;
    Ok((run_id, midnight_ms))
}

fn next_target() -> (i64, String) {
    let midnight_ms = next_midnight_gmt8(crate::store::now_ms());
    (midnight_ms, war_date_gmt8(midnight_ms))
}

async fn prepare_run(state: &AppState, account: &Account, war_date: &str) -> Result<()> {
    if let Some(existing) = state.db.war_run(account.id, war_date).await? {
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
    Ok(())
}

async fn schedule_at(
    notify: Option<Notify>,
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
        let result = runner::execute(
            &task_state,
            &task_account,
            user_id,
            run_id,
            midnight_ms,
            &task_date,
            credits,
        )
        .await;

        match &result {
            Ok(outcome) => {
                let _ = task_state
                    .db
                    .set_war_message(run_id, &outcome.message)
                    .await;
            }
            Err(error) => {
                let _ = task_state
                    .db
                    .set_war_message(run_id, &format!("error: {error:#}"))
                    .await;
            }
        }

        if let Some((bot, chat_id)) = notify {
            let view = match result {
                Ok(outcome) => crate::bot::views::war_result(
                    &outcome.label,
                    outcome.status == WarStatus::Success,
                    &outcome.message,
                    &outcome.details(),
                ),
                Err(error) => crate::bot::views::war_result(
                    &task_account.label,
                    false,
                    &format!("Gagal: {error:#}"),
                    &[],
                ),
            };
            let _ = bot
                .send_message(chat_id, view.text)
                .parse_mode(ParseMode::Html)
                .reply_markup(view.markup)
                .await;
        }
    });

    Ok(run_id)
}
