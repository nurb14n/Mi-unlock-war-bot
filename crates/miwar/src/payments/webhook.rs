//! Endpoint webhook notifikasi Midtrans.

use std::sync::Arc;

use anyhow::Result;
use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use serde_json::Value;
use teloxide::prelude::*;
use teloxide::types::ChatId;

use crate::payments::midtrans::{
    MidtransBody, body_int64_decimal, body_string, event_id, status_from_midtrans,
};
use crate::state::AppState;
use crate::store::payments::PaymentApply;

#[derive(Clone)]
struct WebhookState {
    app: Arc<AppState>,
    bot: Bot,
}

/// Jalankan server webhook (biasanya di belakang Caddy/nginx).
pub async fn serve(bind: &str, app: Arc<AppState>, bot: Bot) -> Result<()> {
    let router = Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/v1/paymentNotification", post(notification))
        .with_state(WebhookState { app, bot });

    let listener = tokio::net::TcpListener::bind(bind).await?;
    tracing::info!("webhook Midtrans mendengarkan di {bind}");
    axum::serve(listener, router).await?;
    Ok(())
}

async fn notification(State(state): State<WebhookState>, body: Bytes) -> impl IntoResponse {
    let value: Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(_) => return (StatusCode::BAD_REQUEST, "invalid json"),
    };
    let Some(map) = value.as_object() else {
        return (StatusCode::BAD_REQUEST, "invalid body");
    };
    if !state.app.midtrans.verify_signature(map) {
        return (StatusCode::FORBIDDEN, "invalid signature");
    }
    if let Err(error) = process(&state, map).await {
        tracing::error!("webhook Midtrans gagal: {error:#}");
    }
    // Signature valid: Midtrans tidak perlu retry walau event diabaikan.
    (StatusCode::OK, "ok")
}

async fn process(state: &WebhookState, body: &MidtransBody) -> Result<()> {
    let order_id = body_string(body, "order_id");
    if order_id.is_empty() {
        return Ok(());
    }

    let Some(remote) = state.app.midtrans.status(&order_id).await else {
        tracing::error!("midtrans status tidak tersedia; notifikasi diabaikan {order_id}");
        return Ok(());
    };

    // Bandingkan body dengan status otoritatif dari Midtrans.
    let body_tx = body_string(body, "transaction_id");
    let remote_tx = body_string(&remote, "transaction_id");
    if !body_tx.is_empty() && !remote_tx.is_empty() && body_tx != remote_tx {
        tracing::error!("midtrans transaction_id mismatch {order_id}");
        return Ok(());
    }
    let remote_order = body_string(&remote, "order_id");
    if !remote_order.is_empty() && remote_order != order_id {
        tracing::error!("midtrans order_id mismatch {order_id}");
        return Ok(());
    }
    if let (Some(in_body), Some(in_remote)) = (
        body_int64_decimal(body, "gross_amount"),
        body_int64_decimal(&remote, "gross_amount"),
    ) {
        if in_body != in_remote {
            tracing::error!("midtrans gross_amount mismatch {order_id}");
            return Ok(());
        }
    }

    let mut effective = remote;
    if !effective.contains_key("gross_amount") && body.contains_key("gross_amount") {
        effective.insert(
            "gross_amount".to_string(),
            body.get("gross_amount").cloned().unwrap_or(Value::Null),
        );
    }

    let next_status = status_from_midtrans(
        &body_string(&effective, "transaction_status"),
        &body_string(&effective, "fraud_status"),
    );
    if next_status.is_empty() {
        return Ok(());
    }

    let event = event_id(&effective);
    let transaction_id = body_string(&effective, "transaction_id");
    let raw = serde_json::to_string(&effective).unwrap_or_default();

    let outcome = state
        .app
        .db
        .apply_payment_event(&order_id, &event, next_status, &transaction_id, &raw)
        .await?;

    if let PaymentApply::Credited {
        tg_user_id,
        credits,
    } = outcome
    {
        if let Some(tg_id) = state.app.db.telegram_id(tg_user_id).await? {
            let _ = state
                .bot
                .send_message(
                    ChatId(tg_id),
                    format!("Pembayaran diterima: {credits} credit ditambahkan."),
                )
                .await;
        }
    }

    Ok(())
}
