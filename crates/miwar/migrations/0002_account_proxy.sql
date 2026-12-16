-- Proxy egress per akun (opsi B: satu IP residensial stabil per akun).
ALTER TABLE mi_accounts ADD COLUMN proxy_url TEXT NOT NULL DEFAULT '';
