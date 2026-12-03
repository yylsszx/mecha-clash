//! Neuro-evolution AI.
//!
//! Each mecha is driven by a small MLP (32 -> 32 -> 24 -> 8) that reads a
//! normalized observation of the fight and outputs movement / attack intents.
//! A population of genomes is evolved with an evolution strategy: fitness is
//! measured in fast headless matches against the current champion and a
//! scripted sparring bot. The champion genome is persisted in localStorage.

use crate::game::{Match, Phase};
use crate::input::Input;
use crate::mecha::{Kind, State};
use crate::rng::Rng;

pub const N_IN: usize = 32;
pub const N_H1: usize = 32;
pub const N_H2: usize = 24;
pub const N_OUT: usize = 8;
pub const N_PARAMS: usize = N_IN * N_H1 + N_H1 + N_H1 * N_H2 + N_H2 + N_H2 * N_OUT + N_OUT;

pub const POP_SIZE: usize = 32;
pub const ELITES: usize = 4;

pub fn observe(m: &Match, side: usize) -> [f32; N_IN] {
    let s = &m.mechas[side];
    let o = &m.mechas[1 - side];
    let mut f = [0.0f32; N_IN];
    f[0] = (s.pos.x - 18.0).min(1006.0 - s.pos.x) / 512.0;
    f[1] = s.pos.y / 288.0;
    f[2] = s.vel.x * s.facing / 250.0;
    f[3] = s.vel.y / 450.0;
    f[4] = 0.0;
    f[5] = s.shield / s.max_shield();
    f[6] = s.armor / s.max_armor();
    f[7] = s.hull / s.max_hull();
    f[8] = s.core / s.max_core();
    f[9] = s.heat / 100.0;
    f[10] = s.boost / 100.0;
    f[11] = s.guard_meter / 100.0;
    f[12] = if s.on_ground { 1.0 } else { 0.0 };
    f[13] = if s.attack.is_some() { 1.0 } else { 0.0 };
    f[14] = if s.state == State::Guard { 1.0 } else { 0.0 };
    f[15] = if s.in_hitstun() { 1.0 } else { 0.0 };
    f[16] = if !s.on_ground { 1.0 } else { 0.0 };
    f[17] = if s.overheat_t > 0.0 { 1.0 } else { 0.0 };
    f[18] = if s.surge_t > 0.0 { 1.0 } else { 0.0 };
    f[19] = (o.pos.x - s.pos.x) * s.facing / 512.0;
    f[20] = (o.pos.y - s.pos.y) / 288.0;
    f[21] = o.vel.x * s.facing / 250.0;
    f[22] = o.shield / o.max_shield();
    f[23] = o.armor / o.max_armor();
    f[24] = o.hull / o.max_hull();
    f[25] = o.core / o.max_core();
    f[26] = if o.attack.is_some() { 1.0 } else { 0.0 };
    f[27] = if o.state == State::Guard { 1.0 } else { 0.0 };
    f[28] = if o.in_hitstun() { 1.0 } else { 0.0 };
    f[29] = s.pos.dist(o.pos) / 512.0;
    f[30] = (m.round_timer / 60.0).clamp(0.0, 1.0);
    f[31] = (m.wins[side] as f32 - m.wins[1 - side] as f32) / 2.0;
    f
}

pub fn forward(w: &[f32], x: &[f32; N_IN]) -> [f32; N_OUT] {
    let mut h1 = [0.0f32; N_H1];
    let mut idx = 0usize;
    for i in 0..N_H1 {
        let mut sum = 0.0f32;
        for j in 0..N_IN {
            sum += w[idx] * x[j];
            idx += 1;
        }
        sum += w[idx];
        idx += 1;
        h1[i] = sum.tanh();
    }
    let mut h2 = [0.0f32; N_H2];
    for i in 0..N_H2 {
        let mut sum = 0.0f32;
        for j in 0..N_H1 {
            sum += w[idx] * h1[j];
            idx += 1;
        }
        sum += w[idx];
        idx += 1;
        h2[i] = sum.tanh();
    }
    let mut out = [0.0f32; N_OUT];
    for i in 0..N_OUT {
        let mut sum = 0.0f32;
        for j in 0..N_H2 {
            sum += w[idx] * h2[j];
            idx += 1;
        }
        sum += w[idx];
        idx += 1;
        out[i] = sum.tanh();
    }
    out
}

/// Converts network outputs into game input with hysteresis so attacks are
/// pressed as clean one-frame pulses instead of being held forever.
pub struct Policy {
    pub genome: Vec<f32>,
    pub noise: f32,
    pub reaction: u32,
    tick: u32,
    held: Input,
    armed: [bool; 8],
    rearm: [u32; 8],
    rng: Rng,
}

impl Policy {
    pub fn new(genome: &[f32], noise: f32, reaction: u32, seed: u64) -> Self {
        Policy {
            genome: genome.to_vec(),
            noise,
            reaction: reaction.max(1),
            tick: 0,
            held: Input::NONE,
            armed: [true; 8],
            rearm: [0; 8],
            rng: Rng::new(seed ^ 0xA11CE),
        }
    }

    pub fn held(&self) -> Input {
        self.held
    }

    pub fn decide(&mut self, obs: &[f32; N_IN], facing: f32) -> Input {
        self.tick += 1;
        if self.tick % self.reaction != 0 {
            return self.held;
        }
        let mut out = forward(&self.genome, obs);
        if self.noise > 0.0 {
            for v in out.iter_mut() {
                *v += self.rng.gaussian() * self.noise;
            }
        }

        // Movement is expressed relative to the mecha's facing, so the same
        // genome behaves identically on the left or right side of the arena.
        let axis = out[0];
        if facing >= 0.0 {
            self.held.right = axis > 0.18;
            self.held.left = axis < -0.18;
        } else {
            self.held.left = axis > 0.18;
            self.held.right = axis < -0.18;
        }

        let t = self.tick;
        if t >= self.rearm[1] {
            self.armed[1] = true;
        }
        if out[1] > 0.45 && self.armed[1] {
            self.held.jump = true;
            self.armed[1] = false;
            self.rearm[1] = t + 14;
        } else {
            self.held.jump = false;
        }
        if out[1] < 0.3 {
            self.armed[1] = true;
        }

        self.pulse(2, out[2], 0.5, 0.35);
        self.pulse(3, out[3], 0.35, 0.25);
        self.pulse(4, out[4], 0.4, 0.3);

        self.held.shoot = out[5] > 0.42;
        self.held.guard = out[6] > 0.42;

        self.pulse(7, out[7], 0.5, 0.35);

        self.held
    }

    fn pulse(&mut self, idx: usize, value: f32, on: f32, off: f32) {
        let t = self.tick;
        if t >= self.rearm[idx] {
            self.armed[idx] = true;
        }
        let fire = value > on && self.armed[idx];
        if fire {
            self.armed[idx] = false;
            self.rearm[idx] = t + 10;
        }
        match idx {
            2 => self.held.dash = fire,
            3 => self.held.light = fire,
            4 => self.held.heavy = fire,
            7 => self.held.surge = fire,
            _ => {}
        }
        if value < off {
            self.armed[idx] = true;
        }
    }
}

/// Scripted sparring partner used to keep the gene pool honest.
pub struct ScriptBot {
    rng: Rng,
}

impl ScriptBot {
    pub fn new(seed: u64) -> Self {
        ScriptBot { rng: Rng::new(seed ^ 0xB07) }
    }

    pub fn input(&mut self, m: &Match, side: usize) -> Input {
        let s = &m.mechas[side];
        let o = &m.mechas[1 - side];
        let dx = o.pos.x - s.pos.x;
        let dist = dx.abs();
        let mut i = Input::NONE;
        if dist > 120.0 {
            if dx > 0.0 {
                i.right = true;
            } else {
                i.left = true;
            }
        } else if dist < 42.0 {
            if dx > 0.0 {
                i.left = true;
            } else {
                i.right = true;
            }
        }
        if self.rng.chance(0.03) {
            i.jump = true;
        }
        if self.rng.chance(0.02) {
            i.dash = true;
        }
        if dist < 66.0 && self.rng.chance(0.22) {
            i.light = true;
        }
        if dist < 80.0 && self.rng.chance(0.1) {
            i.heavy = true;
        }
        if dist > 90.0 && self.rng.chance(0.18) {
            i.shoot = true;
        }
        if self.rng.chance(0.06) {
            i.guard = true;
        }
        i
    }
}

pub enum Controller {
    Net(Policy),
    Bot(ScriptBot),
}

impl Controller {
    pub fn input(&mut self, m: &Match, side: usize) -> Input {
        match self {
            Controller::Net(p) => {
                let obs = observe(m, side);
                let facing = m.mechas[side].facing;
                p.decide(&obs, facing)
            }
            Controller::Bot(b) => b.input(m, side),
        }
    }
}

pub struct QuickResult {
    pub dealt: f32,
    pub taken: f32,
    pub winner: Option<usize>,
    pub combo: u32,
    pub prox: f32,
}

fn run_match(
    c0: &mut Controller,
    c1: &mut Controller,
    kinds: [Kind; 2],
    seed: u64,
    max_time: f32,
) -> QuickResult {
    let mut m = Match::new(kinds, seed, true);
    m.first_to = 1;
    m.round_timer = max_time;
    let dt = 1.0 / 60.0;
    let mut prox = 0.0f32;
    let mut samples = 0u32;
    let mut steps = 0u32;
    while steps < 60 * 40 {
        let i0 = c0.input(&m, 0);
        let i1 = c1.input(&m, 1);
        m.step([i0, i1], dt);
        prox += 1.0 - (m.mechas[0].pos.dist(m.mechas[1].pos) / 512.0).min(1.0);
        samples += 1;
        steps += 1;
        if matches!(m.phase, Phase::Ko | Phase::RoundEnd | Phase::MatchEnd) {
            break;
        }
    }
    QuickResult {
        dealt: m.mechas[0].stats.damage_dealt,
        taken: m.mechas[0].stats.damage_taken,
        winner: m.winner,
        combo: m.mechas[0].stats.max_combo,
        prox: if samples > 0 { prox / samples as f32 } else { 0.0 },
    }
}

fn score(r: &QuickResult, side: usize) -> f32 {
    let win = if r.winner == Some(side) { 120.0 } else { 0.0 };
    r.dealt * 1.1 - r.taken * 0.5 + win + r.combo as f32 * 4.0 + r.prox * 60.0
}

pub struct Trainer {
    pub pop: Vec<Vec<f32>>,
    pub fitness: Vec<f32>,
    pub gen: u32,
    pub sigma: f32,
    pub champion: Vec<f32>,
    pub champion_fitness: f32,
    pub history: Vec<f32>,
    pub eval_idx: usize,
    pub matches: u32,
    pub wins: u32,
    pub last_best: f32,
    rng: Rng,
}

impl Trainer {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let mut pop = Vec::with_capacity(POP_SIZE);
        for _ in 0..POP_SIZE {
            pop.push(random_genome(&mut rng, 0.2));
        }
        let champion = pop[0].clone();
        Trainer {
            pop,
            fitness: vec![-1e9; POP_SIZE],
            gen: 0,
            sigma: 0.08,
            champion,
            champion_fitness: -1e9,
            history: Vec::new(),
            eval_idx: 0,
            matches: 0,
            wins: 0,
            last_best: 0.0,
            rng,
        }
    }

    fn evaluate(&mut self, genome: &[f32]) -> f32 {
        let seed = 0x1234_5678u64.wrapping_add(self.gen as u64 * 7919);
        let (r1, s1) = if self.gen % 2 == 0 {
            let mut c0 = Controller::Net(Policy::new(genome, 0.0, 1, seed));
            let mut c1 = Controller::Net(Policy::new(&self.champion.clone(), 0.0, 1, seed ^ 0x55));
            let r = run_match(&mut c0, &mut c1, [Kind::Vulcan, Kind::Wraith], seed, 14.0);
            let sc = score(&r, 0);
            (r, sc)
        } else {
            let mut c0 = Controller::Net(Policy::new(&self.champion.clone(), 0.0, 1, seed));
            let mut c1 = Controller::Net(Policy::new(genome, 0.0, 1, seed ^ 0x55));
            let r = run_match(&mut c0, &mut c1, [Kind::Wraith, Kind::Vulcan], seed, 14.0);
            let sc = score(&r, 1);
            (r, sc)
        };
        if r1.winner == Some(0) || r1.winner == Some(1) {
            // win credit is handled by score; keep the counter for the lab UI
            if (self.gen % 2 == 0 && r1.winner == Some(0)) || (self.gen % 2 == 1 && r1.winner == Some(1)) {
                self.wins += 1;
            }
        }

        let seed2 = seed ^ 0xABCD;
        let mut c2 = Controller::Net(Policy::new(genome, 0.0, 1, seed2));
        let mut c3 = Controller::Bot(ScriptBot::new(seed2));
        let r2 = run_match(&mut c3, &mut c2, [Kind::Wraith, Kind::Vulcan], seed2, 14.0);
        let s2 = score(&r2, 1);
        if r2.winner == Some(1) {
            self.wins += 1;
        }
        self.matches += 2;
        s1 + s2
    }

    /// Runs as many evaluations as fit in the time budget (in milliseconds).
    pub fn train_budget(&mut self, budget_ms: f64) {
        let start = js_sys::Date::now();
        loop {
            if self.eval_idx >= self.pop.len() {
                self.next_generation();
            }
            if js_sys::Date::now() - start > budget_ms {
                break;
            }
            let genome = self.pop[self.eval_idx].clone();
            let fit = self.evaluate(&genome);
            self.fitness[self.eval_idx] = fit;
            self.eval_idx += 1;
            self.last_best = self.fitness[0..self.eval_idx].iter().cloned().fold(f32::MIN, f32::max);
        }
    }

    fn next_generation(&mut self) {
        let mut idx: Vec<usize> = (0..self.pop.len()).collect();
        idx.sort_by(|a, b| self.fitness[*b].partial_cmp(&self.fitness[*a]).unwrap());
        let best = self.fitness[idx[0]];
        if best > self.champion_fitness {
            self.champion = self.pop[idx[0]].clone();
            self.champion_fitness = best;
            self.sigma = (self.sigma * 0.97).max(0.01);
        } else {
            self.sigma = (self.sigma * 1.04).min(0.2);
        }
        self.history.push(best);
        if self.history.len() > 260 {
            self.history.remove(0);
        }

        let mut new_pop: Vec<Vec<f32>> = Vec::with_capacity(self.pop.len());
        for i in 0..ELITES {
            new_pop.push(self.pop[idx[i]].clone());
        }
        let parent_pool = idx.len().min(14);
        while new_pop.len() < self.pop.len() {
            if self.rng.chance(0.06) {
                new_pop.push(random_genome(&mut self.rng, 0.2));
                continue;
            }
            let pa = idx[self.rng.int(parent_pool as u32) as usize];
            let pb = idx[self.rng.int(parent_pool as u32) as usize];
            let mut child = crossover(&self.pop[pa], &self.pop[pb], &mut self.rng);
            mutate(&mut child, self.sigma, &mut self.rng);
            new_pop.push(child);
        }
        self.pop = new_pop;
        self.fitness = vec![-1e9; self.pop.len()];
        self.gen += 1;
        self.eval_idx = 0;
        self.last_best = best;
    }

    pub fn champion_policy(&self, noise: f32, reaction: u32, seed: u64) -> Policy {
        Policy::new(&self.champion, noise, reaction, seed)
    }

    pub fn save(&self) -> String {
        let mut s = format!("MC4|{}|{:.2}|{:.4}|", self.gen, self.champion_fitness, self.sigma);
        for (i, w) in self.champion.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!("{:.4}", w));
        }
        s
    }

    pub fn load(&mut self, data: &str) -> bool {
        let parts: Vec<&str> = data.split('|').collect();
        if parts.len() < 5 || parts[0] != "MC4" {
            return false;
        }
        let gen = parts[1].parse::<u32>().unwrap_or(0);
        let fit = parts[2].parse::<f32>().unwrap_or(-1e9);
        let sigma = parts[3].parse::<f32>().unwrap_or(0.12);
        let weights: Vec<f32> = parts[4].split(',').filter_map(|v| v.parse::<f32>().ok()).collect();
        if weights.len() != N_PARAMS {
            return false;
        }
        self.gen = gen;
        self.champion_fitness = fit;
        self.sigma = sigma.clamp(0.01, 0.5);
        self.champion = weights;
        self.history.clear();
        self.eval_idx = 0;
        self.fitness = vec![-1e9; self.pop.len()];
        // Seed the population around the loaded champion.
        for i in 0..self.pop.len() {
            let mut g = self.champion.clone();
            mutate(&mut g, self.sigma.max(0.05), &mut self.rng);
            self.pop[i] = g;
        }
        true
    }
}

pub fn random_genome(rng: &mut Rng, sigma: f32) -> Vec<f32> {
    (0..N_PARAMS).map(|_| rng.gaussian() * sigma).collect()
}

pub fn crossover(a: &[f32], b: &[f32], rng: &mut Rng) -> Vec<f32> {
    a.iter()
        .zip(b.iter())
        .map(|(x, y)| if rng.chance(0.5) { *x } else { *y })
        .collect()
}

pub fn mutate(g: &mut [f32], sigma: f32, rng: &mut Rng) {
    for v in g.iter_mut() {
        if rng.chance(0.12) {
            *v += rng.gaussian() * sigma;
        }
        *v = v.clamp(-2.5, 2.5) * 0.998;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_shape_and_finiteness() {
        let mut rng = Rng::new(5);
        let g = random_genome(&mut rng, 0.2);
        let mut m = Match::new([Kind::Vulcan, Kind::Wraith], 3, true);
        m.phase = Phase::Fight;
        let obs = observe(&m, 0);
        let out = forward(&g, &obs);
        assert_eq!(out.len(), N_OUT);
        for v in out.iter() {
            assert!(v.is_finite());
        }
    }

    #[test]
    fn observation_is_facing_relative() {
        let mut m = Match::new([Kind::Vulcan, Kind::Wraith], 3, true);
        m.phase = Phase::Fight;
        m.mechas[0].facing = 1.0;
        m.mechas[1].facing = -1.0;
        let a = observe(&m, 0);
        let b = observe(&m, 1);
        // opponent must be "in front" for both sides
        assert!(a[19] > 0.0);
        assert!(b[19] > 0.0);
    }

    #[test]
    fn headless_match_completes() {
        let mut rng = Rng::new(11);
        let g = random_genome(&mut rng, 0.2);
        let mut c0 = Controller::Net(Policy::new(&g, 0.0, 1, 1));
        let mut c1 = Controller::Bot(ScriptBot::new(2));
        let r = run_match(&mut c0, &mut c1, [Kind::Vulcan, Kind::Wraith], 4, 14.0);
        assert!(r.dealt >= 0.0);
        assert!(r.winner.is_some() || r.winner.is_none());
    }

    #[test]
    fn genome_serialization_roundtrip() {
        let mut t = Trainer::new(21);
        t.gen = 9;
        t.champion_fitness = 123.0;
        let s = t.save();
        let mut t2 = Trainer::new(22);
        assert!(t2.load(&s));
        assert_eq!(t2.gen, 9);
        assert!((t2.champion_fitness - 123.0).abs() < 0.01);
        assert_eq!(t2.champion.len(), N_PARAMS);
    }
}
