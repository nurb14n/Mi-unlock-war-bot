# Deploy

Target: VPS Linux dengan systemd dan Caddy (TLS untuk webhook Midtrans).

Untuk development di Termux (dengan `cloudflared`), lihat
[`termux/README.md`](termux/README.md).

## Langkah

1. Build binary release:
   ```bash
   cargo build --release -p miwar
   ```
2. Buat user dan direktori:
   ```bash
   sudo useradd --system --home /var/lib/miwar --shell /usr/sbin/nologin miwar
   sudo mkdir -p /etc/miwar /var/lib/miwar /opt/miwar
   sudo chown -R miwar:miwar /var/lib/miwar
   sudo chmod 700 /var/lib/miwar
   ```
3. Pasang binary dan config:
   ```bash
   sudo install -m 755 target/release/miwar /usr/local/bin/miwar
   sudo install -m 600 backend/deploy/config.example.toml /etc/miwar/miwar.toml
   sudo install -m 600 backend/deploy/miwar.env.example /etc/miwar/miwar.env
   # isi token dan key, lalu:
   sudo chmod 600 /etc/miwar/miwar.env /etc/miwar/miwar.toml
   ```
   Set `data_dir = "/var/lib/miwar"` di config produksi.
4. Pasang service:
   ```bash
   sudo install -m 644 backend/deploy/miwar.service /etc/systemd/system/miwar.service
   sudo systemctl daemon-reload
   sudo systemctl enable --now miwar
   sudo journalctl -u miwar -f
   ```
5. Webhook: pasang Caddy dengan `backend/deploy/Caddyfile`, lalu isi **Payment Notification URL** di dashboard Midtrans ke `https://<domain>/v1/paymentNotification`.

## Catatan

- Sinkronkan jam VPS (`chrony`); timing war bergantung pada waktu yang akurat.
- Satu instance per database. Jangan jalankan dua service dengan `data_dir` yang sama.
- Sandbox Midtrans untuk uji coba; ganti `MIDTRANS_IS_PRODUCTION=true` setelah siap.
