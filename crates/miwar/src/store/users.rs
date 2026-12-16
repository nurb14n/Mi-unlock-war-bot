//! User Telegram.

use super::{Db, StoreError, is_unique_violation, now_ms};

impl Db {
    /// Buat user bila belum ada, perbarui username, dan kembalikan ID internal.
    pub async fn upsert_user(&self, tg_id: i64, username: &str) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(
            "INSERT INTO tg_users (tg_id, username, created_at_ms) VALUES (?, ?, ?)
             ON CONFLICT(tg_id) DO UPDATE SET username =
                 CASE WHEN excluded.username <> ''
                      THEN excluded.username
                      ELSE tg_users.username END
             RETURNING id",
        )
        .bind(tg_id)
        .bind(username)
        .bind(now_ms())
        .fetch_one(self.pool())
        .await
    }

    /// ID Telegram dari ID internal, untuk mengirim notifikasi.
    pub async fn telegram_id(&self, user_id: i64) -> Result<Option<i64>, sqlx::Error> {
        sqlx::query_scalar("SELECT tg_id FROM tg_users WHERE id = ?")
            .bind(user_id)
            .fetch_optional(self.pool())
            .await
    }

    /// Buat user klien baru dari email + hash password.
    pub async fn create_client(&self, email: &str, password_hash: &str) -> Result<i64, StoreError> {
        let tg_id = crate::client_identity::synthetic_tg_id(email);
        let result = sqlx::query(
            "INSERT INTO tg_users (tg_id, username, email, password_hash, created_at_ms)
             VALUES (?, '', ?, ?, ?)",
        )
        .bind(tg_id)
        .bind(email)
        .bind(password_hash)
        .bind(now_ms())
        .execute(self.pool())
        .await;

        match result {
            Ok(result) => Ok(result.last_insert_rowid()),
            Err(error) if is_unique_violation(&error) => Err(StoreError::EmailTaken),
            Err(error) => Err(error.into()),
        }
    }

    /// `(user_id, password_hash)` untuk login email.
    pub async fn client_credentials(
        &self,
        email: &str,
    ) -> Result<Option<(i64, String)>, sqlx::Error> {
        use sqlx::Row;
        let row = sqlx::query("SELECT id, password_hash FROM tg_users WHERE email = ?")
            .bind(email)
            .fetch_optional(self.pool())
            .await?;
        Ok(row.and_then(|row| {
            let id: i64 = row.get("id");
            let hash: Option<String> = row.get("password_hash");
            hash.map(|hash| (id, hash))
        }))
    }

    pub async fn client_user_id_by_email(&self, email: &str) -> Result<Option<i64>, sqlx::Error> {
        sqlx::query_scalar("SELECT id FROM tg_users WHERE email = ?")
            .bind(email)
            .fetch_optional(self.pool())
            .await
    }

    pub async fn client_email(&self, user_id: i64) -> Result<Option<String>, sqlx::Error> {
        let value: Option<Option<String>> =
            sqlx::query_scalar("SELECT email FROM tg_users WHERE id = ?")
                .bind(user_id)
                .fetch_optional(self.pool())
                .await?;
        Ok(value.flatten())
    }

    pub async fn create_client_session(
        &self,
        user_id: i64,
        token_hash: &str,
        expires_at_ms: i64,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO client_sessions (tg_user_id, token_hash, created_at_ms, expires_at_ms)
             VALUES (?, ?, ?, ?)",
        )
        .bind(user_id)
        .bind(token_hash)
        .bind(now_ms())
        .bind(expires_at_ms)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    pub async fn user_by_session(
        &self,
        token_hash: &str,
        now: i64,
    ) -> Result<Option<i64>, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT tg_user_id FROM client_sessions
             WHERE token_hash = ? AND expires_at_ms > ?",
        )
        .bind(token_hash)
        .bind(now)
        .fetch_optional(self.pool())
        .await
    }

    pub async fn delete_client_session(&self, token_hash: &str) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM client_sessions WHERE token_hash = ?")
            .bind(token_hash)
            .execute(self.pool())
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_db;

    #[tokio::test]
    async fn upsert_is_idempotent_and_updates_username() {
        let db = test_db().await;
        let first = db.upsert_user(42, "lama").await.unwrap();
        let second = db.upsert_user(42, "baru").await.unwrap();
        assert_eq!(first, second);

        let username: String = sqlx::query_scalar("SELECT username FROM tg_users WHERE id = ?")
            .bind(first)
            .fetch_one(db.pool())
            .await
            .unwrap();
        assert_eq!(username, "baru");
    }
}
