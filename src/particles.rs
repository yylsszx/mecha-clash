//! Visual effect system. Particle spawning is a no-op when `enabled == false`,
//! which keeps headless training simulations cheap and deterministic.

use crate::math::Vec2;
use crate::pixel::{self, Ctx};
use crate::rng::Rng;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PKind {
    Spark,
    Smoke,
    Debris,
    Ring,
    Ember,
    Text,
    Slash,
    Dust,
    Flash,
    Thrust,
}

pub struct Particle {
    pub kind: PKind,
    pub pos: Vec2,
    pub vel: Vec2,
    pub life: f32,
    pub max: f32,
    pub size: f32,
    pub color: &'static str,
    pub grav: f32,
    pub drag: f32,
    pub text: String,
    pub angle: f32,
    pub spin: f32,
    pub alpha: f32,
}

pub struct Particles {
    pub items: Vec<Particle>,
    pub enabled: bool,
    rng: Rng,
}

impl Particles {
    pub fn new(enabled: bool) -> Self {
        Particles {
            items: Vec::with_capacity(256),
            enabled,
            rng: Rng::new(0xC0FFEE),
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    fn push(&mut self, p: Particle) {
        if !self.enabled {
            return;
        }
        if self.items.len() >= 460 {
            self.items.drain(0..40);
        }
        self.items.push(p);
    }

    fn base(&mut self, kind: PKind, pos: Vec2, vel: Vec2, life: f32, size: f32, color: &'static str) -> Particle {
        Particle {
            kind,
            pos,
            vel,
            life,
            max: life,
            size,
            color,
            grav: 0.0,
            drag: 0.0,
            text: String::new(),
            angle: 0.0,
            spin: 0.0,
            alpha: 1.0,
        }
    }

    pub fn sparks(&mut self, pos: Vec2, color: &'static str, n: u32, speed: f32) {
        for _ in 0..n {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let s = self.rng.range(speed * 0.3, speed);
            let life = self.rng.range(0.18, 0.42);
            let size = self.rng.range(1.0, 2.5);
            let mut p = self.base(PKind::Spark, pos, Vec2::new(a.cos() * s, a.sin() * s - 40.0), life, size, color);
            p.grav = 620.0;
            p.drag = 2.4;
            self.push(p);
        }
    }

    pub fn smoke(&mut self, pos: Vec2, n: u32) {
        for _ in 0..n {
            let dx = self.rng.range(-4.0, 4.0);
            let dy = self.rng.range(-6.0, 2.0);
            let vx = self.rng.range(-14.0, 14.0);
            let vy = self.rng.range(-30.0, -8.0);
            let life = self.rng.range(0.6, 1.4);
            let size = self.rng.range(3.0, 7.0);
            let mut p = self.base(PKind::Smoke, pos.add(Vec2::new(dx, dy)), Vec2::new(vx, vy), life, size, "#3a4152");
            p.drag = 1.4;
            p.alpha = 0.55;
            self.push(p);
        }
    }

    pub fn dust(&mut self, pos: Vec2, n: u32) {
        for _ in 0..n {
            let dir = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
            let vx = self.rng.range(8.0, 42.0);
            let vy = self.rng.range(-24.0, -4.0);
            let life = self.rng.range(0.3, 0.6);
            let size = self.rng.range(2.0, 4.0);
            let dx = self.rng.range(-6.0, 6.0);
            let mut p = self.base(PKind::Dust, pos.add(Vec2::new(dx, -2.0)), Vec2::new(dir * vx, vy), life, size, "#6b6a63");
            p.drag = 3.0;
            p.grav = 90.0;
            self.push(p);
        }
    }

    pub fn explosion(&mut self, pos: Vec2, big: bool) {
        let n = if big { 26 } else { 12 };
        self.sparks(pos, "#ffd166", n, if big { 320.0 } else { 190.0 });
        self.sparks(pos, "#ff8a3d", n / 2, if big { 240.0 } else { 140.0 });
        self.ring(pos, if big { 34.0 } else { 18.0 }, "#ffd166", 0.4, 3.0, 0.9);
        self.ring(pos, if big { 22.0 } else { 12.0 }, "#ffffff", 0.25, 2.0, 0.8);
        self.smoke(pos, if big { 8 } else { 4 });
        let debris = if big { 10 } else { 5 };
        for _ in 0..debris {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let s = self.rng.range(60.0, 220.0);
            let life = self.rng.range(0.5, 1.0);
            let size = self.rng.range(2.0, 4.0);
            let color = if self.rng.chance(0.5) { "#8a97a8" } else { "#3b4658" };
            let mut p = self.base(PKind::Debris, pos, Vec2::new(a.cos() * s, a.sin() * s - 60.0), life, size, color);
            p.grav = 700.0;
            p.spin = self.rng.range(-12.0, 12.0);
            self.push(p);
        }
    }

    pub fn ring(&mut self, pos: Vec2, size: f32, color: &'static str, life: f32, width: f32, alpha: f32) {
        let mut p = self.base(PKind::Ring, pos, Vec2::ZERO, life, size, color);
        p.size = size;
        p.alpha = alpha;
        p.drag = width;
        self.push(p);
    }

    pub fn text(&mut self, pos: Vec2, text: String, color: &'static str, scale: f32) {
        let mut p = self.base(PKind::Text, pos, Vec2::new(0.0, -42.0), 0.9, scale, color);
        p.text = text;
        p.drag = 1.0;
        self.push(p);
    }

    pub fn thruster(&mut self, pos: Vec2, color: &'static str) {
        let vx = self.rng.range(-10.0, 10.0);
        let vy = self.rng.range(30.0, 80.0);
        let life = self.rng.range(0.12, 0.28);
        let size = self.rng.range(2.0, 4.0);
        let mut p = self.base(PKind::Thrust, pos, Vec2::new(vx, vy), life, size, color);
        p.drag = 1.0;
        self.push(p);
    }

    pub fn slash(&mut self, pos: Vec2, angle: f32, len: f32, color: &'static str) {
        let mut p = self.base(PKind::Slash, pos, Vec2::ZERO, 0.16, len, color);
        p.angle = angle;
        p.spin = 0.6;
        self.push(p);
    }

    pub fn flash(&mut self, pos: Vec2, size: f32, color: &'static str) {
        let p = self.base(PKind::Flash, pos, Vec2::ZERO, 0.12, size, color);
        self.push(p);
    }

    pub fn update(&mut self, dt: f32) {
        for p in self.items.iter_mut() {
            p.life -= dt;
            if p.life <= 0.0 {
                continue;
            }
            p.vel.y += p.grav * dt;
            let d = 1.0 - p.drag * dt;
            p.vel.x *= d;
            p.vel.y *= d;
            p.pos = p.pos.add(p.vel.mul(dt));
            p.angle += p.spin * dt;
            if p.kind == PKind::Ring {
                p.size += 90.0 * dt;
            }
        }
        self.items.retain(|p| p.life > 0.0);
    }

    pub fn draw(&self, ctx: Ctx, cam_x: f32) {
        for p in &self.items {
            let x = p.pos.x - cam_x;
            let y = p.pos.y;
            let t = (p.life / p.max).clamp(0.0, 1.0);
            match p.kind {
                PKind::Spark => {
                    pixel::rect_a(ctx, x, y, p.size, p.size, p.color, t);
                    pixel::rect_a(ctx, x - p.vel.x * 0.012, y - p.vel.y * 0.012, p.size, p.size, p.color, t * 0.4);
                }
                PKind::Smoke => {
                    let s = p.size * (1.6 - t * 0.6);
                    pixel::rect_a(ctx, x - s * 0.5, y - s * 0.5, s, s, p.color, t * 0.5);
                }
                PKind::Debris => {
                    pixel::rect_a(ctx, x, y, p.size, p.size, p.color, t);
                }
                PKind::Ring => {
                    pixel::ring(ctx, x, y, p.size, p.color, t * p.alpha, p.drag.max(1.0));
                }
                PKind::Ember => {
                    pixel::rect_a(ctx, x, y, 1.0, 1.0, p.color, t);
                    pixel::rect_a(ctx, x - 1.0, y - 1.0, 3.0, 3.0, p.color, t * 0.25);
                }
                PKind::Text => {
                    let sc = p.size.max(1.0);
                    let w = crate::font::text_width(&p.text, sc);
                    pixel::text_shadow(ctx, &p.text, x - w * 0.5, y, p.color, "#05060c", sc);
                }
                PKind::Slash => {
                    let a = p.angle;
                    let (c, s) = (a.cos(), a.sin());
                    for i in 0..4 {
                        let off = i as f32 * 2.0;
                        pixel::line(
                            ctx,
                            x - c * p.size + s * off,
                            y - s * p.size - c * off,
                            x + c * p.size + s * off,
                            y + s * p.size - c * off,
                            1.5,
                            p.color,
                        );
                    }
                }
                PKind::Dust => {
                    pixel::rect_a(ctx, x, y, p.size, p.size, p.color, t * 0.8);
                }
                PKind::Flash => {
                    let s = p.size * (1.2 - t * 0.5);
                    pixel::rect_a(ctx, x - s * 0.5, y - s * 0.5, s, s, p.color, t);
                }
                PKind::Thrust => {
                    pixel::rect_a(ctx, x, y, p.size, p.size * 2.0, p.color, t);
                    pixel::rect_a(ctx, x, y + p.size, p.size, p.size, "#ffffff", t * 0.5);
                }
            }
        }
    }
}
