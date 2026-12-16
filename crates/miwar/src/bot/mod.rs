//! Bot Telegram.

mod commands;
mod handlers;
pub(crate) mod views;

pub use commands::Command;

use std::sync::Arc;

use teloxide::prelude::*;
use teloxide::utils::command::BotCommands;

use crate::state::AppState;

/// Jalankan dispatcher sampai Ctrl-C.
pub async fn run(bot: Bot, state: Arc<AppState>) {
    // Daftarkan daftar perintah agar muncul di menu "/" Telegram.
    if let Err(error) = bot.set_my_commands(Command::bot_commands()).await {
        tracing::warn!("gagal mendaftarkan perintah Telegram: {error}");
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
