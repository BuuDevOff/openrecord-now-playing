//! Covers drawn here, for tracks that do not exist.

#![allow(dead_code, reason = "each example takes those it needs")]

use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, PathBuilder, Pixmap, Point, Rect, Shader,
    SpreadMode, Stroke, Transform,
};

const SIDE: f32 = 600.0;

fn paint<'a>([r, g, b, a]: [u8; 4]) -> Paint<'a> {
    Paint {
        shader: Shader::SolidColor(Color::from_rgba8(r, g, b, a)),
        ..Paint::default()
    }
}

/// A picture of `width` by `height`, from `top` to `bottom`.
pub fn gradient(width: u32, height: u32, top: [u8; 3], bottom: [u8; 3], slant: f32) -> Pixmap {
    let mut pixels = Pixmap::new(width, height).expect("a size");
    let stop = |at, [r, g, b]: [u8; 3]| GradientStop::new(at, Color::from_rgba8(r, g, b, 255));
    let paint = Paint {
        shader: LinearGradient::new(
            Point::zero(),
            Point::from_xy(width as f32 * slant, height as f32),
            vec![stop(0.0, top), stop(1.0, bottom)],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .expect("a gradient"),
        ..Paint::default()
    };
    let all = Rect::from_xywh(0.0, 0.0, width as f32, height as f32).expect("a page");
    pixels.fill_rect(all, &paint, Transform::identity(), None);
    pixels
}

fn circle(pixels: &mut Pixmap, x: f32, y: f32, radius: f32, color: [u8; 4]) {
    let path = PathBuilder::from_circle(x, y, radius).expect("a circle");
    let none = Transform::identity();
    pixels.fill_path(&path, &paint(color), FillRule::Winding, none, None);
}

fn png(pixels: &Pixmap) -> Vec<u8> {
    pixels.encode_png().expect("a PNG")
}

/// A sun over the sea.
pub fn sea() -> Vec<u8> {
    let mut pixels = gradient(600, 600, [255, 176, 92], [232, 72, 104], 0.2);
    circle(&mut pixels, 300.0, 330.0, 150.0, [255, 236, 190, 255]);
    let waves = [[190, 58, 110], [138, 44, 112], [86, 34, 98], [44, 24, 74]];
    for (n, [r, g, b]) in waves.into_iter().enumerate() {
        let top = 350.0 + 68.0 * n as f32;
        let mut wave = PathBuilder::new();
        wave.move_to(0.0, SIDE);
        for step in 0..=60 {
            let x = SIDE * step as f32 / 60.0;
            let y = top + (x / 62.0 + 1.7 * n as f32).sin() * (12.0 + 4.0 * n as f32);
            wave.line_to(x, y);
        }
        wave.line_to(SIDE, SIDE);
        wave.close();
        let path = wave.finish().expect("a wave");
        let none = Transform::identity();
        pixels.fill_path(&path, &paint([r, g, b, 255]), FillRule::Winding, none, None);
    }
    png(&pixels)
}

/// Leaves over one another.
pub fn leaves() -> Vec<u8> {
    let mut pixels = gradient(600, 600, [8, 44, 42], [14, 92, 74], 1.0);
    let colors = [
        [52, 211, 153, 190],
        [16, 148, 118, 210],
        [190, 242, 100, 170],
    ];
    for n in 0..14 {
        let turn = 360.0 / 14.0 * n as f32;
        let mut leaf = PathBuilder::new();
        leaf.move_to(300.0, 300.0);
        leaf.quad_to(390.0, 170.0, 300.0, 24.0);
        leaf.quad_to(210.0, 170.0, 300.0, 300.0);
        leaf.close();
        let path = leaf.finish().expect("a leaf");
        let around = Transform::from_rotate_at(turn, 300.0, 300.0);
        let color = paint(colors[n % 3]);
        pixels.fill_path(&path, &color, FillRule::Winding, around, None);
    }
    circle(&mut pixels, 300.0, 300.0, 34.0, [250, 250, 210, 255]);
    png(&pixels)
}

/// The windows of a town at night.
pub fn town() -> Vec<u8> {
    let mut pixels = gradient(600, 600, [22, 30, 84], [70, 56, 150], 0.0);
    circle(&mut pixels, 440.0, 130.0, 58.0, [226, 232, 255, 255]);
    let none = Transform::identity();
    for (n, high) in [330.0, 230.0, 400.0, 290.0, 190.0].into_iter().enumerate() {
        let left = n as f32 * 122.0 - 4.0;
        let tower = Rect::from_xywh(left, SIDE - high, 116.0, high).expect("a tower");
        pixels.fill_rect(tower, &paint([12, 14, 42, 255]), none, None);
        for spot in 0..(high / 46.0) as usize * 3 {
            let (column, row) = ((spot % 3) as f32, (spot / 3) as f32);
            if (spot * 7 + n * 5) % 4 == 0 {
                continue;
            }
            let (x, y) = (left + 16.0 + column * 32.0, SIDE - high + 18.0 + row * 46.0);
            let window = Rect::from_xywh(x, y, 20.0, 28.0).expect("a window");
            pixels.fill_rect(window, &paint([255, 206, 84, 255]), none, None);
        }
    }
    png(&pixels)
}

/// Rings, off their center.
pub fn rings() -> Vec<u8> {
    let mut pixels = gradient(600, 600, [250, 232, 244], [196, 181, 253], 1.0);
    let colors = [
        [124, 58, 237, 255],
        [236, 72, 153, 255],
        [56, 189, 248, 255],
    ];
    for n in 0..9 {
        let radius = 285.0 - 31.0 * n as f32;
        let place = 300.0 + 8.0 * n as f32;
        let path = PathBuilder::from_circle(place, 300.0 - 5.0 * n as f32, radius);
        let stroke = Stroke {
            width: 15.0,
            ..Stroke::default()
        };
        let color = paint(colors[n % 3]);
        pixels.stroke_path(
            &path.expect("a ring"),
            &color,
            &stroke,
            Transform::identity(),
            None,
        );
    }
    png(&pixels)
}

/// Hills in grays.
pub fn hills() -> Vec<u8> {
    let mut pixels = gradient(600, 600, [226, 226, 226], [150, 150, 150], 0.0);
    for n in 0..5 {
        let gray = 150 - 30 * n as u8;
        let x = [120.0, 470.0, 260.0, 560.0, 60.0][n];
        circle(
            &mut pixels,
            x,
            640.0 + 40.0 * n as f32,
            330.0,
            [gray, gray, gray, 255],
        );
    }
    png(&pixels)
}
