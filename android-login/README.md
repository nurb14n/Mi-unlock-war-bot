# MiWar Login (APK)

Aplikasi Android minimal untuk login akun Mi secara lokal, mengambil cookie sesi
(`passToken`, `userId`, `deviceId`) dan service token Mi Community langsung dari
HP, mengenkripsinya dengan kode pairing dari bot, lalu membagikannya ke chat bot
Telegram.

## Alur

1. Di bot: `/add <label>` lalu `/pair` untuk mendapat kode pairing (berlaku 10 menit).
2. Di APK: login akun Mi pada WebView, masukkan kode pairing, tekan **Kirim sesi**.
3. Pilih Telegram dan chat bot; pesan `MISESSION:<pair_id>:<ciphertext>` terkirim.
4. Bot mendekripsi, mencocokkan akun berdasarkan Xiaomi user ID, lalu menyimpan sesi.

Sesi dan service token tidak pernah disimpan di perangkat dan tidak dikirim
dalam bentuk plaintext. Service token diambil di HP agar autentikasi tidak
berasal dari IP VPS; request war tetap dikirim server.
Kunci enkripsi diturunkan dari kode pairing (`SHA-256("miwar-pair:v1:" + kode)`),
jadi kode pairing adalah rahasia satu kali pakai.

## Build

Butuh Android SDK (platform 36, build-tools 36.0.0), JDK 17+, dan Gradle 9.

```bash
ANDROID_HOME=$HOME/android-sdk gradle -p android-login :app:assembleDebug
```

APK hasil build: `android-login/app/build/outputs/apk/debug/app-debug.apk`.

## CI dan rilis otomatis

`.github/workflows/android.yml` membangun APK pada push ke `main` yang mengubah
`android-login/`, lalu memperbarui prerelease `android-latest`. Tag
`android/v*` membuat release penuh:

```bash
git tag android/v0.1.0
git push origin android/v0.1.0
```

Untuk APK release yang ditandatangani, isi repository secrets:
`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`,
`ANDROID_KEY_PASSWORD`. Tanpa keystore, CI merilis APK debug.

