use macroquad::audio::{PlaySoundParams, Sound, load_sound_from_bytes, play_sound, stop_sound};

#[derive(Clone, Copy, Debug)]
pub enum Sfx {
    Shoot,
    Hit,
    Explosion,
    PlayerHit,
    Pickup,
    Loop,
    Warning,
    Clear,
}

impl Sfx {
    fn index(self) -> usize {
        match self {
            Sfx::Shoot => 0,
            Sfx::Hit => 1,
            Sfx::Explosion => 2,
            Sfx::PlayerHit => 3,
            Sfx::Pickup => 4,
            Sfx::Loop => 5,
            Sfx::Warning => 6,
            Sfx::Clear => 7,
        }
    }
}

pub struct Audio {
    sfx: Vec<Sound>,
    bgm: Sound,
    bgm_enabled: bool,
    bgm_playing: bool,
    muted: bool,
    debug: bool,
}

impl Audio {
    pub async fn load() -> Self {
        let debug = std::env::var_os("GAME1942_AUDIO_DEBUG").is_some();
        // Embedded at compile time: no dependency on the current working directory.
        let bytes: &[&[u8]] = &[
            include_bytes!("../assets/sfx/shoot.wav"),
            include_bytes!("../assets/sfx/hit.wav"),
            include_bytes!("../assets/sfx/explosion.wav"),
            include_bytes!("../assets/sfx/player_hit.wav"),
            include_bytes!("../assets/sfx/pickup.wav"),
            include_bytes!("../assets/sfx/loop.wav"),
            include_bytes!("../assets/sfx/warning.wav"),
            include_bytes!("../assets/sfx/clear.wav"),
        ];
        let mut sfx = Vec::with_capacity(bytes.len());
        for (i, data) in bytes.iter().enumerate() {
            sfx.push(
                load_sound_from_bytes(data)
                    .await
                    .unwrap_or_else(|e| panic!("cannot decode embedded sfx #{i}: {e:?}")),
            );
        }
        let bgm = load_sound_from_bytes(include_bytes!("../assets/bgm.wav"))
            .await
            .expect("cannot decode embedded bgm");

        if debug {
            eprintln!("AUDIO loaded {} sfx + bgm, muted=false", sfx.len());
        }

        Self {
            sfx,
            bgm,
            bgm_enabled: false,
            bgm_playing: false,
            muted: false,
            debug,
        }
    }

    pub fn play(&self, sfx: Sfx) {
        if self.muted {
            if self.debug {
                eprintln!("AUDIO sfx {:?} skipped (muted)", sfx);
            }
            return;
        }
        if self.debug {
            eprintln!("AUDIO sfx {:?}", sfx);
        }
        play_sound(
            &self.sfx[sfx.index()],
            PlaySoundParams {
                looped: false,
                volume: 0.8,
            },
        );
    }

    /// Called by the game when entering/leaving a stage.
    pub fn set_bgm_enabled(&mut self, enabled: bool) {
        self.bgm_enabled = enabled;
        if self.debug {
            eprintln!(
                "AUDIO bgm_enabled={} muted={} playing={}",
                enabled, self.muted, self.bgm_playing
            );
        }
        self.sync_bgm();
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        if self.debug {
            eprintln!("AUDIO muted={}", self.muted);
        }
        self.sync_bgm();
    }

    pub fn is_muted(&self) -> bool {
        self.muted
    }

    fn sync_bgm(&mut self) {
        let should_play = self.bgm_enabled && !self.muted;
        if should_play && !self.bgm_playing {
            if self.debug {
                eprintln!("AUDIO bgm PLAY");
            }
            play_sound(
                &self.bgm,
                PlaySoundParams {
                    looped: true,
                    volume: 0.3,
                },
            );
            self.bgm_playing = true;
        } else if !should_play && self.bgm_playing {
            if self.debug {
                eprintln!("AUDIO bgm STOP");
            }
            stop_sound(&self.bgm);
            self.bgm_playing = false;
        }
    }
}
