mod atlas;
mod audio;
mod entities;
mod game;
mod input;
mod text;
mod util;

use macroquad::prelude::*;

use atlas::Atlas;
use audio::Audio;
use game::Game;
use input::GameInput;
use text::TextStyle;

fn window_conf() -> Conf {
    Conf {
        window_title: "1942 - Rust".to_string(),
        window_width: 480,
        window_height: 720,
        window_resizable: false,
        high_dpi: false,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let atlas = Atlas::new();
    let audio = Audio::load().await;
    let text = TextStyle::new();
    let input = GameInput::new();
    let mut game = Game::new(atlas, audio, text, input);

    loop {
        let dt = get_frame_time().min(1.0 / 30.0);
        game.update(dt);
        game.draw();
        next_frame().await;
    }
}
