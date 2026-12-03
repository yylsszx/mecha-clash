//! MECHA CLASH - WASM entry point.
//!
//! The JS glue only forwards keyboard/mouse events, drives the animation loop
//! and persists the AI genome in localStorage. Everything else - simulation,
//! AI, rendering, menus - lives in Rust.

pub mod ai;
pub mod app;
pub mod font;
pub mod game;
pub mod input;
pub mod math;
pub mod mecha;
pub mod particles;
pub mod pixel;
pub mod render;
pub mod rng;
pub mod stage;

use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

#[wasm_bindgen]
pub struct Game {
    app: app::App,
}

#[wasm_bindgen]
impl Game {
    #[wasm_bindgen(constructor)]
    pub fn new(canvas: HtmlCanvasElement) -> Result<Game, JsValue> {
        #[cfg(feature = "console_error_panic_hook")]
        console_error_panic_hook::set_once();
        Ok(Game { app: app::App::new(canvas)? })
    }

    pub fn tick(&mut self, dt: f32) {
        self.app.tick(dt);
    }

    pub fn render(&mut self) {
        self.app.render();
    }

    pub fn key(&mut self, code: String, down: bool) {
        self.app.key(&code, down);
    }

    pub fn mouse_move(&mut self, x: f32, y: f32) {
        self.app.mouse_move(x, y);
    }

    pub fn mouse_down(&mut self, x: f32, y: f32) {
        self.app.mouse_down(x, y);
    }

    pub fn drain_save(&mut self) -> Option<String> {
        self.app.drain_save()
    }

    pub fn save_data(&self) -> String {
        self.app.save_data()
    }

    pub fn load_data(&mut self, data: String) {
        self.app.load_data(&data);
    }

    pub fn debug(&self) -> String {
        self.app.debug()
    }

    pub fn debug_ai(&self) -> String {
        self.app.debug_ai()
    }
}

#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
