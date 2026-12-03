use macroquad::prelude::*;

/// Small helper for the overlay text. Headings use a bundled arcade font
/// (`Press Start 2P`, SIL OFL) so they stay crisp at large sizes, while the HUD
/// keeps macroquad's compact default font.
pub struct TextStyle {
    arcade: Font,
}

impl TextStyle {
    pub fn new() -> Self {
        let arcade =
            load_ttf_font_from_bytes(include_bytes!("../assets/fonts/PressStart2P-Regular.ttf"))
                .expect("cannot load embedded arcade font");
        Self { arcade }
    }

    /// Draws `text` horizontally centered on `cx`, with `y` as the **top** of
    /// the glyphs (macroquad normally treats `y` as the baseline, which makes
    /// text creep upward into panel borders). A dark shadow keeps it readable
    /// over explosions and the moving sea.
    /// Like `centered`, but `cy` is the vertical centre of the glyphs. Used
    /// for menu labels that sit inside a box.
    pub fn centered_middle(&self, text: &str, cx: f32, cy: f32, size: u16, color: Color) {
        let dims = measure_text(text, Some(&self.arcade), size, 1.0);
        self.centered(text, cx, cy - dims.height * 0.5, size, color);
    }

    pub fn centered(&self, text: &str, cx: f32, y: f32, size: u16, color: Color) {
        let dims = measure_text(text, Some(&self.arcade), size, 1.0);
        let x = cx - dims.width * 0.5;
        let baseline = y + dims.offset_y;
        let params = TextParams {
            font: Some(&self.arcade),
            font_size: size,
            ..Default::default()
        };
        draw_text_ex(
            text,
            x + 2.0,
            baseline + 2.0,
            TextParams {
                color: Color::new(0.0, 0.0, 0.0, 0.7 * color.a),
                ..params.clone()
            },
        );
        draw_text_ex(text, x, baseline, TextParams { color, ..params });
    }
}
