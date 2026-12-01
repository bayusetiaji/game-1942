use macroquad::prelude::*;

use crate::atlas::{Atlas, Sprite};
use crate::audio::{Audio, Sfx};
use crate::entities::{Boss, Bullet, Enemy, Particle, Pickup, PickupKind, Player, burst};
use crate::input::{GameInput, InputSnapshot};
use crate::text::TextStyle;
use crate::util::{Rng, circles_overlap, clamp, with_alpha};

#[derive(Clone, Copy)]
enum State {
    Title,
    Playing,
    StageClear(f32),
    GameOver,
}

struct CloudSpot {
    x: f32,
    y: f32,
    r: f32,
    kind: u8,
}

/// Background colors for one stage. Dark bases keep bright bullets readable.
#[derive(Clone, Copy)]
struct StagePalette {
    base: Color,
    band: Color,
    grass: Color,
    cloud: Color,
}

#[derive(Clone, Copy)]
enum Formation {
    Classic,
    Pincer,
    Wall,
    Dive,
    Convoy,
}

/// All stage-specific tuning in one place. Stages 6+ repeat the sequence.
#[derive(Clone, Copy)]
struct StageConfig {
    name: &'static str,
    palette: StagePalette,
    formation: Formation,
    elite_chance: f32,
    wave_gap: f32,
    waves_before_boss: u32,
}

fn stage_config(stage: u32) -> StageConfig {
    let presets = [
        StageConfig {
            name: "GREEN PATROL",
            palette: StagePalette {
                base: Color::new(0.08, 0.21, 0.12, 1.0),
                band: Color::new(0.03, 0.11, 0.06, 1.0),
                grass: Color::new(0.40, 0.75, 0.38, 1.0),
                cloud: Color::new(0.90, 0.95, 1.0, 1.0),
            },
            formation: Formation::Classic,
            elite_chance: 0.06,
            wave_gap: 2.4,
            waves_before_boss: 3,
        },
        StageConfig {
            name: "TEAL PINCER",
            palette: StagePalette {
                base: Color::new(0.05, 0.18, 0.22, 1.0),
                band: Color::new(0.02, 0.09, 0.12, 1.0),
                grass: Color::new(0.30, 0.70, 0.62, 1.0),
                cloud: Color::new(0.88, 0.96, 1.0, 1.0),
            },
            formation: Formation::Pincer,
            elite_chance: 0.10,
            wave_gap: 2.2,
            waves_before_boss: 3,
        },
        StageConfig {
            name: "NIGHT WALL",
            palette: StagePalette {
                base: Color::new(0.12, 0.12, 0.26, 1.0),
                band: Color::new(0.06, 0.06, 0.15, 1.0),
                grass: Color::new(0.55, 0.55, 0.85, 1.0),
                cloud: Color::new(0.92, 0.92, 1.0, 1.0),
            },
            formation: Formation::Wall,
            elite_chance: 0.12,
            wave_gap: 2.0,
            waves_before_boss: 3,
        },
        StageConfig {
            name: "DUST DIVERS",
            palette: StagePalette {
                base: Color::new(0.22, 0.18, 0.09, 1.0),
                band: Color::new(0.11, 0.08, 0.03, 1.0),
                grass: Color::new(0.75, 0.66, 0.32, 1.0),
                cloud: Color::new(1.0, 0.96, 0.86, 1.0),
            },
            formation: Formation::Dive,
            elite_chance: 0.14,
            wave_gap: 1.9,
            waves_before_boss: 4,
        },
        StageConfig {
            name: "PLUM CONVOY",
            palette: StagePalette {
                base: Color::new(0.20, 0.09, 0.18, 1.0),
                band: Color::new(0.10, 0.04, 0.09, 1.0),
                grass: Color::new(0.78, 0.42, 0.62, 1.0),
                cloud: Color::new(1.0, 0.92, 0.98, 1.0),
            },
            formation: Formation::Convoy,
            elite_chance: 0.16,
            wave_gap: 1.8,
            waves_before_boss: 4,
        },
    ];
    let index = (stage.saturating_sub(1) as usize) % presets.len();
    presets[index]
}

/// Snapshot taken at the start of every stage. Dying sends you back here
/// instead of all the way to stage 1.
#[derive(Clone, Copy)]
struct Checkpoint {
    stage: u32,
    score: u32,
    lives: u8,
    power: u8,
    speed: f32,
}

pub struct Game {
    state: State,
    paused: bool,
    player: Player,
    bullets: Vec<Bullet>,
    enemies: Vec<Enemy>,
    pickups: Vec<Pickup>,
    particles: Vec<Particle>,
    boss: Option<Boss>,
    atlas: Atlas,
    audio: Audio,
    text: TextStyle,
    input: GameInput,
    clouds: Vec<CloudSpot>,
    rng: Rng,
    score: u32,
    stage: u32,
    wave: u32,
    wave_timer: f32,
    bg_scroll: f32,
    flash: f32,
    banner: Option<(String, f32)>,
    checkpoint: Checkpoint,
}

impl Game {
    pub fn new(atlas: Atlas, audio: Audio, text: TextStyle, input: GameInput) -> Self {
        let w = screen_width();
        let h = screen_height();
        let mut rng = Rng::new(0x1942);
        let clouds = (0..6)
            .map(|_| CloudSpot {
                x: rng.range(0.0, w),
                y: rng.range(0.0, h),
                r: rng.range(26.0, 54.0),
                kind: rng.irange(0, 3) as u8,
            })
            .collect();
        let player = Player::new(w, h);
        let checkpoint = Checkpoint {
            stage: 1,
            score: 0,
            lives: player.lives,
            power: player.power,
            speed: player.speed,
        };

        Self {
            state: State::Title,
            paused: false,
            player,
            bullets: Vec::new(),
            enemies: Vec::new(),
            pickups: Vec::new(),
            particles: Vec::new(),
            boss: None,
            atlas,
            audio,
            text,
            input,
            clouds,
            rng: Rng::new(0x1942),
            score: 0,
            stage: 1,
            wave: 0,
            wave_timer: 1.2,
            bg_scroll: 0.0,
            flash: 0.0,
            banner: None,
            checkpoint,
        }
    }

    /// Restores the player/score/stage snapshot taken when the stage began.
    fn start_run(&mut self, from_checkpoint: bool) {
        let w = screen_width();
        let h = screen_height();
        if !from_checkpoint {
            let fresh = Player::new(w, h);
            self.checkpoint = Checkpoint {
                stage: 1,
                score: 0,
                lives: fresh.lives,
                power: fresh.power,
                speed: fresh.speed,
            };
        }

        let cp = self.checkpoint;
        let mut player = Player::new(w, h);
        // A retry always gives at least a fresh set of lives, even if the
        // checkpoint was saved with the player down to one.
        player.lives = cp.lives.max(3);
        player.power = cp.power;
        player.speed = cp.speed;
        self.player = player;
        self.stage = cp.stage;
        self.score = cp.score;
        self.bullets.clear();
        self.enemies.clear();
        self.pickups.clear();
        self.particles.clear();
        self.boss = None;
        self.rng = Rng::new(0x1942);
        self.wave = 0;
        self.wave_timer = 1.2;
        self.bg_scroll = 0.0;
        self.flash = 0.0;
        let config = stage_config(self.stage);
        self.banner = Some((format!("STAGE {}: {}", self.stage, config.name), 1.8));
        self.paused = false;
        self.audio.set_bgm_enabled(true);
    }

    fn save_checkpoint(&mut self) {
        self.checkpoint = Checkpoint {
            stage: self.stage,
            score: self.score,
            lives: self.player.lives,
            power: self.player.power,
            speed: self.player.speed,
        };
    }

    pub fn update(&mut self, dt: f32) {
        self.input.poll();
        let input = self.input.snapshot;

        self.flash = (self.flash - dt).max(0.0);
        if let Some((_, t)) = self.banner.as_mut() {
            *t -= dt;
            if *t <= 0.0 {
                self.banner = None;
            }
        }

        if input.mute_pressed {
            self.audio.toggle_mute();
        }

        if input.back_pressed {
            self.state = State::Title;
            self.paused = false;
            self.audio.set_bgm_enabled(false);
            return;
        }

        match self.state {
            State::Title => {
                if input.confirm_pressed {
                    self.start_run(false);
                    self.state = State::Playing;
                }
            }
            State::GameOver => {
                if input.confirm_pressed || input.restart_pressed {
                    self.start_run(true);
                    self.state = State::Playing;
                }
            }
            State::StageClear(t) => {
                self.bg_scroll += 45.0 * dt;
                for p in self.particles.iter_mut() {
                    p.update(dt);
                }
                self.particles.retain(|p| p.is_alive());
                self.state = if t - dt <= 0.0 {
                    State::Playing
                } else {
                    State::StageClear(t - dt)
                };
            }
            State::Playing => {
                if input.pause_pressed {
                    self.paused = !self.paused;
                }
                if !self.paused {
                    self.update_playing(dt, input);
                }
            }
        }
    }

    fn update_playing(&mut self, dt: f32, input: InputSnapshot) {
        let w = screen_width();
        let h = screen_height();
        let scroll = 60.0 + self.stage as f32 * 8.0;
        let config = stage_config(self.stage);

        self.bg_scroll += scroll * 0.9 * dt;

        if self.boss.is_none() {
            self.wave_timer -= dt;
            if self.wave_timer <= 0.0 {
                self.spawn_wave(w);
                self.wave += 1;
                self.wave_timer = (config.wave_gap - self.stage as f32 * 0.04).max(1.1)
                    + self.rng.range(-0.2, 0.2);
                if self.wave >= config.waves_before_boss {
                    let boss = Boss::new(w, self.stage);
                    let banner = format!("WARNING: {}!", boss.name());
                    self.boss = Some(boss);
                    self.banner = Some((banner, 1.8));
                    self.audio.play(Sfx::Warning);
                    self.wave_timer = 999.0;
                }
            }
        }

        self.player
            .update(dt, w, h, input, &self.audio, &mut self.bullets);

        if let Some(boss) = self.boss.as_mut() {
            boss.update(dt, w, self.player.pos, &mut self.bullets, &mut self.rng);
        }
        for enemy in self.enemies.iter_mut() {
            enemy.update(
                dt,
                scroll,
                self.player.pos,
                h,
                &mut self.bullets,
                &mut self.rng,
            );
        }

        for bullet in self.bullets.iter_mut() {
            bullet.update(dt);
        }
        for pickup in self.pickups.iter_mut() {
            pickup.update(dt);
        }
        for particle in self.particles.iter_mut() {
            particle.update(dt);
        }

        self.resolve_player_bullets();
        let (boss_defeated, boss_enraged) = self.resolve_boss_bullets();
        if boss_enraged {
            let name = self.boss.as_ref().map(|b| b.name()).unwrap_or("BOSS");
            self.audio.play(Sfx::Warning);
            self.banner = Some((format!("{} ENRAGED!", name), 1.4));
            let pos = self
                .boss
                .as_ref()
                .map(|b| b.pos)
                .unwrap_or(Vec2::new(w * 0.5, 100.0));
            burst(
                &mut self.particles,
                &mut self.rng,
                pos,
                28,
                Color::new(1.0, 0.35, 0.18, 1.0),
                210.0,
            );
        }
        self.resolve_damage();
        self.collect_pickups();

        if boss_defeated {
            let pos = self
                .boss
                .as_ref()
                .map(|b| b.pos)
                .unwrap_or(Vec2::new(w * 0.5, 100.0));
            burst(
                &mut self.particles,
                &mut self.rng,
                pos,
                90,
                Color::new(1.0, 0.72, 0.25, 1.0),
                280.0,
            );
            self.score += 5000 * self.stage;
            self.boss = None;
            self.stage += 1;
            self.wave = 0;
            self.wave_timer = 1.5;
            self.flash = 0.4;
            self.audio.play(Sfx::Explosion);
            self.audio.play(Sfx::Clear);
            self.banner = Some((format!("STAGE {} CLEAR!", self.stage - 1), 2.2));
            self.save_checkpoint();
            self.state = State::StageClear(2.2);
        }

        self.bullets.retain(|b| b.damage > 0 && !b.offscreen(w, h));
        self.enemies
            .retain(|e| !e.dead && e.pos.y < h + 80.0 && e.pos.x > -100.0 && e.pos.x < w + 100.0);
        self.pickups.retain(|p| !p.is_taken() && p.pos.y < h + 40.0);
        self.particles.retain(|p| p.is_alive());
    }

    fn spawn_wave(&mut self, w: f32) {
        let config = stage_config(self.stage);
        let first_new = self.enemies.len();

        match config.formation {
            Formation::Classic => {
                let kind = self.wave % 4;
                match kind {
                    0 => {
                        for i in -2i32..=2 {
                            let x = w * 0.5 + i as f32 * 54.0;
                            let y = -45.0 - (2 - i.abs()) as f32 * 38.0;
                            self.enemies.push(Enemy::zero(x, y, i as f32 * 0.35));
                        }
                    }
                    1 => {
                        for row in 0..2 {
                            for col in 0..5 {
                                let x = 48.0 + col as f32 * (w - 96.0) / 4.0;
                                let y = -45.0 - row as f32 * 48.0;
                                self.enemies
                                    .push(Enemy::zero(x, y, col as f32 * 0.4 + row as f32));
                            }
                        }
                    }
                    2 => {
                        for i in -1i32..=1 {
                            self.enemies.push(Enemy::betty(
                                w * 0.5 + i as f32 * 96.0,
                                -55.0 - (i.abs() as f32) * 30.0,
                                i as f32,
                            ));
                        }
                        for i in -2..=2 {
                            self.enemies.push(Enemy::zero(
                                w * 0.5 + i as f32 * 42.0,
                                -130.0,
                                i as f32 * 0.3,
                            ));
                        }
                    }
                    _ => {
                        for i in 0..5 {
                            self.enemies.push(Enemy::val(
                                self.rng.range(50.0, w - 50.0),
                                -35.0 - i as f32 * 58.0,
                                i as f32 * 0.22,
                            ));
                        }
                    }
                }
            }
            Formation::Pincer => {
                let swap = self.wave % 2 == 0;
                for side in [-1.0f32, 1.0] {
                    let dir = if swap { -side } else { side };
                    let x = if dir > 0.0 { -30.0 } else { w + 30.0 };
                    for i in 0..3 {
                        self.enemies
                            .push(Enemy::flanker(x, -40.0 - i as f32 * 52.0, dir));
                    }
                }
                if self.wave % 2 == 1 {
                    for i in -1i32..=1 {
                        self.enemies.push(Enemy::val(
                            w * 0.5 + i as f32 * 110.0,
                            -60.0,
                            i as f32 * 0.3,
                        ));
                    }
                }
            }
            Formation::Wall => {
                let gap = (self.wave % 6) as i32;
                for col in 0..6 {
                    if col as i32 == gap {
                        continue;
                    }
                    let x = 40.0 + col as f32 * (w - 80.0) / 5.0;
                    let y = -40.0 - (col % 2) as f32 * 34.0;
                    self.enemies.push(Enemy::zero(x, y, col as f32 * 0.5));
                }
                if self.wave % 2 == 0 {
                    self.enemies.push(Enemy::betty(w * 0.5, -150.0, 0.0));
                }
            }
            Formation::Dive => {
                for i in 0..6 {
                    self.enemies.push(Enemy::val(
                        self.rng.range(60.0, w - 60.0),
                        -35.0 - i as f32 * 46.0,
                        i as f32 * 0.18,
                    ));
                }
                for i in -1i32..=1 {
                    self.enemies.push(Enemy::zero(
                        w * 0.5 + i as f32 * 120.0,
                        -120.0,
                        i as f32 * 0.4,
                    ));
                }
            }
            Formation::Convoy => {
                for i in -1i32..=1 {
                    self.enemies.push(Enemy::betty(
                        w * 0.5 + i as f32 * 110.0,
                        -55.0 - (i.abs() as f32) * 26.0,
                        i as f32 * 0.5,
                    ));
                }
                for i in -2i32..=2 {
                    self.enemies.push(Enemy::zero(
                        w * 0.5 + i as f32 * 46.0,
                        -150.0,
                        i as f32 * 0.3,
                    ));
                }
            }
        }

        for enemy in &mut self.enemies[first_new..] {
            if self.rng.chance(config.elite_chance) {
                enemy.make_elite();
            }
        }
    }

    fn resolve_player_bullets(&mut self) {
        for bullet in self
            .bullets
            .iter_mut()
            .filter(|b| b.friendly && b.damage > 0)
        {
            for enemy in self.enemies.iter_mut() {
                if enemy.dead
                    || !circles_overlap(bullet.pos, bullet.radius, enemy.pos, enemy.radius)
                {
                    continue;
                }
                bullet.damage = 0;
                enemy.hp = enemy.hp.saturating_sub(1);
                self.audio.play(Sfx::Hit);
                burst(
                    &mut self.particles,
                    &mut self.rng,
                    bullet.pos,
                    4,
                    Color::new(1.0, 0.85, 0.35, 1.0),
                    90.0,
                );
                if enemy.hp == 0 {
                    enemy.dead = true;
                    self.score += enemy.score;
                    self.audio.play(Sfx::Explosion);
                    burst(
                        &mut self.particles,
                        &mut self.rng,
                        enemy.pos,
                        22,
                        Color::new(1.0, 0.45, 0.25, 1.0),
                        170.0,
                    );
                    let drop_chance = if enemy.is_elite() { 1.0 } else { 0.13 };
                    if self.rng.chance(drop_chance) {
                        let kind = if enemy.is_elite() {
                            match self.rng.irange(0, 2) {
                                0 => PickupKind::Power,
                                1 => PickupKind::Life,
                                _ => PickupKind::Shield,
                            }
                        } else {
                            match self.rng.irange(0, 9) {
                                0 | 1 => PickupKind::Power,
                                2 => PickupKind::Shield,
                                3 => PickupKind::Speed,
                                4 => PickupKind::Life,
                                _ => PickupKind::Power,
                            }
                        };
                        self.pickups.push(Pickup::new(enemy.pos, kind));
                    }
                }
                break;
            }
        }
    }

    /// Returns `(defeated, just_enraged)` for the current boss.
    fn resolve_boss_bullets(&mut self) -> (bool, bool) {
        let mut defeated = false;
        let mut just_enraged = false;
        if let Some(boss) = self.boss.as_mut() {
            for bullet in self
                .bullets
                .iter_mut()
                .filter(|b| b.friendly && b.damage > 0)
            {
                if circles_overlap(bullet.pos, bullet.radius, boss.pos, boss.radius * 0.85) {
                    bullet.damage = 0;
                    boss.hp = boss.hp.saturating_sub(1);
                    self.audio.play(Sfx::Hit);
                    burst(
                        &mut self.particles,
                        &mut self.rng,
                        bullet.pos,
                        3,
                        Color::new(1.0, 0.9, 0.45, 1.0),
                        70.0,
                    );
                    if boss.check_enrage() {
                        just_enraged = true;
                    }
                    if boss.hp == 0 {
                        defeated = true;
                        break;
                    }
                }
            }
        }
        (defeated, just_enraged)
    }

    fn resolve_damage(&mut self) {
        if !self.player.alive {
            return;
        }

        let mut got_hit = false;
        for bullet in self
            .bullets
            .iter_mut()
            .filter(|b| !b.friendly && b.damage > 0)
        {
            if circles_overlap(
                bullet.pos,
                bullet.radius,
                self.player.pos,
                self.player.radius * 0.8,
            ) {
                bullet.damage = 0;
                if self.player.hit() {
                    got_hit = true;
                    break;
                }
            }
        }

        if !got_hit {
            for enemy in self.enemies.iter() {
                if !enemy.dead
                    && circles_overlap(
                        enemy.pos,
                        enemy.radius * 0.8,
                        self.player.pos,
                        self.player.radius,
                    )
                {
                    got_hit = self.player.hit();
                    break;
                }
            }
        }

        if !got_hit {
            if let Some(boss) = self.boss.as_ref() {
                if circles_overlap(
                    boss.pos,
                    boss.radius * 0.8,
                    self.player.pos,
                    self.player.radius,
                ) {
                    got_hit = self.player.hit();
                }
            }
        }

        if got_hit {
            burst(
                &mut self.particles,
                &mut self.rng,
                self.player.pos,
                28,
                Color::new(1.0, 0.82, 0.25, 1.0),
                190.0,
            );
            self.flash = 0.25;
            self.audio.play(Sfx::PlayerHit);
            if self.player.lives == 0 {
                self.state = State::GameOver;
                self.audio.set_bgm_enabled(false);
                self.banner = Some(("GAME OVER".to_string(), 3.0));
            } else {
                self.banner = Some(("MISSING!".to_string(), 1.0));
            }
        }
    }

    fn collect_pickups(&mut self) {
        for pickup in self.pickups.iter_mut() {
            if pickup.is_taken()
                || !circles_overlap(pickup.pos, 11.0, self.player.pos, self.player.radius + 6.0)
            {
                continue;
            }
            pickup.take();
            self.score += 50;
            self.audio.play(Sfx::Pickup);
            match pickup.kind {
                PickupKind::Power => {
                    self.player.power = (self.player.power + 1).min(3);
                }
                PickupKind::Shield => {
                    self.player.invuln = self.player.invuln.max(4.0);
                }
                PickupKind::Speed => {
                    self.player.speed = (self.player.speed + 25.0).min(350.0);
                }
                PickupKind::Life => {
                    self.player.lives = (self.player.lives + 1).min(5);
                }
            }
            burst(
                &mut self.particles,
                &mut self.rng,
                pickup.pos,
                12,
                Color::new(0.6, 1.0, 0.8, 1.0),
                110.0,
            );
        }
    }

    // -----------------------------------------------------------------------
    // Rendering
    // -----------------------------------------------------------------------

    pub fn draw(&self) {
        let w = screen_width();
        let h = screen_height();

        let palette = stage_config(self.stage).palette;
        clear_background(palette.base);
        self.draw_background(w, h, palette);

        for pickup in &self.pickups {
            pickup.draw(&self.atlas);
        }
        for enemy in &self.enemies {
            enemy.draw(&self.atlas);
        }
        if let Some(boss) = &self.boss {
            boss.draw(&self.atlas);
        }
        for bullet in &self.bullets {
            bullet.draw(&self.atlas);
        }
        self.player.draw(&self.atlas);
        for particle in &self.particles {
            particle.draw(&self.atlas);
        }

        self.draw_hud(w, h);

        if self.flash > 0.0 {
            draw_rectangle(0.0, 0.0, w, h, with_alpha(WHITE, self.flash * 0.35));
        }

        if let Some((msg, t)) = &self.banner {
            let alpha = clamp(t * 2.0, 0.0, 1.0);
            self.text.centered(
                msg,
                w * 0.5,
                h * 0.30,
                14,
                Color::new(1.0, 0.92, 0.35, alpha),
            );
        }

        match self.state {
            State::Title => self.draw_title(w, h),
            State::GameOver => self.draw_game_over(w, h),
            State::StageClear(_) => {
                draw_rectangle(0.0, 0.0, w, h, Color::new(0.0, 0.0, 0.0, 0.35));
            }
            State::Playing => {
                if self.paused {
                    draw_rectangle(0.0, 0.0, w, h, Color::new(0.0, 0.0, 0.0, 0.55));
                    self.text
                        .centered("PAUSE", w * 0.5, h * 0.5 - 18.0, 30, WHITE);
                    self.text.centered(
                        "PRESS P / START TO RESUME",
                        w * 0.5,
                        h * 0.5 + 30.0,
                        10,
                        Color::new(0.75, 0.9, 1.0, 1.0),
                    );
                }
            }
        }
    }

    fn draw_background(&self, w: f32, h: f32, palette: StagePalette) {
        // Dry grass bands give the ground some motion without competing with
        // bullets and enemies.
        for row in 0..18 {
            let y = ((row as f32 * 44.0 + self.bg_scroll * 0.25) % (h + 44.0)) - 22.0;
            draw_rectangle(
                0.0,
                y,
                w,
                12.0,
                with_alpha(palette.band, 0.10 + (row % 3) as f32 * 0.02),
            );
        }

        // Scattered tufts, parallax slightly faster than the bands.
        for row in 0..14 {
            let base_y = ((row as f32 * 54.0 + self.bg_scroll * 0.45) % (h + 54.0)) - 27.0;
            for col in 0..10 {
                let jitter = ((row * 7 + col * 13) as f32).sin() * 6.0;
                let x = col as f32 * (w / 9.0) + ((row % 2) as f32) * (w / 18.0) + jitter;
                let y = base_y + ((col * 5) as f32).sin() * 8.0;
                self.atlas.draw(
                    Sprite::Grass,
                    Vec2::new(x, y),
                    vec2(15.0, 10.0),
                    0.0,
                    with_alpha(palette.grass, 0.65),
                );
            }
        }

        // A few clouds scroll straight down. Each one keeps a random silhouette
        // and a small fixed rotation, but never drifts sideways.
        for (i, cloud) in self.clouds.iter().enumerate() {
            let y = (cloud.y + self.bg_scroll * 0.7) % (h + 140.0) - 70.0;
            let sprite = match cloud.kind % 3 {
                0 => Sprite::Cloud0,
                1 => Sprite::Cloud1,
                _ => Sprite::Cloud2,
            };
            let rot = ((i as f32 * 29.0 + cloud.kind as f32 * 17.0) % 24.0) - 12.0;
            self.atlas.draw(
                sprite,
                Vec2::new(cloud.x, y),
                vec2(cloud.r * 2.1, cloud.r * 1.1),
                rot,
                with_alpha(palette.cloud, 0.45),
            );
        }
    }

    fn draw_hud(&self, w: f32, h: f32) {
        // Row 1: score + stage. Row 2: power pips, loop bar, sound label.
        // Keeping the bar on its own row prevents it from covering "STAGE".
        draw_rectangle(0.0, 0.0, w, 40.0, Color::new(0.0, 0.0, 0.0, 0.42));
        draw_text(&format!("SCORE {:06}", self.score), 12.0, 18.0, 16.0, WHITE);
        let stage_text = format!("STAGE {}", self.stage);
        let stage_w = measure_text(&stage_text, None, 16, 1.0).width;
        draw_text(&stage_text, w - 12.0 - stage_w, 18.0, 16.0, WHITE);

        for i in 0..self.player.lives {
            self.atlas.draw(
                Sprite::Player,
                Vec2::new(18.0 + i as f32 * 22.0, h - 18.0),
                vec2(19.0, 19.0),
                0.0,
                WHITE,
            );
        }

        for i in 0..3 {
            let c = if i < self.player.power {
                Color::new(1.0, 0.85, 0.2, 1.0)
            } else {
                Color::new(1.0, 1.0, 1.0, 0.18)
            };
            draw_rectangle(12.0 + i as f32 * 16.0, 25.0, 12.0, 9.0, c);
        }

        let ready = 1.0 - self.player.loop_cd / 1.5;
        draw_rectangle(w - 112.0, 25.0, 100.0, 8.0, Color::new(1.0, 1.0, 1.0, 0.18));
        draw_rectangle(
            w - 112.0,
            25.0,
            100.0 * clamp(ready, 0.0, 1.0),
            8.0,
            Color::new(0.35, 0.85, 1.0, 1.0),
        );
        let sound_label = if self.audio.is_muted() {
            "SOUND OFF (M)"
        } else {
            "SOUND ON (M)"
        };
        let sound_w = measure_text(sound_label, None, 10, 1.0).width;
        draw_text(
            sound_label,
            w - 120.0 - sound_w,
            34.0,
            10.0,
            Color::new(1.0, 1.0, 1.0, 0.75),
        );

        if let Some(boss) = &self.boss {
            let bar_w = w * 0.6;
            let x = (w - bar_w) * 0.5;
            draw_rectangle(x, 46.0, bar_w, 8.0, Color::new(0.0, 0.0, 0.0, 0.55));
            draw_rectangle(
                x,
                46.0,
                bar_w * boss.hp as f32 / boss.max_hp as f32,
                8.0,
                Color::new(1.0, 0.35, 0.35, 1.0),
            );
        }
    }

    fn draw_title(&self, w: f32, h: f32) {
        draw_rectangle(0.0, 0.0, w, h, Color::new(0.0, 0.0, 0.0, 0.58));
        let cx = w * 0.5;
        self.text.centered("1942", cx, h * 0.24, 52, YELLOW);
        self.text
            .centered("RUST + MACROQUAD", cx, h * 0.24 + 62.0, 12, WHITE);

        let pad_status = if self.input.has_gamepad() {
            "GAMEPAD: CONNECTED"
        } else {
            "GAMEPAD: NOT FOUND"
        };
        let pad_color = if self.input.has_gamepad() {
            Color::new(0.45, 1.0, 0.55, 1.0)
        } else {
            Color::new(0.8, 0.8, 0.8, 0.7)
        };
        let pad_w = measure_text(pad_status, None, 12, 1.0).width;
        draw_text(
            pad_status,
            cx - pad_w * 0.5,
            h * 0.46 - 26.0,
            12.0,
            pad_color,
        );

        // Dense instruction lines stay on the compact default font, but are
        // centered by measuring each line.
        let lines = [
            "ARROWS / WASD  : MOVE",
            "SPACE / J      : FIRE",
            "SHIFT / X / Z  : LOOP",
            "P              : PAUSE",
            "M              : SOUND",
            "DPAD / STICK   : MOVE",
            "A / B / RB     : FIRE",
            "X / Y / LB     : LOOP",
            "START : PAUSE  SELECT: MUTE",
            "HOME  : TITLE",
        ];
        for (i, line) in lines.iter().enumerate() {
            let tw = measure_text(line, None, 13, 1.0).width;
            draw_text(line, cx - tw * 0.5, h * 0.46 + i as f32 * 20.0, 13.0, WHITE);
        }
        self.text.centered(
            "PRESS ENTER / A TO START",
            cx,
            h * 0.76,
            14,
            Color::new(0.45, 0.95, 1.0, 1.0),
        );
    }

    fn draw_game_over(&self, w: f32, h: f32) {
        draw_rectangle(0.0, 0.0, w, h, Color::new(0.0, 0.0, 0.0, 0.68));

        // Panel gives the text a stable, high-contrast background.
        let px = 24.0;
        let py = h * 0.34;
        let panel_w = w - px * 2.0;
        let panel_h = 224.0;
        draw_rectangle(px, py, panel_w, panel_h, Color::new(0.02, 0.06, 0.12, 0.94));
        draw_rectangle_lines(
            px,
            py,
            panel_w,
            panel_h,
            2.0,
            Color::new(0.95, 0.42, 0.35, 0.9),
        );

        let cx = w * 0.5;
        self.text.centered(
            "GAME OVER",
            cx,
            py + 32.0,
            34,
            Color::new(1.0, 0.38, 0.34, 1.0),
        );
        draw_rectangle(
            px + 40.0,
            py + 80.0,
            panel_w - 80.0,
            2.0,
            Color::new(1.0, 0.38, 0.34, 0.45),
        );
        self.text.centered(
            &format!("FINAL SCORE  {:06}", self.score),
            cx,
            py + 98.0,
            16,
            WHITE,
        );
        self.text.centered(
            &format!("RETRY FROM STAGE  {:02}", self.checkpoint.stage),
            cx,
            py + 128.0,
            12,
            Color::new(0.45, 0.85, 1.0, 1.0),
        );
        self.text.centered(
            "PRESS ENTER / R / A TO RETRY STAGE",
            cx,
            py + 166.0,
            11,
            YELLOW,
        );
    }
}
