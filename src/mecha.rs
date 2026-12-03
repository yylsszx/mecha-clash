//! Mecha: stats, movement, state machine, frame-data driven attacks and resources.
//! Combat resolution itself lives in `game.rs`; this module only produces intents
//! (`Event::Shoot`, `Event::Surge`) and hitboxes.

use crate::input::Input;
use crate::math::{approach, clamp, Rect, Vec2};
use crate::particles::Particles;
use crate::rng::Rng;
use crate::stage::{Stage, GROUND_Y};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Vulcan,
    Wraith,
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub outline: &'static str,
    pub dark: &'static str,
    pub mid: &'static str,
    pub light: &'static str,
    pub accent: &'static str,
    pub glow: &'static str,
    pub visor: &'static str,
    pub metal: &'static str,
}

#[derive(Clone, Copy)]
pub struct KindDef {
    pub name: &'static str,
    pub codename: &'static str,
    pub max_shield: f32,
    pub max_armor: f32,
    pub max_hull: f32,
    pub max_core: f32,
    pub walk: f32,
    pub run: f32,
    pub jump: f32,
    pub gravity: f32,
    pub dash_speed: f32,
    pub weight: f32,
    pub attack_mult: f32,
    pub shot_speed: f32,
    pub palette: Palette,
}

impl Kind {
    pub fn def(self) -> KindDef {
        match self {
            Kind::Vulcan => KindDef {
                name: "VULCAN",
                codename: "R-01",
                max_shield: 105.0,
                max_armor: 270.0,
                max_hull: 920.0,
                max_core: 100.0,
                walk: 82.0,
                run: 138.0,
                jump: 390.0,
                gravity: 1650.0,
                dash_speed: 400.0,
                weight: 1.2,
                attack_mult: 1.0,
                shot_speed: 360.0,
                palette: Palette {
                    outline: "#0b0e14",
                    dark: "#2a3244",
                    mid: "#46536a",
                    light: "#7c8aa8",
                    accent: "#ff8a3d",
                    glow: "#ffc46b",
                    visor: "#7ef9ff",
                    metal: "#8a97a8",
                },
            },
            Kind::Wraith => KindDef {
                name: "WRAITH",
                codename: "S-09",
                max_shield: 100.0,
                max_armor: 250.0,
                max_hull: 930.0,
                max_core: 100.0,
                walk: 98.0,
                run: 172.0,
                jump: 415.0,
                gravity: 1600.0,
                dash_speed: 460.0,
                weight: 0.88,
                attack_mult: 1.0,
                shot_speed: 470.0,
                palette: Palette {
                    outline: "#080c16",
                    dark: "#1b2a44",
                    mid: "#2a4160",
                    light: "#5478a8",
                    accent: "#35e0ff",
                    glow: "#9bf6ff",
                    visor: "#ff5d8f",
                    metal: "#7d9bc0",
                },
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Idle,
    Walk,
    Run,
    Jump,
    Fall,
    Dash,
    Guard,
    Charge,
    Attack,
    Hitstun,
    Launched,
    Knockdown,
    Getup,
    Ko,
    Victory,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AttackKind {
    Light1,
    Light2,
    Light3,
    Medium,
    Heavy,
    Sweep,
    Dash,
    AirLight,
    AirHeavy,
    Shoot,
    Charged,
    Surge,
}

#[derive(Clone, Copy, Debug)]
pub struct MoveDef {
    pub startup: i32,
    pub active: i32,
    pub recovery: i32,
    pub damage: f32,
    pub hitstun: f32,
    pub blockstun: f32,
    pub kb_x: f32,
    pub kb_y: f32,
    pub hb_x: f32,
    pub hb_y: f32,
    pub hb_w: f32,
    pub hb_h: f32,
    pub heat: f32,
    pub meter: f32,
    pub guard_dmg: f32,
    pub launch: bool,
    pub knockdown: bool,
    pub dash_speed: f32,
    pub radial: f32,
}

const fn md(
    startup: i32,
    active: i32,
    recovery: i32,
    damage: f32,
    hitstun: f32,
    blockstun: f32,
    kb_x: f32,
    kb_y: f32,
    hb_x: f32,
    hb_y: f32,
    hb_w: f32,
    hb_h: f32,
    heat: f32,
    meter: f32,
    guard_dmg: f32,
) -> MoveDef {
    MoveDef {
        startup,
        active,
        recovery,
        damage,
        hitstun,
        blockstun,
        kb_x,
        kb_y,
        hb_x,
        hb_y,
        hb_w,
        hb_h,
        heat,
        meter,
        guard_dmg,
        launch: false,
        knockdown: false,
        dash_speed: 0.0,
        radial: 0.0,
    }
}

pub fn move_def(kind: AttackKind) -> MoveDef {
    match kind {
        AttackKind::Light1 => md(5, 3, 8, 54.0, 0.24, 0.16, 90.0, 0.0, 6.0, -40.0, 30.0, 22.0, 3.0, 6.0, 8.0),
        AttackKind::Light2 => md(6, 3, 10, 61.0, 0.26, 0.17, 100.0, 0.0, 6.0, -40.0, 32.0, 22.0, 4.0, 7.0, 9.0),
        AttackKind::Light3 => {
            let mut d = md(9, 4, 16, 88.0, 0.34, 0.2, 170.0, -70.0, 6.0, -42.0, 34.0, 24.0, 6.0, 11.0, 12.0);
            d.launch = true;
            d
        }
        AttackKind::Medium => md(10, 4, 14, 98.0, 0.32, 0.2, 190.0, -60.0, 8.0, -40.0, 36.0, 22.0, 7.0, 12.0, 14.0),
        AttackKind::Heavy => {
            let mut d = md(16, 5, 22, 160.0, 0.5, 0.26, 280.0, -170.0, 8.0, -44.0, 42.0, 28.0, 10.0, 18.0, 22.0);
            d.launch = true;
            d
        }
        AttackKind::Sweep => {
            let mut d = md(8, 4, 16, 75.0, 0.4, 0.2, 60.0, 0.0, 4.0, -16.0, 38.0, 16.0, 6.0, 8.0, 12.0);
            d.knockdown = true;
            d
        }
        AttackKind::Dash => {
            let mut d = md(10, 6, 16, 115.0, 0.4, 0.22, 240.0, -40.0, 6.0, -38.0, 38.0, 22.0, 8.0, 12.0, 16.0);
            d.dash_speed = 340.0;
            d
        }
        AttackKind::AirLight => md(6, 5, 9, 64.0, 0.26, 0.16, 100.0, -20.0, 6.0, -36.0, 30.0, 20.0, 4.0, 7.0, 9.0),
        AttackKind::AirHeavy => md(12, 6, 14, 125.0, 0.4, 0.22, 180.0, 80.0, 6.0, -36.0, 34.0, 24.0, 7.0, 13.0, 16.0),
        AttackKind::Shoot => md(12, 0, 14, 68.0, 0.3, 0.18, 60.0, 0.0, 0.0, 0.0, 0.0, 0.0, 12.0, 7.0, 8.0),
        AttackKind::Charged => md(18, 0, 18, 160.0, 0.45, 0.25, 160.0, -40.0, 0.0, 0.0, 0.0, 0.0, 30.0, 16.0, 18.0),
        AttackKind::Surge => {
            let mut d = md(8, 4, 20, 135.0, 0.55, 0.3, 320.0, -180.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            d.radial = 84.0;
            d
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ActiveAttack {
    pub kind: AttackKind,
    pub frame: i32,
    pub hit: bool,
    pub def: MoveDef,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub damage_dealt: f32,
    pub damage_taken: f32,
    pub max_combo: u32,
    pub hits: u32,
    pub blocks: u32,
    pub parries: u32,
    pub shots: u32,
    pub surges: u32,
}

#[derive(Clone, Debug)]
pub enum Event {
    Shoot { owner: usize, charged: bool },
    Surge { owner: usize },
    Overheat { owner: usize },
}

pub struct Mecha {
    pub id: usize,
    pub kind: Kind,
    pub pos: Vec2,
    pub vel: Vec2,
    pub facing: f32,
    pub on_ground: bool,
    pub on_platform: bool,
    pub drop_timer: f32,
    pub state: State,
    pub state_t: f32,
    pub attack: Option<ActiveAttack>,
    pub walk_phase: f32,
    pub air_jumps: u32,
    pub dash_cd: f32,
    pub air_dash_used: bool,
    pub shield: f32,
    pub armor: f32,
    pub hull: f32,
    pub core: f32,
    pub core_exposed: bool,
    pub heat: f32,
    pub overheat_t: f32,
    pub boost: f32,
    pub guard_meter: f32,
    pub surge_meter: f32,
    pub surge_t: f32,
    pub hitstun: f32,
    pub hit_flash: f32,
    pub invuln: f32,
    pub parry_window: f32,
    pub parry_cd: f32,
    pub charge_t: f32,
    pub last_hit_t: f32,
    pub armor_layers: u32,
    pub shield_broken: bool,
    pub stats: Stats,
    pub ko_t: f32,
}

impl Mecha {
    pub fn new(id: usize, kind: Kind, x: f32, facing: f32) -> Self {
        let d = kind.def();
        let mut m = Mecha {
            id,
            kind,
            pos: Vec2::new(x, GROUND_Y),
            vel: Vec2::ZERO,
            facing,
            on_ground: true,
            on_platform: false,
            drop_timer: 0.0,
            state: State::Idle,
            state_t: 0.0,
            attack: None,
            walk_phase: 0.0,
            air_jumps: 1,
            dash_cd: 0.0,
            air_dash_used: false,
            shield: d.max_shield,
            armor: d.max_armor,
            hull: d.max_hull,
            core: d.max_core,
            core_exposed: false,
            heat: 0.0,
            overheat_t: 0.0,
            boost: 100.0,
            guard_meter: 100.0,
            surge_meter: 0.0,
            surge_t: 0.0,
            hitstun: 0.0,
            hit_flash: 0.0,
            invuln: 0.0,
            parry_window: 0.0,
            parry_cd: 0.0,
            charge_t: 0.0,
            last_hit_t: 10.0,
            armor_layers: 3,
            shield_broken: false,
            stats: Stats::default(),
            ko_t: 0.0,
        };
        m.armor_layers = armor_layers(m.armor, d.max_armor);
        m
    }

    pub fn def(&self) -> KindDef {
        self.kind.def()
    }

    pub fn max_shield(&self) -> f32 {
        self.def().max_shield
    }
    pub fn max_armor(&self) -> f32 {
        self.def().max_armor
    }
    pub fn max_hull(&self) -> f32 {
        self.def().max_hull
    }
    pub fn max_core(&self) -> f32 {
        self.def().max_core
    }

    pub fn total_frac(&self) -> f32 {
        let total = self.max_shield() + self.max_armor() + self.max_hull() + self.max_core();
        (self.shield + self.armor + self.hull + self.core) / total
    }

    pub fn reset_round(&mut self, x: f32, facing: f32) {
        let d = self.def();
        self.pos = Vec2::new(x, GROUND_Y);
        self.vel = Vec2::ZERO;
        self.facing = facing;
        self.on_ground = true;
        self.on_platform = false;
        self.drop_timer = 0.0;
        self.state = State::Idle;
        self.state_t = 0.0;
        self.attack = None;
        self.air_jumps = 1;
        self.dash_cd = 0.0;
        self.air_dash_used = false;
        self.shield = d.max_shield;
        self.armor = d.max_armor;
        self.hull = d.max_hull;
        self.core = d.max_core;
        self.core_exposed = false;
        self.heat = 0.0;
        self.overheat_t = 0.0;
        self.boost = 100.0;
        self.guard_meter = 100.0;
        self.surge_meter = 0.0;
        self.surge_t = 0.0;
        self.hitstun = 0.0;
        self.hit_flash = 0.0;
        self.invuln = 0.0;
        self.parry_window = 0.0;
        self.parry_cd = 0.0;
        self.charge_t = 0.0;
        self.last_hit_t = 10.0;
        self.armor_layers = 3;
        self.shield_broken = false;
        self.ko_t = 0.0;
    }

    pub fn reset_stats(&mut self) {
        self.stats = Stats::default();
    }

    pub fn is_attacking(&self) -> bool {
        self.attack.is_some()
    }

    pub fn attack_kind(&self) -> Option<AttackKind> {
        self.attack.as_ref().map(|a| a.kind)
    }

    pub fn in_hitstun(&self) -> bool {
        self.hitstun > 0.0 || self.state == State::Knockdown || self.state == State::Getup
    }

    pub fn guard_active(&self) -> bool {
        self.state == State::Guard && self.on_ground
    }

    pub fn hurtbox(&self) -> Rect {
        if self.state == State::Knockdown {
            Rect::new(self.pos.x - 14.0, self.pos.y - 16.0, 28.0, 16.0)
        } else if self.state == State::Guard {
            Rect::new(self.pos.x - 11.0, self.pos.y - 48.0, 22.0, 48.0)
        } else {
            Rect::new(self.pos.x - 12.0, self.pos.y - 52.0, 24.0, 52.0)
        }
    }

    fn def_rect(&self, def: &MoveDef) -> Rect {
        let x = if self.facing >= 0.0 {
            self.pos.x + def.hb_x
        } else {
            self.pos.x - def.hb_x - def.hb_w
        };
        Rect::new(x, self.pos.y + def.hb_y, def.hb_w, def.hb_h)
    }

    /// Hitbox for the current attack, if it is in an active frame and has not connected yet.
    pub fn attack_hitbox(&self) -> Option<Rect> {
        let a = self.attack.as_ref()?;
        if a.hit || a.frame < a.def.startup || a.frame >= a.def.startup + a.def.active {
            return None;
        }
        if a.def.radial > 0.0 {
            return Some(Rect::new(
                self.pos.x - a.def.radial,
                self.pos.y - a.def.radial * 0.5 - 24.0,
                a.def.radial * 2.0,
                a.def.radial,
            ));
        }
        Some(self.def_rect(&a.def))
    }

    pub fn attack_radial(&self) -> Option<f32> {
        let a = self.attack.as_ref()?;
        if a.hit || a.def.radial <= 0.0 || a.frame < a.def.startup || a.frame >= a.def.startup + a.def.active {
            return None;
        }
        Some(a.def.radial)
    }

    fn start_attack(&mut self, kind: AttackKind, events: &mut Vec<Event>) {
        let def = move_def(kind);
        self.attack = Some(ActiveAttack { kind, frame: 0, hit: false, def });
        self.state = State::Attack;
        self.state_t = 0.0;
        self.charge_t = 0.0;
        self.heat = (self.heat + def.heat).min(100.0);
        if self.heat >= 100.0 {
            self.overheat();
            events.push(Event::Overheat { owner: self.id });
        }
    }

    fn overheat(&mut self) {
        self.overheat_t = 1.2;
        self.heat = 55.0;
        self.attack = None;
        self.charge_t = 0.0;
        self.state = State::Idle;
    }

    fn fire_shoot(&mut self, charged: bool, events: &mut Vec<Event>) {
        let kind = if charged { AttackKind::Charged } else { AttackKind::Shoot };
        let def = move_def(kind);
        self.attack = Some(ActiveAttack { kind, frame: 0, hit: true, def });
        self.state = State::Attack;
        self.state_t = 0.0;
        self.charge_t = 0.0;
        self.heat = (self.heat + def.heat).min(100.0);
        events.push(Event::Shoot { owner: self.id, charged });
        if self.heat >= 100.0 {
            self.overheat();
            events.push(Event::Overheat { owner: self.id });
        }
    }

    fn integrate(&mut self, dt: f32, stage: &Stage, fx: &mut Particles) {
        let d = self.def();
        if !self.on_ground {
            self.vel.y += d.gravity * dt;
        }
        let prev_y = self.pos.y;
        let fall_speed = self.vel.y;
        self.pos.x += self.vel.x * dt;
        self.pos.y += self.vel.y * dt;

        if self.pos.x < stage.left {
            self.pos.x = stage.left;
            self.vel.x = 0.0;
        }
        if self.pos.x > stage.right {
            self.pos.x = stage.right;
            self.vel.x = 0.0;
        }

        let mut grounded = false;
        let mut on_plat = false;
        if self.pos.y >= stage.ground_y {
            self.pos.y = stage.ground_y;
            self.vel.y = 0.0;
            grounded = true;
        }
        if self.drop_timer <= 0.0 && self.vel.y >= 0.0 && !grounded {
            for p in &stage.platforms {
                if self.pos.x > p.x - 2.0
                    && self.pos.x < p.x + p.w + 2.0
                    && prev_y <= p.y + 0.5
                    && self.pos.y >= p.y
                {
                    self.pos.y = p.y;
                    self.vel.y = 0.0;
                    grounded = true;
                    on_plat = true;
                    break;
                }
            }
        }

        let was_air = !self.on_ground;
        self.on_ground = grounded;
        self.on_platform = on_plat;
        if grounded {
            self.air_jumps = 1;
            self.air_dash_used = false;
            if was_air && fall_speed > 240.0 && fx.enabled {
                fx.dust(self.pos, 6);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        held: &Input,
        pressed: &Input,
        _released: &Input,
        opp: &Mecha,
        stage: &Stage,
        dt: f32,
        rng: &mut Rng,
        fx: &mut Particles,
        events: &mut Vec<Event>,
    ) {
        self.state_t += dt;
        self.hit_flash = (self.hit_flash - dt).max(0.0);
        self.invuln = (self.invuln - dt).max(0.0);
        self.dash_cd = (self.dash_cd - dt).max(0.0);
        self.parry_cd = (self.parry_cd - dt).max(0.0);
        self.parry_window = (self.parry_window - dt).max(0.0);
        self.drop_timer = (self.drop_timer - dt).max(0.0);
        self.last_hit_t += dt;
        if self.surge_t > 0.0 {
            self.surge_t = (self.surge_t - dt).max(0.0);
        }
        if self.overheat_t > 0.0 {
            self.overheat_t = (self.overheat_t - dt).max(0.0);
        }

        // Resource regeneration.
        let guarding = self.state == State::Guard;
        let heat_regen = if guarding {
            26.0
        } else if self.attack.is_none() {
            12.0
        } else {
            0.0
        };
        self.heat = (self.heat - heat_regen * dt).max(0.0);
        let boost_regen = if self.on_ground { 28.0 } else { 10.0 };
        self.boost = (self.boost + boost_regen * dt).min(100.0);
        if !guarding {
            self.guard_meter = (self.guard_meter + 24.0 * dt).min(100.0);
        }
        if self.last_hit_t > 2.2 && !self.core_exposed {
            self.shield = (self.shield + 12.0 * dt).min(self.max_shield());
        }
        self.armor_layers = armor_layers(self.armor, self.max_armor());
        if self.hull <= 0.0 && !self.core_exposed {
            self.core_exposed = true;
            self.shield = 0.0;
        }
        if self.core_exposed {
            self.shield = 0.0;
        }

        // Visual only effects.
        if fx.enabled {
            if !self.on_ground && rng.chance(0.4) {
                let p = self.pos.add(Vec2::new(-self.facing * 6.0, -30.0));
                fx.thruster(p, if self.kind == Kind::Vulcan { "#ff8a3d" } else { "#35e0ff" });
            }
            if self.state == State::Dash && rng.chance(0.6) {
                fx.thruster(self.pos.add(Vec2::new(-self.facing * 8.0, -26.0)), "#9bf6ff");
            }
            if self.core_exposed && rng.chance(0.12) {
                fx.smoke(self.pos.add(Vec2::new(rng.range(-5.0, 5.0), -32.0)), 1);
            }
        }

        if self.state == State::Ko {
            self.ko_t += dt;
            self.vel.x = approach(self.vel.x, 0.0, 900.0 * dt);
            self.integrate(dt, stage, fx);
            return;
        }
        if self.state == State::Victory {
            self.vel.x = approach(self.vel.x, 0.0, 900.0 * dt);
            self.integrate(dt, stage, fx);
            return;
        }

        if self.hitstun > 0.0 {
            self.hitstun -= dt;
            self.state = if self.vel.y < -40.0 { State::Launched } else { State::Hitstun };
            self.integrate(dt, stage, fx);
            if self.on_ground && self.state == State::Launched {
                self.state = State::Knockdown;
                self.state_t = 0.0;
                self.hitstun = 0.0;
                self.vel.x = 0.0;
            }
            if self.hitstun <= 0.0 && self.state == State::Hitstun {
                self.state = State::Idle;
            }
            return;
        }
        if self.state == State::Knockdown {
            self.vel.x = approach(self.vel.x, 0.0, 1600.0 * dt);
            self.integrate(dt, stage, fx);
            if self.state_t > 0.55 {
                self.state = State::Getup;
                self.state_t = 0.0;
                self.invuln = 0.55;
            }
            return;
        }
        if self.state == State::Getup {
            self.integrate(dt, stage, fx);
            if self.state_t > 0.32 {
                self.state = State::Idle;
                self.state_t = 0.0;
            }
            return;
        }

        // Face the opponent unless committed to something.
        if self.state != State::Guard && self.attack.is_none() && self.charge_t <= 0.0 {
            self.facing = if opp.pos.x >= self.pos.x { 1.0 } else { -1.0 };
        }

        // Attack progression / cancels.
        if self.attack.is_some() {
            let mut ended = false;
            let mut chain: Option<AttackKind> = None;
            let kind;
            let frame;
            {
                let atk = self.attack.as_mut().unwrap();
                atk.frame += 1;
                kind = atk.kind;
                frame = atk.frame;
                let def = atk.def;
                match atk.kind {
                    AttackKind::Dash => {
                        self.vel.x = self.facing * def.dash_speed;
                        self.vel.y = 0.0;
                    }
                    AttackKind::AirHeavy => {
                        self.vel.y = (self.vel.y + 1200.0 * dt).min(460.0);
                        self.vel.x = self.facing * 150.0;
                    }
                    AttackKind::Sweep => {
                        self.vel.x = approach(self.vel.x, 0.0, 2600.0 * dt);
                    }
                    _ => {
                        if self.on_ground {
                            self.vel.x = approach(self.vel.x, 0.0, 2200.0 * dt);
                        }
                    }
                }
                let total = def.startup + def.active + def.recovery;
                if frame > def.startup + def.active && frame < total {
                    if pressed.light {
                        chain = match kind {
                            AttackKind::Light1 => Some(AttackKind::Light2),
                            AttackKind::Light2 => Some(AttackKind::Light3),
                            _ => None,
                        };
                    }
                    if chain.is_none() && pressed.heavy && kind == AttackKind::Medium {
                        chain = Some(AttackKind::Heavy);
                    }
                }
                if frame >= total {
                    ended = true;
                }
            }
            if let Some(next) = chain {
                self.start_attack(next, events);
                self.integrate(dt, stage, fx);
                return;
            }
            if ended {
                self.attack = None;
                self.state = if self.on_ground { State::Idle } else { State::Fall };
                self.state_t = 0.0;
            }
            self.integrate(dt, stage, fx);
            return;
        }

        // Charging a plasma shot.
        if self.charge_t > 0.0 {
            if held.shoot {
                self.charge_t += dt;
                self.state = State::Charge;
                self.vel.x = approach(self.vel.x, 0.0, 900.0 * dt);
                if self.charge_t >= 1.15 {
                    self.fire_shoot(true, events);
                }
            } else {
                let charged = self.charge_t >= 0.45;
                self.fire_shoot(charged, events);
            }
            self.integrate(dt, stage, fx);
            return;
        }

        // Surge activation.
        if pressed.surge && self.surge_meter >= 100.0 && self.overheat_t <= 0.0 {
            self.surge_meter = 0.0;
            self.surge_t = 8.0;
            self.invuln = 0.45;
            self.start_attack(AttackKind::Surge, events);
            events.push(Event::Surge { owner: self.id });
            self.integrate(dt, stage, fx);
            return;
        }

        // Guard.
        if held.guard && self.on_ground {
            if self.state != State::Guard {
                self.state = State::Guard;
                self.state_t = 0.0;
            }
            if pressed.guard && self.parry_cd <= 0.0 {
                self.parry_window = 0.15;
            }
            self.vel.x = approach(self.vel.x, 0.0, 2400.0 * dt);
            self.integrate(dt, stage, fx);
            return;
        } else if self.state == State::Guard {
            self.state = State::Idle;
            self.state_t = 0.0;
        }

        // Jump / double jump / platform drop.
        if pressed.jump {
            if self.on_ground {
                if held.down && self.on_platform {
                    self.drop_timer = 0.22;
                    self.on_ground = false;
                    self.on_platform = false;
                    self.vel.y = 60.0;
                } else {
                    self.vel.y = -self.def().jump;
                    self.on_ground = false;
                    self.on_platform = false;
                    self.air_jumps = 1;
                    self.air_dash_used = false;
                    self.state = State::Jump;
                    self.state_t = 0.0;
                    if fx.enabled {
                        fx.dust(self.pos, 4);
                    }
                }
            } else if self.air_jumps > 0 {
                self.air_jumps -= 1;
                self.vel.y = -self.def().jump * 0.92;
                self.state = State::Jump;
                self.state_t = 0.0;
                if fx.enabled {
                    fx.ring(self.pos.add(Vec2::new(0.0, -20.0)), 8.0, "#7ef9ff", 0.25, 2.0, 0.6);
                }
            }
        }

        // Dash.
        if pressed.dash && self.dash_cd <= 0.0 && self.overheat_t <= 0.0 {
            let cost = if self.on_ground { 26.0 } else { 34.0 };
            if self.on_ground && self.boost >= cost {
                self.boost -= cost;
                self.state = State::Dash;
                self.state_t = 0.0;
                self.dash_cd = 0.32;
                self.vel.x = self.facing * self.def().dash_speed;
                self.vel.y = 0.0;
                if fx.enabled {
                    fx.dust(self.pos, 6);
                }
            } else if !self.on_ground && !self.air_dash_used && self.boost >= cost {
                self.boost -= cost;
                self.air_dash_used = true;
                self.state = State::Dash;
                self.state_t = 0.0;
                self.dash_cd = 0.3;
                let dir = if held.axis() != 0.0 { held.axis() } else { self.facing };
                self.vel.x = dir * self.def().dash_speed * 0.92;
                self.vel.y = 0.0;
                if fx.enabled {
                    fx.ring(self.pos.add(Vec2::new(0.0, -24.0)), 10.0, "#9bf6ff", 0.3, 2.0, 0.7);
                }
            }
        }

        // Dash attack cancel.
        if self.state == State::Dash && pressed.light && self.on_ground {
            self.start_attack(AttackKind::Dash, events);
            self.integrate(dt, stage, fx);
            return;
        }

        // Attacks.
        if self.overheat_t <= 0.0 {
            if pressed.light {
                let kind = if !self.on_ground {
                    AttackKind::AirLight
                } else if held.down {
                    AttackKind::Sweep
                } else {
                    AttackKind::Light1
                };
                self.start_attack(kind, events);
                self.integrate(dt, stage, fx);
                return;
            }
            if pressed.heavy {
                let kind = if !self.on_ground { AttackKind::AirHeavy } else { AttackKind::Heavy };
                self.start_attack(kind, events);
                self.integrate(dt, stage, fx);
                return;
            }
            if pressed.shoot && self.heat < 95.0 {
                self.charge_t = 0.0001;
                self.state = State::Charge;
            }
        }

        // Movement.
        let ax = held.axis();
        let speed_mult = if self.overheat_t > 0.0 { 0.55 } else { 1.0 };
        if self.on_ground {
            let d = self.def();
            let target = ax * if held.down { d.walk * 0.45 } else { d.run } * speed_mult;
            let accel = if ax != 0.0 { 1800.0 } else { 2200.0 };
            self.vel.x = approach(self.vel.x, target, accel * dt);
            if self.state != State::Dash {
                self.state = if ax != 0.0 {
                    if self.vel.x.abs() > d.run * 0.72 {
                        State::Run
                    } else {
                        State::Walk
                    }
                } else {
                    State::Idle
                };
            }
        } else {
            self.vel.x += ax * 560.0 * dt;
            self.vel.x = clamp(self.vel.x, -220.0, 220.0);
            if self.state != State::Dash {
                self.state = if self.vel.y < 0.0 { State::Jump } else { State::Fall };
            }
        }
        if !self.on_ground && self.vel.y < -150.0 && !held.jump {
            self.vel.y = -150.0;
        }
        if held.down && !self.on_ground && self.vel.y > 0.0 {
            self.vel.y = (self.vel.y + 1500.0 * dt).min(520.0);
        }
        self.walk_phase += self.vel.x.abs() * dt * 0.22;
        self.integrate(dt, stage, fx);
    }
}

pub fn armor_layers(armor: f32, max: f32) -> u32 {
    if armor <= 0.0 {
        0
    } else if max <= 0.0 {
        0
    } else {
        let per = max / 3.0;
        ((armor / per).ceil() as u32).clamp(1, 3)
    }
}
