//! Bot Telegram.

mod commands;
mod handlers;
pub(crate) mod views;

pub use commands::Command;

use std::sync::Arc;

use teloxide::prelude::*;
use teloxide::types::{BotCommandScope, ChatId, Recipient};
use teloxide::utils::command::BotCommands;

use crate::state::AppState;

/// Jalankan dispatcher sampai Ctrl-C.
pub async fn run(bot: Bot, state: Arc<AppState>) {
    // Menu perintah hanya untuk admin: default dikosongkan, lalu per chat admin.
    if let Err(error) = bot.set_my_commands(Vec::new()).await {
        tracing::warn!("gagal membersihkan menu perintah Telegram: {error}");
    }
    for admin_id in &state.config.security.admin_user_ids {
        if let Err(error) = bot
            .set_my_commands(Command::bot_commands())
            .scope(BotCommandScope::Chat {
                chat_id: Recipient::Id(ChatId(*admin_id)),
            })
            .await
        {
            tracing::warn!("gagal mendaftarkan perintah Telegram untuk {admin_id}: {error}");
        }
    }

    let handler = dptree::entry()
        .branch(
            Update::filter_message()
                .branch(
                    dptree::entry()
                        .filter_command::<Command>()
                        .endpoint(handlers::handle_command),
                )
                .branch(dptree::endpoint(handlers::handle_plain)),
        )
        .branch(Update::filter_callback_query().endpoint(handlers::handle_callback));

    Dispatcher::builder(bot, handler)
        .dependencies(dptree::deps![state])
        .enable_ctrlc_handler()
        .build()
        .dispatch()
        .await;
}
