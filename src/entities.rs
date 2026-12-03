use macroquad::prelude::*;

use crate::atlas::{Atlas, Sprite};
use crate::audio::{Audio, Sfx};
use crate::input::InputSnapshot;
use crate::util::{Rng, clamp, direction, rotate, with_alpha};

const LOOP_TIME: f32 = 0.42;
const LOOP_COOLDOWN: f32 = 1.5;

/// Who fired a friendly bullet. Enemy bullets have no owner. Keeping this on
/// the bullet itself is what makes the optional score race possible: a kill
/// is credited to the pilot who landed the last hit.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    P1,
    P2,
}

impl Owner {
    pub fn label(self) -> &'static str {
        match self {
            Owner::P1 => "P1",
            Owner::P2 => "P2",
        }
    }

    pub fn tint(self) -> Color {
        match self {
            Owner::P1 => Color::new(1.0, 1.0, 1.0, 1.0),
            Owner::P2 => Color::new(0.55, 0.85, 1.0, 1.0),
        }
    }
}

// ---------------------------------------------------------------------------
// Bullets
// ---------------------------------------------------------------------------

pub struct Bullet {
    pub pos: Vec2,
    pub vel: Vec2,
    pub radius: f32,
    pub friendly: bool,
    pub damage: u8,
    pub owner: Option<Owner>,
}

impl Bullet {
    pub fn player(pos: Vec2, vel: Vec2, owner: Owner) -> Self {
        Self {
            pos,
            vel,
            radius: 3.5,
            friendly: true,
            damage: 1,
            owner: Some(owner),
        }
    }

    pub fn enemy(pos: Vec2, vel: Vec2) -> Self {
        Self {
            pos,
            vel,
            radius: 4.0,
            friendly: false,
            damage: 1,
            owner: None,
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.pos.x += self.vel.x * dt;
        self.pos.y += self.vel.y * dt;
    }

    pub fn offscreen(&self, w: f32, h: f32) -> bool {
        self.pos.y < -40.0 || self.pos.y > h + 40.0 || self.pos.x < -40.0 || self.pos.x > w + 40.0
    }

    pub fn draw(&self, atlas: &Atlas) {
        let sprite = if self.friendly {
            Sprite::BulletPlayer
        } else {
            Sprite::BulletEnemy
        };
        let size = if self.friendly { 13.0 } else { 16.0 };
        let tint = self.owner.map_or(WHITE, Owner::tint);
        atlas.draw(sprite, self.pos, vec2(size, size), 0.0, tint);
    }
}

// ---------------------------------------------------------------------------
// Player
// ---------------------------------------------------------------------------

pub struct Player {
    pub pos: Vec2,
    pub speed: f32,
    pub power: u8,
    pub lives: u8,
    pub radius: f32,
    pub invuln: f32,
    pub loop_timer: f32,
    pub loop_cd: f32,
    pub shoot_cd: f32,
    pub respawn_timer: f32,
    pub alive: bool,
}

impl Player {
    pub fn new(w: f32, h: f32) -> Self {
        Self {
            pos: Vec2::new(w * 0.5, h - 70.0),
            speed: 250.0,
            power: 1,
            lives: 3,
            radius: 12.0,
            invuln: 1.5,
            loop_timer: 0.0,
            loop_cd: 0.0,
            shoot_cd: 0.0,
            respawn_timer: 0.0,
            alive: true,
        }
    }

    pub fn update(
        &mut self,
        dt: f32,
        w: f32,
        h: f32,
        input: InputSnapshot,
        owner: Owner,
        audio: &Audio,
        bullets: &mut Vec<Bullet>,
    ) {
        self.invuln = (self.invuln - dt).max(0.0);
        self.loop_cd = (self.loop_cd - dt).max(0.0);
        self.shoot_cd = (self.shoot_cd - dt).max(0.0);
        self.loop_timer = (self.loop_timer - dt).max(0.0);

        if !self.alive {
            self.respawn_timer -= dt;
            if self.respawn_timer <= 0.0 && self.lives > 0 {
                self.alive = true;
                // P2 respawns slightly to the side so the two ships never
                // stack exactly on top of each other in race mode.
                let spawn_x = if owner == Owner::P2 {
                    w * 0.5 + 28.0
                } else {
                    w * 0.5
                };
                self.pos = Vec2::new(spawn_x.min(w - self.radius), h - 70.0);
                self.invuln = 2.0;
            }
            return;
        }

        let mut mx = input.move_x;
        let mut my = input.move_y;
        // Keyboard diagonals are normalized like before; analog stick values
        // below full deflection keep their partial speed.
        let len = (mx * mx + my * my).sqrt();
        if len > 1.0 {
            mx /= len;
            my /= len;
        }
        let move_speed = if self.loop_timer > 0.0 {
            self.speed * 0.55
        } else {
            self.speed
        };
        self.pos.x = clamp(
            self.pos.x + mx * move_speed * dt,
            self.radius,
            w - self.radius,
        );
        self.pos.y = clamp(
            self.pos.y + my * move_speed * dt,
            self.radius + 24.0,
            h - self.radius,
        );

        if input.loop_pressed && self.loop_cd <= 0.0 && self.loop_timer <= 0.0 {
            self.loop_timer = LOOP_TIME;
            self.loop_cd = LOOP_COOLDOWN;
            self.invuln = self.invuln.max(LOOP_TIME + 0.2);
            audio.play(Sfx::Loop);
        }

        if input.fire && self.shoot_cd <= 0.0 {
            self.fire(bullets, owner);
            self.shoot_cd = 0.14;
            audio.play(Sfx::Shoot);
        }
    }

    fn fire(&self, bullets: &mut Vec<Bullet>, owner: Owner) {
        let x = self.pos.x;
        let y = self.pos.y - 16.0;
        let speed = 430.0;

        match self.power {
            1 => {
                bullets.push(Bullet::player(
                    Vec2::new(x, y),
                    Vec2::new(0.0, -speed),
                    owner,
                ));
            }
            2 => {
                for dx in [-6.0, 6.0] {
                    bullets.push(Bullet::player(
                        Vec2::new(x + dx, y),
                        Vec2::new(0.0, -speed),
                        owner,
                    ));
                }
            }
            _ => {
                for dx in [-7.0, 7.0] {
                    bullets.push(Bullet::player(
                        Vec2::new(x + dx, y),
                        Vec2::new(0.0, -speed),
                        owner,
                    ));
                }
                for side in [-1.0, 1.0] {
                    let dir = direction(Vec2::new(x, y), Vec2::new(x + side * 70.0, y - 100.0));
                    bullets.push(Bullet::player(
                        Vec2::new(x + side * 10.0, y),
                        Vec2::new(dir.x * speed, dir.y * speed),
                        owner,
                    ));
                }
            }
        }
    }

    /// A player can only take damage when flying and not protected. Enemy
    /// shots pass through an invulnerable ship so the other pilot can still be
    /// hit in race mode.
    pub fn can_be_hit(&self) -> bool {
        self.alive && self.invuln <= 0.0 && self.loop_timer <= 0.0
    }

    /// Returns true when the hit actually costs a life.
    pub fn hit(&mut self) -> bool {
        if !self.can_be_hit() {
            return false;
        }
        self.lives = self.lives.saturating_sub(1);
        self.alive = false;
        self.respawn_timer = 1.1;
        self.power = 1;
        true
    }

    pub fn draw(&self, atlas: &Atlas, owner: Owner) {
        if !self.alive {
            // A pilot with no lives left is frozen in place as a dark wreck.
            // A pilot who still has lives is mid-respawn and stays hidden.
            if self.lives == 0 {
                let base = owner.tint();
                let ghost = Color::new(base.r * 0.35, base.g * 0.38, base.b * 0.42, 0.5);
                atlas.draw(Sprite::Player, self.pos, vec2(42.0, 42.0), 0.0, ghost);
            }
            return;
        }
        let alpha = if self.invuln > 0.0 && (self.invuln * 10.0) as i32 % 2 == 0 {
            0.45
        } else {
            1.0
        };
        let rot = if self.loop_timer > 0.0 {
            (1.0 - self.loop_timer / LOOP_TIME) * 360.0
        } else {
            0.0
        };
        let base = owner.tint();
        let tint = Color::new(base.r, base.g, base.b, alpha);

        if self.loop_timer > 0.0 {
            atlas.draw(Sprite::PlayerGlow, self.pos, vec2(62.0, 62.0), 0.0, tint);
        }

        atlas.draw(Sprite::Player, self.pos, vec2(42.0, 42.0), rot, tint);

        if self.power > 1 {
            atlas.draw(
                Sprite::BulletPlayer,
                Vec2::new(self.pos.x - 11.0, self.pos.y + 9.0),
                vec2(9.0, 9.0),
                0.0,
                tint,
            );
            atlas.draw(
                Sprite::BulletPlayer,
                Vec2::new(self.pos.x + 11.0, self.pos.y + 9.0),
                vec2(9.0, 9.0),
                0.0,
                tint,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Enemies
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EnemyKind {
    Zero,
    Betty,
    Val,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pattern {
    Formation,
    Sine,
    Dive,
}

pub struct Enemy {
    pub pos: Vec2,
    pub kind: EnemyKind,
    pub hp: u8,
    pub radius: f32,
    pub score: u32,
    pub dead: bool,
    base_x: f32,
    age: f32,
    phase: f32,
    pattern: Pattern,
    sway_amp: f32,
    sway_freq: f32,
    drift_x: f32,
    dive_delay: f32,
    shoot_timer: f32,
    elite: bool,
}

impl Enemy {
    pub fn zero(x: f32, y: f32, phase: f32) -> Self {
        Self {
            pos: Vec2::new(x, y),
            kind: EnemyKind::Zero,
            hp: 1,
            radius: 13.0,
            score: 100,
            dead: false,
            base_x: x,
            age: 0.0,
            phase,
            pattern: Pattern::Formation,
            sway_amp: 16.0,
            sway_freq: 1.7,
            drift_x: 0.0,
            dive_delay: 0.0,
            shoot_timer: 1.2 + phase * 0.2,
            elite: false,
        }
    }

    pub fn betty(x: f32, y: f32, phase: f32) -> Self {
        Self {
            pos: Vec2::new(x, y),
            kind: EnemyKind::Betty,
            hp: 3,
            radius: 19.0,
            score: 300,
            dead: false,
            base_x: x,
            age: 0.0,
            phase,
            pattern: Pattern::Sine,
            sway_amp: 26.0,
            sway_freq: 0.9,
            drift_x: 0.0,
            dive_delay: 0.0,
            shoot_timer: 1.0 + phase * 0.1,
            elite: false,
        }
    }

    pub fn val(x: f32, y: f32, delay: f32) -> Self {
        Self {
            pos: Vec2::new(x, y),
            kind: EnemyKind::Val,
            hp: 1,
            radius: 12.0,
            score: 150,
            dead: false,
            base_x: x,
            age: 0.0,
            phase: 0.0,
            pattern: Pattern::Dive,
            sway_amp: 0.0,
            sway_freq: 0.0,
            drift_x: 0.0,
            dive_delay: delay,
            shoot_timer: 999.0,
            elite: false,
        }
    }

    /// Zero that enters from the side and drifts inward for pincer waves.
    pub fn flanker(x: f32, y: f32, dir: f32) -> Self {
        Self {
            pos: Vec2::new(x, y),
            kind: EnemyKind::Zero,
            hp: 2,
            radius: 14.0,
            score: 200,
            dead: false,
            base_x: x,
            age: 0.0,
            phase: 0.0,
            pattern: Pattern::Formation,
            sway_amp: 10.0,
            sway_freq: 1.2,
            drift_x: dir * 58.0,
            dive_delay: 0.0,
            shoot_timer: 1.0,
            elite: false,
        }
    }

    pub fn make_elite(&mut self) {
        if self.elite {
            return;
        }
        self.elite = true;
        self.hp = self.hp.saturating_add(2);
        self.radius += 2.0;
        self.score *= 2;
    }

    pub fn is_elite(&self) -> bool {
        self.elite
    }

    pub fn update(
        &mut self,
        dt: f32,
        scroll: f32,
        player: Vec2,
        h: f32,
        bullets: &mut Vec<Bullet>,
        rng: &mut Rng,
    ) {
        self.age += dt;
        self.base_x += self.drift_x * dt;

        match self.pattern {
            Pattern::Formation => {
                self.pos.y += scroll * dt;
                self.pos.x =
                    self.base_x + (self.age * self.sway_freq + self.phase).sin() * self.sway_amp;
            }
            Pattern::Sine => {
                self.pos.y += scroll * 0.8 * dt;
                self.pos.x =
                    self.base_x + (self.age * self.sway_freq + self.phase).sin() * self.sway_amp;
            }
            Pattern::Dive => {
                if self.dive_delay > 0.0 {
                    self.dive_delay -= dt;
                    self.pos.y += scroll * 0.45 * dt;
                } else {
                    let dir = direction(self.pos, Vec2::new(player.x, h + 60.0));
                    self.pos.x += dir.x * 215.0 * dt;
                    self.pos.y += dir.y * 215.0 * dt;
                }
            }
        }

        self.shoot_timer -= dt;
        if self.shoot_timer <= 0.0 {
            if self.kind != EnemyKind::Val && self.pos.y > 8.0 && self.pos.y < h * 0.72 {
                self.fire(player, bullets, rng);
            }
            self.shoot_timer = match self.kind {
                EnemyKind::Zero => rng.range(1.8, 3.0),
                EnemyKind::Betty => rng.range(1.0, 1.7),
                EnemyKind::Val => 999.0,
            };
        }
    }

    fn fire(&self, player: Vec2, bullets: &mut Vec<Bullet>, rng: &mut Rng) {
        let speed = rng.range(155.0, 185.0);
        let dir = direction(self.pos, player);
        if self.kind == EnemyKind::Betty {
            for deg in [-20.0, 0.0, 20.0] {
                let d = rotate(dir, deg);
                bullets.push(Bullet::enemy(self.pos, Vec2::new(d.x * speed, d.y * speed)));
            }
        } else {
            bullets.push(Bullet::enemy(
                self.pos,
                Vec2::new(dir.x * speed, dir.y * speed),
            ));
        }
    }

    pub fn draw(&self, atlas: &Atlas) {
        let (sprite, size) = match self.kind {
            EnemyKind::Zero => (Sprite::Zero, 36.0),
            EnemyKind::Betty => (Sprite::Betty, 48.0),
            EnemyKind::Val => (Sprite::Val, 34.0),
        };
        let size = if self.elite { size + 4.0 } else { size };
        let tint = if self.elite {
            Color::new(1.0, 0.82, 0.35, 1.0)
        } else {
            WHITE
        };
        atlas.draw(sprite, self.pos, vec2(size, size), 0.0, tint);
    }
}

// ---------------------------------------------------------------------------
// Pickups
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub enum PickupKind {
    Power,
    Shield,
    Speed,
    Life,
}

pub struct Pickup {
    pub pos: Vec2,
    pub kind: PickupKind,
    taken: bool,
}

impl Pickup {
    pub fn new(pos: Vec2, kind: PickupKind) -> Self {
        Self {
            pos,
            kind,
            taken: false,
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.pos.y += 85.0 * dt;
    }

    pub fn is_taken(&self) -> bool {
        self.taken
    }

    pub fn take(&mut self) {
        self.taken = true;
    }

    pub fn draw(&self, atlas: &Atlas) {
        let sprite = match self.kind {
            PickupKind::Power => Sprite::PickupPower,
            PickupKind::Shield => Sprite::PickupShield,
            PickupKind::Speed => Sprite::PickupSpeed,
            PickupKind::Life => Sprite::PickupLife,
        };
        atlas.draw(sprite, self.pos, vec2(30.0, 30.0), 0.0, WHITE);
    }
}

// ---------------------------------------------------------------------------
// Particles
// ---------------------------------------------------------------------------

pub struct Particle {
    pub pos: Vec2,
    vel: Vec2,
    life: f32,
    max_life: f32,
    size: f32,
    color: Color,
}

impl Particle {
    fn new(pos: Vec2, vel: Vec2, life: f32, size: f32, color: Color) -> Self {
        Self {
            pos,
            vel,
            life,
            max_life: life,
            size,
            color,
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.pos.x += self.vel.x * dt;
        self.pos.y += self.vel.y * dt;
        let damping = (1.0 - 1.8 * dt).max(0.0);
        self.vel.x *= damping;
        self.vel.y *= damping;
        self.life -= dt;
    }

    pub fn is_alive(&self) -> bool {
        self.life > 0.0
    }

    pub fn draw(&self, atlas: &Atlas) {
        let a = clamp(self.life / self.max_life, 0.0, 1.0);
        let size = self.size * 4.5 * (0.4 + 0.6 * a);
        atlas.draw(
            Sprite::Particle,
            self.pos,
            vec2(size, size),
            0.0,
            with_alpha(self.color, a),
        );
    }
}

pub fn burst(
    particles: &mut Vec<Particle>,
    rng: &mut Rng,
    pos: Vec2,
    count: usize,
    color: Color,
    speed: f32,
) {
    for _ in 0..count {
        let angle = rng.range(0.0, std::f32::consts::TAU);
        let spd = rng.range(speed * 0.25, speed);
        let vel = Vec2::new(angle.cos() * spd, angle.sin() * spd);
        particles.push(Particle::new(
            pos,
            vel,
            rng.range(0.25, 0.65),
            rng.range(2.5, 5.5),
            color,
        ));
    }
}

// ---------------------------------------------------------------------------
// Boss
// ---------------------------------------------------------------------------

/// Four distinct bosses, cycling by stage. Each has its own sprite, HP,
/// movement speed and attack rotation.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BossKind {
    Ironclad,
    SkyFortress,
    Serpent,
    Leviathan,
}

impl BossKind {
    fn for_stage(stage: u32) -> Self {
        match (stage.max(1) - 1) % 4 {
            0 => BossKind::Ironclad,
            1 => BossKind::SkyFortress,
            2 => BossKind::Serpent,
            _ => BossKind::Leviathan,
        }
    }

    fn name(self) -> &'static str {
        match self {
            BossKind::Ironclad => "IRONCLAD",
            BossKind::SkyFortress => "SKY FORTRESS",
            BossKind::Serpent => "SERPENT",
            BossKind::Leviathan => "LEVIATHAN",
        }
    }

    fn sprite(self) -> Sprite {
        match self {
            BossKind::Ironclad => Sprite::Boss0,
            BossKind::SkyFortress => Sprite::Boss1,
            BossKind::Serpent => Sprite::Boss2,
            BossKind::Leviathan => Sprite::Boss3,
        }
    }

    fn core_tint(self) -> Color {
        match self {
            BossKind::Ironclad => WHITE,
            BossKind::SkyFortress => Color::new(0.55, 1.0, 1.0, 1.0),
            BossKind::Serpent => Color::new(0.7, 1.0, 0.6, 1.0),
            BossKind::Leviathan => Color::new(1.0, 0.72, 0.5, 1.0),
        }
    }

    fn hp(self, stage: u32) -> u8 {
        let base = match self {
            BossKind::Ironclad => 34,
            BossKind::SkyFortress => 42,
            BossKind::Serpent => 48,
            BossKind::Leviathan => 56,
        };
        let bonus = ((stage.max(1) - 1) / 4) * 8;
        (base + bonus).min(u8::MAX as u32) as u8
    }

    fn radius(self) -> f32 {
        match self {
            BossKind::Ironclad => 38.0,
            BossKind::SkyFortress => 40.0,
            BossKind::Serpent => 36.0,
            BossKind::Leviathan => 42.0,
        }
    }

    fn speed(self) -> f32 {
        match self {
            BossKind::Ironclad => 78.0,
            BossKind::SkyFortress => 62.0,
            BossKind::Serpent => 96.0,
            BossKind::Leviathan => 70.0,
        }
    }

    fn phase_time(self) -> f32 {
        match self {
            BossKind::Ironclad => 3.0,
            BossKind::SkyFortress => 2.6,
            BossKind::Serpent => 2.0,
            BossKind::Leviathan => 2.3,
        }
    }

    fn fire_interval(self) -> (f32, f32) {
        match self {
            BossKind::Ironclad => (0.55, 0.85),
            BossKind::SkyFortress => (0.6, 0.95),
            BossKind::Serpent => (0.42, 0.65),
            BossKind::Leviathan => (0.5, 0.75),
        }
    }
}

pub struct Boss {
    pub pos: Vec2,
    pub hp: u8,
    pub max_hp: u8,
    pub radius: f32,
    pub kind: BossKind,
    age: f32,
    dir: f32,
    entering: bool,
    shoot_timer: f32,
    enraged: bool,
}

impl Boss {
    pub fn new(w: f32, stage: u32) -> Self {
        let kind = BossKind::for_stage(stage);
        let hp = kind.hp(stage);
        Self {
            pos: Vec2::new(w * 0.5, -80.0),
            hp,
            max_hp: hp,
            radius: kind.radius(),
            kind,
            age: 0.0,
            dir: 1.0,
            entering: true,
            shoot_timer: 1.0,
            enraged: false,
        }
    }

    pub fn name(&self) -> &'static str {
        self.kind.name()
    }

    /// Flips once when the boss drops to half health.
    pub fn check_enrage(&mut self) -> bool {
        if self.enraged || self.hp == 0 {
            return false;
        }
        if self.hp <= self.max_hp / 2 {
            self.enraged = true;
            return true;
        }
        false
    }

    fn fire_fan(&self, bullets: &mut Vec<Bullet>, count: u32, spread: f32, speed: f32) {
        let half = (count - 1) as f32 * 0.5;
        for i in 0..count {
            let d = rotate(Vec2::new(0.0, 1.0), (i as f32 - half) * spread);
            bullets.push(Bullet::enemy(self.pos, Vec2::new(d.x * speed, d.y * speed)));
        }
    }

    fn fire_ring(&self, bullets: &mut Vec<Bullet>, count: u32, speed: f32, offset: f32) {
        for i in 0..count {
            let d = rotate(
                Vec2::new(0.0, 1.0),
                offset + i as f32 * 360.0 / count as f32,
            );
            bullets.push(Bullet::enemy(self.pos, Vec2::new(d.x * speed, d.y * speed)));
        }
    }

    fn fire_spiral(&self, bullets: &mut Vec<Bullet>, count: u32, speed: f32) {
        let spin = self.age * 70.0;
        for i in 0..count {
            let d = rotate(Vec2::new(0.0, 1.0), spin + i as f32 * 360.0 / count as f32);
            bullets.push(Bullet::enemy(self.pos, Vec2::new(d.x * speed, d.y * speed)));
        }
    }

    fn fire_aimed(
        &self,
        bullets: &mut Vec<Bullet>,
        player: Vec2,
        count: u32,
        spread: f32,
        speed: f32,
        rng: &mut Rng,
    ) {
        let base = direction(self.pos, player);
        let half = (count - 1) as f32 * 0.5;
        for i in 0..count {
            let d = rotate(base, (i as f32 - half) * spread + rng.range(-3.0, 3.0));
            bullets.push(Bullet::enemy(self.pos, Vec2::new(d.x * speed, d.y * speed)));
        }
    }

    pub fn update(
        &mut self,
        dt: f32,
        w: f32,
        player: Vec2,
        bullets: &mut Vec<Bullet>,
        rng: &mut Rng,
    ) {
        self.age += dt;
        if self.entering {
            self.pos.y += 55.0 * dt;
            if self.pos.y >= 100.0 {
                self.pos.y = 100.0;
                self.entering = false;
            }
            return;
        }

        let speed = self.kind.speed() * if self.enraged { 1.35 } else { 1.0 };
        self.pos.x += self.dir * speed * dt;
        if self.pos.x > w - 60.0 {
            self.pos.x = w - 60.0;
            self.dir = -1.0;
        } else if self.pos.x < 60.0 {
            self.pos.x = 60.0;
            self.dir = 1.0;
        }

        self.shoot_timer -= dt;
        if self.shoot_timer <= 0.0 {
            let phase_time = self.kind.phase_time() * if self.enraged { 0.7 } else { 1.0 };
            let phase = (self.age / phase_time) as u8 % 4;
            if self.enraged {
                match phase {
                    0 => self.fire_ring(bullets, 12, 165.0, self.age * 45.0),
                    1 => self.fire_aimed(bullets, player, 4, 14.0, 220.0, rng),
                    2 => self.fire_spiral(bullets, 10, 170.0),
                    _ => self.fire_fan(bullets, 9, 11.0, 190.0),
                }
            } else {
                match self.kind {
                    BossKind::Ironclad => match phase {
                        0 => self.fire_fan(bullets, 5, 17.0, 165.0),
                        1 => self.fire_aimed(bullets, player, 2, 24.0, 190.0, rng),
                        2 => self.fire_ring(bullets, 8, 145.0, 0.0),
                        _ => self.fire_fan(bullets, 5, 17.0, 165.0),
                    },
                    BossKind::SkyFortress => match phase {
                        0 => self.fire_fan(bullets, 7, 13.0, 150.0),
                        1 => self.fire_aimed(bullets, player, 3, 16.0, 205.0, rng),
                        2 => self.fire_ring(bullets, 12, 130.0, 15.0),
                        _ => self.fire_aimed(bullets, player, 2, 10.0, 220.0, rng),
                    },
                    BossKind::Serpent => match phase {
                        0 => self.fire_spiral(bullets, 6, 160.0),
                        1 => self.fire_aimed(bullets, player, 2, 20.0, 210.0, rng),
                        2 => self.fire_fan(bullets, 5, 22.0, 170.0),
                        _ => self.fire_spiral(bullets, 8, 145.0),
                    },
                    BossKind::Leviathan => match phase {
                        0 => self.fire_ring(bullets, 10, 135.0, 0.0),
                        1 => self.fire_fan(bullets, 9, 12.0, 175.0),
                        2 => self.fire_spiral(bullets, 10, 150.0),
                        _ => self.fire_aimed(bullets, player, 4, 14.0, 215.0, rng),
                    },
                }
            }
            let (lo, hi) = self.kind.fire_interval();
            let scale = if self.enraged { 0.75 } else { 1.0 };
            self.shoot_timer = rng.range(lo * scale, hi * scale);
        }
    }

    pub fn draw(&self, atlas: &Atlas) {
        let pulse = 0.5 + 0.5 * (self.age * 6.0).sin();
        let size = 100.0;
        atlas.draw(self.kind.sprite(), self.pos, vec2(size, size), 0.0, WHITE);
        let core_tint = if self.enraged {
            Color::new(1.0, 0.38, 0.22, 1.0)
        } else {
            self.kind.core_tint()
        };
        atlas.draw(
            Sprite::BossCore,
            self.pos,
            vec2(30.0 + pulse * 7.0, 30.0 + pulse * 7.0),
            0.0,
            core_tint,
        );
    }
}
