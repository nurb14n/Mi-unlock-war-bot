-- Pesan hasil war terakhir agar bisa ditampilkan di aplikasi klien.
ALTER TABLE war_runs ADD COLUMN message TEXT NOT NULL DEFAULT '';
