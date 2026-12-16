-- Simpan jumlah coin yang ditahan agar refund tetap benar walau config berubah.
ALTER TABLE war_runs ADD COLUMN coins INTEGER NOT NULL DEFAULT 1;
