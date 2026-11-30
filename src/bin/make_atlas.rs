//! Generates `assets/sprites.png`, a small grid atlas used by the game.
//!
//! Run with: `cargo run --bin make_atlas`
//! The game loads the PNG at runtime, so you can replace the art without
//! touching the Rust code (keep the same 64x64 cell layout).

use image::{Rgba, RgbaImage};

const W: u32 = 512;
const H: u32 = 192;
const CELL: i32 = 64;

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba<u8> {
    Rgba([r, g, b, a])
}

fn put(img: &mut RgbaImage, x: i32, y: i32, color: Rgba<u8>) {
    if x >= 0 && y >= 0 && (x as u32) < W && (y as u32) < H {
        img.put_pixel(x as u32, y as u32, color);
    }
}

fn fill_rect(img: &mut RgbaImage, x0: i32, y0: i32, x1: i32, y1: i32, color: Rgba<u8>) {
    for y in y0..=y1 {
        for x in x0..=x1 {
            put(img, x, y, color);
        }
    }
}

fn stroke_rect(img: &mut RgbaImage, x0: i32, y0: i32, x1: i32, y1: i32, color: Rgba<u8>) {
    fill_rect(img, x0, y0, x1, y0, color);
    fill_rect(img, x0, y1, x1, y1, color);
    fill_rect(img, x0, y0, x0, y1, color);
    fill_rect(img, x1, y0, x1, y1, color);
}

fn fill_circle(img: &mut RgbaImage, cx: i32, cy: i32, r: i32, color: Rgba<u8>) {
    let rr = (r * r) as f32;
    for y in cy - r..=cy + r {
        for x in cx - r..=cx + r {
            let dx = (x - cx) as f32;
            let dy = (y - cy) as f32;
            if dx * dx + dy * dy <= rr {
                put(img, x, y, color);
            }
        }
    }
}

/// Circle with alpha fading towards the edge (used for glows and particles).
fn fill_circle_soft(img: &mut RgbaImage, cx: i32, cy: i32, r: i32, color: Rgba<u8>) {
    for y in cy - r..=cy + r {
        for x in cx - r..=cx + r {
            let dx = (x - cx) as f32;
            let dy = (y - cy) as f32;
            let d = (dx * dx + dy * dy).sqrt();
            if d <= r as f32 {
                let a = (color.0[3] as f32 * (1.0 - d / r as f32)) as u8;
                put(img, x, y, rgba(color.0[0], color.0[1], color.0[2], a));
            }
        }
    }
}

fn fill_ellipse(img: &mut RgbaImage, cx: i32, cy: i32, rx: i32, ry: i32, color: Rgba<u8>) {
    for y in cy - ry..=cy + ry {
        for x in cx - rx..=cx + rx {
            let dx = (x - cx) as f32 / rx as f32;
            let dy = (y - cy) as f32 / ry as f32;
            if dx * dx + dy * dy <= 1.0 {
                put(img, x, y, color);
            }
        }
    }
}

fn edge(a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> f32 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}

fn fill_triangle(
    img: &mut RgbaImage,
    a: (f32, f32),
    b: (f32, f32),
    c: (f32, f32),
    color: Rgba<u8>,
) {
    let min_x = a.0.min(b.0).min(c.0).floor() as i32;
    let max_x = a.0.max(b.0).max(c.0).ceil() as i32;
    let min_y = a.1.min(b.1).min(c.1).floor() as i32;
    let max_y = a.1.max(b.1).max(c.1).ceil() as i32;
    let area = edge(a, b, c);
    if area.abs() < 0.0001 {
        return;
    }
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            let w0 = edge(b, c, p) / area;
            let w1 = edge(c, a, p) / area;
            let w2 = edge(a, b, p) / area;
            let inside =
                (w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0) || (w0 <= 0.0 && w1 <= 0.0 && w2 <= 0.0);
            if inside {
                put(img, x, y, color);
            }
        }
    }
}

fn fill_polygon(img: &mut RgbaImage, pts: &[(f32, f32)], color: Rgba<u8>) {
    for i in 1..pts.len() - 1 {
        fill_triangle(img, pts[0], pts[i], pts[i + 1], color);
    }
}

fn fill_poly(
    img: &mut RgbaImage,
    center: (i32, i32),
    radius: i32,
    sides: usize,
    rotation: f32,
    color: Rgba<u8>,
) {
    let mut pts = Vec::new();
    for i in 0..sides {
        let a = rotation + i as f32 * std::f32::consts::TAU / sides as f32;
        pts.push((
            center.0 as f32 + a.cos() * radius as f32,
            center.1 as f32 + a.sin() * radius as f32,
        ));
    }
    for i in 1..sides - 1 {
        fill_triangle(img, pts[0], pts[i], pts[i + 1], color);
    }
}

fn center(col: i32, row: i32) -> (i32, i32) {
    (col * CELL + CELL / 2, row * CELL + CELL / 2)
}

/// Top-down P-51 Mustang-inspired player ship: straight wings, bubble canopy,
/// silver airframe, red spinner / wingtips / tail.
fn draw_player(img: &mut RgbaImage) {
    let (cx, cy) = center(0, 0);
    let p = |dx: f32, dy: f32| (cx as f32 + dx, cy as f32 + dy);

    let metal_dark = rgba(104, 118, 128, 255);
    let metal = rgba(186, 198, 208, 255);
    let metal_light = rgba(232, 238, 242, 255);
    let red = rgba(198, 54, 50, 255);
    let red_dark = rgba(128, 30, 30, 255);
    let olive = rgba(62, 78, 58, 255);
    let glass = rgba(36, 66, 86, 255);
    let glass_hi = rgba(132, 196, 224, 255);

    // Spinning propeller blur behind the nose.
    fill_rect(
        img,
        cx - 19,
        cy - 30,
        cx + 19,
        cy - 29,
        rgba(70, 78, 86, 170),
    );
    fill_circle(img, cx, cy - 30, 3, metal_dark);

    // Straight laminar wings with rounded-ish tips.
    fill_polygon(
        img,
        &[
            p(-29.0, -7.0),
            p(29.0, -7.0),
            p(31.0, -2.0),
            p(29.0, 5.0),
            p(-29.0, 5.0),
            p(-31.0, -2.0),
        ],
        metal_dark,
    );
    fill_polygon(
        img,
        &[
            p(-27.0, -5.0),
            p(27.0, -5.0),
            p(29.0, -1.0),
            p(27.0, 3.0),
            p(-27.0, 3.0),
            p(-29.0, -1.0),
        ],
        metal_light,
    );
    fill_polygon(
        img,
        &[p(-8.0, -5.0), p(8.0, -5.0), p(8.0, 3.0), p(-8.0, 3.0)],
        metal,
    );
    fill_polygon(
        img,
        &[p(-31.0, -2.0), p(-27.0, -5.0), p(-26.0, 3.0), p(-30.0, 1.0)],
        red,
    );
    fill_polygon(
        img,
        &[p(31.0, -2.0), p(27.0, -5.0), p(26.0, 3.0), p(30.0, 1.0)],
        red,
    );

    // Fuselage.
    fill_polygon(
        img,
        &[
            p(-5.0, -27.0),
            p(5.0, -27.0),
            p(8.0, -16.0),
            p(8.0, 4.0),
            p(6.0, 20.0),
            p(4.0, 27.0),
            p(-4.0, 27.0),
            p(-6.0, 20.0),
            p(-8.0, 4.0),
            p(-8.0, -16.0),
        ],
        metal_dark,
    );
    fill_polygon(
        img,
        &[
            p(-4.0, -25.0),
            p(4.0, -25.0),
            p(6.0, -15.0),
            p(6.0, 3.0),
            p(4.0, 19.0),
            p(3.0, 25.0),
            p(-3.0, 25.0),
            p(-4.0, 19.0),
            p(-6.0, 3.0),
            p(-6.0, -15.0),
        ],
        metal,
    );
    fill_polygon(
        img,
        &[p(-4.0, -24.0), p(4.0, -24.0), p(5.0, -15.0), p(-5.0, -15.0)],
        olive,
    );

    // Red spinner and bubble canopy.
    fill_circle(img, cx, cy - 26, 4, red);
    fill_circle(img, cx, cy - 26, 2, red_dark);
    fill_ellipse(img, cx, cy - 8, 6, 10, metal_dark);
    fill_ellipse(img, cx, cy - 8, 5, 8, glass);
    fill_ellipse(img, cx - 2, cy - 11, 2, 4, glass_hi);

    // Red tailplane + exhaust stacks.
    fill_polygon(
        img,
        &[
            p(-15.0, 20.0),
            p(15.0, 20.0),
            p(17.0, 24.0),
            p(15.0, 28.0),
            p(-15.0, 28.0),
            p(-17.0, 24.0),
        ],
        red_dark,
    );
    fill_polygon(
        img,
        &[
            p(-13.0, 21.0),
            p(13.0, 21.0),
            p(14.0, 24.0),
            p(13.0, 26.0),
            p(-13.0, 26.0),
            p(-14.0, 24.0),
        ],
        red,
    );
    fill_rect(img, cx - 9, cy + 4, cx - 6, cy + 6, metal_dark);
    fill_rect(img, cx + 6, cy + 4, cx + 9, cy + 6, metal_dark);
}

fn draw_player_glow(img: &mut RgbaImage) {
    let (cx, cy) = center(1, 0);
    fill_circle_soft(img, cx, cy, 29, rgba(255, 240, 120, 110));
}

fn draw_bullet_player(img: &mut RgbaImage) {
    let (cx, cy) = center(2, 0);
    fill_circle_soft(img, cx, cy, 8, rgba(255, 232, 90, 255));
    fill_circle(img, cx, cy, 4, rgba(255, 246, 170, 255));
    fill_circle(img, cx, cy, 2, rgba(255, 255, 255, 255));
}

fn draw_bullet_enemy(img: &mut RgbaImage) {
    let (cx, cy) = center(3, 0);
    fill_circle_soft(img, cx, cy, 9, rgba(255, 92, 58, 255));
    fill_circle(img, cx, cy, 5, rgba(255, 150, 80, 255));
    fill_circle(img, cx, cy, 2, rgba(255, 240, 210, 255));
}

/// A6M Zero-inspired fighter: silver airframe, olive wings, red sun roundels.
fn draw_zero(img: &mut RgbaImage) {
    let (cx, cy) = center(4, 0);
    let p = |dx: f32, dy: f32| (cx as f32 + dx, cy as f32 + dy);
    let olive = rgba(88, 102, 84, 255);
    let olive_light = rgba(126, 142, 116, 255);
    let metal = rgba(188, 194, 186, 255);
    let red = rgba(206, 58, 46, 255);
    let glass = rgba(38, 58, 70, 255);
    let glass_hi = rgba(140, 194, 214, 255);

    // Enemies point down: nose at +y, tail at -y.
    fill_polygon(
        img,
        &[p(-28.0, -2.0), p(28.0, -2.0), p(26.0, 6.0), p(-26.0, 6.0)],
        olive,
    );
    fill_polygon(
        img,
        &[p(-26.0, 0.0), p(26.0, 0.0), p(25.0, 4.0), p(-25.0, 4.0)],
        olive_light,
    );
    fill_circle(img, cx - 18, cy + 2, 4, red);
    fill_circle(img, cx + 18, cy + 2, 4, red);
    fill_polygon(
        img,
        &[
            p(-13.0, -20.0),
            p(13.0, -20.0),
            p(12.0, -15.0),
            p(-12.0, -15.0),
        ],
        olive,
    );
    fill_polygon(
        img,
        &[
            p(-6.0, -22.0),
            p(6.0, -22.0),
            p(7.0, -6.0),
            p(6.0, 16.0),
            p(3.0, 25.0),
            p(-3.0, 25.0),
            p(-6.0, 16.0),
            p(-7.0, -6.0),
        ],
        metal,
    );
    fill_ellipse(img, cx, cy - 7, 5, 8, glass);
    fill_ellipse(img, cx - 1, cy - 10, 2, 3, glass_hi);
    fill_circle(img, cx, cy + 24, 3, olive);
}

/// G4M Betty-inspired twin-engine bomber: olive drab, orange prop hubs.
fn draw_betty(img: &mut RgbaImage) {
    let (cx, cy) = center(5, 0);
    let p = |dx: f32, dy: f32| (cx as f32 + dx, cy as f32 + dy);
    let olive = rgba(84, 98, 68, 255);
    let olive_light = rgba(116, 130, 92, 255);
    let metal = rgba(152, 158, 144, 255);
    let orange = rgba(248, 148, 68, 255);
    let dark = rgba(48, 58, 42, 255);
    let glass = rgba(40, 62, 74, 255);

    fill_polygon(
        img,
        &[p(-30.0, -3.0), p(30.0, -3.0), p(29.0, 5.0), p(-29.0, 5.0)],
        olive,
    );
    fill_polygon(
        img,
        &[p(-28.0, -1.0), p(28.0, -1.0), p(27.0, 3.0), p(-27.0, 3.0)],
        olive_light,
    );
    for dx in [-19, 19] {
        let ex = cx + dx;
        fill_circle(img, ex, cy + 1, 6, dark);
        fill_circle(img, ex, cy + 1, 3, orange);
    }
    fill_polygon(
        img,
        &[
            p(-16.0, -22.0),
            p(16.0, -22.0),
            p(14.0, -16.0),
            p(-14.0, -16.0),
        ],
        olive,
    );
    fill_polygon(
        img,
        &[
            p(-7.0, -25.0),
            p(7.0, -25.0),
            p(8.0, -8.0),
            p(7.0, 14.0),
            p(4.0, 26.0),
            p(-4.0, 26.0),
            p(-7.0, 14.0),
            p(-8.0, -8.0),
        ],
        metal,
    );
    fill_ellipse(img, cx, cy + 17, 5, 7, glass);
    fill_circle(img, cx, cy - 6, 4, dark);
}

/// D3A Val-inspired dive bomber: yellow wings, red roundels, red tail.
fn draw_val(img: &mut RgbaImage) {
    let (cx, cy) = center(6, 0);
    let p = |dx: f32, dy: f32| (cx as f32 + dx, cy as f32 + dy);
    let yellow = rgba(196, 156, 72, 255);
    let yellow_light = rgba(228, 194, 108, 255);
    let red = rgba(206, 56, 44, 255);
    let metal = rgba(178, 182, 170, 255);
    let glass = rgba(38, 58, 70, 255);
    let dark = rgba(72, 62, 44, 255);

    fill_polygon(
        img,
        &[
            p(-25.0, -3.0),
            p(25.0, -3.0),
            p(27.0, 2.0),
            p(25.0, 7.0),
            p(-25.0, 7.0),
            p(-27.0, 2.0),
        ],
        yellow,
    );
    fill_polygon(
        img,
        &[
            p(-23.0, -1.0),
            p(23.0, -1.0),
            p(24.0, 2.0),
            p(23.0, 5.0),
            p(-23.0, 5.0),
            p(-24.0, 2.0),
        ],
        yellow_light,
    );
    fill_circle(img, cx - 16, cy + 2, 4, red);
    fill_circle(img, cx + 16, cy + 2, 4, red);
    fill_polygon(
        img,
        &[
            p(-12.0, -21.0),
            p(12.0, -21.0),
            p(11.0, -16.0),
            p(-11.0, -16.0),
        ],
        red,
    );
    fill_polygon(
        img,
        &[
            p(-5.0, -24.0),
            p(5.0, -24.0),
            p(6.0, -8.0),
            p(5.0, 15.0),
            p(3.0, 26.0),
            p(-3.0, 26.0),
            p(-5.0, 15.0),
            p(-6.0, -8.0),
        ],
        metal,
    );
    fill_polygon(
        img,
        &[p(-5.0, -18.0), p(5.0, -18.0), p(5.0, -8.0), p(-5.0, -8.0)],
        red,
    );
    fill_ellipse(img, cx, cy - 6, 4, 7, glass);
    fill_rect(img, cx - 1, cy + 8, cx + 1, cy + 14, dark);
}

fn draw_particle(img: &mut RgbaImage) {
    let (cx, cy) = center(7, 0);
    fill_circle_soft(img, cx, cy, 13, rgba(255, 255, 255, 255));
}

fn pickup_base(img: &mut RgbaImage, col: i32, color: Rgba<u8>) -> (i32, i32) {
    let (cx, cy) = center(col, 1);
    fill_rect(img, cx - 13, cy - 13, cx + 13, cy + 13, color);
    stroke_rect(
        img,
        cx - 13,
        cy - 13,
        cx + 13,
        cy + 13,
        rgba(30, 26, 38, 255),
    );
    stroke_rect(
        img,
        cx - 11,
        cy - 11,
        cx + 11,
        cy + 11,
        rgba(255, 255, 255, 150),
    );
    (cx, cy)
}

fn draw_pickup_power(img: &mut RgbaImage) {
    let (cx, cy) = pickup_base(img, 0, rgba(250, 205, 48, 255));
    for dy in [-8, 0, 8] {
        fill_circle(img, cx, cy + dy, 3, rgba(255, 255, 240, 255));
    }
}

fn draw_pickup_shield(img: &mut RgbaImage) {
    let (cx, cy) = pickup_base(img, 1, rgba(70, 208, 236, 255));
    fill_circle(img, cx, cy, 9, rgba(24, 86, 110, 255));
    fill_circle(img, cx, cy, 6, rgba(130, 240, 255, 255));
    fill_circle(img, cx, cy, 3, rgba(24, 86, 110, 255));
}

fn draw_pickup_speed(img: &mut RgbaImage) {
    let (cx, cy) = pickup_base(img, 2, rgba(86, 224, 112, 255));
    fill_triangle(
        img,
        (cx as f32, (cy - 11) as f32),
        ((cx - 9) as f32, (cy + 2) as f32),
        ((cx + 9) as f32, (cy + 2) as f32),
        rgba(240, 255, 240, 255),
    );
    fill_triangle(
        img,
        (cx as f32, (cy - 2) as f32),
        ((cx - 9) as f32, (cy + 11) as f32),
        ((cx + 9) as f32, (cy + 11) as f32),
        rgba(210, 250, 215, 255),
    );
}

fn draw_pickup_life(img: &mut RgbaImage) {
    let (cx, cy) = pickup_base(img, 3, rgba(248, 112, 158, 255));
    fill_circle(img, cx - 5, cy - 4, 5, rgba(255, 225, 238, 255));
    fill_circle(img, cx + 5, cy - 4, 5, rgba(255, 225, 238, 255));
    fill_triangle(
        img,
        ((cx - 10) as f32, (cy - 1) as f32),
        ((cx + 10) as f32, (cy - 1) as f32),
        (cx as f32, (cy + 11) as f32),
        rgba(255, 225, 238, 255),
    );
}

/// Stage 1 boss: purple ironclad with red side pods.
fn draw_boss0(img: &mut RgbaImage) {
    let (cx, cy) = center(4, 1);
    fill_poly(img, (cx, cy), 30, 8, 0.0, rgba(112, 44, 118, 255));
    fill_poly(img, (cx, cy - 3), 21, 8, 0.0, rgba(168, 72, 150, 255));
    fill_rect(
        img,
        cx - 42,
        cy - 9,
        cx - 24,
        cy + 9,
        rgba(174, 62, 82, 255),
    );
    fill_rect(
        img,
        cx + 24,
        cy - 9,
        cx + 42,
        cy + 9,
        rgba(174, 62, 82, 255),
    );
    fill_circle(img, cx - 28, cy + 12, 6, rgba(255, 106, 56, 255));
    fill_circle(img, cx + 28, cy + 12, 6, rgba(255, 106, 56, 255));
    fill_circle(img, cx, cy + 3, 11, rgba(255, 208, 74, 255));
    fill_circle(img, cx, cy + 3, 5, rgba(255, 250, 208, 255));
}

/// Stage 2 boss: teal sky fortress with swept wings and twin engines.
fn draw_boss1(img: &mut RgbaImage) {
    let (cx, cy) = center(0, 2);
    let p = |dx: f32, dy: f32| (cx as f32 + dx, cy as f32 + dy);
    let steel = rgba(58, 104, 116, 255);
    let steel_light = rgba(96, 156, 166, 255);
    let trim = rgba(232, 196, 96, 255);
    let engine = rgba(242, 132, 60, 255);
    let core = rgba(150, 244, 236, 255);

    fill_polygon(
        img,
        &[
            p(-5.0, -16.0),
            p(-31.0, -10.0),
            p(-34.0, 3.0),
            p(-16.0, 9.0),
            p(-5.0, 5.0),
        ],
        steel,
    );
    fill_polygon(
        img,
        &[
            p(5.0, -16.0),
            p(31.0, -10.0),
            p(34.0, 3.0),
            p(16.0, 9.0),
            p(5.0, 5.0),
        ],
        steel,
    );
    fill_polygon(
        img,
        &[
            p(-9.0, -24.0),
            p(9.0, -24.0),
            p(12.0, 16.0),
            p(7.0, 27.0),
            p(-7.0, 27.0),
            p(-12.0, 16.0),
        ],
        steel_light,
    );
    fill_rect(img, cx - 30, cy - 3, cx - 18, cy, trim);
    fill_rect(img, cx + 18, cy - 3, cx + 30, cy, trim);
    fill_circle(img, cx - 24, cy + 2, 7, engine);
    fill_circle(img, cx + 24, cy + 2, 7, engine);
    fill_circle(img, cx - 24, cy + 2, 3, trim);
    fill_circle(img, cx + 24, cy + 2, 3, trim);
    fill_circle(img, cx, cy + 4, 11, trim);
    fill_circle(img, cx, cy + 4, 6, core);
}

/// Stage 3 boss: green serpent carrier with lime stripes.
fn draw_boss2(img: &mut RgbaImage) {
    let (cx, cy) = center(1, 2);
    let p = |dx: f32, dy: f32| (cx as f32 + dx, cy as f32 + dy);
    let green = rgba(52, 96, 72, 255);
    let green_light = rgba(84, 146, 104, 255);
    let lime = rgba(172, 224, 112, 255);
    let gold = rgba(240, 196, 84, 255);
    let core = rgba(196, 252, 180, 255);

    fill_polygon(
        img,
        &[
            p(-4.0, -20.0),
            p(-32.0, -6.0),
            p(-30.0, 2.0),
            p(-10.0, 12.0),
            p(-4.0, 6.0),
        ],
        green,
    );
    fill_polygon(
        img,
        &[
            p(4.0, -20.0),
            p(32.0, -6.0),
            p(30.0, 2.0),
            p(10.0, 12.0),
            p(4.0, 6.0),
        ],
        green,
    );
    fill_triangle(img, p(-30.0, -4.0), p(-20.0, -7.0), p(-18.0, 2.0), lime);
    fill_triangle(img, p(30.0, -4.0), p(20.0, -7.0), p(18.0, 2.0), lime);
    fill_polygon(
        img,
        &[
            p(-8.0, -26.0),
            p(8.0, -26.0),
            p(10.0, 10.0),
            p(6.0, 26.0),
            p(-6.0, 26.0),
            p(-10.0, 10.0),
        ],
        green_light,
    );
    fill_polygon(
        img,
        &[p(-5.0, -25.0), p(5.0, -25.0), p(6.0, -12.0), p(-6.0, -12.0)],
        gold,
    );
    fill_circle(img, cx, cy + 4, 10, gold);
    fill_circle(img, cx, cy + 4, 5, core);
}

/// Stage 4 boss: dark crimson leviathan with gold armor bands.
fn draw_boss3(img: &mut RgbaImage) {
    let (cx, cy) = center(2, 2);
    let p = |dx: f32, dy: f32| (cx as f32 + dx, cy as f32 + dy);
    let dark = rgba(62, 28, 34, 255);
    let red = rgba(140, 42, 44, 255);
    let red_light = rgba(206, 72, 58, 255);
    let gold = rgba(248, 196, 84, 255);
    let core = rgba(255, 236, 160, 255);

    fill_polygon(
        img,
        &[
            p(-4.0, -14.0),
            p(-26.0, -18.0),
            p(-34.0, -2.0),
            p(-22.0, 4.0),
            p(-28.0, 14.0),
            p(-8.0, 8.0),
        ],
        dark,
    );
    fill_polygon(
        img,
        &[
            p(4.0, -14.0),
            p(26.0, -18.0),
            p(34.0, -2.0),
            p(22.0, 4.0),
            p(28.0, 14.0),
            p(8.0, 8.0),
        ],
        dark,
    );
    fill_polygon(
        img,
        &[
            p(-6.0, -12.0),
            p(-24.0, -15.0),
            p(-29.0, -1.0),
            p(-18.0, 2.0),
            p(-6.0, 4.0),
        ],
        red,
    );
    fill_polygon(
        img,
        &[
            p(6.0, -12.0),
            p(24.0, -15.0),
            p(29.0, -1.0),
            p(18.0, 2.0),
            p(6.0, 4.0),
        ],
        red,
    );
    fill_polygon(
        img,
        &[
            p(-10.0, -24.0),
            p(10.0, -24.0),
            p(12.0, 14.0),
            p(6.0, 27.0),
            p(-6.0, 27.0),
            p(-12.0, 14.0),
        ],
        red_light,
    );
    fill_rect(img, cx - 11, cy - 6, cx + 11, cy - 3, gold);
    fill_rect(img, cx - 9, cy + 12, cx + 9, cy + 15, gold);
    fill_circle(img, cx, cy + 3, 10, gold);
    fill_circle(img, cx, cy + 3, 5, core);
}

fn draw_boss_core(img: &mut RgbaImage) {
    let (cx, cy) = center(5, 1);
    fill_circle_soft(img, cx, cy, 15, rgba(255, 248, 190, 255));
    fill_circle(img, cx, cy, 6, rgba(255, 255, 235, 255));
}

/// Small dry-grass tuft seen from above. Replaces the old sea wave sprite.
fn draw_grass(img: &mut RgbaImage) {
    let (cx, cy) = center(7, 1);
    let p = |dx: f32, dy: f32| (cx as f32 + dx, cy as f32 + dy);

    fill_rect(
        img,
        cx - 19,
        cy + 9,
        cx + 19,
        cy + 11,
        rgba(120, 94, 50, 180),
    );
    fill_triangle(
        img,
        p(-18.0, 10.0),
        p(-14.0, 10.0),
        p(-21.0, -7.0),
        rgba(126, 100, 54, 255),
    );
    fill_triangle(
        img,
        p(-8.0, 11.0),
        p(-3.0, 11.0),
        p(-7.0, -14.0),
        rgba(162, 134, 72, 255),
    );
    fill_triangle(
        img,
        p(0.0, 11.0),
        p(6.0, 11.0),
        p(11.0, -11.0),
        rgba(196, 168, 96, 255),
    );
    fill_triangle(
        img,
        p(8.0, 10.0),
        p(13.0, 10.0),
        p(21.0, -4.0),
        rgba(150, 122, 64, 255),
    );
}

/// Paints one cloud from a list of `(offset_x, offset_y, radius)` blobs.
/// Soft grey bases plus bright cores give a puffy, slightly transparent look.
fn paint_cloud(img: &mut RgbaImage, cell: (i32, i32), blobs: &[(i32, i32, i32)]) {
    let (cx, cy) = center(cell.0, cell.1);

    for &(dx, dy, r) in blobs {
        fill_circle_soft(img, cx + dx, cy + dy + 2, r, rgba(146, 164, 182, 140));
    }
    for &(dx, dy, r) in blobs {
        let inner = (r - 3).max(2);
        fill_circle(
            img,
            cx + dx - 2,
            cy + dy - 2,
            inner,
            rgba(232, 240, 246, 255),
        );
    }
    if let Some(&(dx, dy, r)) = blobs.iter().max_by_key(|&&(_, _, r)| r) {
        fill_circle_soft(
            img,
            cx + dx - 4,
            cy + dy - 5,
            (r / 2).max(3),
            rgba(255, 255, 255, 255),
        );
    }
}

fn draw_cloud0(img: &mut RgbaImage) {
    paint_cloud(
        img,
        (3, 2),
        &[
            (-16, 4, 12),
            (-5, -5, 15),
            (8, -3, 14),
            (18, 5, 11),
            (2, 9, 13),
        ],
    );
}

fn draw_cloud1(img: &mut RgbaImage) {
    paint_cloud(
        img,
        (4, 2),
        &[
            (-18, 5, 12),
            (-8, -7, 14),
            (4, -10, 13),
            (15, -3, 15),
            (23, 6, 10),
            (5, 8, 12),
        ],
    );
}

fn draw_cloud2(img: &mut RgbaImage) {
    paint_cloud(
        img,
        (5, 2),
        &[
            (-20, 8, 11),
            (-9, 0, 13),
            (2, -8, 14),
            (14, -4, 13),
            (24, 4, 11),
            (-2, 10, 12),
        ],
    );
}

fn main() {
    let mut img = RgbaImage::new(W, H);
    for pixel in img.pixels_mut() {
        *pixel = rgba(0, 0, 0, 0);
    }

    // Row 0
    draw_player(&mut img);
    draw_player_glow(&mut img);
    draw_bullet_player(&mut img);
    draw_bullet_enemy(&mut img);
    draw_zero(&mut img);
    draw_betty(&mut img);
    draw_val(&mut img);
    draw_particle(&mut img);

    // Row 1
    draw_pickup_power(&mut img);
    draw_pickup_shield(&mut img);
    draw_pickup_speed(&mut img);
    draw_pickup_life(&mut img);
    draw_boss0(&mut img);
    draw_boss_core(&mut img);
    draw_grass(&mut img);

    // Row 2 (extra boss variants + cloud shapes)
    draw_boss1(&mut img);
    draw_boss2(&mut img);
    draw_boss3(&mut img);
    draw_cloud0(&mut img);
    draw_cloud1(&mut img);
    draw_cloud2(&mut img);

    std::fs::create_dir_all("assets").expect("cannot create assets/");
    image::save_buffer(
        "assets/sprites.png",
        img.as_raw(),
        W,
        H,
        image::ColorType::Rgba8,
    )
    .expect("cannot save assets/sprites.png");

    println!(
        "Wrote assets/sprites.png ({}x{}, {} cells of {}x{})",
        W,
        H,
        (W / CELL as u32) * (H / CELL as u32),
        CELL,
        CELL
    );
}
