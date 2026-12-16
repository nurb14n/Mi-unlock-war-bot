//! Impor sesi Mi dari payload terenkripsi.
//!
//! Dipakai bersama oleh bot (admin/pairing) dan API HTTP yang dipanggil APK.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use migate::LoginBundle;
use migate::SessionCipher;

use crate::state::AppState;
use crate::store::StoreError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionImport {
    Imported {
        label: String,
        service_token: bool,
    },
    InvalidPayload,
    CannotDecrypt,
    AccountNotFound {
        xiaomi_user_id: String,
    },
    AccountMismatch {
        label: String,
        existing: String,
        incoming: String,
    },
    AccountAlreadyLinked {
        xiaomi_user_id: String,
    },
    AccountLimit,
}

impl SessionImport {
    /// Pesan singkat untuk bot maupun klien HTTP.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::Imported {
                label,
                service_token,
            } => format!(
                "Sesi akun '{label}' berhasil disimpan.{}",
                if *service_token {
                    " Service token disimpan."
                } else {
                    " Service token tidak ada."
                }
            ),
            Self::InvalidPayload => "Payload sesi bukan base64 valid.".to_string(),
            Self::CannotDecrypt => {
                "Gagal mendekripsi sesi. Pastikan kode pairing benar.".to_string()
            }
            Self::AccountNotFound { xiaomi_user_id } => format!(
                "Tidak bisa menentukan akun untuk Xiaomi user ID {xiaomi_user_id}. \
                 Gunakan /pair <label> atau pastikan hanya ada satu akun yang belum tertaut."
            ),
            Self::AccountMismatch {
                label,
                existing,
                incoming,
            } => format!(
                "Akun '{label}' sudah tertaut ke Xiaomi user ID {existing}, bukan {incoming}."
            ),
            Self::AccountAlreadyLinked { xiaomi_user_id } => {
                format!("Xiaomi user ID {xiaomi_user_id} sudah tertaut ke akun lain.")
            }
            Self::AccountLimit => "Batas jumlah akun tercapai. Hubungi admin.".to_string(),
        }
    }
}

/// Dekripsi payload dan simpan sesi ke akun milik user tersebut.
pub async fn import_session(
    state: &AppState,
    key: &[u8; 32],
    tg_user_id: i64,
    account_id: Option<i64>,
    payload: &str,
) -> Result<SessionImport, StoreError> {
    let Ok(bytes) = STANDARD.decode(payload) else {
        return Ok(SessionImport::InvalidPayload);
    };
    let Ok(bundle) = SessionCipher::new(key).decrypt::<LoginBundle>(&bytes) else {
        return Ok(SessionImport::CannotDecrypt);
    };
    let session = bundle.session.clone();

    // Username kosong tidak menimpa username Telegram yang sudah ada.
    let user_id = state.db.upsert_user(tg_user_id, "").await?;

    let account = if let Some(account_id) = account_id {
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

    let account = match account {
        Some(account) => account,
        None => {
            // Klien aplikasi tidak perlu /add: buat akun otomatis.
            let count = state.db.count_accounts(user_id).await?;
            if count >= i64::from(state.config.limits.max_accounts_per_user) {
                return Ok(SessionImport::AccountLimit);
            }
            let label: String = format!("mi-{}", session.user_id).chars().take(32).collect();
            match state.db.account_by_label(user_id, &label).await? {
                Some(account) => account,
                None => {
                    let id = state.db.add_account(user_id, &label).await?;
                    match state.db.account_by_id(id).await? {
                        Some(account) => account,
                        None => {
                            return Ok(SessionImport::AccountNotFound {
                                xiaomi_user_id: session.user_id,
                            });
                        }
                    }
                }
            }
        }
    };

    if let Some(existing) = &account.xiaomi_user_id {
        if existing != &session.user_id {
            return Ok(SessionImport::AccountMismatch {
                label: account.label,
                existing: existing.clone(),
                incoming: session.user_id,
            });
        }
    }

    if let Err(error) = state
        .db
        .set_account_identity(account.id, &session.user_id, &session.device_id)
        .await
    {
        if crate::store::is_unique_violation(&error) {
            return Ok(SessionImport::AccountAlreadyLinked {
                xiaomi_user_id: session.user_id,
            });
        }
        return Err(error.into());
    }

    state.sessions.save(&account.id.to_string(), &session)?;
    let service_token = if let Some(token) = bundle.service_token() {
        state
            .sessions
            .save_service_token(&account.id.to_string(), &token)?;
        true
    } else {
        false
    };

    Ok(SessionImport::Imported {
        label: account.label,
        service_token,
    })
}

#[cfg(test)]
mod tests {
    use migate::PassTokenSession;

    use super::*;
    use crate::state::test_support::TempDir;

    fn bundle() -> LoginBundle {
        LoginBundle {
            session: PassTokenSession {
                user_id: "xiaomi-1".to_string(),
                pass_token: "pass".to_string(),
                device_id: "dev".to_string(),
            },
            service_cookies: std::collections::HashMap::from([(
                "new_bbs_serviceToken".to_string(),
                "svc".to_string(),
            )]),
            service_obtained_at_ms: 1,
        }
    }

    #[tokio::test]
    async fn imports_bundle_into_bound_account() {
        let db = crate::store::test_db().await;
        let user = crate::store::test_user(&db, 42).await;
        let account = db.add_account(user, "utama").await.unwrap();
        let temp = TempDir::new();
        let state = AppState::for_test(db.clone(), temp.path());

        let key = [9u8; 32];
        let payload = STANDARD.encode(SessionCipher::new(&key).encrypt(&bundle()).unwrap());

        let outcome = import_session(&state, &key, 42, Some(account), &payload)
            .await
            .unwrap();
        assert_eq!(
            outcome,
            SessionImport::Imported {
                label: "utama".to_string(),
                service_token: true
            }
        );

        let stored = db.account_by_id(account).await.unwrap().unwrap();
        assert_eq!(stored.xiaomi_user_id.as_deref(), Some("xiaomi-1"));
        let session = state.sessions.load(&account.to_string()).unwrap().unwrap();
        assert_eq!(session.user_id, "xiaomi-1");
        assert!(
            state
                .sessions
                .load_service_token(&account.to_string())
                .unwrap()
                .is_some()
        );
    }

    #[tokio::test]
    async fn rejects_invalid_payload_and_wrong_key() {
        let db = crate::store::test_db().await;
        let user = crate::store::test_user(&db, 42).await;
        let account = db.add_account(user, "utama").await.unwrap();
        let temp = TempDir::new();
        let state = AppState::for_test(db, temp.path());

        assert_eq!(
            import_session(&state, &[9u8; 32], 42, Some(account), "!!!")
                .await
                .unwrap(),
            SessionImport::InvalidPayload
        );

        let encrypted = SessionCipher::new(&[1u8; 32]).encrypt(&bundle()).unwrap();
        assert_eq!(
            import_session(
                &state,
                &[9u8; 32],
                42,
                Some(account),
                &STANDARD.encode(encrypted),
            )
            .await
            .unwrap(),
            SessionImport::CannotDecrypt
        );
    }
}
