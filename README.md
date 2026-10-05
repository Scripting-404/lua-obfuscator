# Discord Lua Obfuscator Bot

Discord bot sederhana dengan slash command `/obfuscate`.

Bot menerima file `.lua` atau `.txt`, menjalankan source-to-source obfuscation, lalu mengirimkan hasilnya kembali sebagai file `<nama>_obf.lua`.

## Struktur

```text
discord-lua-obfuscator/
├── bot.py
├── obfuscator.py
├── requirements.txt
├── .env.example
├── .gitignore
└── README.md
```

## Fitur

- Slash command `/obfuscate`
- Input maksimal 300 KB
- Membaca file UTF-8
- Enkripsi string literal dengan XOR
- Penyamaran integer sederhana
- Control-flow flattening top-level
- Menghapus komentar pada output
- Menghasilkan file `<nama>_obf.lua`

## Menjalankan secara lokal

### 1. Clone repository

```bash
git clone https://github.com/USERNAME/REPOSITORY.git
cd REPOSITORY
```

### 2. Buat virtual environment

```bash
python -m venv .venv
```

Linux/macOS:

```bash
source .venv/bin/activate
```

Windows:

```powershell
.venv\Scripts\activate
```

### 3. Install dependency

```bash
pip install -r requirements.txt
```

### 4. Buat environment variable

Linux/macOS:

```bash
export DISCORD_TOKEN="TOKEN_BOT_KAMU"
```

PowerShell:

```powershell
$env:DISCORD_TOKEN="TOKEN_BOT_KAMU"
```

Alternatif untuk development lokal: salin `.env.example` menjadi `.env`, tetapi `bot.py` saat ini membaca `DISCORD_TOKEN` dari environment OS.

### 5. Jalankan

```bash
python bot.py
```

## Setup Discord

1. Buka Discord Developer Portal.
2. Buat application.
3. Tambahkan Bot.
4. Salin token bot.
5. Undang bot ke server dengan scope:
   - `bot`
   - `applications.commands`
6. Jalankan bot.

Bot akan melakukan sync slash command ketika login.

## Deployment

Untuk hosting yang mendukung Python worker/service:

- Build/install command:

```bash
pip install -r requirements.txt
```

- Start command:

```bash
python bot.py
```

- Environment variable:

```text
DISCORD_TOKEN=TOKEN_BOT_KAMU
```

Jangan commit token Discord ke GitHub.

## Batasan obfuscator

Obfuscator ini adalah source-to-source obfuscator, bukan VM bytecode obfuscator.

Ia tidak melakukan rename variabel asli. Pemisahan statement menggunakan parser ringan berbasis token dan kedalaman blok, bukan full Lua parser. Script Lua/Luau yang sangat tidak lazim tetap perlu diuji hasilnya sebelum digunakan.

Long string dan beberapa bentuk sintaks khusus sengaja diperlakukan konservatif untuk mengurangi risiko merusak source.

## Lisensi

Tambahkan lisensi sendiri jika project ini akan dipublikasikan atau didistribusikan.
