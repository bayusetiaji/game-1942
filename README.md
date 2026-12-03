# 1942 (Rust + macroquad)

Prototype game shoot-'em-up vertikal terinspirasi 1942-nya Capcom. Visual entity memakai sprite sheet (`assets/sprites.png`), SFX + BGM chiptune generated (`assets/*.wav`).

## Menjalankan

```bash
cargo run
```

## Kontrol

| Input | Aksi |
| --- | --- |
| `← ↑ ↓ →` / `WASD` | Gerakkan pesawat |
| `Space` / `J` | Tembak (tahan) |
| `Shift` / `X` / `Z` | Loop: putaran 360° + invulnerable singkat (cooldown 1.5 detik) |
| `P` | Pause |
| `M` | On/off suara |
| `Enter` | Mulai / new game |
| `Esc` | Kembali ke title |

### Mode 2 player (opsional, drop-in)

Game tetap mulai sebagai 1 player. P2 bisa bergabung kapan saja saat sedang bermain atau di sela stage:

- **Keyboard:** tekan `2` untuk join, `0` untuk keluar.
- **Gamepad kedua:** tekan `Start` untuk join, `Select` untuk keluar.

Saat P2 join, skor P2 disamakan dulu dengan skor P1 (**catch-up score**), jadi race mengukur performa sejak P2 masuk. Setelah itu skor dihitung terpisah: musuh/boss yang mati dari peluru P2 masuk ke skor P2, pickup masuk ke pemain yang mengambilnya. HUD menampilkan `P1` dan `P2`, dengan peluru P2 berwarna biru muda.

P1 tetap bisa memakai `WASD` + `Space/J/F` + `Shift/X/Z`. P2 memakai:

| Input P2 | Aksi |
| --- | --- |
| `← ↑ ↓ →` | Gerakkan pesawat P2 |
| `/` | Tembak (tahan) |
| `.` | Loop |
| `2` / `0` | Join / keluar race |

Siapa pun yang kehabisan nyawa lebih dulu **langsung freeze** dan tidak respawn, tetapi skornya tetap dicatat di papan akhir. Pemain yang masih punya nyawa lanjut terbang solo sampai nyawanya habis. Layar hasil akhir baru muncul setelah **semua** pemain kehabisan nyawa, dan pemenangnya adalah pemain dengan **skor tertinggi** (status siapa habis duluan hanya ditampilkan sebagai info). Dari layar ini hanya ada menu **NEW GAME**: permainan dimulai lagi dari stage 1 dengan skor P1 dan P2 di-reset. Menu ini sengaja hanya menerima `Enter`, `R`, atau `Start` — tombol tembak `A` tidak bisa memicunya agar skor akhir tidak terlewat.

### Gamepad (SNES-like / generik)

Gamepad dibaca lewat `gilrs` (mendukung hotplug dan mapping SDL). Keyboard tetap bisa dipakai bersamaan.

Disarankan controller **Xbox / XInput-compatible** karena mapping-nya paling stabil di Windows. Controller PS3/DirectInput juga bisa dipakai, tetapi kalau ada arah atau tombol yang aneh, coba driver XInput atau mapping `SDL_GAMECONTROLLERCONFIG`.

| Tombol gamepad | Aksi |
| --- | --- |
| D-pad / left stick | Gerakkan pesawat (stick analog juga mendukung kecepatan bertahap) |
| `A` / `B` / `RB` | Tembak (tahan) |
| `X` / `Y` / `LB` | Loop (invulnerable singkat) |
| `Start` | P1: pause / mulai / new game. Pad kedua: join race, lalu pause / new game |
| `Select` | P1: on/off suara. Pad kedua: keluar race |
| `Home` | Kembali ke title |

Gamepad pertama dipakai P1, gamepad kedua dipakai P2. Kalau P2 tidak pernah join, game berjalan normal sebagai 1 player.

Layar title menampilkan jumlah gamepad yang terdeteksi, misalnya `GAMEPADS: 2 CONNECTED`. Keempat arah D-pad dibaca dari tombol **dan** axis hat. Sumbu Y (hat maupun stick analog kiri) dinormalisasi supaya **atas = -1, bawah = +1**; ini juga menangani controller PS3 yang melaporkan stick terbalik.

Kalau ada arah/tombol yang masih aneh, jalankan dengan debug:

```bash
$env:GAME1942_PAD_DEBUG=1; cargo run   # PowerShell
$env:GAME1942_AUDIO_DEBUG=1; cargo run # cek apakah SFX/BGM dipanggil & status mute
```

Debug akan mencetak event/axis controller dan aktivitas audio ke stderr. Kalau controller tidak dikenali, set `SDL_GAMECONTROLLERCONFIG` dengan mapping SDL2 untuk controller tersebut.

## Fitur yang sudah ada

- **Variasi stage lewat `StageConfig`**: tiap stage punya nama, palet, formasi musuh, peluang elite, jeda wave, dan jumlah wave sebelum boss.
- Musuh bergaya WWII: **Zero** (formasi V/barisan), **Betty** (bomber twin-engine, spread 3 arah), **Val** (dive bomber yang menyusul pemain).
- Musuh bisa menembak aim ke pemain. Sebagian musuh bisa jadi **elite** (HP lebih tinggi, warna emas, score dobel, drop pickup pasti).
- Power-up: `P` (naikkan level tembakan), `S` (shield), `V` (speed), `1UP`.
- Musuh yang dihancurkan memberi score; setelah 3–4 wave muncul boss yang berganti per stage: **Ironclad → Sky Fortress → Serpent → Leviathan** (loop), masing-masing dengan sprite, HP, kecepatan, dan 4 pola tembakan sendiri + HP bar. Banner `WARNING: NAMA BOSS!` muncul saat boss datang. Saat HP tinggal setengah, boss masuk **fase marah**: lebih cepat, pola tembakan berubah, core memerah, dan banner `ENRAGED!` muncul.
- Nyawa, respawn + invulnerability, stage clear, game over, HUD.
- **Mode 2 player opsional (score race)**: P2 bisa join/keluar kapan saja tanpa mengubah alur 1 player. Skor dipisah per pemain, catch-up score saat join, peluru P2 berwarna biru, dan HUD menampilkan kedua skor. Boss/musuh tetap satu dunia; pemain yang kehabisan nyawa lebih dulu freeze dan pemain lain lanjut solo sampai semua nyawa habis, lalu pemenangnya ditentukan dari skor tertinggi.
- **Game over → NEW GAME**: setelah semua pemain kehabisan nyawa, layar hasil akhir hanya menawarkan satu pilihan, yaitu memulai permainan baru dari stage 1 dengan skor P1 dan P2 di-reset ke nol.
- Overlay (title, warning boss, pause, game over) pakai font arcade `Press Start 2P`, rata tengah otomatis + shadow. Layar game over punya panel kontras dan menu `NEW GAME`.
- Kontrol keyboard **dan gamepad generik/SNES-like** (D-pad, A/B/X/Y, Start/Select) lewat `gilrs`.
- SFX: tembak, kena musuh, ledakan, player kena, pickup, loop, warning boss, stage clear.
- BGM chiptune 8 detik yang loop selama stage berjalan; auto-stop saat game over.
- Latar bergulir dengan **palet berbeda tiap stage** (hijau tua → teal → biru tua → zaitun → plum, lalu berulang): rumput, pita lahan, dan beberapa awan dengan tiga siluet acak yang melayang turun lurus. Semua palet sengaja gelap supaya peluru terang tetap jelas. Banner `STAGE N: NAMA` muncul setiap kali stage dimulai.

## Sprite sheet

- Atlas: `assets/sprites.png`, 24 sel @64×64 (512×192).
- Generator: `cargo run --bin make_atlas` — menulis ulang PNG jika kamu ingin reset ke seni bawaan.
- Sprite player bergaya **P‑51 Mustang** (sayap lurus, bubble canopy, spinner + ekor merah).
- Kamu bisa mengganti gambar di PNG itu langsung (tetap dengan layout 8 kolom × 3 baris), lalu `cargo run`; tidak perlu mengubah Rust.
- PNG di-embed ke binary via `include_bytes!`, jadi `.exe` bisa dijalankan dari folder mana pun.

Urutan sel:
- baris 0 = player, glow, peluru player, peluru musuh, Zero, Betty, Val, partikel;
- baris 1 = pickup P/S/V/1UP, Ironclad, core bos, (kosong), rumput;
- baris 2 = Sky Fortress, Serpent, Leviathan, awan 0, awan 1, awan 2 (sisanya kosong).

## Struktur

- `src/main.rs` — konfigurasi window + loop `update`/`draw`.
- `src/atlas.rs` — definisi `Sprite` + `draw_texture_ex` dari atlas.
- `src/audio.rs` — loader WAV, SFX, BGM loop, mute.
- `src/game.rs` — state machine, spawn wave, collision, HUD/overlay.
- `src/input.rs` — gabungan keyboard + dua gamepad (`gilrs`) jadi snapshot aksi per player.
- `src/entities.rs` — player, peluru, musuh, pickup, partikel, boss.
- `src/text.rs` — font arcade + helper teks rata tengah dengan shadow.
- `src/util.rs` — RNG kecil, clamp, overlap lingkaran, rotasi vektor.
- `src/bin/make_atlas.rs` — generator PNG atlas.
- `src/bin/make_audio.rs` — generator WAV SFX + BGM.

## Font

- `assets/fonts/PressStart2P-Regular.ttf` dipakai untuk judul/overlay; lisensinya ada di `assets/fonts/OFL.txt` (SIL Open Font License 1.1).
- Font di-embed via `include_bytes!`. HUD tetap pakai font default macroquad agar teks kecil tetap rapat.

## Audio

Jalankan `cargo run --bin make_audio` untuk menulis ulang:
- `assets/bgm.wav` — 8 detik, 22.05 kHz mono.
- `assets/sfx/*.wav` — 8 efek pendek.

Kamu bisa mengganti file WAV mana pun dengan versi sendiri (nama file sama) tanpa ubah Rust; `cargo run` akan rebuild otomatis. WAV juga di-embed ke binary. Tekan `M` in-game untuk mute.

Catatan: `macroquad` harus diaktifkan dengan `features = ["audio"]` di `Cargo.toml`. Tanpa itu, modul `audio` tetap ada tapi jadi no-op dan memunculkan warning `macroquad's "audio" feature disabled`.

## Ide lanjutan

- Animasi frame (misalnya 4 frame loop/ledakan) dengan menambah baris atlas.
- High score persisten + difficulty curve.
- Lebih banyak variasi formasi musuh dan boss ke-5.
- Mode versus penuh dengan stage/lives terpisah.
