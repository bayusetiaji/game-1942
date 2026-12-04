use macroquad::prelude::*;

use crate::atlas::{Atlas, Sprite};
use crate::audio::{Audio, Sfx};
use crate::entities::{Boss, Bullet, Enemy, Owner, Particle, Pickup, PickupKind, Player, burst};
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

pub struct Game {
    state: State,
    paused: bool,
    p1: Player,
    p2: Option<Player>,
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
    score_p1: u32,
    score_p2: u32,
    stage: u32,
    wave: u32,
    wave_timer: f32,
    bg_scroll: f32,
    flash: f32,
    banner: Option<(String, f32)>,
    /// Set when P2 asks to join from the title screen, consumed on start.
    p2_join_requested: bool,
    /// First pilot to run out of lives in the current 2P run. `None` means the
    /// race is still running or both pilots were eliminated on the same frame.
    race_loser: Option<Owner>,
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
        let p1 = Player::new(w, h);

        Self {
            state: State::Title,
            paused: false,
            p1,
            p2: None,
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
            score_p1: 0,
            score_p2: 0,
            stage: 1,
            wave: 0,
            wave_timer: 1.2,
            bg_scroll: 0.0,
            flash: 0.0,
            banner: None,
            p2_join_requested: false,
            race_loser: None,
        }
    }

    /// Adds P2 midway through a run. Scores are levelled so the race measures
    /// performance from the moment they join instead of the whole stage.
    fn join_p2(&mut self) {
        if self.p2.is_some() {
            return;
        }
        let w = screen_width();
        let h = screen_height();
        let mut p2 = Player::new(w, h);
        p2.pos.x = (w * 0.5 + 28.0).min(w - p2.radius);
        p2.invuln = 2.0;
        self.p1.pos.x = (w * 0.5 - 28.0).max(self.p1.radius);
        self.p2 = Some(p2);
        self.score_p2 = self.score_p1;
        self.p2_join_requested = false;
        self.race_loser = None;
        self.banner = Some(("P2 JOINED - SCORE RACE!".to_string(), 1.8));
    }

    fn leave_p2(&mut self) {
        // An eliminated P2 stays on the scoreboard, so only a pilot with lives
        // left can choose to leave the race.
        let can_leave = self.p2.as_ref().map_or(false, |p2| p2.lives > 0);
        if can_leave && self.p2.take().is_some() {
            self.p2_join_requested = false;
            self.race_loser = None;
            self.banner = Some(("P2 LEFT - 1P MODE".to_string(), 1.4));
            // If P1 was already eliminated, the race is over the moment the
            // last pilot walks away.
            if self.p1.lives == 0 {
                self.trigger_game_over();
            }
        }
    }

    fn trigger_game_over(&mut self) {
        self.state = State::GameOver;
        self.audio.set_bgm_enabled(false);
        self.banner = Some(("GAME OVER".to_string(), 3.0));
    }

    /// Starts a completely fresh run: stage 1, zero scores, and fresh lives.
    /// `keep_p2` carries the second pilot into the new game when the match
    /// that just ended was a 2P race.
    fn start_run(&mut self, keep_p2: bool) {
        let w = screen_width();
        let h = screen_height();

        self.p1 = Player::new(w, h);
        self.p2 = None;
        self.score_p1 = 0;
        self.score_p2 = 0;
        self.stage = 1;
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
        self.race_loser = None;
        self.paused = false;

        let join_p2 = keep_p2 || self.p2_join_requested;
        self.p2_join_requested = false;
        if join_p2 {
            self.join_p2();
        }

        let config = stage_config(self.stage);
        self.banner = Some((format!("STAGE {}: {}", self.stage, config.name), 1.8));
        self.audio.set_bgm_enabled(true);
    }

    pub fn update(&mut self, dt: f32) {
        self.input.poll(self.p2.is_some());
        let inputs = self.input.snapshots;
        let input = inputs[0];

        // P2 can drop in during play or between stages. On the title screen the
        // request is remembered and applied once the run starts.
        if inputs[1].join_pressed && self.p2.is_none() && !matches!(self.state, State::GameOver) {
            if matches!(self.state, State::Playing | State::StageClear(_)) {
                self.join_p2();
            } else {
                self.p2_join_requested = true;
                self.banner = Some(("P2 READY - START THE RUN!".to_string(), 1.8));
            }
        }
        if inputs[1].leave_pressed && self.p2.is_some() && !matches!(self.state, State::GameOver) {
            self.leave_p2();
        }

        self.flash = (self.flash - dt).max(0.0);
        if let Some((_, t)) = self.banner.as_mut() {
            *t -= dt;
            if *t <= 0.0 {
                self.banner = None;
            }
        }

        // Either active pilot can pause, mute, go back, or start a new game.
        // A frozen pilot's pad goes quiet so it cannot interrupt the survivor,
        // except on the game-over screen where both may restart.
        let p2_control = if matches!(self.state, State::GameOver)
            || self.p2.as_ref().map_or(false, |p2| p2.lives > 0)
        {
            inputs[1]
        } else {
            InputSnapshot::default()
        };

        if input.mute_pressed || p2_control.mute_pressed {
            self.audio.toggle_mute();
        }

        if input.back_pressed || p2_control.back_pressed {
            self.state = State::Title;
            self.paused = false;
            self.audio.set_bgm_enabled(false);
            return;
        }

        match self.state {
            State::Title => {
                // P2's Start only queues a join on the title screen; P1 still
                // starts the actual run.
                if input.confirm_pressed {
                    self.start_run(false);
                    self.state = State::Playing;
                }
            }
            State::GameOver => {
                if input.new_game_pressed || p2_control.new_game_pressed {
                    let keep_p2 = self.p2.is_some();
                    self.start_run(keep_p2);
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
                if input.pause_pressed || p2_control.pause_pressed {
                    self.paused = !self.paused;
                }
                if !self.paused {
                    self.update_playing(dt, inputs);
                }
            }
        }
    }

    fn update_playing(&mut self, dt: f32, inputs: [InputSnapshot; 2]) {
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

        self.p1.update(
            dt,
            w,
            h,
            inputs[0],
            Owner::P1,
            &self.audio,
            &mut self.bullets,
        );
        if let Some(p2) = self.p2.as_mut() {
            p2.update(
                dt,
                w,
                h,
                inputs[1],
                Owner::P2,
                &self.audio,
                &mut self.bullets,
            );
        }

        let boss_target = self.nearest_player_pos(Vec2::new(w * 0.5, 100.0));
        if let Some(boss) = self.boss.as_mut() {
            boss.update(dt, w, boss_target, &mut self.bullets, &mut self.rng);
        }
        let targets: Vec<Vec2> = self
            .enemies
            .iter()
            .map(|enemy| self.nearest_player_pos(enemy.pos))
            .collect();
        for (enemy, target) in self.enemies.iter_mut().zip(targets) {
            enemy.update(dt, scroll, target, h, &mut self.bullets, &mut self.rng);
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
        let (boss_defeated, boss_enraged, boss_owner) = self.resolve_boss_bullets();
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
            self.add_score(boss_owner, 5000 * self.stage);
            self.boss = None;
            self.stage += 1;
            self.wave = 0;
            self.wave_timer = 1.5;
            self.flash = 0.4;
            self.audio.play(Sfx::Explosion);
            self.audio.play(Sfx::Clear);
            self.banner = Some((format!("STAGE {} CLEAR!", self.stage - 1), 2.2));
            self.refill_lives_for_new_stage();
            self.state = State::StageClear(2.2);
        }

        self.bullets.retain(|b| b.damage > 0 && !b.offscreen(w, h));
        self.enemies
            .retain(|e| !e.dead && e.pos.y < h + 80.0 && e.pos.x > -100.0 && e.pos.x < w + 100.0);
        self.pickups.retain(|p| !p.is_taken() && p.pos.y < h + 40.0);
        self.particles.retain(|p| p.is_alive());
    }

    /// Each new stage starts with full lives for pilots who are still in the
    /// run. Eliminated pilots remain frozen until the game-over screen.
    fn refill_lives_for_new_stage(&mut self) {
        let w = screen_width();
        let h = screen_height();
        let fresh = Player::new(w, h);
        let max_lives = fresh.lives;

        if self.p1.lives > 0 {
            self.p1.lives = max_lives;
            self.p1.respawn_timer = 0.0;
            self.p1.alive = true;
            self.p1.invuln = self.p1.invuln.max(1.0);
        }
        if let Some(p2) = self.p2.as_mut() {
            if p2.lives > 0 {
                p2.lives = max_lives;
                p2.respawn_timer = 0.0;
                p2.alive = true;
                p2.invuln = p2.invuln.max(1.0);
                // Keep P2 separated from P1 for the first frame of the stage.
                self.p1.pos.x = (w * 0.5 - 28.0).max(self.p1.radius);
                p2.pos.x = (w * 0.5 + 28.0).min(w - p2.radius);
                p2.pos.y = h - 70.0;
            }
        }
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
                    let points = enemy.score;
                    match bullet.owner {
                        Some(Owner::P2) => self.score_p2 = self.score_p2.saturating_add(points),
                        _ => self.score_p1 = self.score_p1.saturating_add(points),
                    }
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

    /// Returns `(defeated, just_enraged, last_hitter)` for the current boss.
    fn resolve_boss_bullets(&mut self) -> (bool, bool, Option<Owner>) {
        let mut defeated = false;
        let mut just_enraged = false;
        let mut last_hitter = None;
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
                        last_hitter = bullet.owner;
                        break;
                    }
                }
            }
        }
        (defeated, just_enraged, last_hitter)
    }

    fn resolve_damage(&mut self) {
        let mut claimed = [false, false];
        let mut hits: Vec<(usize, Vec2)> = Vec::new();

        for bullet in self
            .bullets
            .iter_mut()
            .filter(|b| !b.friendly && b.damage > 0)
        {
            if let Some(idx) = hit_index(
                bullet.pos,
                bullet.radius,
                &self.p1,
                self.p2.as_ref(),
                claimed,
            ) {
                bullet.damage = 0;
                claimed[idx] = true;
                hits.push((idx, bullet.pos));
            }
        }

        for enemy in self.enemies.iter() {
            if enemy.dead {
                continue;
            }
            if let Some(idx) = hit_index(
                enemy.pos,
                enemy.radius * 0.8,
                &self.p1,
                self.p2.as_ref(),
                claimed,
            ) {
                claimed[idx] = true;
                hits.push((idx, enemy.pos));
            }
        }

        if let Some(boss) = self.boss.as_ref() {
            if let Some(idx) = hit_index(
                boss.pos,
                boss.radius * 0.8,
                &self.p1,
                self.p2.as_ref(),
                claimed,
            ) {
                hits.push((idx, boss.pos));
            }
        }

        if hits.is_empty() {
            return;
        }

        let p1_was_out = self.p1.lives == 0;
        let p2_was_out = self.p2.as_ref().map_or(false, |p2| p2.lives == 0);
        for (idx, pos) in hits {
            self.apply_player_hit(idx, pos);
        }
        self.resolve_race_state(p1_was_out, p2_was_out);
    }

    fn apply_player_hit(&mut self, player: usize, pos: Vec2) {
        let got_hit = if player == 0 {
            self.p1.hit()
        } else {
            self.p2.as_mut().map_or(false, |p2| p2.hit())
        };
        if !got_hit {
            return;
        }

        let lives = if player == 0 {
            self.p1.lives
        } else {
            self.p2.as_ref().map_or(0, |p2| p2.lives)
        };

        burst(
            &mut self.particles,
            &mut self.rng,
            pos,
            28,
            Color::new(1.0, 0.82, 0.25, 1.0),
            190.0,
        );
        self.flash = 0.25;
        self.audio.play(Sfx::PlayerHit);

        if lives > 0 {
            let label = match (player, self.p2.is_some()) {
                (0, false) => "MISSING!".to_string(),
                (0, true) => "P1 MISSING!".to_string(),
                _ => "P2 MISSING!".to_string(),
            };
            self.banner = Some((label, 1.0));
        }
    }

    /// Handles elimination order after all hits for this frame are applied.
    /// A pilot at zero lives stays frozen; the other one keeps flying solo.
    fn resolve_race_state(&mut self, p1_was_out: bool, p2_was_out: bool) {
        let p1_out = self.p1.lives == 0;
        let p2_exists = self.p2.is_some();
        let p2_out = self.p2.as_ref().map_or(false, |p2| p2.lives == 0);
        let all_out = p1_out && (!p2_exists || p2_out);

        if all_out {
            self.trigger_game_over();
            return;
        }

        if p1_out && !p1_was_out {
            if self.race_loser.is_none() {
                self.race_loser = Some(Owner::P1);
            }
            self.banner = Some(("P1 OUT - P2 CONTINUES".to_string(), 1.8));
        } else if p2_out && !p2_was_out {
            if self.race_loser.is_none() {
                self.race_loser = Some(Owner::P2);
            }
            self.banner = Some(("P2 OUT - P1 CONTINUES".to_string(), 1.8));
        }
    }

    fn collect_pickups(&mut self) {
        for pickup in self.pickups.iter_mut() {
            if pickup.is_taken() {
                continue;
            }
            let Some(player) = pickup_index(pickup.pos, &self.p1, self.p2.as_ref()) else {
                continue;
            };
            let kind = pickup.kind;
            let pos = pickup.pos;
            pickup.take();

            if player == 0 {
                self.score_p1 = self.score_p1.saturating_add(50);
            } else {
                self.score_p2 = self.score_p2.saturating_add(50);
            }
            self.audio.play(Sfx::Pickup);

            let target = if player == 0 {
                &mut self.p1
            } else {
                self.p2.as_mut().unwrap()
            };
            match kind {
                PickupKind::Power => {
                    target.power = (target.power + 1).min(3);
                }
                PickupKind::Shield => {
                    target.invuln = target.invuln.max(4.0);
                }
                PickupKind::Speed => {
                    target.speed = (target.speed + 25.0).min(350.0);
                }
                PickupKind::Life => {
                    target.lives = (target.lives + 1).min(5);
                }
            }
            burst(
                &mut self.particles,
                &mut self.rng,
                pos,
                12,
                Color::new(0.6, 1.0, 0.8, 1.0),
                110.0,
            );
        }
    }

    fn nearest_player_pos(&self, pos: Vec2) -> Vec2 {
        let p1 = self.p1.pos;
        let p2 = self.p2.as_ref().filter(|p2| p2.alive);

        if !self.p1.alive {
            return p2.map_or(p1, |p2| p2.pos);
        }
        let Some(p2) = p2 else {
            return p1;
        };
        let dx1 = pos.x - p1.x;
        let dy1 = pos.y - p1.y;
        let dx2 = pos.x - p2.pos.x;
        let dy2 = pos.y - p2.pos.y;
        if dx2 * dx2 + dy2 * dy2 < dx1 * dx1 + dy1 * dy1 {
            p2.pos
        } else {
            p1
        }
    }

    fn add_score(&mut self, owner: Option<Owner>, amount: u32) {
        match owner {
            Some(Owner::P2) => self.score_p2 = self.score_p2.saturating_add(amount),
            _ => self.score_p1 = self.score_p1.saturating_add(amount),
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
        self.p1.draw(&self.atlas, Owner::P1);
        if let Some(p2) = &self.p2 {
            p2.draw(&self.atlas, Owner::P2);
        }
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
        let race = self.p2.is_some();
        let hud_h = if race { 58.0 } else { 40.0 };
        draw_rectangle(0.0, 0.0, w, hud_h, Color::new(0.0, 0.0, 0.0, 0.42));

        if race {
            // Scores share one row; power pips and loop bars get their own
            // rows so the two pilots never overlap in the compact HUD.
            draw_text(
                &format!("P1 {:06}", self.score_p1),
                10.0,
                15.0,
                11.0,
                Owner::P1.tint(),
            );
            let p2_text = format!("P2 {:06}", self.score_p2);
            let p2_w = measure_text(&p2_text, None, 11, 1.0).width;
            draw_text(&p2_text, w - 10.0 - p2_w, 15.0, 11.0, Owner::P2.tint());

            let stage_text = format!("STAGE {}", self.stage);
            let stage_w = measure_text(&stage_text, None, 11, 1.0).width;
            draw_text(
                &stage_text,
                w * 0.5 - stage_w * 0.5,
                15.0,
                11.0,
                Color::new(1.0, 0.9, 0.55, 1.0),
            );

            self.draw_power_pips(12.0, 22.0, self.p1.power, Owner::P1);
            self.draw_power_pips(
                w - 56.0,
                22.0,
                self.p2.as_ref().map_or(0, |p2| p2.power),
                Owner::P2,
            );
            self.draw_loop_bar(12.0, 34.0, self.p1.loop_cd, Owner::P1);
            self.draw_loop_bar(
                w - 112.0,
                34.0,
                self.p2.as_ref().map_or(0.0, |p2| p2.loop_cd),
                Owner::P2,
            );
        } else {
            // Row 1: score + stage. Row 2: power pips, loop bar, sound label.
            draw_text(
                &format!("SCORE {:06}", self.score_p1),
                12.0,
                18.0,
                16.0,
                WHITE,
            );
            let stage_text = format!("STAGE {}", self.stage);
            let stage_w = measure_text(&stage_text, None, 16, 1.0).width;
            draw_text(&stage_text, w - 12.0 - stage_w, 18.0, 16.0, WHITE);
            self.draw_power_pips(12.0, 25.0, self.p1.power, Owner::P1);
            self.draw_loop_bar(w - 112.0, 25.0, self.p1.loop_cd, Owner::P1);
        }

        for i in 0..self.p1.lives {
            self.atlas.draw(
                Sprite::Player,
                Vec2::new(18.0 + i as f32 * 22.0, h - 18.0),
                vec2(19.0, 19.0),
                0.0,
                Owner::P1.tint(),
            );
        }
        if self.p1.lives == 0 {
            draw_text(
                &format!("{} OUT", Owner::P1.label()),
                12.0,
                h - 14.0,
                11.0,
                Owner::P1.tint(),
            );
        }
        if let Some(p2) = &self.p2 {
            for i in 0..p2.lives {
                let x = w - 18.0 - i as f32 * 22.0;
                self.atlas.draw(
                    Sprite::Player,
                    Vec2::new(x, h - 18.0),
                    vec2(19.0, 19.0),
                    0.0,
                    Owner::P2.tint(),
                );
            }
            if p2.lives == 0 {
                let label = format!("{} OUT", Owner::P2.label());
                let lw = measure_text(&label, None, 11, 1.0).width;
                draw_text(&label, w - 12.0 - lw, h - 14.0, 11.0, Owner::P2.tint());
            }
        }

        let sound_label = if self.audio.is_muted() {
            "SOUND OFF (M)"
        } else {
            "SOUND ON (M)"
        };
        let sound_w = measure_text(sound_label, None, 10, 1.0).width;
        let sound_x = if race {
            w * 0.5 - sound_w * 0.5
        } else {
            w - 120.0 - sound_w
        };
        draw_text(
            sound_label,
            sound_x,
            if race { 54.0 } else { 34.0 },
            10.0,
            Color::new(1.0, 1.0, 1.0, 0.75),
        );

        if let Some(boss) = &self.boss {
            let bar_w = w * 0.6;
            let x = (w - bar_w) * 0.5;
            let y = if race { 60.0 } else { 46.0 };
            draw_rectangle(x, y, bar_w, 8.0, Color::new(0.0, 0.0, 0.0, 0.55));
            draw_rectangle(
                x,
                y,
                bar_w * boss.hp as f32 / boss.max_hp as f32,
                8.0,
                Color::new(1.0, 0.35, 0.35, 1.0),
            );
        }
    }

    fn draw_power_pips(&self, x: f32, y: f32, power: u8, owner: Owner) {
        let filled = match owner {
            Owner::P1 => Color::new(1.0, 0.85, 0.2, 1.0),
            Owner::P2 => Color::new(0.45, 0.85, 1.0, 1.0),
        };
        for i in 0..3 {
            let c = if i < power {
                filled
            } else {
                Color::new(1.0, 1.0, 1.0, 0.18)
            };
            draw_rectangle(x + i as f32 * 16.0, y, 12.0, 9.0, c);
        }
    }

    fn draw_loop_bar(&self, x: f32, y: f32, loop_cd: f32, owner: Owner) {
        let ready = 1.0 - loop_cd / 1.5;
        let color = match owner {
            Owner::P1 => Color::new(0.35, 0.85, 1.0, 1.0),
            Owner::P2 => Color::new(1.0, 0.65, 0.35, 1.0),
        };
        draw_rectangle(x, y, 100.0, 8.0, Color::new(1.0, 1.0, 1.0, 0.18));
        draw_rectangle(x, y, 100.0 * clamp(ready, 0.0, 1.0), 8.0, color);
    }

    fn draw_title(&self, w: f32, h: f32) {
        draw_rectangle(0.0, 0.0, w, h, Color::new(0.0, 0.0, 0.0, 0.58));
        let cx = w * 0.5;
        self.text.centered("1942", cx, h * 0.24, 52, YELLOW);
        self.text
            .centered("RUST + MACROQUAD", cx, h * 0.24 + 62.0, 12, WHITE);

        let pads = self.input.gamepad_count();
        let pad_status = match pads {
            0 => "GAMEPAD: NOT FOUND".to_string(),
            1 => "GAMEPAD: 1 CONNECTED".to_string(),
            n => format!("GAMEPADS: {n} CONNECTED"),
        };
        let pad_color = if pads > 0 {
            Color::new(0.45, 1.0, 0.55, 1.0)
        } else {
            Color::new(0.8, 0.8, 0.8, 0.7)
        };
        let pad_w = measure_text(&pad_status, None, 12, 1.0).width;
        draw_text(
            &pad_status,
            cx - pad_w * 0.5,
            h * 0.46 - 26.0,
            12.0,
            pad_color,
        );

        // Dense instruction lines stay on the compact default font, but are
        // centered by measuring each line.
        let lines = [
            "P1  ARROWS / WASD : MOVE",
            "P1  SPACE / J     : FIRE",
            "P1  SHIFT / X / Z : LOOP",
            "P   PAUSE    M    : SOUND",
            "PAD DPAD / STICK  : MOVE",
            "PAD A/B/RB        : FIRE",
            "PAD X/Y/LB        : LOOP",
            "PAD START/PAUSE   : PAUSE",
            "PAD HOME          : TITLE",
            "2P: KEY 2 / PAD2 START = JOIN",
            "P2: ARROWS + / = FIRE + . = LOOP",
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

        let menu_y = if self.p2.is_some() {
            self.text.centered(
                &format!("P1 {:06}   P2 {:06}", self.score_p1, self.score_p2),
                cx,
                py + 98.0,
                13,
                WHITE,
            );
            // The winner is always decided by score; who froze first is only
            // an extra stat, not the final result.
            let winner = if self.score_p2 > self.score_p1 {
                "P2 WINS BY SCORE"
            } else if self.score_p1 > self.score_p2 {
                "P1 WINS BY SCORE"
            } else {
                "RACE TIE"
            };
            let detail = match self.race_loser {
                Some(Owner::P1) => " - P1 OUT FIRST",
                Some(Owner::P2) => " - P2 OUT FIRST",
                None => "",
            };
            let result = format!("{winner}{detail}");
            self.text.centered(&result, cx, py + 124.0, 10, YELLOW);
            py + 158.0
        } else {
            self.text.centered(
                &format!("FINAL SCORE  {:06}", self.score_p1),
                cx,
                py + 102.0,
                16,
                WHITE,
            );
            py + 142.0
        };

        // The only choice after game over is a clean new game.
        let menu_box_h = 36.0;
        draw_rectangle(
            cx - 96.0,
            menu_y - menu_box_h * 0.5,
            192.0,
            menu_box_h,
            Color::new(0.0, 0.16, 0.24, 0.95),
        );
        draw_rectangle_lines(
            cx - 96.0,
            menu_y - menu_box_h * 0.5,
            192.0,
            menu_box_h,
            1.5,
            Color::new(0.45, 0.85, 1.0, 0.9),
        );
        self.text
            .centered_middle("NEW GAME", cx, menu_y, 14, YELLOW);
        self.text.centered(
            "SCORES RESET - PRESS ENTER / R / START",
            cx,
            menu_y + 32.0,
            10,
            Color::new(0.45, 0.95, 1.0, 1.0),
        );
    }
}

/// First pilot that can still be damaged by an overlap. `claimed` prevents two
/// bullets from taking the same life in one frame.
fn hit_index(
    pos: Vec2,
    radius: f32,
    p1: &Player,
    p2: Option<&Player>,
    claimed: [bool; 2],
) -> Option<usize> {
    if !claimed[0] && p1.can_be_hit() && circles_overlap(pos, radius, p1.pos, p1.radius * 0.8) {
        return Some(0);
    }
    if !claimed[1] {
        if let Some(p2) = p2 {
            if p2.can_be_hit() && circles_overlap(pos, radius, p2.pos, p2.radius * 0.8) {
                return Some(1);
            }
        }
    }
    None
}

/// Nearest pilot touching a pickup. When both overlap, the closer one wins.
/// Frozen pilots are skipped so their last position cannot vacuum loot.
fn pickup_index(pos: Vec2, p1: &Player, p2: Option<&Player>) -> Option<usize> {
    let r = 11.0;
    let d1 = if p1.alive && circles_overlap(pos, r, p1.pos, p1.radius + 6.0) {
        let dx = pos.x - p1.pos.x;
        let dy = pos.y - p1.pos.y;
        Some(dx * dx + dy * dy)
    } else {
        None
    };
    let d2 = p2.and_then(|p2| {
        if p2.alive && circles_overlap(pos, r, p2.pos, p2.radius + 6.0) {
            let dx = pos.x - p2.pos.x;
            let dy = pos.y - p2.pos.y;
            Some(dx * dx + dy * dy)
        } else {
            None
        }
    });
    match (d1, d2) {
        (Some(a), Some(b)) if b < a => Some(1),
        (Some(_), _) => Some(0),
        (None, Some(_)) => Some(1),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready_player(x: f32) -> Player {
        let mut player = Player::new(480.0, 720.0);
        player.pos = Vec2::new(x, 300.0);
        player.invuln = 0.0;
        player
    }

    #[test]
    fn hit_index_respects_claimed_and_invulnerability() {
        let p1 = ready_player(100.0);
        let p2 = ready_player(300.0);
        assert_eq!(
            hit_index(p1.pos, 5.0, &p1, Some(&p2), [false, false]),
            Some(0)
        );
        assert_eq!(hit_index(p1.pos, 5.0, &p1, Some(&p2), [true, false]), None);
        assert_eq!(
            hit_index(p2.pos, 5.0, &p1, Some(&p2), [true, false]),
            Some(1)
        );

        let mut shielded = ready_player(100.0);
        shielded.invuln = 1.0;
        assert_eq!(
            hit_index(shielded.pos, 5.0, &shielded, None, [false, false]),
            None
        );
    }

    #[test]
    fn pickup_goes_to_the_closer_pilot() {
        let p1 = ready_player(100.0);
        let p2 = ready_player(112.0);
        let pickup = Vec2::new(110.0, 300.0);
        assert_eq!(pickup_index(pickup, &p1, Some(&p2)), Some(1));
        assert_eq!(pickup_index(pickup, &p1, None), Some(0));
    }

    #[test]
    fn frozen_pilot_cannot_claim_pickups() {
        let p1 = ready_player(100.0);
        let mut p2 = ready_player(112.0);
        let pickup = Vec2::new(110.0, 300.0);
        assert_eq!(pickup_index(pickup, &p1, Some(&p2)), Some(1));

        p2.lives = 0;
        p2.alive = false;
        assert_eq!(pickup_index(pickup, &p1, Some(&p2)), Some(0));
    }
}
