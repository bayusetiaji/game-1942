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
| `Enter` | Mulai / restart |
| `Esc` | Kembali ke title |

### Gamepad (SNES-like / generik)

Gamepad dibaca lewat `gilrs` (mendukung hotplug dan mapping SDL). Keyboard tetap bisa dipakai bersamaan.

Disarankan controller **Xbox / XInput-compatible** karena mapping-nya paling stabil di Windows. Controller PS3/DirectInput juga bisa dipakai, tetapi kalau ada arah atau tombol yang aneh, coba driver XInput atau mapping `SDL_GAMECONTROLLERCONFIG`.

| Tombol gamepad | Aksi |
| --- | --- |
| D-pad / left stick | Gerakkan pesawat (stick analog juga mendukung kecepatan bertahap) |
| `A` / `B` / `RB` | Tembak (tahan) |
| `X` / `Y` / `LB` | Loop (invulnerable singkat) |
| `Start` | Pause / mulai / restart |
| `Select` | On/off suara |
| `Home` | Kembali ke title |

Layar title menampilkan status `GAMEPAD: CONNECTED` atau `NOT FOUND`. Keempat arah D-pad dibaca dari tombol **dan** axis hat. Sumbu Y (hat maupun stick analog kiri) dinormalisasi supaya **atas = -1, bawah = +1**; ini juga menangani controller PS3 yang melaporkan stick terbalik.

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
- **Checkpoint tiap stage**: mati di stage 2 akan retry dari stage 2 (score, power, dan speed dikembalikan ke kondisi awal stage itu). Nyawa saat retry minimal 3, meski checkpoint-nya tersisa 1. Mulai dari title tetap fresh dari stage 1.
- Overlay (title, warning boss, pause, game over) pakai font arcade `Press Start 2P`, rata tengah otomatis + shadow. Layar game over punya panel kontras dan menampilkan `RETRY FROM STAGE`.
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
- `src/input.rs` — gabungan keyboard + gamepad (`gilrs`) jadi satu snapshot aksi.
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
- Mode two-player.
