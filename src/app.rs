//! Application shell: modes, menus, human/AI input, training loop and rendering.

use std::collections::HashSet;

use crate::ai::{observe, Policy, ScriptBot, Trainer};
use crate::game::{Match, Phase};
use crate::input::Input;
use crate::mecha::Kind;
use crate::pixel::{self, Ctx};
use crate::render;
use crate::stage::{VIEW_H, VIEW_W};
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Title,
    Menu,
    HowTo,
    Fight,
    Arena,
    Lab,
    Pause,
    Victory,
}

pub struct App {
    ctx: CanvasRenderingContext2d,
    pub mode: Mode,
    pub t: f32,
    pub fps: f32,
    acc: f32,
    menu_sel: usize,
    difficulty: usize,
    pause_sel: usize,
    keys: HashSet<String>,
    mouse_x: f32,
    mouse_y: f32,
    pub match_: Match,
    pub trainer: Trainer,
    p2_policy: Option<Policy>,
    arena_policies: [Policy; 2],
    pub training: bool,
    pub arena_speed: u32,
    pub warmup: f32,
    pub warmup_done: bool,
    vs_cpu: bool,
    paused_from: Mode,
    save_timer: f32,
    pending_save: Option<String>,
    end_timer: f32,
    demo: Match,
    demo_bots: [ScriptBot; 2],
    seed: u64,
}

impl App {
    pub fn new(canvas: HtmlCanvasElement) -> Result<App, JsValue> {
        let ctx = canvas
            .get_context("2d")?
            .ok_or_else(|| JsValue::from_str("no 2d context"))?
            .dyn_into::<CanvasRenderingContext2d>()?;
        canvas.set_width(VIEW_W as u32);
        canvas.set_height(VIEW_H as u32);
        ctx.set_image_smoothing_enabled(false);

        let seed = 0x51EED_1234u64;
        let mut demo = Match::new([Kind::Vulcan, Kind::Wraith], 0xD3E0u64, false);
        demo.first_to = 1;
        let app = App {
            ctx,
            mode: Mode::Title,
            t: 0.0,
            fps: 60.0,
            acc: 0.0,
            menu_sel: 0,
            difficulty: 1,
            pause_sel: 0,
            keys: HashSet::new(),
            mouse_x: 0.0,
            mouse_y: 0.0,
            match_: Match::new([Kind::Vulcan, Kind::Wraith], seed, false),
            trainer: Trainer::new(seed),
            p2_policy: None,
            arena_policies: [
                Policy::new(&[0.0; crate::ai::N_PARAMS], 0.0, 1, 1),
                Policy::new(&[0.0; crate::ai::N_PARAMS], 0.0, 1, 2),
            ],
            training: true,
            arena_speed: 1,
            warmup: 0.0,
            warmup_done: false,
            vs_cpu: true,
            paused_from: Mode::Fight,
            save_timer: 0.0,
            pending_save: None,
            end_timer: 0.0,
            demo,
            demo_bots: [ScriptBot::new(0xB07), ScriptBot::new(0xB08)],
            seed,
        };
        Ok(app)
    }

    fn held_key(&self, code: &str) -> bool {
        self.keys.contains(code)
    }

    fn human_input(&self, side: usize) -> Input {
        let mut i = Input::NONE;
        if side == 0 {
            i.left = self.held_key("KeyA");
            i.right = self.held_key("KeyD");
            i.up = self.held_key("KeyW") || self.held_key("Space");
            i.jump = self.held_key("KeyW") || self.held_key("Space");
            i.down = self.held_key("KeyS");
            i.dash = self.held_key("ShiftLeft");
            i.light = self.held_key("KeyJ");
            i.heavy = self.held_key("KeyK");
            i.shoot = self.held_key("KeyL");
            i.guard = self.held_key("KeyU");
            i.surge = self.held_key("KeyI");
        } else {
            i.left = self.held_key("ArrowLeft");
            i.right = self.held_key("ArrowRight");
            i.up = self.held_key("ArrowUp");
            i.jump = self.held_key("ArrowUp");
            i.down = self.held_key("ArrowDown");
            i.dash = self.held_key("ShiftRight");
            i.light = self.held_key("Comma");
            i.heavy = self.held_key("Period");
            i.shoot = self.held_key("Slash");
            i.guard = self.held_key("Semicolon");
            i.surge = self.held_key("Quote");
        }
        i
    }

    fn ai_input(&mut self, side: usize) -> Input {
        let obs = observe(&self.match_, side);
        match side {
            0 => self.arena_policies[0].decide(&obs, self.match_.mechas[0].facing),
            _ => self.p2_policy.as_mut().expect("p2 policy").decide(&obs, self.match_.mechas[side].facing),
        }
    }

    fn start_fight(&mut self, vs_cpu: bool) {
        self.match_ = Match::new([Kind::Vulcan, Kind::Wraith], self.seed.wrapping_add(self.t as u64), false);
        self.match_.first_to = 2;
        self.vs_cpu = vs_cpu;
        self.p2_policy = if vs_cpu {
            let (noise, reaction) = match self.difficulty {
                0 => (0.45, 9),
                1 => (0.2, 5),
                _ => (0.06, 2),
            };
            Some(self.trainer.champion_policy(noise, reaction, self.seed ^ 0xC0DE))
        } else {
            None
        };
        self.mode = Mode::Fight;
        self.acc = 0.0;
        self.end_timer = 0.0;
    }

    fn start_arena(&mut self) {
        self.match_ = Match::new([Kind::Vulcan, Kind::Wraith], self.seed.wrapping_add(self.t as u64), false);
        self.match_.first_to = 2;
        let p0 = self.trainer.champion_policy(0.05, 1, self.seed ^ 0x1111);
        let p1 = self.trainer.champion_policy(0.05, 1, self.seed ^ 0x2222);
        self.arena_policies = [p0, p1];
        self.mode = Mode::Arena;
        self.acc = 0.0;
        self.end_timer = 0.0;
    }

    pub fn tick(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        self.t += dt;
        if dt > 0.0001 {
            self.fps = crate::math::lerp(self.fps, 1.0 / dt, 0.06);
        }

        match self.mode {
            Mode::Title => {
                let i0 = self.demo_bots[0].input(&self.demo, 0);
                let i1 = self.demo_bots[1].input(&self.demo, 1);
                self.demo.step([i0, i1], dt);
                if self.demo.phase == Phase::MatchEnd {
                    self.demo = Match::new([Kind::Vulcan, Kind::Wraith], 0xD3A1u64, false);
                    self.demo.first_to = 1;
                }
                if !self.warmup_done {
                    self.trainer.train_budget(5.0);
                    self.warmup = (self.warmup + dt / 9.0).min(1.0);
                    if self.warmup >= 1.0 {
                        self.warmup_done = true;
                        self.pending_save = Some(self.trainer.save());
                    }
                }
            }
            Mode::Menu | Mode::HowTo => {
                let i0 = self.demo_bots[0].input(&self.demo, 0);
                let i1 = self.demo_bots[1].input(&self.demo, 1);
                self.demo.step([i0, i1], dt);
            }
            Mode::Fight => {
                if self.trainer.gen < 4 {
                    self.trainer.train_budget(2.0);
                }
                self.acc += dt;
                let step = 1.0 / 60.0;
                let mut n = 0;
                while self.acc >= step && n < 5 {
                    let held0 = self.human_input(0);
                    let held1 = if self.vs_cpu { self.ai_input(1) } else { self.human_input(1) };
                    self.match_.step([held0, held1], step);
                    self.acc -= step;
                    n += 1;
                }
                if self.match_.phase == Phase::MatchEnd {
                    self.mode = Mode::Victory;
                }
            }
            Mode::Arena | Mode::Lab => {
                if self.training {
                    self.trainer.train_budget(8.0);
                }
                self.acc += dt;
                let step = 1.0 / 60.0;
                let mut n = 0;
                while self.acc >= step && n < 5 {
                    for _ in 0..self.arena_speed {
                        let held0 = self.arena_policies[0].decide(&observe(&self.match_, 0), self.match_.mechas[0].facing);
                        let held1 = self.arena_policies[1].decide(&observe(&self.match_, 1), self.match_.mechas[1].facing);
                        self.match_.step([held0, held1], step);
                    }
                    self.acc -= step;
                    n += 1;
                }
                if self.match_.phase == Phase::MatchEnd {
                    self.end_timer += dt;
                    if self.end_timer > 2.5 {
                        self.start_arena();
                        if self.mode == Mode::Lab {
                            self.mode = Mode::Lab;
                        }
                    }
                } else {
                    self.end_timer = 0.0;
                }
            }
            Mode::Pause | Mode::Victory => {}
        }

        self.save_timer += dt;
        if self.save_timer > 10.0 {
            self.save_timer = 0.0;
            self.pending_save = Some(self.trainer.save());
        }
    }

    pub fn debug(&self) -> String {
        format!(
            "mode={:?} gen={} fit={:.1} wins={} matches={} phase={:?} mwins={:?} round={} p0=({:.0},{:.0}) p1=({:.0},{:.0}) hp0={:.0}/{:.0}/{:.0} hp1={:.0}/{:.0}/{:.0} st0={:?} st1={:?}",
            self.mode,
            self.trainer.gen,
            self.trainer.champion_fitness,
            self.trainer.wins,
            self.trainer.matches,
            self.match_.phase,
            self.match_.wins,
            self.match_.round,
            self.match_.mechas[0].pos.x,
            self.match_.mechas[0].pos.y,
            self.match_.mechas[1].pos.x,
            self.match_.mechas[1].pos.y,
            self.match_.mechas[0].shield,
            self.match_.mechas[0].armor,
            self.match_.mechas[0].hull,
            self.match_.mechas[1].shield,
            self.match_.mechas[1].armor,
            self.match_.mechas[1].hull,
            self.match_.mechas[0].state,
            self.match_.mechas[1].state
        )
    }

    pub fn debug_ai(&self) -> String {
        let obs0 = observe(&self.match_, 0);
        let out0 = crate::ai::forward(&self.trainer.champion, &obs0);
        let obs1 = observe(&self.match_, 1);
        let out1 = crate::ai::forward(&self.trainer.champion, &obs1);
        format!(
            "out0={:?} held0={:?} out1={:?} held1={:?} f0={:.0} f1={:.0} heat0={:.0} heat1={:.0} oh0={:.2} oh1={:.2} st0={:?} st1={:?}",
            out0,
            self.arena_policies[0].held(),
            out1,
            self.arena_policies[1].held(),
            self.match_.mechas[0].facing,
            self.match_.mechas[1].facing,
            self.match_.mechas[0].heat,
            self.match_.mechas[1].heat,
            self.match_.mechas[0].overheat_t,
            self.match_.mechas[1].overheat_t,
            self.match_.mechas[0].state,
            self.match_.mechas[1].state
        )
    }

    pub fn drain_save(&mut self) -> Option<String> {
        self.pending_save.take()
    }

    pub fn save_data(&self) -> String {
        self.trainer.save()
    }

    pub fn load_data(&mut self, data: &str) {
        if self.trainer.load(data) {
            self.warmup_done = true;
            self.warmup = 1.0;
        }
    }

    pub fn key(&mut self, code: &str, down: bool) {
        if down {
            if self.keys.insert(code.to_string()) {
                self.on_key_press(code);
            }
        } else {
            self.keys.remove(code);
        }
    }

    fn on_key_press(&mut self, code: &str) {
        match self.mode {
            Mode::Title => {
                if code == "Enter" || code == "Space" {
                    self.mode = Mode::Menu;
                }
            }
            Mode::Menu => match code {
                "Escape" => self.mode = Mode::Title,
                "ArrowUp" | "KeyW" => {
                    self.menu_sel = (self.menu_sel + render::MENU_ITEMS.len() - 1) % render::MENU_ITEMS.len();
                }
                "ArrowDown" | "KeyS" => {
                    self.menu_sel = (self.menu_sel + 1) % render::MENU_ITEMS.len();
                }
                "ArrowLeft" | "KeyA" => {
                    self.difficulty = (self.difficulty + 2) % 3;
                }
                "ArrowRight" | "KeyD" => {
                    self.difficulty = (self.difficulty + 1) % 3;
                }
                "Enter" | "Space" => self.confirm_menu(),
                _ => {}
            },
            Mode::HowTo => {
                if code == "Escape" || code == "Enter" {
                    self.mode = Mode::Menu;
                }
            }
            Mode::Fight => {
                if code == "Escape" || code == "KeyP" {
                    self.paused_from = Mode::Fight;
                    self.mode = Mode::Pause;
                    self.pause_sel = 0;
                }
            }
            Mode::Arena => match code {
                "Escape" | "KeyP" => {
                    self.paused_from = Mode::Arena;
                    self.mode = Mode::Pause;
                    self.pause_sel = 0;
                }
                "KeyT" => self.training = !self.training,
                "Digit1" => self.arena_speed = 1,
                "Digit2" => self.arena_speed = 2,
                "Digit3" => self.arena_speed = 4,
                _ => {}
            },
            Mode::Lab => match code {
                "Escape" => self.mode = Mode::Menu,
                "KeyT" => self.training = !self.training,
                "KeyS" => self.pending_save = Some(self.trainer.save()),
                "KeyR" => {
                    self.trainer = Trainer::new(self.seed);
                    self.warmup_done = false;
                    self.warmup = 0.0;
                }
                _ => {}
            },
            Mode::Pause => match code {
                "Escape" => self.resume(),
                "ArrowUp" | "KeyW" => self.pause_sel = (self.pause_sel + 2) % 3,
                "ArrowDown" | "KeyS" => self.pause_sel = (self.pause_sel + 1) % 3,
                "Enter" | "Space" => match self.pause_sel {
                    0 => self.resume(),
                    1 => self.restart(),
                    _ => {
                        self.mode = Mode::Menu;
                    }
                },
                _ => {}
            },
            Mode::Victory => {
                if code == "Enter" || code == "Space" {
                    self.restart();
                } else if code == "Escape" {
                    self.mode = Mode::Menu;
                }
            }
        }
    }

    fn confirm_menu(&mut self) {
        match self.menu_sel {
            0 => self.start_fight(true),
            1 => self.start_fight(false),
            2 => self.start_arena(),
            3 => {
                self.start_arena();
                self.mode = Mode::Lab;
            }
            _ => self.mode = Mode::HowTo,
        }
    }

    fn resume(&mut self) {
        self.mode = self.paused_from;
    }

    fn restart(&mut self) {
        if self.paused_from == Mode::Arena {
            self.start_arena();
        } else {
            self.start_fight(self.vs_cpu);
        }
    }

    pub fn mouse_move(&mut self, x: f32, y: f32) {
        self.mouse_x = x;
        self.mouse_y = y;
        if self.mode == Mode::Menu {
            for i in 0..render::MENU_ITEMS.len() {
                let iy = 74.0 + i as f32 * 27.0;
                if y >= iy && y <= iy + 22.0 && x >= 100.0 && x <= 412.0 {
                    self.menu_sel = i;
                }
            }
        }
        if self.mode == Mode::Pause {
            for i in 0..3 {
                let iy = 118.0 + i as f32 * 22.0;
                if y >= iy && y <= iy + 16.0 && x >= 172.0 && x <= 340.0 {
                    self.pause_sel = i;
                }
            }
        }
    }

    pub fn mouse_down(&mut self, x: f32, y: f32) {
        match self.mode {
            Mode::Title => self.mode = Mode::Menu,
            Mode::Menu => {
                for i in 0..render::MENU_ITEMS.len() {
                    let iy = 74.0 + i as f32 * 27.0;
                    if y >= iy && y <= iy + 22.0 && x >= 100.0 && x <= 412.0 {
                        self.menu_sel = i;
                        self.confirm_menu();
                        return;
                    }
                }
                for i in 0..3 {
                    let dx = 196.0 + i as f32 * 56.0;
                    if y >= 214.0 && y <= 228.0 && x >= dx - 3.0 && x <= dx + 47.0 {
                        self.difficulty = i;
                    }
                }
            }
            Mode::Pause => {
                for i in 0..3 {
                    let iy = 118.0 + i as f32 * 22.0;
                    if y >= iy && y <= iy + 16.0 && x >= 172.0 && x <= 340.0 {
                        self.pause_sel = i;
                        match i {
                            0 => self.resume(),
                            1 => self.restart(),
                            _ => self.mode = Mode::Menu,
                        }
                        return;
                    }
                }
            }
            Mode::Lab => {
                for i in 0..4 {
                    let bx = 36.0 + i as f32 * 112.0;
                    if y >= 238.0 && y <= 254.0 && x >= bx && x <= bx + 104.0 {
                        match i {
                            0 => self.training = !self.training,
                            1 => self.pending_save = Some(self.trainer.save()),
                            2 => {
                                self.trainer = Trainer::new(self.seed);
                                self.warmup_done = false;
                                self.warmup = 0.0;
                            }
                            _ => self.mode = Mode::Menu,
                        }
                        return;
                    }
                }
            }
            Mode::Victory => {
                if y > 228.0 {
                    if x < VIEW_W * 0.5 {
                        self.restart();
                    } else {
                        self.mode = Mode::Menu;
                    }
                }
            }
            _ => {}
        }
    }

    pub fn render(&mut self) {
        let ctx = &self.ctx;
        let _ = ctx.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        pixel::rect(ctx, 0.0, 0.0, VIEW_W, VIEW_H, "#05060f");

        match self.mode {
            Mode::Title => {
                self.render_match(&self.demo, true, false);
                render::draw_title(ctx, self.t, if self.warmup_done { 0.0 } else { self.warmup });
            }
            Mode::Menu => {
                self.render_match(&self.demo, true, false);
                render::draw_menu(ctx, self.t, self.menu_sel, self.difficulty);
            }
            Mode::HowTo => {
                self.render_match(&self.demo, true, false);
                render::draw_howto(ctx, self.t);
            }
            Mode::Fight | Mode::Pause | Mode::Victory => {
                self.render_match(&self.match_, false, true);
                render::draw_hud(ctx, &self.match_, self.t, None);
                render::draw_banner(ctx, &self.match_);
                match self.mode {
                    Mode::Pause => render::draw_pause(ctx, self.pause_sel),
                    Mode::Victory => render::draw_victory(ctx, &self.match_, self.t),
                    _ => {}
                }
            }
            Mode::Arena => {
                self.render_match(&self.match_, false, true);
                let ai = render::AiHud {
                    gen: self.trainer.gen,
                    fitness: self.trainer.champion_fitness,
                    training: self.training,
                    speed: self.arena_speed,
                    wins: self.trainer.wins,
                    matches: self.trainer.matches,
                };
                render::draw_hud(ctx, &self.match_, self.t, Some(&ai));
                render::draw_banner(ctx, &self.match_);
            }
            Mode::Lab => {
                self.render_match(&self.match_, false, true);
                render::draw_ai_lab(
                    ctx,
                    self.trainer.gen,
                    self.trainer.champion_fitness,
                    self.trainer.sigma,
                    &self.trainer.history,
                    self.trainer.wins,
                    self.trainer.matches,
                    self.training,
                    self.t,
                );
            }
        }
        render::draw_fps(ctx, self.fps);
    }

    fn render_match(&self, m: &Match, demo: bool, effects: bool) {
        let ctx = &self.ctx;
        let cam = m.cam.x + m.cam.ox;
        m.stage.draw_background(ctx, cam, self.t);
        m.stage.draw_floor(ctx, cam, self.t);
        m.stage.draw_platforms(ctx, cam, self.t);
        render::draw_mecha(ctx, &m.mechas[1], self.t, cam);
        render::draw_mecha(ctx, &m.mechas[0], self.t, cam);
        if effects {
            render::draw_projectiles(ctx, m, cam);
            m.particles.draw(ctx, cam);
        }
        if m.flash > 0.0 {
            pixel::rect_a(ctx, 0.0, 0.0, VIEW_W, VIEW_H, "#ffffff", m.flash * 0.28);
        }
        m.stage.draw_foreground_rain(ctx, cam, self.t);
        render::draw_vignette(ctx);
        if demo {
            pixel::rect_a(ctx, 0.0, 0.0, VIEW_W, VIEW_H, "#05060f", 0.42);
        }
    }
}
