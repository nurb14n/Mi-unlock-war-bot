-- Akun klien aplikasi: email + password, dengan token sesi bearer.

ALTER TABLE tg_users ADD COLUMN email TEXT;
ALTER TABLE tg_users ADD COLUMN password_hash TEXT;
CREATE UNIQUE INDEX idx_tg_users_email ON tg_users(email) WHERE email IS NOT NULL;

CREATE TABLE client_sessions (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    tg_user_id   INTEGER NOT NULL REFERENCES tg_users(id) ON DELETE CASCADE,
    token_hash   TEXT NOT NULL UNIQUE,
    created_at_ms INTEGER NOT NULL,
    expires_at_ms INTEGER NOT NULL
);

CREATE INDEX idx_client_sessions_user ON client_sessions(tg_user_id);
