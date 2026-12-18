//! State bersama yang di-inject ke handler bot.

use std::sync::Arc;

use migate::SessionStore;

use crate::config::Config;
use crate::pairing::PairingStore;
use crate::payments::midtrans::MidtransClient;
use crate::store::Db;

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub config: Arc<Config>,
    pub sessions: Arc<SessionStore>,
    pub pairings: Arc<PairingStore>,
    pub midtrans: Arc<MidtransClient>,
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use migate::SessionStore;

    use super::AppState;
    use crate::config::Config;
    use crate::pairing::PairingStore;
    use crate::payments::midtrans::MidtransClient;
    use crate::store::Db;

    /// Direktori sementara yang dibersihkan saat drop.
    pub(crate) struct TempDir(PathBuf);

    impl TempDir {
        pub(crate) fn new() -> Self {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir()
                .join(format!("miunlock-war-test-{}-{nanos}", std::process::id()));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        pub(crate) fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    impl AppState {
        pub(crate) fn for_test(db: Db, dir: &Path) -> Self {
            Self {
                db,
                config: Arc::new(Config::default()),
                sessions: Arc::new(SessionStore::new(dir.join("sessions"), &[0u8; 32])),
                pairings: Arc::new(PairingStore::default()),
                midtrans: Arc::new(MidtransClient::from_keys("", "", false)),
            }
        }
    }
}
