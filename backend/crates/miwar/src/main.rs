use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Context;
use migate::SessionStore;
use miwar::bot;
use miwar::config::Config;
use miwar::pairing::PairingStore;
use miwar::payments::midtrans::MidtransClient;
use miwar::secrets::session_key_from_env;
use miwar::state::AppState;
use miwar::store::Db;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let path = std::env::var("MIWAR_CONFIG").unwrap_or_else(|_| "miwar.toml".to_string());
    let config = Config::load(&path).context("gagal memuat config")?;

    let data_dir = PathBuf::from(&config.storage.data_dir);
    std::fs::create_dir_all(&data_dir).context("gagal membuat data dir")?;

    let db_path = data_dir.join("miwar.db");
    let db = Db::connect(db_path.to_str().context("path database bukan UTF-8")?)
        .await
        .context("gagal membuka database")?;
    db.migrate().await.context("gagal migrasi database")?;

    let key = session_key_from_env()?;
    let sessions = SessionStore::new(data_dir.join("sessions"), &key);

    let state = Arc::new(AppState {
        db,
        config: Arc::new(config),
        sessions: Arc::new(sessions),
        pairings: Arc::new(PairingStore::default()),
        midtrans: Arc::new(MidtransClient::from_env()),
    });

    // Selesaikan war yang tertinggal sebelum bot menerima jadwal baru.
    match miwar::war::reconcile::reconcile(&state).await {
        Ok(report) => tracing::info!("rekonsiliasi war: {report:?}"),
        Err(error) => tracing::error!("rekonsiliasi war gagal: {error:#}"),
    }

    let bot = teloxide::Bot::from_env();

    // Webhook pembayaran berjalan di samping bot.
    let webhook_state = Arc::clone(&state);
    let webhook_bot = bot.clone();
    let bind = state.config.payments.webhook_bind.clone();
    tokio::spawn(async move {
        if let Err(error) = miwar::payments::webhook::serve(&bind, webhook_state, webhook_bot).await
        {
            tracing::error!("webhook Midtrans berhenti: {error:#}");
        }
    });

    bot::run(bot, state).await;
    Ok(())
}
