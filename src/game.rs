//! Match simulation: rounds, layered damage, hit detection, projectiles,
//! camera, hitstop and the round/match state machine.

use crate::input::Input;
use crate::math::{clamp, lerp, Rect, Vec2};
use crate::mecha::{armor_layers, move_def, ActiveAttack, AttackKind, Event, Kind, Mecha, MoveDef, State};
use crate::particles::Particles;
use crate::rng::Rng;
use crate::stage::{Stage, VIEW_W, WORLD_W};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Intro,
    Fight,
    Ko,
    RoundEnd,
    MatchEnd,
}

pub struct Banner {
    pub text: &'static str,
    pub color: &'static str,
    pub t: f32,
    pub max: f32,
    pub scale: f32,
}

#[derive(Clone, Copy)]
pub struct Camera {
    pub x: f32,
    pub shake: f32,
    pub ox: f32,
    pub oy: f32,
}

impl Camera {
    pub fn new() -> Self {
        Camera { x: 256.0, shake: 0.0, ox: 0.0, oy: 0.0 }
    }
}

pub struct Projectile {
    pub pos: Vec2,
    pub vel: Vec2,
    pub owner: usize,
    pub life: f32,
    pub charged: bool,
}

struct DamageResult {
    dealt: f32,
    shield_break: bool,
    armor_break: bool,
    core_expose: bool,
}

pub struct Match {
    pub mechas: [Mecha; 2],
    pub stage: Stage,
    pub projectiles: Vec<Projectile>,
    pub particles: Particles,
    pub cam: Camera,
    pub time: f32,
    pub round_timer: f32,
    pub round: u32,
    pub wins: [u32; 2],
    pub first_to: u32,
    pub phase: Phase,
    pub phase_t: f32,
    pub banner: Option<Banner>,
    pub hitstop: i32,
    pub shake: f32,
    pub slowmo: f32,
    pub winner: Option<usize>,
    pub overtime: bool,
    pub combo: [u32; 2],
    pub combo_timer: [f32; 2],
    pub prev: [Input; 2],
    pub headless: bool,
    pub rng: Rng,
    pub vis_rng: Rng,
    pub events: Vec<Event>,
    pub flash: f32,
    pub ko_side: Option<usize>,
}

impl Match {
    pub fn new(kinds: [Kind; 2], seed: u64, headless: bool) -> Self {
        let mut m = Match {
            mechas: [
                Mecha::new(0, kinds[0], 380.0, 1.0),
                Mecha::new(1, kinds[1], 644.0, -1.0),
            ],
            stage: Stage::new(),
            projectiles: Vec::new(),
            particles: Particles::new(!headless),
            cam: Camera::new(),
            time: 0.0,
            round_timer: 60.0,
            round: 1,
            wins: [0, 0],
            first_to: 2,
            phase: Phase::Intro,
            phase_t: 0.0,
            banner: None,
            hitstop: 0,
            shake: 0.0,
            slowmo: 1.0,
            winner: None,
            overtime: false,
            combo: [0, 0],
            combo_timer: [0.0, 0.0],
            prev: [Input::NONE; 2],
            headless,
            rng: Rng::new(seed),
            vis_rng: Rng::new(seed ^ 0x5EED_1234),
            events: Vec::new(),
            flash: 0.0,
            ko_side: None,
        };
        m.set_banner("ROUND 1", "#e8ecff", 1.1);
        m
    }

    pub fn set_banner(&mut self, text: &'static str, color: &'static str, dur: f32) {
        self.banner = Some(Banner { text, color, t: dur, max: dur, scale: 2.0 });
    }

    pub fn banner_small(&mut self, text: &'static str, color: &'static str, dur: f32) {
        self.banner = Some(Banner { text, color, t: dur, max: dur, scale: 1.0 });
    }

    fn new_round(&mut self) {
        self.mechas[0].reset_round(380.0, 1.0);
        self.mechas[1].reset_round(644.0, -1.0);
        self.projectiles.clear();
        self.particles.clear();
        self.round_timer = 60.0;
        self.overtime = false;
        self.combo = [0, 0];
        self.combo_timer = [0.0, 0.0];
        self.hitstop = 0;
        self.shake = 0.0;
        self.slowmo = 1.0;
        self.winner = None;
        self.ko_side = None;
        self.flash = 0.0;
        self.phase = Phase::Intro;
        self.phase_t = 0.0;
        self.cam.x = 256.0;
        let label = if self.wins[0] == 1 && self.wins[1] == 1 { "FINAL ROUND" } else { "ROUND 2" };
        self.set_banner(if self.round == 1 { "ROUND 1" } else { label }, "#e8ecff", 1.1);
    }

    pub fn step(&mut self, held: [Input; 2], dt: f32) {
        let dt = dt * self.slowmo;
        let pressed = [held[0].pressed(&self.prev[0]), held[1].pressed(&self.prev[1])];
        let released = [held[0].released(&self.prev[0]), held[1].released(&self.prev[1])];
        self.prev = held;

        if self.hitstop > 0 {
            self.hitstop -= 1;
            self.particles.update(dt * 0.35);
            self.update_camera(dt);
            self.flash = (self.flash - dt * 6.0).max(0.0);
            self.update_banner(dt);
            return;
        }

        self.time += dt;
        self.phase_t += dt;
        self.flash = (self.flash - dt * 5.0).max(0.0);
        self.shake = (self.shake - dt * 26.0).max(0.0);
        self.slowmo = lerp(self.slowmo, 1.0, dt * 2.0);
        self.update_banner(dt);
        self.update_combos(dt);

        match self.phase {
            Phase::Intro => {
                let none = Input::NONE;
                self.update_mechas([none, none], [none, none], [none, none], dt);
                if self.phase_t >= 1.05 {
                    self.phase = Phase::Fight;
                    self.phase_t = 0.0;
                    self.set_banner("FIGHT!", "#ffd166", 0.8);
                }
            }
            Phase::Fight => {
                self.round_timer -= dt;
                self.update_mechas(held, pressed, released, dt);
                self.push_apart();
                self.resolve_attacks();
                self.update_projectiles(dt);
                if self.round_timer <= 0.0 {
                    self.round_timer = 0.0;
                    self.time_over();
                }
            }
            Phase::Ko => {
                let none = Input::NONE;
                self.update_mechas([none, none], [none, none], [none, none], dt);
                self.update_projectiles(dt);
                if self.phase_t >= 2.1 {
                    self.phase = Phase::RoundEnd;
                    self.phase_t = 0.0;
                    self.winner = Some(1 - self.ko_side.unwrap_or(0));
                    self.wins[self.winner.unwrap()] += 1;
                    self.set_banner(
                        if self.winner.unwrap() == 0 { "P1 WINS ROUND" } else { "P2 WINS ROUND" },
                        "#e8ecff",
                        1.4,
                    );
                    if let Some(w) = self.winner {
                        self.mechas[w].state = State::Victory;
                        self.mechas[w].state_t = 0.0;
                    }
                }
            }
            Phase::RoundEnd => {
                let none = Input::NONE;
                self.update_mechas([none, none], [none, none], [none, none], dt);
                if self.phase_t >= 1.9 {
                    if self.wins[0] >= self.first_to || self.wins[1] >= self.first_to {
                        self.phase = Phase::MatchEnd;
                        self.phase_t = 0.0;
                        self.banner = None;
                    } else {
                        self.round += 1;
                        self.new_round();
                    }
                }
            }
            Phase::MatchEnd => {
                let none = Input::NONE;
                self.update_mechas([none, none], [none, none], [none, none], dt);
            }
        }

        self.particles.update(dt);
        self.process_events();
        self.update_camera(dt);
    }

    fn update_banner(&mut self, dt: f32) {
        if let Some(b) = self.banner.as_mut() {
            b.t -= dt;
            if b.t <= 0.0 {
                self.banner = None;
            }
        }
    }

    fn update_combos(&mut self, dt: f32) {
        for i in 0..2 {
            if self.combo_timer[i] > 0.0 {
                self.combo_timer[i] -= dt;
                if self.combo_timer[i] <= 0.0 {
                    self.combo[i] = 0;
                }
            }
            if !self.mechas[1 - i].in_hitstun() && self.combo_timer[i] <= 0.0 {
                self.combo[i] = 0;
            }
        }
    }

    fn update_mechas(
        &mut self,
        held: [Input; 2],
        pressed: [Input; 2],
        released: [Input; 2],
        dt: f32,
    ) {
        for i in 0..2 {
            let (m, o) = if i == 0 {
                let (a, b) = self.mechas.split_at_mut(1);
                (&mut a[0], &b[0])
            } else {
                let (a, b) = self.mechas.split_at_mut(1);
                (&mut b[0], &a[0])
            };
            m.update(
                &held[i],
                &pressed[i],
                &released[i],
                o,
                &self.stage,
                dt,
                &mut self.rng,
                &mut self.particles,
                &mut self.events,
            );
        }
    }

    fn process_events(&mut self) {
        if self.events.is_empty() {
            return;
        }
        let events = std::mem::take(&mut self.events);
        for ev in events {
            match ev {
                Event::Shoot { owner, charged } => self.spawn_projectile(owner, charged),
                Event::Surge { owner } => {
                    let pos = self.mechas[owner].pos;
                    self.particles.ring(pos.add(Vec2::new(0.0, -26.0)), 18.0, "#ffce54", 0.5, 4.0, 1.0);
                    self.particles.ring(pos.add(Vec2::new(0.0, -26.0)), 30.0, "#ff8a3d", 0.4, 3.0, 0.8);
                    self.particles.sparks(pos.add(Vec2::new(0.0, -26.0)), "#ffce54", 24, 320.0);
                    self.banner_small("SURGE", "#ffce54", 0.9);
                    self.shake = self.shake.max(6.0);
                    self.mechas[owner].stats.surges += 1;
                }
                Event::Overheat { owner } => {
                    let pos = self.mechas[owner].pos;
                    self.particles.smoke(pos.add(Vec2::new(0.0, -34.0)), 6);
                    self.particles.sparks(pos.add(Vec2::new(0.0, -34.0)), "#ff8a3d", 10, 180.0);
                    self.banner_small("OVERHEAT", "#ff8a3d", 0.9);
                }
            }
        }
    }

    fn spawn_projectile(&mut self, owner: usize, charged: bool) {
        let (pos, dir, speed) = {
            let m = &self.mechas[owner];
            (
                m.pos.add(Vec2::new(m.facing * 18.0, -30.0)),
                m.facing,
                m.def().shot_speed,
            )
        };
        self.projectiles.push(Projectile {
            pos,
            vel: Vec2::new(dir * speed, 0.0),
            owner,
            life: if charged { 1.7 } else { 1.15 },
            charged,
        });
        self.mechas[owner].stats.shots += 1;
        self.particles.flash(pos, if charged { 18.0 } else { 9.0 }, "#9bf6ff");
        self.particles.sparks(pos, "#9bf6ff", if charged { 12 } else { 5 }, 160.0);
        if charged {
            self.shake = self.shake.max(3.0);
        }
    }

    fn update_projectiles(&mut self, dt: f32) {
        let mut i = 0;
        while i < self.projectiles.len() {
            let (pos, _vel, owner, charged, life) = {
                let p = &mut self.projectiles[i];
                p.pos = p.pos.add(p.vel.mul(dt));
                p.life -= dt;
                (p.pos, p.vel, p.owner, p.charged, p.life)
            };
            if life <= 0.0 || pos.x < -40.0 || pos.x > WORLD_W + 40.0 {
                self.projectiles.remove(i);
                continue;
            }
            let target = 1 - owner;
            let hurt = self.mechas[target].hurtbox();
            let hb = Rect::new(pos.x - (if charged { 9.0 } else { 6.0 }), pos.y - 5.0, if charged { 18.0 } else { 12.0 }, 10.0);
            if hb.overlaps(hurt) && self.mechas[target].invuln <= 0.0 {
                self.projectiles.remove(i);
                let def = move_def(if charged { AttackKind::Charged } else { AttackKind::Shoot });
                self.resolve_hit(owner, target, &def, true);
                self.particles.explosion(pos, charged);
                continue;
            }
            i += 1;
        }

        // projectile vs projectile
        let n = self.projectiles.len();
        if n > 1 {
            let mut remove = vec![false; n];
            for a in 0..n {
                for b in (a + 1)..n {
                    if self.projectiles[a].owner != self.projectiles[b].owner
                        && self.projectiles[a].pos.dist(self.projectiles[b].pos) < 16.0
                    {
                        remove[a] = true;
                        remove[b] = true;
                    }
                }
            }
            for idx in (0..n).rev() {
                if remove[idx] {
                    let pos = self.projectiles[idx].pos;
                    self.projectiles.remove(idx);
                    self.particles.sparks(pos, "#9bf6ff", 8, 180.0);
                }
            }
        }
    }

    /// Fighting-game style pushbox: mechas cannot occupy the same space.
    fn push_apart(&mut self) {
        let ha = self.mechas[0].hurtbox();
        let hb = self.mechas[1].hurtbox();
        if !ha.overlaps(hb) {
            return;
        }
        let dx = self.mechas[1].pos.x - self.mechas[0].pos.x;
        let dir = if dx >= 0.0 { 1.0 } else { -1.0 };
        let min_dist = 36.0;
        let overlap = min_dist - dx.abs();
        if overlap <= 0.0 {
            return;
        }
        let push = overlap * 0.5;
        let mut a = self.mechas[0].pos.x - dir * push;
        let mut b = self.mechas[1].pos.x + dir * push;
        let (left, right) = (self.stage.left, self.stage.right);
        if a < left {
            b += left - a;
            a = left;
        }
        if a > right {
            b -= a - right;
            a = right;
        }
        if b < left {
            a += left - b;
            b = left;
        }
        if b > right {
            a -= b - right;
            b = right;
        }
        self.mechas[0].pos.x = a.clamp(left, right);
        self.mechas[1].pos.x = b.clamp(left, right);
    }

    fn resolve_attacks(&mut self) {
        for i in 0..2 {
            let j = 1 - i;
            if self.mechas[i].invuln > 0.0 {
                continue;
            }
            let radial = self.mechas[i].attack_radial();
            let hb = self.mechas[i].attack_hitbox();
            if radial.is_none() && hb.is_none() {
                continue;
            }
            let connect = if let Some(r) = radial {
                self.mechas[i].pos.dist(self.mechas[j].pos) < r + 16.0
            } else if let Some(hb) = hb {
                hb.overlaps(self.mechas[j].hurtbox())
            } else {
                false
            };
            if !connect {
                continue;
            }
            let def = {
                let a = self.mechas[i].attack.as_mut().unwrap();
                a.hit = true;
                a.def
            };
            self.resolve_hit(i, j, &def, false);
        }
    }

    fn apply_damage(&mut self, idx: usize, raw: f32, guarded: bool) -> DamageResult {
        let mut res = DamageResult { dealt: 0.0, shield_break: false, armor_break: false, core_expose: false };
        let m = &mut self.mechas[idx];
        let mut dmg = raw;
        if guarded {
            dmg *= 0.25;
        }
        if m.core_exposed {
            dmg *= 1.2;
        }

        if m.shield > 0.0 {
            let t = dmg.min(m.shield);
            m.shield -= t;
            dmg -= t;
            res.dealt += t;
            if m.shield <= 0.0 {
                m.shield = 0.0;
                res.shield_break = true;
            }
        }
        if dmg > 0.0 && m.armor > 0.0 {
            let before = armor_layers(m.armor, m.max_armor());
            let a = dmg * 0.5;
            m.armor -= a;
            dmg *= 0.65;
            res.dealt += a;
            if m.armor < 0.0 {
                m.armor = 0.0;
            }
            let after = armor_layers(m.armor, m.max_armor());
            if after < before {
                res.armor_break = true;
            }
        }
        if dmg > 0.0 {
            if m.hull > 0.0 {
                let t = dmg.min(m.hull);
                m.hull -= t;
                dmg -= t;
                res.dealt += t;
            }
            if dmg > 0.0 {
                m.core -= dmg;
                res.dealt += dmg;
            }
        }
        m.last_hit_t = 0.0;
        m.hit_flash = 0.2;
        if m.hull <= 0.0 && !m.core_exposed {
            m.core_exposed = true;
            m.shield = 0.0;
            res.core_expose = true;
        }
        if m.core < 0.0 {
            m.core = 0.0;
        }
        res
    }

    fn resolve_hit(&mut self, attacker: usize, defender: usize, def: &MoveDef, projectile: bool) {
        if self.mechas[defender].invuln > 0.0 {
            return;
        }

        // Parry: a short window after pressing guard negates the hit.
        if self.mechas[defender].parry_window > 0.0 && self.mechas[defender].on_ground {
            let pos = self.mechas[defender].pos;
            {
                let d = &mut self.mechas[defender];
                d.parry_window = 0.0;
                d.parry_cd = 0.8;
                d.heat = (d.heat - 25.0).max(0.0);
                d.surge_meter = (d.surge_meter + 20.0).min(100.0);
                d.stats.parries += 1;
            }
            self.hitstop = 12;
            self.shake = self.shake.max(7.0);
            self.set_banner("PARRY!", "#9bf6ff", 0.8);
            self.particles.sparks(pos.add(Vec2::new(0.0, -30.0)), "#9bf6ff", 18, 280.0);
            self.particles.ring(pos.add(Vec2::new(0.0, -30.0)), 14.0, "#9bf6ff", 0.35, 3.0, 0.9);
            if !projectile {
                let a = &mut self.mechas[attacker];
                a.hitstun = a.hitstun.max(0.5);
                a.state = State::Hitstun;
                a.attack = None;
                a.charge_t = 0.0;
            }
            return;
        }

        // Guard: heavy reduction, guard meter drain, chip damage.
        if self.mechas[defender].guard_active() && self.mechas[defender].guard_meter > 0.0 {
            let dealt = self.apply_damage(defender, def.damage, true).dealt;
            let push_dir = if self.mechas[attacker].pos.x < self.mechas[defender].pos.x { 1.0 } else { -1.0 };
            {
                let d = &mut self.mechas[defender];
                d.guard_meter = (d.guard_meter - def.guard_dmg * 0.55).max(0.0);
                d.stats.blocks += 1;
                d.vel.x += push_dir * def.kb_x * 0.45;
                if d.guard_meter <= 0.0 {
                    d.hitstun = 0.95;
                    d.state = State::Hitstun;
                    d.attack = None;
                    d.charge_t = 0.0;
                }
            }
            self.mechas[attacker].stats.damage_dealt += dealt;
            self.mechas[defender].stats.damage_taken += dealt;
            self.hitstop = 4;
            self.shake = self.shake.max(2.5);
            let pos = self.mechas[defender].pos;
            self.particles.sparks(pos.add(Vec2::new(0.0, -28.0)), "#7ef9ff", 8, 150.0);
            if self.mechas[defender].guard_meter <= 0.0 {
                self.set_banner("GUARD BREAK", "#ff5d8f", 1.0);
                self.hitstop = 10;
            }
            self.combo[defender] = 0;
            return;
        }

        let mut dmg = def.damage * self.mechas[attacker].def().attack_mult;
        if self.mechas[attacker].surge_t > 0.0 {
            dmg *= 1.2;
        }
        // Combo scaling keeps long stun-locks from being infinite.
        let combo_before = self.combo[attacker].min(8);
        dmg *= 0.93f32.powi(combo_before as i32).max(0.45);
        let res = self.apply_damage(defender, dmg, false);
        let dealt = res.dealt;
        self.mechas[attacker].stats.damage_dealt += dealt;
        self.mechas[attacker].stats.hits += 1;
        self.mechas[defender].stats.damage_taken += dealt;
        self.mechas[attacker].surge_meter = (self.mechas[attacker].surge_meter + def.meter).min(100.0);
        self.mechas[defender].surge_meter = (self.mechas[defender].surge_meter + def.meter * 0.6).min(100.0);

        let was_stunned = self.mechas[defender].in_hitstun();
        if was_stunned || self.combo_timer[attacker] > 0.0 {
            self.combo[attacker] += 1;
        } else {
            self.combo[attacker] = 1;
        }
        self.combo_timer[attacker] = 1.3;
        if self.combo[attacker] > self.mechas[attacker].stats.max_combo {
            self.mechas[attacker].stats.max_combo = self.combo[attacker];
        }

        let dir = if self.mechas[attacker].pos.x < self.mechas[defender].pos.x { 1.0 } else { -1.0 };
        {
            let d = &mut self.mechas[defender];
            d.hitstun = def.hitstun * (0.9f32.powi(combo_before.min(6) as i32)).max(0.55);
            d.state = State::Hitstun;
            d.attack = None;
            d.charge_t = 0.0;
            d.vel.x = dir * def.kb_x / d.def().weight;
            d.vel.y = def.kb_y / d.def().weight;
            if def.launch {
                d.on_ground = false;
                d.state = State::Launched;
            }
            if def.knockdown {
                d.hitstun = def.hitstun.max(0.55);
            }
        }

        self.hitstop = if def.damage > 80.0 { 11 } else if def.damage > 50.0 { 8 } else { 5 };
        self.shake = self.shake.max(if def.damage > 80.0 { 8.0 } else { 4.0 });
        let pos = self.mechas[defender].pos;
        self.particles.sparks(pos.add(Vec2::new(0.0, -30.0)), "#ffd166", 14, 250.0);
        self.particles.sparks(pos.add(Vec2::new(0.0, -30.0)), "#ffffff", 6, 170.0);
        let dmg_color = if dealt > 80.0 {
            "#ff8a3d"
        } else if dealt > 50.0 {
            "#ffe9a8"
        } else {
            "#ffffff"
        };
        self.particles.text(
            pos.add(Vec2::new(0.0, -62.0)),
            format!("{}", dealt.round() as i32),
            dmg_color,
            2.0,
        );
        self.particles.ring(pos.add(Vec2::new(0.0, -34.0)), 10.0, "#ffd166", 0.22, 2.0, 0.8);
        if res.shield_break {
            self.set_banner("SHIELD BREAK", "#7ef9ff", 1.0);
            self.particles.ring(pos.add(Vec2::new(0.0, -26.0)), 20.0, "#7ef9ff", 0.4, 3.0, 0.9);
        }
        if res.armor_break {
            self.set_banner("ARMOR BREAK", "#ffce54", 1.0);
            self.particles.sparks(pos.add(Vec2::new(0.0, -30.0)), "#8a97a8", 14, 220.0);
        }
        if res.core_expose {
            self.set_banner("CORE EXPOSED", "#ff5d8f", 1.3);
            self.particles.ring(pos.add(Vec2::new(0.0, -26.0)), 26.0, "#ff5d8f", 0.5, 4.0, 1.0);
            self.shake = self.shake.max(8.0);
        }

        if self.mechas[defender].core <= 0.0 {
            self.ko(defender);
        }
    }

    fn ko(&mut self, loser: usize) {
        self.phase = Phase::Ko;
        self.phase_t = 0.0;
        self.ko_side = Some(loser);
        self.winner = Some(1 - loser);
        self.slowmo = 0.35;
        self.set_banner("K.O.", "#ff5d8f", 2.0);
        self.hitstop = 14;
        self.shake = 12.0;
        self.flash = 1.0;
        {
            let m = &mut self.mechas[loser];
            m.state = State::Ko;
            m.attack = None;
            m.hitstun = 0.0;
            m.vel.x = -m.facing * 160.0;
            m.vel.y = -220.0;
            m.on_ground = false;
        }
        let pos = self.mechas[loser].pos;
        self.particles.explosion(pos.add(Vec2::new(0.0, -26.0)), true);
        self.particles.explosion(pos.add(Vec2::new(0.0, -10.0)), true);
    }

    fn time_over(&mut self) {
        let a = self.mechas[0].total_frac();
        let b = self.mechas[1].total_frac();
        if (a - b).abs() < 0.002 {
            if !self.overtime {
                self.overtime = true;
                self.round_timer = 20.0;
                self.set_banner("SUDDEN DEATH", "#ff5d8f", 1.4);
                return;
            }
            // Double time-over: award the round to the more aggressive side.
            let w = if self.mechas[0].stats.damage_dealt >= self.mechas[1].stats.damage_dealt {
                0
            } else {
                1
            };
            self.award_round(w);
            return;
        }
        let w = if a > b { 0 } else { 1 };
        self.award_round(w);
    }

    fn award_round(&mut self, w: usize) {
        self.phase = Phase::RoundEnd;
        self.phase_t = 0.0;
        self.winner = Some(w);
        self.wins[w] += 1;
        self.set_banner(if w == 0 { "P1 WINS ROUND" } else { "P2 WINS ROUND" }, "#e8ecff", 1.4);
        self.mechas[w].state = State::Victory;
        self.mechas[w].state_t = 0.0;
    }

    fn update_camera(&mut self, dt: f32) {
        if self.headless {
            return;
        }
        let mid = (self.mechas[0].pos.x + self.mechas[1].pos.x) * 0.5;
        let look = (self.mechas[0].vel.x + self.mechas[1].vel.x) * 0.06;
        let target = clamp(mid + look - VIEW_W * 0.5, 0.0, WORLD_W - VIEW_W);
        self.cam.x = lerp(self.cam.x, target, 1.0 - (-8.0 * dt).exp());
        self.cam.shake = self.shake;
        self.cam.ox = self.vis_rng.range(-self.shake, self.shake);
        self.cam.oy = self.vis_rng.range(-self.shake, self.shake) * 0.6;
    }

    pub fn mecha(&self, i: usize) -> &Mecha {
        &self.mechas[i]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fight_match() -> Match {
        let mut m = Match::new([Kind::Vulcan, Kind::Wraith], 7, true);
        m.phase = Phase::Fight;
        m.phase_t = 0.0;
        m.mechas[0].pos.x = 500.0;
        m.mechas[1].pos.x = 528.0;
        m
    }

    #[test]
    fn layers_absorb_in_order() {
        let mut m = fight_match();
        let before = (m.mechas[1].shield, m.mechas[1].armor, m.mechas[1].hull, m.mechas[1].core);
        let def = move_def(AttackKind::Light1);
        m.resolve_hit(0, 1, &def, false);
        let after = &m.mechas[1];
        assert!(after.shield < before.0, "shield must absorb first");
        assert!(after.hull <= before.2);
        assert!(after.core <= before.3);
    }

    #[test]
    fn core_destruction_triggers_ko() {
        let mut m = fight_match();
        for _ in 0..80 {
            m.apply_damage(1, 90.0, false);
        }
        assert_eq!(m.mechas[1].core, 0.0);
        let def = move_def(AttackKind::Light1);
        m.resolve_hit(0, 1, &def, false);
        assert_eq!(m.phase, Phase::Ko);
        assert_eq!(m.winner, Some(0));
    }

    #[test]
    fn guard_reduces_damage() {
        let mut m = fight_match();
        m.mechas[1].state = State::Guard;
        m.mechas[1].on_ground = true;
        let def = move_def(AttackKind::Heavy);
        m.resolve_hit(0, 1, &def, false);
        let guarded = m.mechas[1].hull;

        let mut m2 = fight_match();
        m2.resolve_hit(0, 1, &def, false);
        let unguarded = m2.mechas[1].hull;
        assert!(guarded > unguarded, "guard must reduce damage");
    }

    #[test]
    fn deterministic_simulation() {
        let mut a = Match::new([Kind::Vulcan, Kind::Wraith], 99, true);
        let mut b = Match::new([Kind::Vulcan, Kind::Wraith], 99, true);
        a.phase = Phase::Fight;
        b.phase = Phase::Fight;
        for i in 0..180 {
            let inp = Input {
                right: true,
                light: i % 11 == 0,
                jump: i % 37 == 0,
                ..Input::NONE
            };
            a.step([inp, Input::NONE], 1.0 / 60.0);
            b.step([inp, Input::NONE], 1.0 / 60.0);
        }
        assert_eq!(a.mechas[0].pos.x, b.mechas[0].pos.x);
        assert_eq!(a.mechas[0].pos.y, b.mechas[0].pos.y);
        assert_eq!(a.mechas[1].hull, b.mechas[1].hull);
    }

    #[test]
    fn pushbox_prevents_stacking() {
        let mut m = fight_match();
        m.mechas[0].pos.x = 500.0;
        m.mechas[1].pos.x = 505.0;
        m.push_apart();
        assert!((m.mechas[1].pos.x - m.mechas[0].pos.x).abs() >= 27.9);
    }
}
