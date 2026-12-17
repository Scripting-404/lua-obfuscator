# Scripting 404 — Obfuscator APK (Rust Engine + GitHub Actions)

Proyek ini mengubah webtool **Scripting 404 Obfuscator** menjadi aplikasi Android (`.apk`) native dengan **Rust** sebagai engine obfuscator utama melalui JNI (`librust_engine.so`), serta pipeline build otomatis di **GitHub Actions**.

## Arsitektur

- `rust-engine/` — Porting penuh algoritma `dex_obfuscator.py` (10-layer cipher, permutasi, rotasi bit, PRNG, token biner, fragmentasi acak, anti-tamper, dan verifikasi integritas) ke bahasa **Rust** (`opt-level = 3`, `lto = true`) dengan binding JNI. Jauh lebih cepat daripada Python di Termux tanpa mengurangi ketepatan hasil Lua.
- `android/` — Aplikasi Android (Kotlin + WebView) yang memuat UI asli `index.html` secara lokal (`file:///android_asset/index.html`) dan menghubungkannya ke `RustEngine` lewat `AndroidBridge`, lengkap dengan file picker `.lua` native dan penyimpanan file ke storage HP.
- `.github/workflows/build-apk.yml` — Workflow GitHub Actions yang otomatis:
  1. Menjalankan `cargo test` pada `rust-engine`
  2. Mengompilasi `librust_engine.so` untuk `arm64-v8a`, `armeabi-v7a`, dan `x86_64` menggunakan `cargo-ndk`
  3. Membangun `app-debug.apk` dan `app-release-unsigned.apk` dengan Gradle
  4. Mengunggah hasil APK ke tab **Actions → Artifacts** (dan **Releases** jika push tag `v*`).

## Cara Build APK di GitHub

1. Buat repository baru di GitHub (public atau private).
2. Ekstrak isi arsip ini dan push seluruh folder (termasuk folder tersembunyi `.github/`) ke branch `main` atau `master`:
   ```bash
   git init
   git add .
   git commit -m "Initial Rust + Android APK setup"
   git branch -M main
   git remote add origin https://github.com/<username>/<repo>.git
   git push -u origin main
   ```
3. Buka tab **Actions** di repository GitHub Anda, pilih workflow **Build Android APK (Rust + Kotlin)**.
4. Setelah selesai (±3–5 menit), unduh file `scripting404-obfuscator-apk` di bagian **Artifacts** (berisi `app-debug.apk` yang siap langsung diinstal di HP Android).


## Upgrade 4.4.0 — DEX Analyzer

- Added a dedicated **DEX** bottom-navigation tab.
- Select an Android `.dex` file from device storage and analyze it offline.
- Rust JNI engine validates the DEX header and extracts class descriptors, method index names, and a bounded string-pool report.
- Export the report as `.txt` or copy it to the clipboard.
- Existing Lua Obfuscator and its Scripting 404 Lua deobfuscation format remain unchanged.

**Important limitation:** this module is a structural DEX analyzer, not a full Java/Kotlin decompiler. It cannot reliably restore renamed identifiers or reconstruct source code from stripped DEX files. A complete source decompiler would require a dedicated decompiler such as JADX (a separate, substantially larger integration).

### Build validation

The Rust engine requires the Rust toolchain and Android NDK targets used by the existing GitHub Actions workflow. Run `cargo fmt --check` and `cargo test` inside `rust-engine/`, then build the APK through GitHub Actions.

## Optional Lua/Luau tool sources

A curated source collection from the supplied archive is stored in `lua-tools/source-collection/`. These are source references and are not all wired into the Android UI. Review each tool's runtime requirements and license before enabling or redistributing it. See that folder's README and manifest.
