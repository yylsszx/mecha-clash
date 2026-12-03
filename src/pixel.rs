//! Pixel drawing primitives on top of the Canvas2D context.
//! All coordinates are rounded so the art stays on the pixel grid.

use crate::font;
use wasm_bindgen::JsValue;
use web_sys::CanvasRenderingContext2d;

pub type Ctx<'a> = &'a CanvasRenderingContext2d;

#[inline]
pub fn rect(ctx: Ctx, x: f32, y: f32, w: f32, h: f32, color: &str) {
    ctx.set_fill_style(&JsValue::from_str(color));
    ctx.fill_rect(x.round() as f64, y.round() as f64, w.round().max(1.0) as f64, h.round().max(1.0) as f64);
}

#[inline]
pub fn rect_a(ctx: Ctx, x: f32, y: f32, w: f32, h: f32, color: &str, alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    ctx.save();
    ctx.set_global_alpha(alpha.clamp(0.0, 1.0) as f64);
    rect(ctx, x, y, w, h, color);
    ctx.restore();
}

#[inline]
pub fn outline_rect(ctx: Ctx, x: f32, y: f32, w: f32, h: f32, color: &str) {
    rect(ctx, x, y, w, 1.0, color);
    rect(ctx, x, y + h - 1.0, w, 1.0, color);
    rect(ctx, x, y, 1.0, h, color);
    rect(ctx, x + w - 1.0, y, 1.0, h, color);
}

/// Thick pixel line (Bresenham-ish sampling with a square brush).
pub fn line(ctx: Ctx, x0: f32, y0: f32, x1: f32, y1: f32, thick: f32, color: &str) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = x0 + dx * t;
        let y = y0 + dy * t;
        rect(ctx, x - thick * 0.5, y - thick * 0.5, thick, thick, color);
    }
}

/// Limb with a dark outline: used by the mecha skeletal renderer.
pub fn limb(ctx: Ctx, x0: f32, y0: f32, x1: f32, y1: f32, thick: f32, color: &str, outline: &str) {
    line(ctx, x0, y0, x1, y1, thick + 2.0, outline);
    line(ctx, x0, y0, x1, y1, thick, color);
}

pub fn text(ctx: Ctx, s: &str, x: f32, y: f32, color: &str, scale: f32) {
    let mut cx = x;
    for ch in s.chars() {
        let g = font::glyph(ch as u8);
        for row in 0..7 {
            for col in 0..5 {
                if g[row] & (1 << (4 - col)) != 0 {
                    rect(
                        ctx,
                        cx + col as f32 * scale,
                        y + row as f32 * scale,
                        scale,
                        scale,
                        color,
                    );
                }
            }
        }
        cx += (font::GLYPH_W as f32 + 1.0) * scale;
    }
}

pub fn text_shadow(ctx: Ctx, s: &str, x: f32, y: f32, color: &str, shadow: &str, scale: f32) {
    text(ctx, s, x + scale, y + scale, shadow, scale);
    text(ctx, s, x, y, color, scale);
}

pub fn text_center(ctx: Ctx, s: &str, cx: f32, y: f32, color: &str, scale: f32) {
    let w = font::text_width(s, scale);
    text(ctx, s, (cx - w * 0.5).round(), y, color, scale);
}

pub fn text_center_shadow(ctx: Ctx, s: &str, cx: f32, y: f32, color: &str, shadow: &str, scale: f32) {
    let w = font::text_width(s, scale);
    text_shadow(ctx, s, (cx - w * 0.5).round(), y, color, shadow, scale);
}

/// Soft radial glow (smooth circles are fine for energy effects).
pub fn glow(ctx: Ctx, cx: f32, cy: f32, r: f32, color: &str, alpha: f32) {
    ctx.save();
    ctx.set_global_alpha(alpha.clamp(0.0, 1.0) as f64);
    ctx.set_fill_style(&JsValue::from_str(color));
    ctx.begin_path();
    ctx.arc(cx as f64, cy as f64, r.max(0.5) as f64, 0.0, std::f64::consts::TAU)
        .unwrap_or_default();
    ctx.fill();
    ctx.restore();
}

pub fn ring(ctx: Ctx, cx: f32, cy: f32, r: f32, color: &str, alpha: f32, width: f32) {
    ctx.save();
    ctx.set_global_alpha(alpha.clamp(0.0, 1.0) as f64);
    ctx.set_stroke_style(&JsValue::from_str(color));
    ctx.set_line_width(width as f64);
    ctx.begin_path();
    ctx.arc(cx as f64, cy as f64, r.max(0.5) as f64, 0.0, std::f64::consts::TAU)
        .unwrap_or_default();
    ctx.stroke();
    ctx.restore();
}

/// Ordered dithering between two colors, used for sky bands and metal plates.
pub fn dither(ctx: Ctx, x: f32, y: f32, w: f32, h: f32, a: &str, b: &str, step: f32) {
    let x0 = x.round();
    let y0 = y.round();
    let mut yy = 0.0;
    while yy < h {
        let mut xx = 0.0;
        while xx < w {
            let on = ((xx / step) as i32 + (yy / step) as i32) % 2 == 0;
            if on {
                rect(ctx, x0 + xx, y0 + yy, step, step, b);
            } else {
                rect(ctx, x0 + xx, y0 + yy, step, step, a);
            }
            xx += step;
        }
        yy += step;
    }
}

/// Horizontal bar with a 1px frame, used for HUD meters.
pub fn meter(ctx: Ctx, x: f32, y: f32, w: f32, h: f32, frac: f32, color: &str, back: &str) {
    rect(ctx, x - 1.0, y - 1.0, w + 2.0, h + 2.0, "#05060c");
    rect(ctx, x, y, w, h, back);
    let fw = (w * frac.clamp(0.0, 1.0)).round();
    if fw > 0.0 {
        rect(ctx, x, y, fw, h, color);
    }
}
