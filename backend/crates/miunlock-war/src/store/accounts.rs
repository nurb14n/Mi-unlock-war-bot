//! Akun Xiaomi milik user Telegram.

use super::{Db, StoreError, is_unique_violation, now_ms};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Account {
    pub id: i64,
    pub label: String,
    pub xiaomi_user_id: Option<String>,
    pub device_id: Option<String>,
    pub send_offset_ms: i64,
    pub enabled: bool,
    pub proxy_url: String,
}

impl Db {
    pub async fn add_account(&self, tg_user_id: i64, label: &str) -> Result<i64, StoreError> {
        let result = sqlx::query(
            "INSERT INTO mi_accounts (tg_user_id, label, created_at_ms) VALUES (?, ?, ?)",
        )
        .bind(tg_user_id)
        .bind(label)
        .bind(now_ms())
        .execute(self.pool())
        .await;

        match result {
            Ok(result) => Ok(result.last_insert_rowid()),
            Err(error) if is_unique_violation(&error) => Err(StoreError::DuplicateLabel),
            Err(error) => Err(error.into()),
        }
    }

    pub async fn list_accounts(&self, tg_user_id: i64) -> Result<Vec<Account>, sqlx::Error> {
        sqlx::query_as::<_, Account>(
            "SELECT id, label, xiaomi_user_id, device_id, send_offset_ms, enabled, proxy_url
             FROM mi_accounts WHERE tg_user_id = ? ORDER BY id",
        )
        .bind(tg_user_id)
        .fetch_all(self.pool())
        .await
    }

    pub async fn count_accounts(&self, tg_user_id: i64) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar("SELECT COUNT(*) FROM mi_accounts WHERE tg_user_id = ?")
            .bind(tg_user_id)
            .fetch_one(self.pool())
            .await
    }

    pub async fn account_by_label(
        &self,
        tg_user_id: i64,
        label: &str,
    ) -> Result<Option<Account>, sqlx::Error> {
        sqlx::query_as::<_, Account>(
            "SELECT id, label, xiaomi_user_id, device_id, send_offset_ms, enabled, proxy_url
             FROM mi_accounts WHERE tg_user_id = ? AND label = ?",
        )
        .bind(tg_user_id)
        .bind(label)
        .fetch_optional(self.pool())
        .await
    }

    pub async fn account_by_xiaomi_user_id(
        &self,
        tg_user_id: i64,
        xiaomi_user_id: &str,
    ) -> Result<Option<Account>, sqlx::Error> {
        sqlx::query_as::<_, Account>(
            "SELECT id, label, xiaomi_user_id, device_id, send_offset_ms, enabled, proxy_url
             FROM mi_accounts WHERE tg_user_id = ? AND xiaomi_user_id = ?",
        )
        .bind(tg_user_id)
        .bind(xiaomi_user_id)
        .fetch_optional(self.pool())
        .await
    }

    /// Akun milik user yang belum tertaut ke Xiaomi user ID.
    pub async fn unlinked_accounts(&self, tg_user_id: i64) -> Result<Vec<Account>, sqlx::Error> {
        sqlx::query_as::<_, Account>(
            "SELECT id, label, xiaomi_user_id, device_id, send_offset_ms, enabled, proxy_url
             FROM mi_accounts WHERE tg_user_id = ? AND xiaomi_user_id IS NULL ORDER BY id",
        )
        .bind(tg_user_id)
        .fetch_all(self.pool())
        .await
    }

    pub async fn remove_account(&self, tg_user_id: i64, label: &str) -> Result<bool, sqlx::Error> {
        let result = sqlx::query("DELETE FROM mi_accounts WHERE tg_user_id = ? AND label = ?")
            .bind(tg_user_id)
            .bind(label)
            .execute(self.pool())
            .await?;
        Ok(result.rows_affected() > 0)
    }

    /// Ganti label akun. `false` jika label lama tidak ditemukan.
    pub async fn rename_account(
        &self,
        tg_user_id: i64,
        label: &str,
        new_label: &str,
    ) -> Result<bool, StoreError> {
        let result =
            sqlx::query("UPDATE mi_accounts SET label = ? WHERE tg_user_id = ? AND label = ?")
                .bind(new_label)
                .bind(tg_user_id)
                .bind(label)
                .execute(self.pool())
                .await;

        match result {
            Ok(result) => Ok(result.rows_affected() > 0),
            Err(error) if is_unique_violation(&error) => Err(StoreError::DuplicateLabel),
            Err(error) => Err(error.into()),
        }
    }

    pub async fn set_account_identity(
        &self,
        account_id: i64,
        xiaomi_user_id: &str,
        device_id: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE mi_accounts SET xiaomi_user_id = ?, device_id = ? WHERE id = ?")
            .bind(xiaomi_user_id)
            .bind(device_id)
            .bind(account_id)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    pub async fn set_account_offset(
        &self,
        account_id: i64,
        offset_ms: i64,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE mi_accounts SET send_offset_ms = ? WHERE id = ?")
            .bind(offset_ms)
            .bind(account_id)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    pub async fn account_by_id(&self, account_id: i64) -> Result<Option<Account>, sqlx::Error> {
        sqlx::query_as::<_, Account>(
            "SELECT id, label, xiaomi_user_id, device_id, send_offset_ms, enabled, proxy_url
             FROM mi_accounts WHERE id = ?",
        )
        .bind(account_id)
        .fetch_optional(self.pool())
        .await
    }

    /// Seperti [`Self::account_by_id`] tetapi hanya milik user tersebut.
    pub async fn account_by_id_for_user(
        &self,
        account_id: i64,
        tg_user_id: i64,
    ) -> Result<Option<Account>, sqlx::Error> {
        sqlx::query_as::<_, Account>(
            "SELECT id, label, xiaomi_user_id, device_id, send_offset_ms, enabled, proxy_url
             FROM mi_accounts WHERE id = ? AND tg_user_id = ?",
        )
        .bind(account_id)
        .bind(tg_user_id)
        .fetch_optional(self.pool())
        .await
    }

    /// Set atau hapus (string kosong) proxy egress akun.
    pub async fn set_account_proxy(
        &self,
        account_id: i64,
        proxy_url: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE mi_accounts SET proxy_url = ? WHERE id = ?")
            .bind(proxy_url)
            .bind(account_id)
            .execute(self.pool())
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{test_db, test_user};
    use super::*;

    #[tokio::test]
    async fn add_list_and_remove() {
        let db = test_db().await;
        let user = test_user(&db, 42).await;

        let id = db.add_account(user, "utama").await.unwrap();
        let accounts = db.list_accounts(user).await.unwrap();
        assert_eq!(accounts.len(), 1);
        assert_eq!(accounts[0].id, id);
        assert_eq!(accounts[0].label, "utama");
        assert_eq!(accounts[0].send_offset_ms, 0);
        assert!(accounts[0].enabled);
        assert_eq!(db.count_accounts(user).await.unwrap(), 1);

        assert!(db.remove_account(user, "utama").await.unwrap());
        assert!(!db.remove_account(user, "utama").await.unwrap());
        assert_eq!(db.count_accounts(user).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn duplicate_label_is_reported() {
        let db = test_db().await;
        let user = test_user(&db, 42).await;
        db.add_account(user, "utama").await.unwrap();
        assert!(matches!(
            db.add_account(user, "utama").await,
            Err(StoreError::DuplicateLabel)
        ));
    }

    #[tokio::test]
    async fn rename_account_reports_missing_and_duplicate() {
        let db = test_db().await;
        let user = test_user(&db, 42).await;
        db.add_account(user, "utama").await.unwrap();
        db.add_account(user, "cadangan").await.unwrap();

        assert!(db.rename_account(user, "utama", "baru").await.unwrap());
        assert!(db.account_by_label(user, "baru").await.unwrap().is_some());
        assert!(!db.rename_account(user, "utama", "x").await.unwrap());
        assert!(matches!(
            db.rename_account(user, "baru", "cadangan").await,
            Err(StoreError::DuplicateLabel)
        ));
    }

    #[tokio::test]
    async fn identity_and_offset_are_updated() {
        let db = test_db().await;
        let user = test_user(&db, 42).await;
        let id = db.add_account(user, "utama").await.unwrap();

        db.set_account_identity(id, "xiaomi-1", "device-1")
            .await
            .unwrap();
        db.set_account_offset(id, -75).await.unwrap();

        let account = db.account_by_label(user, "utama").await.unwrap().unwrap();
        assert_eq!(account.xiaomi_user_id.as_deref(), Some("xiaomi-1"));
        assert_eq!(account.device_id.as_deref(), Some("device-1"));
        assert_eq!(account.send_offset_ms, -75);
    }

    #[tokio::test]
    async fn proxy_is_stored_per_account() {
        let db = test_db().await;
        let user = test_user(&db, 42).await;
        let id = db.add_account(user, "utama").await.unwrap();

        let account = db.account_by_id(id).await.unwrap().unwrap();
        assert_eq!(account.proxy_url, "");

        db.set_account_proxy(id, "http://user:pass@proxy.example:8000")
            .await
            .unwrap();
        let account = db.account_by_id(id).await.unwrap().unwrap();
        assert_eq!(account.proxy_url, "http://user:pass@proxy.example:8000");

        db.set_account_proxy(id, "").await.unwrap();
        let account = db.account_by_id(id).await.unwrap().unwrap();
        assert_eq!(account.proxy_url, "");
    }
}
