//! Stage geometry plus the fully procedural parallax background.
//! No image assets: the night city, billboards, highway, drones, rain and the
//! rooftop arena are all drawn from seeded math so every frame is deterministic.

use crate::math::hash01;
use crate::pixel::{self, Ctx};

pub const GROUND_Y: f32 = 246.0;
pub const WORLD_W: f32 = 1024.0;
pub const VIEW_W: f32 = 512.0;
pub const VIEW_H: f32 = 288.0;

#[derive(Clone, Copy, Debug)]
pub struct Platform {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub struct Stage {
    pub ground_y: f32,
    pub platforms: Vec<Platform>,
    pub left: f32,
    pub right: f32,
}

impl Stage {
    pub fn new() -> Self {
        Stage {
            ground_y: GROUND_Y,
            platforms: vec![
                Platform { x: 150.0, y: 186.0, w: 140.0, h: 8.0 },
                Platform { x: 734.0, y: 186.0, w: 140.0, h: 8.0 },
                Platform { x: 440.0, y: 132.0, w: 144.0, h: 8.0 },
            ],
            left: 18.0,
            right: WORLD_W - 18.0,
        }
    }

    pub fn draw_background(&self, ctx: Ctx, cam_x: f32, t: f32) {
        draw_sky(ctx);
        draw_stars(ctx, cam_x, t);
        draw_moon(ctx, cam_x, t);
        draw_clouds(ctx, cam_x, t);
        draw_far_city(ctx, cam_x, t);
        draw_mid_city(ctx, cam_x, t);
        draw_highway(ctx, cam_x, t);
        draw_drones(ctx, cam_x, t);
        draw_rain(ctx, cam_x, t, 0.16);
    }

    pub fn draw_floor(&self, ctx: Ctx, cam_x: f32, t: f32) {
        // rooftop slab
        pixel::rect(ctx, 0.0, GROUND_Y, VIEW_W, VIEW_H - GROUND_Y, "#11151f");
        pixel::rect(ctx, 0.0, GROUND_Y, VIEW_W, 2.0, "#2a3550");
        pixel::rect(ctx, 0.0, GROUND_Y + 2.0, VIEW_W, 1.0, "#0a0d15");
        // panel seams
        let mut x = -((cam_x * 1.0) % 64.0);
        while x < VIEW_W {
            pixel::rect(ctx, x, GROUND_Y + 3.0, 1.0, VIEW_H - GROUND_Y - 3.0, "#0a0d15");
            x += 64.0;
        }
        // neon edge strip (world locked)
        let pulse = 0.55 + 0.45 * (t * 2.4).sin();
        let mut wx = 0.0;
        while wx < WORLD_W {
            let sx = wx - cam_x;
            if sx > -8.0 && sx < VIEW_W + 8.0 {
                pixel::rect_a(ctx, sx, GROUND_Y - 1.0, 8.0, 2.0, "#35e0ff", 0.5 + 0.4 * pulse);
                pixel::rect_a(ctx, sx + 2.0, GROUND_Y - 2.0, 4.0, 1.0, "#9bf6ff", 0.35 * pulse);
            }
            wx += 32.0;
        }
        // hazard blocks at the arena edges
        for i in 0..14 {
            let hx = i as f32 * 6.0;
            pixel::rect(ctx, hx, GROUND_Y + 4.0, 4.0, 6.0, if i % 2 == 0 { "#ffce54" } else { "#10131a" });
            let hx2 = VIEW_W - 6.0 - hx;
            pixel::rect(ctx, hx2, GROUND_Y + 4.0, 4.0, 6.0, if i % 2 == 0 { "#ffce54" } else { "#10131a" });
        }
        // vents with steam
        for (vx, seed) in [(300.0, 3u32), (712.0, 9u32)] {
            let sx = vx - cam_x;
            if sx > -40.0 && sx < VIEW_W + 40.0 {
                pixel::rect(ctx, sx - 9.0, GROUND_Y + 14.0, 18.0, 10.0, "#1a2233");
                pixel::rect(ctx, sx - 8.0, GROUND_Y + 15.0, 16.0, 1.0, "#2f3c55");
                for g in 0..4 {
                    pixel::rect(ctx, sx - 7.0 + g as f32 * 4.0, GROUND_Y + 18.0, 2.0, 4.0, "#0b0f18");
                }
                for s in 0..3 {
                    let ph = (t * 0.5 + s as f32 * 0.33 + seed as f32 * 0.11) % 1.0;
                    let yy = GROUND_Y + 12.0 - ph * 26.0;
                    pixel::rect_a(ctx, sx - 3.0 + (ph * 8.0 - 4.0), yy, 4.0, 3.0, "#8fa6c8", 0.22 * (1.0 - ph));
                }
            }
        }
        // hanging cables
        for i in 0..3 {
            let sx = 120.0 + i as f32 * 380.0 - cam_x;
            pixel::rect_a(ctx, sx, GROUND_Y + 20.0, 1.0, 18.0, "#05070d", 0.8);
            pixel::rect_a(ctx, sx + 1.0, GROUND_Y + 24.0, 10.0, 1.0, "#05070d", 0.6);
        }
    }

    pub fn draw_platforms(&self, ctx: Ctx, cam_x: f32, t: f32) {
        for (i, p) in self.platforms.iter().enumerate() {
            let sx = p.x - cam_x;
            if sx > VIEW_W || sx + p.w < 0.0 {
                continue;
            }
            // support struts fading into the dark
            pixel::rect_a(ctx, sx + 12.0, p.y + 8.0, 2.0, 34.0, "#0a0e18", 0.85);
            pixel::rect_a(ctx, sx + p.w - 14.0, p.y + 8.0, 2.0, 34.0, "#0a0e18", 0.85);
            pixel::rect_a(ctx, sx + 12.0, p.y + 14.0, p.w - 24.0, 1.0, "#0a0e18", 0.7);
            // slab
            pixel::rect(ctx, sx, p.y, p.w, p.h, "#232b3d");
            pixel::rect(ctx, sx, p.y, p.w, 2.0, "#39445c");
            pixel::rect(ctx, sx, p.y + 2.0, p.w, 1.0, "#4d5b78");
            pixel::rect(ctx, sx, p.y + p.h - 2.0, p.w, 2.0, "#121722");
            // panel lines
            let mut px = sx + 16.0;
            while px < sx + p.w - 4.0 {
                pixel::rect(ctx, px, p.y + 4.0, 1.0, p.h - 6.0, "#1a2132");
                px += 16.0;
            }
            // edge lights
            let blink = 0.6 + 0.4 * (t * 3.0 + i as f32).sin();
            pixel::rect_a(ctx, sx + 1.0, p.y + 1.0, 3.0, 2.0, "#35e0ff", blink);
            pixel::rect_a(ctx, sx + p.w - 4.0, p.y + 1.0, 3.0, 2.0, "#ff8a3d", blink);
            pixel::rect_a(ctx, sx + 1.0, p.y + 1.0, 3.0, 2.0, "#9bf6ff", blink * 0.3);
        }
    }

    pub fn draw_foreground_rain(&self, ctx: Ctx, cam_x: f32, t: f32) {
        draw_rain(ctx, cam_x, t, 0.32);
        // splash rings on the rooftop
        for i in 0..7 {
            let ph = (t * 0.8 + i as f32 * 0.137) % 1.0;
            let x = (hash01(i * 31 + 5) * VIEW_W + cam_x * 0.2) % VIEW_W;
            pixel::ring(ctx, x, GROUND_Y + 6.0, 2.0 + ph * 5.0, "#7ea0c8", (1.0 - ph) * 0.35, 1.0);
        }
    }
}

fn draw_sky(ctx: Ctx) {
    const SKY: [&str; 12] = [
        "#04050d", "#050712", "#070a18", "#090d20", "#0b1129", "#0f1634",
        "#131c40", "#18234e", "#1e2b5c", "#24336a", "#2b3c78", "#334687",
    ];
    for i in 0..12 {
        pixel::rect(ctx, 0.0, i as f32 * 24.0, VIEW_W, 25.0, SKY[i]);
    }
}

fn draw_stars(ctx: Ctx, cam_x: f32, t: f32) {
    for i in 0..90u32 {
        let x = hash01(i) * 1600.0 - cam_x * 0.05;
        let x = ((x % 1600.0) + 1600.0) % 1600.0 - 200.0;
        if x < -4.0 || x > VIEW_W + 4.0 {
            continue;
        }
        let y = hash01(i + 91) * 150.0;
        let tw = 0.35 + 0.65 * (t * (0.6 + hash01(i + 17) * 1.6) + i as f32).sin().abs();
        let s = if hash01(i + 33) > 0.9 { 2.0 } else { 1.0 };
        pixel::rect_a(ctx, x, y, s, s, "#cfd8ff", tw * 0.9);
    }
}

fn draw_moon(ctx: Ctx, cam_x: f32, t: f32) {
    let x = 432.0 - cam_x * 0.03;
    let y = 64.0 + (t * 0.2).sin() * 1.5;
    pixel::glow(ctx, x, y, 54.0, "#8f9bd8", 0.10);
    pixel::glow(ctx, x, y, 38.0, "#b9c2f0", 0.12);
    pixel::glow(ctx, x, y, 25.0, "#d9d7f2", 0.95);
    // craters
    pixel::rect(ctx, x - 9.0, y - 6.0, 6.0, 5.0, "#c3c1e2");
    pixel::rect(ctx, x + 4.0, y + 2.0, 8.0, 6.0, "#c9c7e6");
    pixel::rect(ctx, x - 2.0, y + 10.0, 5.0, 3.0, "#c3c1e2");
    pixel::rect(ctx, x + 10.0, y - 9.0, 4.0, 3.0, "#c9c7e6");
}

fn draw_clouds(ctx: Ctx, cam_x: f32, t: f32) {
    for i in 0..7u32 {
        let speed = 3.0 + hash01(i + 3) * 5.0;
        let mut x = hash01(i + 11) * 1600.0 + t * speed - cam_x * 0.08;
        x = ((x % 1600.0) + 1600.0) % 1600.0 - 200.0;
        let y = 66.0 + hash01(i + 29) * 72.0;
        let w = 60.0 + hash01(i + 41) * 90.0;
        pixel::rect_a(ctx, x, y, w, 5.0, "#161d3a", 0.55);
        pixel::rect_a(ctx, x + 14.0, y - 3.0, w * 0.6, 4.0, "#1b2344", 0.45);
        pixel::rect_a(ctx, x - 8.0, y + 3.0, w * 0.8, 3.0, "#121831", 0.5);
    }
}

fn draw_far_city(ctx: Ctx, cam_x: f32, t: f32) {
    let tile = 1600.0;
    let off = ((cam_x * 0.12) % tile + tile) % tile;
    for copy in 0..2 {
        let base = -off + copy as f32 * tile;
        for i in 0..34u32 {
            let bx = base + i as f32 * 47.0 + hash01(i * 7 + 1) * 12.0;
            if bx > VIEW_W + 20.0 || bx + 52.0 < -20.0 {
                continue;
            }
            let bw = 30.0 + hash01(i * 5 + 2) * 22.0;
            let bh = 44.0 + hash01(i * 3 + 9) * 118.0;
            let by = GROUND_Y - bh;
            pixel::rect(ctx, bx, by, bw, bh, "#121a2e");
            pixel::rect(ctx, bx, by, bw, 1.0, "#223052");
            // windows
            let mut wy = by + 6.0;
            let mut row = 0;
            while wy < GROUND_Y - 6.0 {
                let mut wx = bx + 3.0;
                let mut col = 0;
                while wx < bx + bw - 3.0 {
                    let h = hash01(i * 131 + row * 17 + col * 7 + 3);
                    if h > 0.82 {
                        let c = if h > 0.94 { "#ffd166" } else { "#35e0ff" };
                        pixel::rect(ctx, wx, wy, 2.0, 2.0, c);
                    } else {
                        pixel::rect(ctx, wx, wy, 2.0, 2.0, "#1b2742");
                    }
                    wx += 5.0;
                    col += 1;
                }
                wy += 7.0;
                row += 1;
            }
            // antenna + blinking beacon
            if hash01(i * 13 + 5) > 0.55 {
                let ax = bx + bw * 0.5;
                pixel::rect(ctx, ax, by - 12.0, 1.0, 12.0, "#1a2440");
                let blink = ((t * 1.4 + i as f32 * 0.7).sin() * 0.5 + 0.5) > 0.6;
                if blink {
                    pixel::rect(ctx, ax - 1.0, by - 13.0, 3.0, 2.0, "#ff5d5d");
                    pixel::glow(ctx, ax, by - 12.0, 6.0, "#ff5d5d", 0.25);
                }
            }
            // vertical neon sign
            if i % 6 == 2 {
                let sx = bx + bw - 5.0;
                let sy = by + 12.0;
                let c = match i % 3 {
                    0 => "#ff5d8f",
                    1 => "#35e0ff",
                    _ => "#ffce54",
                };
                pixel::rect(ctx, sx - 1.0, sy - 1.0, 7.0, 22.0, "#05070d");
                for k in 0..5 {
                    pixel::rect(ctx, sx, sy + k as f32 * 4.0, 5.0, 2.0, c);
                }
                pixel::glow(ctx, sx + 2.0, sy + 10.0, 14.0, c, 0.10);
            }
        }
    }
}

fn draw_mid_city(ctx: Ctx, cam_x: f32, t: f32) {
    let tile = 1600.0;
    let off = ((cam_x * 0.3) % tile + tile) % tile;
    for copy in 0..2 {
        let base = -off + copy as f32 * tile;
        for i in 0..16u32 {
            let bx = base + i as f32 * 104.0 + hash01(i * 19 + 4) * 20.0;
            if bx > VIEW_W + 40.0 || bx + 100.0 < -40.0 {
                continue;
            }
            let bw = 62.0 + hash01(i * 23 + 7) * 34.0;
            let bh = 70.0 + hash01(i * 29 + 3) * 96.0;
            let by = GROUND_Y - bh;
            pixel::rect(ctx, bx, by, bw, bh, "#182238");
            pixel::rect(ctx, bx, by, bw, 2.0, "#22304e");
            pixel::rect(ctx, bx, by, 2.0, bh, "#1a2440");
            // lit window grid
            let mut wy = by + 8.0;
            let mut row = 0;
            while wy < GROUND_Y - 8.0 {
                let mut wx = bx + 6.0;
                let mut col = 0;
                while wx < bx + bw - 6.0 {
                    let h = hash01(i * 71 + row * 13 + col * 5 + 8);
                    if h > 0.7 {
                        let c = if h > 0.9 { "#ff8a3d" } else { "#7ef9ff" };
                        pixel::rect(ctx, wx, wy, 3.0, 2.0, c);
                    }
                    wx += 7.0;
                    col += 1;
                }
                wy += 9.0;
                row += 1;
            }
            // rooftop billboard with scrolling text
            if i % 4 == 1 {
                let bbw = 58.0;
                let bbx = bx + 8.0;
                let bby = by - 20.0;
                pixel::rect(ctx, bbx - 2.0, bby - 2.0, bbw + 4.0, 18.0, "#05070d");
                pixel::rect(ctx, bbx, bby, bbw, 14.0, "#0d1730");
                let msg = match i % 3 {
                    0 => "MECHA",
                    1 => "CLASH",
                    _ => "NEO CITY",
                };
                let scroll = ((t * 26.0) as i32 % 80) as f32;
                pixel::text(ctx, msg, bbx + 4.0 - scroll, bby + 4.0, "#35e0ff", 1.0);
                pixel::rect_a(ctx, bbx, bby + 12.0, bbw, 1.0, "#35e0ff", 0.5);
                pixel::glow(ctx, bbx + bbw * 0.5, bby + 7.0, 30.0, "#35e0ff", 0.05);
            }
            // ledge lights
            pixel::rect_a(ctx, bx, GROUND_Y - 2.0, bw, 1.0, "#2f3c55", 0.8);
        }
    }
}

fn draw_highway(ctx: Ctx, cam_x: f32, t: f32) {
    let y = 214.0;
    let off = ((cam_x * 0.5) % 1600.0 + 1600.0) % 1600.0;
    pixel::rect(ctx, 0.0, y, VIEW_W, 12.0, "#080c18");
    pixel::rect(ctx, 0.0, y, VIEW_W, 1.0, "#1a2440");
    pixel::rect(ctx, 0.0, y + 11.0, VIEW_W, 1.0, "#05070d");
    // dashed centre line
    let mut x = -off;
    while x < VIEW_W {
        pixel::rect(ctx, x, y + 5.0, 14.0, 1.0, "#2a3550");
        x += 28.0;
    }
    // traffic streaks
    for i in 0..10u32 {
        let speed = 90.0 + hash01(i + 2) * 120.0;
        let dir = if i % 2 == 0 { 1.0 } else { -1.0 };
        let mut x = (hash01(i + 6) * 1600.0 + t * speed * dir) % 1600.0;
        if x < 0.0 {
            x += 1600.0;
        }
        let x = x - off;
        if x < -30.0 || x > VIEW_W + 30.0 {
            continue;
        }
        let c = if dir > 0.0 { "#fff3d6" } else { "#ff6b6b" };
        pixel::rect_a(ctx, x, y + 3.0 + (i % 3) as f32 * 2.0, 10.0, 1.0, c, 0.75);
        pixel::rect_a(ctx, x + (if dir > 0.0 { 10.0 } else { -6.0 }), y + 3.0 + (i % 3) as f32 * 2.0, 6.0, 1.0, c, 0.25);
    }
}

fn draw_drones(ctx: Ctx, cam_x: f32, t: f32) {
    for i in 0..3u32 {
        let mut x = (t * (10.0 + i as f32 * 4.0) + i as f32 * 260.0) % 1200.0 - 100.0;
        x -= cam_x * 0.7;
        let y = 96.0 + i as f32 * 22.0 + (t * 1.3 + i as f32) .sin() * 7.0;
        if x < -20.0 || x > VIEW_W + 20.0 {
            continue;
        }
        pixel::rect(ctx, x - 4.0, y, 8.0, 3.0, "#1b2438");
        pixel::rect(ctx, x - 1.0, y - 1.0, 2.0, 1.0, "#2f3c55");
        let blink = ((t * 4.0 + i as f32) .sin() * 0.5 + 0.5) > 0.55;
        if blink {
            pixel::rect(ctx, x - 5.0, y + 1.0, 2.0, 1.0, "#ff5d5d");
            pixel::rect(ctx, x + 3.0, y + 1.0, 2.0, 1.0, "#35e0ff");
        }
        pixel::rect_a(ctx, x - 1.0, y - 4.0, 2.0, 2.0, "#7ef9ff", 0.25);
    }
}

fn draw_rain(ctx: Ctx, cam_x: f32, t: f32, alpha: f32) {
    for i in 0..80u32 {
        let speed = 420.0 + hash01(i + 4) * 260.0;
        let mut x = hash01(i * 3 + 1) * 1200.0 - cam_x * 0.9;
        x = ((x % 1200.0) + 1200.0) % 1200.0 - 200.0;
        let mut y = (hash01(i * 5 + 2) * VIEW_H + t * speed) % (VIEW_H + 40.0) - 20.0;
        if x < -10.0 || x > VIEW_W + 10.0 {
            continue;
        }
        y += x * 0.06;
        pixel::rect_a(ctx, x, y, 1.0, 7.0, "#7ea0c8", alpha);
    }
}
