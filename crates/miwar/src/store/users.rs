//! User Telegram.

use super::{Db, now_ms};

impl Db {
    /// Buat user bila belum ada, perbarui username, dan kembalikan ID internal.
    pub async fn upsert_user(&self, tg_id: i64, username: &str) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(
            "INSERT INTO tg_users (tg_id, username, created_at_ms) VALUES (?, ?, ?)
             ON CONFLICT(tg_id) DO UPDATE SET username = excluded.username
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
