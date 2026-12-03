//! Rendering: skeletal pixel mechas, projectiles, HUD and every menu screen.
//! All art is generated in code (no image assets), which keeps the whole game
//! inside the Rust/WASM bundle.

use crate::font;
use crate::game::Match;
use crate::math::{clamp, lerp, Vec2};
use crate::mecha::{AttackKind, Mecha, State};
use crate::pixel::{self, Ctx};
use crate::stage::VIEW_W;

// ---------------------------------------------------------------- mecha pose

#[derive(Clone, Copy)]
struct Pose {
    hip: Vec2,
    shoulder: Vec2,
    head: Vec2,
    elbow_f: Vec2,
    hand_f: Vec2,
    elbow_b: Vec2,
    hand_b: Vec2,
    knee_f: Vec2,
    foot_f: Vec2,
    knee_b: Vec2,
    foot_b: Vec2,
}

impl Default for Pose {
    fn default() -> Self {
        Pose {
            hip: Vec2::new(0.0, -20.0),
            shoulder: Vec2::new(0.0, -40.0),
            head: Vec2::new(0.0, -49.0),
            elbow_f: Vec2::new(7.0, -33.0),
            hand_f: Vec2::new(9.0, -27.0),
            elbow_b: Vec2::new(-5.0, -33.0),
            hand_b: Vec2::new(-7.0, -27.0),
            knee_f: Vec2::new(3.0, -10.0),
            foot_f: Vec2::new(3.0, 0.0),
            knee_b: Vec2::new(-3.0, -10.0),
            foot_b: Vec2::new(-3.0, 0.0),
        }
    }
}

fn pose(m: &Mecha, t: f32) -> Pose {
    let mut p = Pose::default();
    let moving = m.vel.x.abs() > 10.0 && m.on_ground;
    let swing = if moving { m.walk_phase.sin() * 6.0 } else { 0.0 };
    let bob = if m.on_ground && !moving { (t * 2.3).sin() * 0.8 } else { 0.0 };
    p.hip.y += bob;
    p.shoulder.y += bob;
    p.head.y += bob;
    p.elbow_f.y += bob;
    p.hand_f.y += bob;
    p.elbow_b.y += bob;
    p.hand_b.y += bob;
    p.foot_f.x += swing;
    p.knee_f.x += swing * 0.5;
    p.foot_b.x -= swing;
    p.knee_b.x -= swing * 0.5;
    p.foot_f.y -= swing.max(0.0) * 0.6;
    p.foot_b.y -= (-swing).max(0.0) * 0.6;

    match m.state {
        State::Guard => {
            p.hip.y = -18.0;
            p.shoulder.y = -37.0;
            p.head.y = -46.0;
            p.elbow_f = Vec2::new(8.0, -36.0);
            p.hand_f = Vec2::new(12.0, -33.0);
            p.elbow_b = Vec2::new(4.0, -34.0);
            p.hand_b = Vec2::new(8.0, -29.0);
            p.foot_f.x = 5.0;
            p.foot_b.x = -6.0;
        }
        State::Dash => {
            p.hip = Vec2::new(0.0, -19.0);
            p.shoulder = Vec2::new(6.0, -38.0);
            p.head = Vec2::new(8.0, -47.0);
            p.foot_f = Vec2::new(12.0, -1.0);
            p.knee_f = Vec2::new(7.0, -10.0);
            p.foot_b = Vec2::new(-10.0, -1.0);
            p.knee_b = Vec2::new(-6.0, -10.0);
            p.elbow_f = Vec2::new(0.0, -34.0);
            p.hand_f = Vec2::new(-3.0, -30.0);
            p.elbow_b = Vec2::new(-8.0, -33.0);
            p.hand_b = Vec2::new(-12.0, -29.0);
        }
        State::Jump => {
            p.foot_f = Vec2::new(4.0, -9.0);
            p.knee_f = Vec2::new(5.0, -15.0);
            p.foot_b = Vec2::new(-4.0, -6.0);
            p.knee_b = Vec2::new(-5.0, -13.0);
            p.elbow_f = Vec2::new(7.0, -36.0);
            p.hand_f = Vec2::new(9.0, -40.0);
            p.elbow_b = Vec2::new(-7.0, -35.0);
            p.hand_b = Vec2::new(-9.0, -39.0);
        }
        State::Fall => {
            p.foot_f = Vec2::new(5.0, -2.0);
            p.knee_f = Vec2::new(5.0, -11.0);
            p.foot_b = Vec2::new(-6.0, -3.0);
            p.knee_b = Vec2::new(-5.0, -12.0);
            p.elbow_f = Vec2::new(9.0, -34.0);
            p.hand_f = Vec2::new(12.0, -31.0);
            p.elbow_b = Vec2::new(-9.0, -34.0);
            p.hand_b = Vec2::new(-12.0, -31.0);
        }
        State::Hitstun => {
            p.hip.x = -2.0;
            p.shoulder = Vec2::new(-4.0, -39.0);
            p.head = Vec2::new(-6.0, -48.0);
            p.elbow_f = Vec2::new(2.0, -38.0);
            p.hand_f = Vec2::new(6.0, -43.0);
            p.elbow_b = Vec2::new(-9.0, -36.0);
            p.hand_b = Vec2::new(-12.0, -41.0);
            p.foot_f.x = 7.0;
            p.foot_b.x = -7.0;
        }
        State::Launched => {
            p.hip = Vec2::new(-3.0, -18.0);
            p.shoulder = Vec2::new(-9.0, -34.0);
            p.head = Vec2::new(-12.0, -43.0);
            p.foot_f = Vec2::new(10.0, -7.0);
            p.knee_f = Vec2::new(6.0, -14.0);
            p.foot_b = Vec2::new(-2.0, -2.0);
            p.knee_b = Vec2::new(-3.0, -10.0);
            p.elbow_f = Vec2::new(-4.0, -34.0);
            p.hand_f = Vec2::new(-9.0, -39.0);
        }
        State::Knockdown | State::Ko => {
            p.hip = Vec2::new(-3.0, -9.0);
            p.shoulder = Vec2::new(10.0, -15.0);
            p.head = Vec2::new(15.0, -18.0);
            p.foot_f = Vec2::new(-8.0, -2.0);
            p.knee_f = Vec2::new(-4.0, -7.0);
            p.foot_b = Vec2::new(-10.0, -1.0);
            p.knee_b = Vec2::new(-7.0, -6.0);
            p.elbow_f = Vec2::new(6.0, -14.0);
            p.hand_f = Vec2::new(11.0, -9.0);
            p.elbow_b = Vec2::new(2.0, -11.0);
            p.hand_b = Vec2::new(-2.0, -7.0);
        }
        State::Victory => {
            p.elbow_f = Vec2::new(7.0, -43.0);
            p.hand_f = Vec2::new(10.0, -55.0);
            p.elbow_b = Vec2::new(-7.0, -34.0);
            p.hand_b = Vec2::new(-9.0, -28.0);
        }
        State::Charge => {
            p.elbow_f = Vec2::new(8.0, -36.0);
            p.hand_f = Vec2::new(12.0, -36.0);
            p.elbow_b = Vec2::new(5.0, -35.0);
            p.hand_b = Vec2::new(10.0, -34.0);
        }
        _ => {}
    }

    if let Some(a) = m.attack.as_ref() {
        let def = a.def;
        let total = (def.startup + def.active + def.recovery) as f32;
        let prog = (a.frame as f32 / total.max(1.0)).clamp(0.0, 1.0);
        match a.kind {
            AttackKind::Light1 | AttackKind::Light2 | AttackKind::Light3 | AttackKind::Medium => {
                let ext = if a.frame < def.startup {
                    -0.5
                } else if a.frame < def.startup + def.active {
                    1.0
                } else {
                    1.0 - prog * 0.4
                };
                p.hand_f = Vec2::new(9.0 + ext * 14.0, -37.0 + ext * 1.5);
                p.elbow_f = Vec2::new(5.0 + ext * 7.0, -35.0);
                p.shoulder.x += ext * 2.0;
                p.head.x += ext * 2.0;
                p.foot_f.x += ext * 4.0;
            }
            AttackKind::Heavy => {
                if a.frame < def.startup {
                    p.hand_f = Vec2::new(-4.0, -45.0);
                    p.elbow_f = Vec2::new(0.0, -38.0);
                    p.shoulder.x -= 2.0;
                } else {
                    p.hand_f = Vec2::new(11.0, -55.0);
                    p.elbow_f = Vec2::new(5.0, -43.0);
                    p.shoulder.x += 3.0;
                    p.foot_f.x += 3.0;
                }
            }
            AttackKind::Sweep => {
                p.hip.y = -13.0;
                p.shoulder.y = -31.0;
                p.head.y = -40.0;
                p.foot_f = Vec2::new(21.0, -1.0);
                p.knee_f = Vec2::new(10.0, -7.0);
                p.hand_f = Vec2::new(3.0, -18.0);
                p.elbow_f = Vec2::new(2.0, -26.0);
            }
            AttackKind::Dash => {
                p.hand_f = Vec2::new(23.0, -36.0);
                p.elbow_f = Vec2::new(11.0, -36.0);
                p.shoulder.x += 4.0;
            }
            AttackKind::AirLight => {
                p.hand_f = Vec2::new(16.0, -38.0);
                p.elbow_f = Vec2::new(9.0, -37.0);
            }
            AttackKind::AirHeavy => {
                p.foot_f = Vec2::new(17.0, -2.0);
                p.knee_f = Vec2::new(9.0, -10.0);
                p.shoulder.x += 3.0;
            }
            AttackKind::Shoot | AttackKind::Charged => {
                p.hand_f = Vec2::new(19.0, -36.0);
                p.elbow_f = Vec2::new(10.0, -35.0);
                p.shoulder.x += 2.0;
            }
            AttackKind::Surge => {
                p.hand_f = Vec2::new(16.0, -45.0);
                p.hand_b = Vec2::new(-14.0, -43.0);
                p.elbow_f = Vec2::new(9.0, -40.0);
                p.elbow_b = Vec2::new(-9.0, -38.0);
            }
        }
    }
    p
}

fn lrect(ctx: Ctx, bx: f32, by: f32, f: f32, x: f32, y: f32, w: f32, h: f32, c: &str) {
    let wx = if f >= 0.0 { bx + x } else { bx - x - w };
    pixel::rect(ctx, wx, by + y, w, h, c);
}

fn lline(ctx: Ctx, bx: f32, by: f32, f: f32, a: Vec2, b: Vec2, thick: f32, c: &str, outline: &str) {
    pixel::limb(ctx, bx + a.x * f, by + a.y, bx + b.x * f, by + b.y, thick, c, outline);
}

pub fn draw_mecha(ctx: Ctx, m: &Mecha, t: f32, cam_x: f32) {
    let p = pose(m, t);
    let bx = m.pos.x - cam_x;
    let by = m.pos.y;
    let f = m.facing;
    let pal = m.def().palette;

    pixel::rect_a(ctx, bx - 15.0, by - 1.0, 30.0, 3.0, "#05060c", 0.5);
    pixel::glow(ctx, bx, by - 30.0, 38.0, pal.accent, 0.05);

    if m.surge_t > 0.0 {
        let ph = (t * 6.0).sin();
        pixel::ring(ctx, bx, by - 28.0, 32.0 + ph * 2.0, "#ffce54", 0.3, 2.0);
        pixel::ring(ctx, bx, by - 28.0, 24.0 - ph * 2.0, "#ff8a3d", 0.22, 1.5);
    }

    // backpack
    lrect(ctx, bx, by, f, -14.0, -46.0, 8.0, 18.0, pal.dark);
    lrect(ctx, bx, by, f, -15.0, -37.0, 5.0, 6.0, pal.mid);
    lrect(ctx, bx, by, f, -15.0, -29.0, 5.0, 6.0, pal.mid);
    lrect(ctx, bx, by, f, -13.0, -44.0, 5.0, 2.0, pal.accent);
    if !m.on_ground || m.state == State::Dash {
        let flame = 5.0 + (t * 30.0).sin().abs() * 5.0;
        pixel::rect_a(ctx, bx - f * 13.0 - 2.0, by - 37.0, 5.0, flame, pal.accent, 0.9);
        pixel::rect_a(ctx, bx - f * 13.0, by - 35.0, 2.0, flame * 0.7, "#ffffff", 0.7);
        pixel::rect_a(ctx, bx - f * 13.0 - 2.0, by - 29.0, 5.0, flame * 0.8, pal.accent, 0.8);
    }

    // back arm
    lline(ctx, bx, by, f, p.shoulder, p.elbow_b, 5.0, pal.dark, pal.outline);
    lline(ctx, bx, by, f, p.elbow_b, p.hand_b, 4.0, pal.mid, pal.outline);
    lrect(ctx, bx, by, f, p.hand_b.x - 3.0, p.hand_b.y - 3.0, 7.0, 7.0, pal.dark);

    // back leg
    lline(ctx, bx, by, f, p.hip, p.knee_b, 8.0, pal.dark, pal.outline);
    lline(ctx, bx, by, f, p.knee_b, p.foot_b, 6.0, pal.dark, pal.outline);
    lrect(ctx, bx, by, f, p.foot_b.x - 3.0, p.foot_b.y - 3.0, 11.0, 4.0, pal.metal);
    lrect(ctx, bx, by, f, p.foot_b.x - 3.0, p.foot_b.y - 3.0, 11.0, 1.0, pal.light);

    // torso
    lline(ctx, bx, by, f, p.hip, p.shoulder, 17.0, pal.mid, pal.outline);
    lrect(ctx, bx, by, f, -8.0, -30.0, 16.0, 8.0, pal.dark);
    lrect(ctx, bx, by, f, -7.0, -29.0, 14.0, 2.0, pal.mid);
    lrect(ctx, bx, by, f, -10.0, -48.0, 20.0, 18.0, pal.mid);
    lrect(ctx, bx, by, f, -9.0, -47.0, 18.0, 4.0, pal.light);
    lrect(ctx, bx, by, f, -9.0, -42.0, 18.0, 1.0, pal.dark);
    lrect(ctx, bx, by, f, -1.0, -44.0, 2.0, 13.0, pal.accent);
    lrect(ctx, bx, by, f, -9.0, -32.0, 18.0, 2.0, pal.dark);
    lrect(ctx, bx, by, f, -8.0, -40.0, 4.0, 2.0, pal.dark);
    lrect(ctx, bx, by, f, 4.0, -40.0, 4.0, 2.0, pal.dark);

    if m.core_exposed {
        let pulse = 0.5 + 0.5 * (t * 7.0).sin();
        pixel::glow(ctx, bx, by - 38.0, 13.0, "#ff5d8f", 0.22 + 0.2 * pulse);
        lrect(ctx, bx, by, f, -3.0, -40.0, 6.0, 5.0, "#ff5d8f");
        lrect(ctx, bx, by, f, -2.0, -39.0, 4.0, 3.0, "#ffffff");
    } else {
        let pulse = 0.5 + 0.5 * (t * 3.0).sin();
        pixel::glow(ctx, bx, by - 38.0, 6.0, pal.visor, 0.16 + 0.12 * pulse);
        lrect(ctx, bx, by, f, -2.0, -39.0, 4.0, 3.0, pal.visor);
    }

    // hip plates
    lrect(ctx, bx, by, f, -10.0, -27.0, 6.0, 7.0, pal.dark);
    lrect(ctx, bx, by, f, 4.0, -27.0, 6.0, 7.0, pal.dark);
    lrect(ctx, bx, by, f, -9.0, -26.0, 4.0, 2.0, pal.accent);
    lrect(ctx, bx, by, f, 5.0, -26.0, 4.0, 2.0, pal.accent);

    if m.armor_layers >= 2 {
        lrect(ctx, bx, by, f, -14.0, -48.0, 10.0, 11.0, pal.dark);
        lrect(ctx, bx, by, f, -13.0, -47.0, 8.0, 3.0, pal.light);
        lrect(ctx, bx, by, f, -13.0, -41.0, 8.0, 2.0, pal.accent);
        lrect(ctx, bx, by, f, 4.0, -48.0, 10.0, 11.0, pal.dark);
        lrect(ctx, bx, by, f, 5.0, -47.0, 8.0, 3.0, pal.light);
        lrect(ctx, bx, by, f, 5.0, -41.0, 8.0, 2.0, pal.accent);
    }

    // head
    lrect(ctx, bx, by, f, -7.0, -60.0, 14.0, 12.0, pal.mid);
    lrect(ctx, bx, by, f, -6.0, -59.0, 12.0, 3.0, pal.light);
    lrect(ctx, bx, by, f, -5.0, -53.0, 10.0, 2.0, pal.visor);
    lrect(ctx, bx, by, f, -8.0, -54.0, 2.0, 6.0, pal.dark);
    lrect(ctx, bx, by, f, -2.0, -62.0, 5.0, 2.0, pal.accent);
    pixel::limb(ctx, bx + 3.0 * f, by - 60.0, bx + 7.0 * f, by - 69.0, 1.0, pal.accent, pal.outline);
    pixel::glow(ctx, bx + 1.0 * f, by - 52.0, 5.0, pal.visor, 0.25);

    // front leg
    lline(ctx, bx, by, f, p.hip, p.knee_f, 8.0, pal.mid, pal.outline);
    lline(ctx, bx, by, f, p.knee_f, p.foot_f, 6.0, pal.light, pal.outline);
    if m.armor_layers >= 1 {
        lrect(ctx, bx, by, f, p.knee_f.x - 3.0, p.knee_f.y - 1.0, 7.0, 5.0, pal.dark);
        lrect(ctx, bx, by, f, p.knee_f.x - 2.0, p.knee_f.y, 5.0, 1.0, pal.accent);
    }
    lrect(ctx, bx, by, f, p.foot_f.x - 4.0, p.foot_f.y - 4.0, 12.0, 4.0, pal.metal);
    lrect(ctx, bx, by, f, p.foot_f.x - 4.0, p.foot_f.y - 4.0, 12.0, 1.0, pal.light);
    lrect(ctx, bx, by, f, p.foot_f.x + 5.0, p.foot_f.y - 3.0, 3.0, 3.0, pal.dark);
    lrect(ctx, bx, by, f, p.knee_f.x - 2.0, p.knee_f.y + 3.0, 4.0, 5.0, pal.accent);

    // front arm
    lline(ctx, bx, by, f, p.shoulder, p.elbow_f, 5.0, pal.mid, pal.outline);
    lline(ctx, bx, by, f, p.elbow_f, p.hand_f, 4.0, pal.light, pal.outline);
    if m.armor_layers >= 2 {
        lrect(ctx, bx, by, f, p.elbow_f.x - 2.0, p.elbow_f.y - 2.0, 5.0, 5.0, pal.dark);
    }
    lrect(ctx, bx, by, f, p.hand_f.x - 3.0, p.hand_f.y - 3.0, 7.0, 7.0, pal.dark);
    lrect(ctx, bx, by, f, p.hand_f.x - 2.0, p.hand_f.y - 2.0, 5.0, 2.0, pal.accent);

    // weapons
    if m.kind == crate::mecha::Kind::Vulcan {
        lrect(ctx, bx, by, f, -17.0, -50.0, 12.0, 6.0, pal.metal);
        lrect(ctx, bx, by, f, -17.0, -49.0, 10.0, 2.0, pal.accent);
        lrect(ctx, bx, by, f, -6.0, -50.0, 4.0, 4.0, pal.dark);
        lrect(ctx, bx, by, f, p.hand_f.x - 4.0, p.hand_f.y - 4.0, 9.0, 9.0, pal.metal);
        lrect(ctx, bx, by, f, p.hand_f.x - 3.0, p.hand_f.y - 3.0, 7.0, 3.0, pal.accent);
        lrect(ctx, bx, by, f, p.hand_f.x - 3.0, p.hand_f.y + 2.0, 7.0, 2.0, pal.dark);
    } else {
        let hx = bx + p.hand_f.x * f;
        let hy = by + p.hand_f.y;
        pixel::limb(ctx, hx, hy, hx + 21.0 * f, hy - 4.0, 2.0, pal.accent, pal.outline);
        pixel::rect_a(ctx, hx + 5.0 * f, hy - 2.0, 13.0, 1.0, "#ffffff", 0.6);
        lrect(ctx, bx, by, f, -16.0, -49.0, 10.0, 5.0, pal.metal);
        lrect(ctx, bx, by, f, -16.0, -48.0, 8.0, 1.0, pal.accent);
    }

    if m.state == State::Guard {
        let pulse = 0.55 + 0.35 * (t * 8.0).sin();
        for i in 0..8 {
            pixel::rect_a(ctx, bx + f * (15.0 + (i as f32 * 0.4).sin()), by - 47.0 + i as f32 * 4.5, 3.0, 4.0, "#7ef9ff", pulse * 0.7);
        }
        pixel::glow(ctx, bx + f * 15.0, by - 30.0, 12.0, "#7ef9ff", 0.12);
    }

    if m.state == State::Charge {
        let k = (m.charge_t / 1.15).clamp(0.0, 1.0);
        let r = 4.0 + k * 8.0;
        pixel::glow(ctx, bx + f * 14.0, by - 36.0, r + 5.0, pal.glow, 0.5);
        pixel::glow(ctx, bx + f * 14.0, by - 36.0, r, "#ffffff", 0.9);
    }

    if let Some(a) = m.attack.as_ref() {
        if matches!(a.kind, AttackKind::Shoot | AttackKind::Charged) && a.frame <= a.def.startup + 3 {
            pixel::glow(ctx, bx + f * 23.0, by - 36.0, 9.0, "#9bf6ff", 0.8);
            pixel::rect(ctx, bx + f * 23.0 - 2.0, by - 37.0, 5.0, 3.0, "#ffffff");
        }
    }

    if m.hit_flash > 0.0 {
        pixel::rect_a(ctx, bx - 14.0, by - 62.0, 28.0, 62.0, "#ffffff", m.hit_flash * 1.6);
    }
}

pub fn draw_projectiles(ctx: Ctx, m: &Match, cam_x: f32) {
    for p in &m.projectiles {
        let x = p.pos.x - cam_x;
        let y = p.pos.y;
        let c = if p.owner == 0 { "#7ef9ff" } else { "#ff8a3d" };
        pixel::glow(ctx, x, y, if p.charged { 16.0 } else { 9.0 }, c, 0.45);
        pixel::rect(ctx, x - 4.0, y - 1.0, 8.0, 3.0, "#ffffff");
        pixel::rect(ctx, x - 8.0, y, 4.0, 1.0, c);
        pixel::rect(ctx, x + 4.0, y, 4.0, 1.0, c);
        if p.charged {
            pixel::ring(ctx, x, y, 8.0, c, 0.6, 1.5);
        }
    }
}

// ---------------------------------------------------------------------- HUD

fn hull_color(f: f32) -> &'static str {
    if f > 0.55 {
        "#5dd39e"
    } else if f > 0.28 {
        "#ffce54"
    } else {
        "#ff5d5d"
    }
}

pub struct AiHud {
    pub gen: u32,
    pub fitness: f32,
    pub training: bool,
    pub speed: u32,
    pub wins: u32,
    pub matches: u32,
}

pub fn draw_hud(ctx: Ctx, m: &Match, t: f32, ai: Option<&AiHud>) {
    for side in 0..2 {
        let mch = &m.mechas[side];
        let right = side == 1;
        let x = if right { VIEW_W - 158.0 } else { 8.0 };
        pixel::rect_a(ctx, x - 4.0, 4.0, 162.0, 42.0, "#05060c", 0.55);
        pixel::rect(ctx, x - 4.0, 4.0, 162.0, 1.0, "#232a38");
        let name = format!("{} {}", mch.def().codename, mch.def().name);
        pixel::text(ctx, &name, x, 7.0, if right { "#9bf6ff" } else { "#ffd166" }, 1.0);
        // hull with ghost
        let w = 150.0;
        let frac = (mch.hull / mch.max_hull()).clamp(0.0, 1.0);
        pixel::meter(ctx, x, 17.0, w, 5.0, frac, hull_color(frac), "#1a1f2e");
        pixel::meter(ctx, x, 25.0, w, 3.0, mch.armor / mch.max_armor(), "#ffce54", "#1a1f2e");
        pixel::meter(ctx, x, 30.0, w, 2.0, mch.shield / mch.max_shield(), "#7ef9ff", "#1a1f2e");
        if mch.core_exposed {
            pixel::meter(ctx, x, 34.0, w, 2.0, mch.core / mch.max_core(), "#ff5d8f", "#1a1f2e");
        }
        for r in 0..2 {
            let won = (m.wins[side] as i32) > r as i32;
            pixel::rect(ctx, x + r as f32 * 9.0, 40.0, 6.0, 3.0, if won { "#ffd166" } else { "#232a38" });
        }
        // bottom resources
        let bx = if side == 0 { 8.0 } else { VIEW_W - 112.0 };
        pixel::rect_a(ctx, bx - 4.0, 250.0, 116.0, 34.0, "#05060c", 0.55);
        pixel::text(ctx, "HEAT", bx, 252.0, "#ff8a3d", 1.0);
        pixel::meter(ctx, bx + 36.0, 253.0, 70.0, 4.0, mch.heat / 100.0, "#ff8a3d", "#1a1f2e");
        pixel::text(ctx, "BOOST", bx, 260.0, "#7ef9ff", 1.0);
        pixel::meter(ctx, bx + 36.0, 261.0, 70.0, 3.0, mch.boost / 100.0, "#7ef9ff", "#1a1f2e");
        pixel::text(ctx, "SURGE", bx, 267.0, "#ffce54", 1.0);
        pixel::meter(ctx, bx + 36.0, 268.0, 70.0, 3.0, mch.surge_meter / 100.0, "#ffce54", "#1a1f2e");
        if mch.surge_meter >= 99.9 {
            pixel::text(ctx, "READY", bx + 36.0, 273.0, "#ffce54", 1.0);
        }
    }

    // timer
    let tm = m.round_timer.ceil().max(0.0) as i32;
    pixel::text_center_shadow(ctx, &format!("{:02}", tm), VIEW_W * 0.5, 6.0, "#e8ecff", "#05060c", 2.0);
    pixel::text_center(ctx, &format!("ROUND {}", m.round), VIEW_W * 0.5, 25.0, "#6b7a99", 1.0);
    if m.overtime {
        pixel::text_center(ctx, "SUDDEN DEATH", VIEW_W * 0.5, 34.0, "#ff5d8f", 1.0);
    }

    // combo counters
    for side in 0..2 {
        if m.combo[side] >= 2 {
            let txt = format!("{} HITS", m.combo[side]);
            let x = if side == 0 { 18.0 } else { VIEW_W - 18.0 - font::text_width(&txt, 1.0) };
            let bounce = (t * 12.0).sin().abs() * 2.0;
            pixel::text_shadow(ctx, &txt, x, 54.0 - bounce, "#ffd166", "#05060c", 1.0);
        }
    }

    if let Some(ai) = ai {
        let txt = format!(
            "GEN {:>3}  FIT {:>7.1}  {}  {:>2}X",
            ai.gen,
            ai.fitness,
            if ai.training { "TRAINING" } else { "PAUSED" },
            ai.speed
        );
        pixel::text_center(ctx, &txt, VIEW_W * 0.5, 38.0, if ai.training { "#5dd39e" } else { "#6b7a99" }, 1.0);
        pixel::text_center(ctx, "T:TRAIN   1/2/3:SPEED   ESC:PAUSE", VIEW_W * 0.5, 48.0, "#46536b", 1.0);
    }
}

pub fn draw_banner(ctx: Ctx, m: &Match) {
    if let Some(b) = &m.banner {
        let k = b.t / b.max;
        let alpha = if k > 0.85 {
            (1.0 - k) / 0.15
        } else if k < 0.2 {
            k / 0.2
        } else {
            1.0
        };
        ctx.save();
        ctx.set_global_alpha((alpha.clamp(0.0, 1.0) * 0.95) as f64);
        pixel::text_center_shadow(ctx, b.text, VIEW_W * 0.5, 104.0, b.color, "#05060c", b.scale);
        let w = font::text_width(b.text, b.scale) * 0.72;
        pixel::rect_a(ctx, VIEW_W * 0.5 - w * 0.5, 120.0, w, 1.0, b.color, 0.65);
        pixel::rect_a(ctx, VIEW_W * 0.5 - w * 0.5, 122.0, w, 1.0, b.color, 0.25);
        ctx.restore();
    }
}

pub fn draw_vignette(ctx: Ctx) {
    for i in 0..10 {
        let a = 0.22 - i as f32 * 0.02;
        pixel::rect_a(ctx, 0.0, i as f32 * 2.0, VIEW_W, 2.0, "#000000", a);
        pixel::rect_a(ctx, 0.0, 288.0 - (i + 1) as f32 * 2.0, VIEW_W, 2.0, "#000000", a);
    }
    for i in 0..8 {
        let a = 0.18 - i as f32 * 0.02;
        pixel::rect_a(ctx, i as f32 * 2.0, 0.0, 2.0, 288.0, "#000000", a);
        pixel::rect_a(ctx, VIEW_W - (i + 1) as f32 * 2.0, 0.0, 2.0, 288.0, "#000000", a);
    }
}

// ----------------------------------------------------------------- UI screens

pub fn draw_title(ctx: Ctx, t: f32, warmup: f32) {
    pixel::rect_a(ctx, 0.0, 0.0, VIEW_W, 288.0, "#05060f", 0.55);
    // scanline shimmer
    for i in 0..12 {
        let y = (t * 26.0 + i as f32 * 24.0) % 288.0;
        pixel::rect_a(ctx, 0.0, y, VIEW_W, 1.0, "#35e0ff", 0.03);
    }
    pixel::text_center_shadow(ctx, "MECHA", VIEW_W * 0.5, 62.0, "#e8ecff", "#05060c", 4.0);
    pixel::text_center_shadow(ctx, "CLASH", VIEW_W * 0.5, 100.0, "#35e0ff", "#05060c", 4.0);
    pixel::rect_a(ctx, VIEW_W * 0.5 - 92.0, 138.0, 184.0, 1.0, "#35e0ff", 0.6);
    pixel::text_center(ctx, "NEURO-EVOLUTION ARENA", VIEW_W * 0.5, 146.0, "#9bf6ff", 1.0);
    pixel::text_center(ctx, "RUST + WASM  //  RETRO PIXEL COMBAT", VIEW_W * 0.5, 158.0, "#6b7a99", 1.0);

    if warmup > 0.0 {
        pixel::text_center(ctx, "CALIBRATING NEURAL CORE...", VIEW_W * 0.5, 196.0, "#ffce54", 1.0);
        pixel::meter(ctx, VIEW_W * 0.5 - 60.0, 208.0, 120.0, 4.0, warmup, "#ffce54", "#1a1f2e");
    } else {
        let blink = (t * 2.2).sin() > -0.2;
        if blink {
            pixel::text_center_shadow(ctx, "PRESS ENTER", VIEW_W * 0.5, 200.0, "#e8ecff", "#05060c", 2.0);
        }
    }
    pixel::text_center(ctx, "TWO MECHAS  //  FOUR HEALTH LAYERS  //  SELF-LEARNING AI", VIEW_W * 0.5, 228.0, "#46536b", 1.0);
}

pub const MENU_ITEMS: [(&str, &str); 5] = [
    ("VS CPU", "Fight the evolving neural network."),
    ("2P VERSUS", "Local duel on one keyboard."),
    ("AI ARENA", "Watch two networks fight while training runs."),
    ("AI LAB", "Inspect generations, fitness and save the champion."),
    ("HOW TO PLAY", "Controls, health layers and frame data."),
];

pub fn draw_menu(ctx: Ctx, _t: f32, selected: usize, difficulty: usize) {
    pixel::rect_a(ctx, 0.0, 0.0, VIEW_W, 288.0, "#05060f", 0.72);
    pixel::rect(ctx, 88.0, 34.0, 336.0, 216.0, "#0b0f1c");
    pixel::outline_rect(ctx, 88.0, 34.0, 336.0, 216.0, "#2a3550");
    pixel::rect(ctx, 88.0, 34.0, 336.0, 2.0, "#35e0ff");
    pixel::text_center(ctx, "SELECT MODE", VIEW_W * 0.5, 46.0, "#e8ecff", 2.0);

    for (i, (label, desc)) in MENU_ITEMS.iter().enumerate() {
        let y = 78.0 + i as f32 * 27.0;
        let active = i == selected;
        if active {
            pixel::rect_a(ctx, 100.0, y - 4.0, 312.0, 22.0, "#35e0ff", 0.10);
            pixel::rect(ctx, 100.0, y - 4.0, 2.0, 22.0, "#35e0ff");
            pixel::text(ctx, ">", 106.0, y, "#35e0ff", 1.0);
        }
        pixel::text(ctx, label, 118.0, y, if active { "#e8ecff" } else { "#8fa0bd" }, 1.0);
        if active {
            pixel::text(ctx, desc, 118.0, y + 10.0, "#6b7a99", 1.0);
        }
    }

    // difficulty row
    pixel::text(ctx, "CPU LEVEL", 118.0, 218.0, "#6b7a99", 1.0);
    for (i, label) in ["EASY", "NORMAL", "HARD"].iter().enumerate() {
        let x = 196.0 + i as f32 * 56.0;
        let active = i == difficulty;
        if active {
            pixel::rect(ctx, x - 3.0, 216.0, 50.0, 11.0, "#ffce54");
        }
        pixel::text(ctx, label, x, 218.0, if active { "#0b0f1c" } else { "#8fa0bd" }, 1.0);
    }
    pixel::text_center(ctx, "ARROWS / WASD  SELECT    ENTER  CONFIRM    ESC  BACK", VIEW_W * 0.5, 240.0, "#46536b", 1.0);
}

pub fn draw_howto(ctx: Ctx, t: f32) {
    pixel::rect_a(ctx, 0.0, 0.0, VIEW_W, 288.0, "#05060f", 0.82);
    pixel::rect(ctx, 26.0, 18.0, 460.0, 252.0, "#0b0f1c");
    pixel::outline_rect(ctx, 26.0, 18.0, 460.0, 252.0, "#2a3550");
    pixel::text_center(ctx, "HOW TO PLAY", VIEW_W * 0.5, 28.0, "#e8ecff", 2.0);
    pixel::rect(ctx, 26.0, 48.0, 460.0, 1.0, "#2a3550");

    pixel::text(ctx, "PLAYER 1", 38.0, 58.0, "#ffd166", 1.0);
    let p1 = [
        "A / D       MOVE",
        "W / SPACE   JUMP (DOUBLE JUMP)",
        "S           CROUCH / FAST FALL",
        "J           LIGHT ATTACK (CHAIN)",
        "K           HEAVY ATTACK",
        "L           SHOOT (HOLD TO CHARGE)",
        "U           GUARD / PARRY",
        "I           SURGE (FULL METER)",
        "SHIFT       DASH / AIR DASH",
    ];
    for (i, line) in p1.iter().enumerate() {
        pixel::text(ctx, line, 38.0, 72.0 + i as f32 * 11.0, "#c8d2e8", 1.0);
    }

    pixel::text(ctx, "PLAYER 2", 262.0, 58.0, "#9bf6ff", 1.0);
    let p2 = [
        "LEFT / RIGHT   MOVE",
        "UP             JUMP",
        "DOWN           CROUCH",
        "COMMA          LIGHT",
        "PERIOD         HEAVY",
        "SLASH          SHOOT",
        "SEMICOLON      GUARD",
        "QUOTE          SURGE",
        "R-SHIFT        DASH",
    ];
    for (i, line) in p2.iter().enumerate() {
        pixel::text(ctx, line, 262.0, 72.0 + i as f32 * 11.0, "#c8d2e8", 1.0);
    }

    pixel::rect(ctx, 26.0, 176.0, 460.0, 1.0, "#2a3550");
    pixel::text(ctx, "SYSTEMS", 38.0, 184.0, "#ffce54", 1.0);
    let sys = [
        "SHIELD absorbs damage and regenerates after 2.5s.",
        "ARMOR has 3 layers: while it holds, hull damage is reduced by 35%.",
        "HULL is the main body. At zero the CORE is exposed: +20% damage taken.",
        "Destroy the CORE or win on time (best of 3 rounds) to take the match.",
        "Heat locks attacks at 100. Boost fuels dashes. Surge meter fills on hits.",
    ];
    for (i, line) in sys.iter().enumerate() {
        pixel::text(ctx, line, 38.0, 196.0 + i as f32 * 11.0, "#8fa0bd", 1.0);
    }
    let blink = (t * 2.0).sin() > -0.3;
    if blink {
        pixel::text_center(ctx, "PRESS ESC TO RETURN", VIEW_W * 0.5, 258.0, "#35e0ff", 1.0);
    }
}

pub fn draw_pause(ctx: Ctx, selected: usize) {
    pixel::rect_a(ctx, 0.0, 0.0, VIEW_W, 288.0, "#05060f", 0.66);
    pixel::rect(ctx, 156.0, 78.0, 200.0, 132.0, "#0b0f1c");
    pixel::outline_rect(ctx, 156.0, 78.0, 200.0, 132.0, "#2a3550");
    pixel::text_center(ctx, "PAUSED", VIEW_W * 0.5, 90.0, "#e8ecff", 2.0);
    let items = ["RESUME", "RESTART MATCH", "QUIT TO MENU"];
    for (i, label) in items.iter().enumerate() {
        let y = 122.0 + i as f32 * 22.0;
        if i == selected {
            pixel::rect_a(ctx, 172.0, y - 4.0, 168.0, 16.0, "#35e0ff", 0.15);
            pixel::rect(ctx, 172.0, y - 4.0, 2.0, 16.0, "#35e0ff");
            pixel::text(ctx, ">", 178.0, y, "#35e0ff", 1.0);
        }
        pixel::text(ctx, label, 192.0, y, if i == selected { "#e8ecff" } else { "#8fa0bd" }, 1.0);
    }
}

pub fn draw_victory(ctx: Ctx, m: &Match, t: f32) {
    pixel::rect_a(ctx, 0.0, 0.0, VIEW_W, 288.0, "#05060f", 0.7);
    let winner = m.winner.unwrap_or(0);
    let perfect = m.mechas[winner].total_frac() > 0.999;
    let title = if perfect { "PERFECT VICTORY" } else { "VICTORY" };
    pixel::text_center_shadow(ctx, title, VIEW_W * 0.5, 56.0, "#ffce54", "#05060c", 3.0);
    pixel::text_center(
        ctx,
        &format!("{} WINS THE MATCH", m.mechas[winner].def().name),
        VIEW_W * 0.5,
        92.0,
        "#e8ecff",
        1.0,
    );
    pixel::rect(ctx, 106.0, 110.0, 300.0, 1.0, "#2a3550");

    let headers = ["", m.mechas[0].def().name, m.mechas[1].def().name];
    let xs = [116.0, 236.0, 356.0];
    for i in 0..3 {
        pixel::text(ctx, headers[i], xs[i], 120.0, "#6b7a99", 1.0);
    }
    let rows: [(&str, f32, f32); 5] = [
        ("DAMAGE", m.mechas[0].stats.damage_dealt, m.mechas[1].stats.damage_dealt),
        ("MAX COMBO", m.mechas[0].stats.max_combo as f32, m.mechas[1].stats.max_combo as f32),
        ("HITS", m.mechas[0].stats.hits as f32, m.mechas[1].stats.hits as f32),
        ("BLOCKS", m.mechas[0].stats.blocks as f32, m.mechas[1].stats.blocks as f32),
        ("PARRIES", m.mechas[0].stats.parries as f32, m.mechas[1].stats.parries as f32),
    ];
    for (r, (label, a, b)) in rows.iter().enumerate() {
        let y = 134.0 + r as f32 * 13.0;
        pixel::text(ctx, label, 116.0, y, "#8fa0bd", 1.0);
        pixel::text(ctx, &format!("{}", a.round() as i32), 236.0, y, "#e8ecff", 1.0);
        pixel::text(ctx, &format!("{}", b.round() as i32), 356.0, y, "#e8ecff", 1.0);
    }
    pixel::rect(ctx, 106.0, 202.0, 300.0, 1.0, "#2a3550");
    pixel::text_center(ctx, "ROUNDS", VIEW_W * 0.5 - 40.0, 210.0, "#6b7a99", 1.0);
    pixel::text_center(ctx, &format!("{} - {}", m.wins[0], m.wins[1]), VIEW_W * 0.5 + 40.0, 210.0, "#e8ecff", 1.0);
    let blink = (t * 2.2).sin() > -0.3;
    if blink {
        pixel::text_center(ctx, "ENTER  REMATCH        ESC  MENU", VIEW_W * 0.5, 244.0, "#35e0ff", 1.0);
    }
}

pub fn draw_ai_lab(ctx: Ctx, gen: u32, fitness: f32, sigma: f32, history: &[f32], wins: u32, matches: u32, training: bool, t: f32) {
    pixel::rect_a(ctx, 0.0, 0.0, VIEW_W, 288.0, "#05060f", 0.78);
    pixel::rect(ctx, 24.0, 16.0, 464.0, 256.0, "#0b0f1c");
    pixel::outline_rect(ctx, 24.0, 16.0, 464.0, 256.0, "#2a3550");
    pixel::text(ctx, "AI LAB", 36.0, 26.0, "#e8ecff", 2.0);
    pixel::text(ctx, "NEUROEVOLUTION STATUS", 36.0, 46.0, "#6b7a99", 1.0);

    let rows = [
        ("GENERATION", format!("{}", gen)),
        ("BEST FITNESS", format!("{:.1}", fitness)),
        ("MUTATION SIGMA", format!("{:.3}", sigma)),
        ("EVAL WINS", format!("{} / {}", wins, matches)),
        ("POPULATION", format!("{}", crate::ai::POP_SIZE)),
        ("PARAMETERS", format!("{}", crate::ai::N_PARAMS)),
    ];
    for (i, (label, value)) in rows.iter().enumerate() {
        let y = 62.0 + i as f32 * 13.0;
        pixel::text(ctx, label, 36.0, y, "#8fa0bd", 1.0);
        pixel::text(ctx, value, 150.0, y, "#e8ecff", 1.0);
    }

    // fitness graph
    let gx = 36.0;
    let gy = 148.0;
    let gw = 250.0;
    let gh = 76.0;
    pixel::rect(ctx, gx, gy, gw, gh, "#070a14");
    pixel::outline_rect(ctx, gx, gy, gw, gh, "#232a38");
    pixel::text(ctx, "FITNESS HISTORY", gx, gy - 10.0, "#6b7a99", 1.0);
    if history.len() >= 2 {
        let max = history.iter().cloned().fold(f32::MIN, f32::max).max(1.0);
        let min = history.iter().cloned().fold(f32::MAX, f32::min).min(0.0);
        let span = (max - min).max(1.0);
        let n = history.len();
        for i in 1..n {
            let x0 = gx + (i - 1) as f32 / (n - 1) as f32 * gw;
            let x1 = gx + i as f32 / (n - 1) as f32 * gw;
            let y0 = gy + gh - (history[i - 1] - min) / span * (gh - 6.0) - 3.0;
            let y1 = gy + gh - (history[i] - min) / span * (gh - 6.0) - 3.0;
            pixel::line(ctx, x0, y0, x1, y1, 1.0, "#35e0ff");
        }
        pixel::text(ctx, &format!("{:.0}", max), gx + 2.0, gy + 2.0, "#46536b", 1.0);
        pixel::text(ctx, &format!("{:.0}", min), gx + 2.0, gy + gh - 9.0, "#46536b", 1.0);
    } else {
        pixel::text(ctx, "TRAIN TO POPULATE GRAPH", gx + 40.0, gy + 32.0, "#46536b", 1.0);
    }

    // live network diagram
    let nx = 306.0;
    pixel::text(ctx, "NETWORK", nx, 138.0, "#6b7a99", 1.0);
    for layer in 0..4 {
        let lx = nx + 10.0 + layer as f32 * 40.0;
        let count = match layer {
            0 => 8,
            1 => 6,
            2 => 5,
            _ => 4,
        };
        for i in 0..count {
            let ly = 152.0 + i as f32 * 11.0;
            let active = (t * 3.0 + layer as f32 + i as f32 * 0.7).sin() > 0.2;
            pixel::rect(ctx, lx, ly, 4.0, 4.0, if active { "#35e0ff" } else { "#232a38" });
            if layer < 3 {
                pixel::rect_a(ctx, lx + 4.0, ly + 1.0, 36.0, 1.0, "#2a3550", 0.4);
            }
        }
    }
    pixel::text(ctx, "32 -> 32 -> 24 -> 8", nx + 4.0, 214.0, "#46536b", 1.0);

    // buttons
    let labels = ["TRAIN / PAUSE", "SAVE CHAMPION", "RESET AI", "BACK"];
    for (i, label) in labels.iter().enumerate() {
        let bx = 36.0 + i as f32 * 112.0;
        let by = 238.0;
        let active = match i {
            0 => training,
            _ => false,
        };
        pixel::rect(ctx, bx, by, 104.0, 16.0, if active { "#1d3a2a" } else { "#111726" });
        pixel::outline_rect(ctx, bx, by, 104.0, 16.0, if active { "#5dd39e" } else { "#2a3550" });
        pixel::text(ctx, label, bx + 8.0, by + 5.0, if active { "#5dd39e" } else { "#c8d2e8" }, 1.0);
    }
}

pub fn draw_difficulty_note(ctx: Ctx, difficulty: usize) {
    let label = match difficulty {
        0 => "EASY",
        1 => "NORMAL",
        _ => "HARD",
    };
    pixel::text_center(ctx, &format!("CPU LEVEL: {}", label), VIEW_W * 0.5, 224.0, "#ffce54", 1.0);
}

pub fn draw_fps(ctx: Ctx, fps: f32) {
    pixel::text(ctx, &format!("{:.0} FPS", fps), 4.0, 281.0, "#46536b", 1.0);
}
