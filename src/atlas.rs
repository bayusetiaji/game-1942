use macroquad::prelude::*;

/// One cell of `assets/sprites.png`. Keep the generator in `src/bin/make_atlas.rs`
/// in sync when adding new sprites.
#[derive(Clone, Copy)]
pub enum Sprite {
    Player,
    PlayerGlow,
    BulletPlayer,
    BulletEnemy,
    Zero,
    Betty,
    Val,
    Particle,
    PickupPower,
    PickupShield,
    PickupSpeed,
    PickupLife,
    Boss0,
    Boss1,
    Boss2,
    Boss3,
    BossCore,
    Grass,
    Cloud0,
    Cloud1,
    Cloud2,
}

impl Sprite {
    fn cell(self) -> (u32, u32) {
        match self {
            Sprite::Player => (0, 0),
            Sprite::PlayerGlow => (1, 0),
            Sprite::BulletPlayer => (2, 0),
            Sprite::BulletEnemy => (3, 0),
            Sprite::Zero => (4, 0),
            Sprite::Betty => (5, 0),
            Sprite::Val => (6, 0),
            Sprite::Particle => (7, 0),
            Sprite::PickupPower => (0, 1),
            Sprite::PickupShield => (1, 1),
            Sprite::PickupSpeed => (2, 1),
            Sprite::PickupLife => (3, 1),
            Sprite::Boss0 => (4, 1),
            Sprite::BossCore => (5, 1),
            Sprite::Grass => (7, 1),
            Sprite::Boss1 => (0, 2),
            Sprite::Boss2 => (1, 2),
            Sprite::Boss3 => (2, 2),
            Sprite::Cloud0 => (3, 2),
            Sprite::Cloud1 => (4, 2),
            Sprite::Cloud2 => (5, 2),
        }
    }

    fn rect(self) -> Rect {
        let (col, row) = self.cell();
        Rect::new(col as f32 * 64.0, row as f32 * 64.0, 64.0, 64.0)
    }
}

pub struct Atlas {
    texture: Texture2D,
}

impl Atlas {
    /// Atlas is embedded into the binary, so the game works from any folder.
    pub fn new() -> Self {
        let texture =
            Texture2D::from_file_with_format(include_bytes!("../assets/sprites.png"), None);
        texture.set_filter(FilterMode::Nearest);
        Self { texture }
    }

    /// Draws one atlas cell centered at `pos`. `rot` is in degrees.
    pub fn draw(&self, sprite: Sprite, pos: Vec2, size: Vec2, rot: f32, tint: Color) {
        draw_texture_ex(
            &self.texture,
            pos.x - size.x * 0.5,
            pos.y - size.y * 0.5,
            tint,
            DrawTextureParams {
                source: Some(sprite.rect()),
                dest_size: Some(size),
                rotation: rot.to_radians(),
                ..Default::default()
            },
        );
    }
}
