//! Domain murni tanpa I/O untuk war Mi Unlock.
//!
//! Semua perhitungan waktu memakai epoch milidetik supaya tidak bergantung
//! pada zona waktu atau library waktu.

pub mod credit;
pub mod offset;
pub mod time;
pub mod war;
