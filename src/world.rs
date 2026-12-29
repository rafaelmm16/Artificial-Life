use crate::creature::{Creature, CreatureState};
use crate::genome::{Genome, Species};
use rand::Rng;
use std::collections::VecDeque;
use std::f32::consts::TAU;

/// Limite máximo de amostras guardadas nos gráficos de histórico.
pub const MAX_HISTORY: usize = 240;

/// Limite de segurança para manter boa performance mesmo em 10x ou WASM.
pub const MAX_CREATURES: usize = 360;
pub const MAX_FOOD: usize = 440;

/// Duração de um ciclo completo das estações (em segundos de simulação).
pub const SEASON_PERIOD: f32 = 90.0;

/// Uma unidade de comida (nutriente/planta) no ecossistema.
#[derive(Debug, Clone, Copy)]
pub struct Food {
    pub x: f32,
    pub y: f32,
    pub energy: f32,
    pub radius: f32,
}

/// Foto estatística periódica para alimentar os gráficos em tempo real.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, Default)]
pub struct StatsSample {
    pub time: f32,
    pub foragers: usize,
    pub titans: usize,
    pub swarmers: usize,
    pub predators: usize,
    pub food_count: usize,
    pub avg_speed: f32,
    pub avg_vision: f32,
    pub avg_size: f32,
    pub avg_evo_level: f32,
    pub max_generation: u32,
}

/// Configuração ajustável em tempo real pelo usuário.
#[derive(Debug, Clone)]
pub struct SimConfig {
    pub food_spawn_rate: f32, // comidas por segundo (base)
    pub mutation_rate: f32,   // probabilidade de mutação por gene (0..=1)
    pub allow_predators: bool,
    pub auto_reseed: bool,
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            food_spawn_rate: 15.0,
            mutation_rate: 0.55,
            allow_predators: true,
            auto_reseed: true,
        }
    }
}

/// Evento visual leve emitido pela simulação para disparar partículas/efeitos.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub enum VisualEvent {
    Eat { x: f32, y: f32 },
    Birth { x: f32, y: f32, species: Species },
    Kill { x: f32, y: f32 },
    CannibalTransform { x: f32, y: f32 },
}

/// Estado completo do ecossistema evolutivo.
pub struct World {
    pub width: f32,
    pub height: f32,
    pub creatures: Vec<Creature>,
    pub food: Vec<Food>,
    pub events: Vec<VisualEvent>,
    pub config: SimConfig,
    pub sim_time: f32,
    pub total_births: u64,
    pub total_deaths: u64,
    pub cannibal_conversions: u64,
    pub max_generation_ever: u32,
    pub max_evo_level_ever: u32,
    pub initial_avg_speed: f32,
    pub initial_avg_vision: f32,
    pub initial_avg_size: f32,
    pub history: VecDeque<StatsSample>,
    next_id: u64,
    food_accumulator: f32,
    stats_timer: f32,
}

impl World {
    pub fn new<R: Rng>(width: f32, height: f32, config: SimConfig, rng: &mut R) -> Self {
        let mut world = Self {
            width: width.max(200.0),
            height: height.max(200.0),
            creatures: Vec::with_capacity(128),
            food: Vec::with_capacity(MAX_FOOD),
            events: Vec::with_capacity(64),
            config,
            sim_time: 0.0,
            total_births: 0,
            total_deaths: 0,
            cannibal_conversions: 0,
            max_generation_ever: 1,
            max_evo_level_ever: 1,
            initial_avg_speed: 0.0,
            initial_avg_vision: 0.0,
            initial_avg_size: 0.0,
            history: VecDeque::with_capacity(MAX_HISTORY),
            next_id: 1,
            food_accumulator: 0.0,
            stats_timer: 0.0,
        };

        let pred_count = if world.config.allow_predators { 3 } else { 0 };
        world.seed_initial(20, 10, 16, pred_count, 165, rng);
        let init = world.current_stats();
        world.initial_avg_speed = init.avg_speed;
        world.initial_avg_vision = init.avg_vision;
        world.initial_avg_size = init.avg_size;
        world.record_stats();
        world
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        self.width = width.max(200.0);
        self.height = height.max(200.0);
        for c in &mut self.creatures {
            c.x = c.x.rem_euclid(self.width);
            c.y = c.y.rem_euclid(self.height);
        }
        for f in &mut self.food {
            f.x = f.x.rem_euclid(self.width);
            f.y = f.y.rem_euclid(self.height);
        }
    }

    /// Semeia todas as espécies iniciais e comida.
    pub fn seed_initial<R: Rng>(
        &mut self,
        foragers: usize,
        titans: usize,
        swarmers: usize,
        predators: usize,
        food_count: usize,
        rng: &mut R,
    ) {
        for _ in 0..foragers {
            self.spawn_species(Species::Forager, rng);
        }
        for _ in 0..titans {
            self.spawn_species(Species::Titan, rng);
        }
        for _ in 0..swarmers {
            self.spawn_species(Species::Swarmer, rng);
        }
        for _ in 0..predators {
            self.spawn_species(Species::Predator, rng);
        }
        for _ in 0..food_count {
            self.spawn_random_food(rng);
        }
    }

    pub fn spawn_species<R: Rng>(&mut self, species: Species, rng: &mut R) {
        if self.creatures.len() >= MAX_CREATURES {
            return;
        }
        let actual_species = if species == Species::Predator && !self.config.allow_predators {
            Species::Forager
        } else {
            species
        };
        let genome = Genome::for_species(actual_species, rng);
        let x = rng.gen_range(0.0..self.width);
        let y = rng.gen_range(0.0..self.height);
        let initial_energy = genome.max_energy() * 0.70;
        let id = self.alloc_id();
        self.creatures
            .push(Creature::new(id, x, y, genome, 1, initial_energy, rng));
        self.total_births += 1;
    }

    pub fn spawn_random_herbivore_mix<R: Rng>(&mut self, count: usize, rng: &mut R) {
        for _ in 0..count {
            let sp = Species::random_herbivore(rng);
            self.spawn_species(sp, rng);
        }
    }

    pub fn spawn_random_food<R: Rng>(&mut self, rng: &mut R) {
        if self.food.len() >= MAX_FOOD {
            return;
        }
        // 40% de chance de nascer perto de outra comida (forma manchas férteis naturais)
        let (x, y) = if !self.food.is_empty() && rng.gen::<f32>() < 0.40 {
            let anchor = self.food[rng.gen_range(0..self.food.len())];
            let dx = rng.gen_range(-46.0..=46.0);
            let dy = rng.gen_range(-46.0..=46.0);
            (
                (anchor.x + dx).rem_euclid(self.width),
                (anchor.y + dy).rem_euclid(self.height),
            )
        } else {
            (
                rng.gen_range(0.0..self.width),
                rng.gen_range(0.0..self.height),
            )
        };

        self.food.push(Food {
            x,
            y,
            energy: rng.gen_range(26.0..=38.0),
            radius: 3.4,
        });
    }

    /// Adiciona comida em uma posição específica (ex: clique direito do usuário).
    pub fn spawn_food_at(&mut self, x: f32, y: f32, energy: f32) {
        if self.food.len() >= MAX_FOOD {
            return;
        }
        self.food.push(Food {
            x: x.rem_euclid(self.width),
            y: y.rem_euclid(self.height),
            energy,
            radius: 3.8,
        });
    }

    /// Multiplicador sazonal (oscila entre 0.55x no inverno e 1.45x na primavera).
    pub fn season_multiplier(&self) -> f32 {
        let phase = (self.sim_time / SEASON_PERIOD) * TAU;
        1.0 + 0.45 * phase.sin()
    }

    pub fn season_name(&self) -> &'static str {
        let norm = self.season_norm();
        if norm < 0.25 {
            "Primavera"
        } else if norm < 0.50 {
            "Verao"
        } else if norm < 0.75 {
            "Outono"
        } else {
            "Inverno"
        }
    }

    pub fn season_norm(&self) -> f32 {
        (self.sim_time % SEASON_PERIOD) / SEASON_PERIOD
    }

    /// Encontra a criatura mais próxima de um ponto clicado na tela.
    pub fn find_creature_at(&self, x: f32, y: f32) -> Option<u64> {
        let mut best: Option<(u64, f32)> = None;
        for c in &self.creatures {
            let dx = c.x - x;
            let dy = c.y - y;
            let dist = (dx * dx + dy * dy).sqrt();
            let hit_radius = (c.genome.size + 8.0).max(14.0);
            if dist <= hit_radius && best.map_or(true, |(_, d)| dist < d) {
                best = Some((c.id, dist));
            }
        }
        best.map(|(id, _)| id)
    }

    pub fn get_creature(&self, id: u64) -> Option<&Creature> {
        self.creatures.iter().find(|c| c.id == id)
    }

    /// Avança a simulação em `dt` segundos.
    pub fn update<R: Rng>(&mut self, dt: f32, rng: &mut R) {
        self.sim_time += dt;

        // 1. Crescimento contínuo de comida modulado pelas estações
        let effective_food_rate = self.config.food_spawn_rate * self.season_multiplier();
        self.food_accumulator += effective_food_rate * dt;
        while self.food_accumulator >= 1.0 {
            self.food_accumulator -= 1.0;
            self.spawn_random_food(rng);
        }

        // Snapshot leve para decisões sensoriais sem conflito de borrow
        // (id, x, y, size, species, energy_ratio)
        let snapshots: Vec<(u64, f32, f32, f32, Species, f32)> = self
            .creatures
            .iter()
            .map(|c| {
                (
                    c.id,
                    c.x,
                    c.y,
                    c.genome.size,
                    c.genome.species,
                    c.energy_ratio(),
                )
            })
            .collect();

        let world_w = self.width;
        let world_h = self.height;
        let allow_predators = self.config.allow_predators;

        // 2. Percepção, decisão e movimento de cada criatura
        for c in &mut self.creatures {
            let vision_sq = c.genome.vision_radius * c.genome.vision_radius;
            let is_pred = allow_predators && c.genome.is_predator();

            let mut desired_angle: Option<f32> = None;
            let mut speed_factor = 0.55_f32;
            c.target_pos = None;

            if is_pred {
                // Predador só caça quando não está saciado (< 85% de energia)
                let hungry = c.energy_ratio() < 0.85;
                let mut best_prey: Option<(f32, f32, f32)> = None;
                if hungry {
                    for &(oid, ox, oy, osize, osp, _) in &snapshots {
                        if oid == c.id || osp == Species::Predator {
                            continue;
                        }
                        // Titãs exigem predador grande; demais presas até 1.20x o tamanho
                        let max_prey_size = if osp == Species::Titan {
                            c.genome.size * 1.05
                        } else {
                            c.genome.size * 1.22
                        };
                        if osize > max_prey_size {
                            continue;
                        }
                        let (dx, dy) = toroidal_delta(c.x, c.y, ox, oy, world_w, world_h);
                        let dist_sq = dx * dx + dy * dy;
                        if dist_sq <= vision_sq && best_prey.map_or(true, |b| dist_sq < b.0) {
                            best_prey = Some((dist_sq, dx, dy));
                            c.target_pos = Some((ox, oy));
                        }
                    }
                }

                if let Some((_, dx, dy)) = best_prey {
                    desired_angle = Some(dy.atan2(dx));
                    speed_factor = 1.0;
                    c.state = CreatureState::Hunting;
                } else {
                    speed_factor = 0.48;
                    c.state = CreatureState::Wandering;
                }
            } else {
                // Não-predadores: primeiro verificam ameaças (predadores próximos)
                let mut threat: Option<(f32, f32, f32)> = None;
                if allow_predators {
                    for &(oid, ox, oy, osize, osp, _) in &snapshots {
                        if oid == c.id || osp != Species::Predator {
                            continue;
                        }
                        let danger_size = if c.genome.species == Species::Titan {
                            c.genome.size * 0.92
                        } else {
                            c.genome.size * 0.78
                        };
                        if osize < danger_size {
                            continue;
                        }
                        let (dx, dy) = toroidal_delta(c.x, c.y, ox, oy, world_w, world_h);
                        let dist_sq = dx * dx + dy * dy;
                        if dist_sq <= vision_sq && threat.map_or(true, |t| dist_sq < t.0) {
                            threat = Some((dist_sq, dx, dy));
                        }
                    }
                }

                if let Some((_, dx, dy)) = threat {
                    desired_angle = Some((-dy).atan2(-dx));
                    speed_factor = 1.0;
                    c.state = CreatureState::Fleeing;
                } else if let Some((dx, dy, fx, fy)) =
                    nearest_food(c.x, c.y, vision_sq, world_w, world_h, &self.food)
                {
                    desired_angle = Some(dy.atan2(dx));
                    speed_factor = if c.energy_ratio() < 0.50 { 0.98 } else { 0.84 };
                    c.state = CreatureState::Foraging;
                    c.target_pos = Some((fx, fy));
                } else if allow_predators && c.energy_ratio() < 0.28 {
                    // FOME EXTREMA sem comida à vista: pode tentar canibalismo contra alguém menor da própria espécie!
                    let mut kin_prey: Option<(f32, f32, f32)> = None;
                    for &(oid, ox, oy, osize, osp, oenergy) in &snapshots {
                        if oid == c.id || osp != c.genome.species {
                            continue;
                        }
                        // Ataca membros menores ou mais debilitados da mesma espécie
                        if osize <= c.genome.size * 1.02 && oenergy <= c.energy_ratio() + 0.25 {
                            let (dx, dy) = toroidal_delta(c.x, c.y, ox, oy, world_w, world_h);
                            let dist_sq = dx * dx + dy * dy;
                            if dist_sq <= vision_sq && kin_prey.map_or(true, |k| dist_sq < k.0) {
                                kin_prey = Some((dist_sq, dx, dy));
                                c.target_pos = Some((ox, oy));
                            }
                        }
                    }

                    if let Some((_, dx, dy)) = kin_prey {
                        desired_angle = Some(dy.atan2(dx));
                        speed_factor = 1.0;
                        c.state = CreatureState::Cannibalizing;
                    } else {
                        c.state = CreatureState::Wandering;
                    }
                } else {
                    // Enxames (Swarmer) tendem a nadar em cardume quando explorando
                    if c.genome.species == Species::Swarmer {
                        let mut sum_dx = 0.0f32;
                        let mut sum_dy = 0.0f32;
                        let mut neighbors = 0u32;
                        for &(oid, ox, oy, _, osp, _) in &snapshots {
                            if oid == c.id || osp != Species::Swarmer {
                                continue;
                            }
                            let (dx, dy) = toroidal_delta(c.x, c.y, ox, oy, world_w, world_h);
                            let dist_sq = dx * dx + dy * dy;
                            if dist_sq > 25.0 * 25.0 && dist_sq <= vision_sq {
                                sum_dx += dx;
                                sum_dy += dy;
                                neighbors += 1;
                            }
                        }
                        if neighbors > 0 {
                            desired_angle = Some(sum_dy.atan2(sum_dx));
                            speed_factor = 0.68;
                        }
                    }
                    c.state = CreatureState::Wandering;
                }
            }

            if let Some(angle) = desired_angle {
                c.steer_toward(angle, dt);
            } else {
                c.update_wander(dt, rng);
            }

            c.step_physics(dt, speed_factor, world_w, world_h);
        }

        // 3. Alimentação (plantas) — quanto mais come, mais evolui individualmente!
        let mut eaten_food = vec![false; self.food.len()];
        for c in &mut self.creatures {
            if c.genome.is_predator() {
                continue;
            }
            let plant_efficiency = (1.0 - c.genome.diet * 1.1).max(0.35);
            for (fi, f) in self.food.iter().enumerate() {
                if eaten_food[fi] {
                    continue;
                }
                let (dx, dy) = toroidal_delta(c.x, c.y, f.x, f.y, world_w, world_h);
                let eat_dist = c.genome.size + f.radius;
                if dx * dx + dy * dy <= eat_dist * eat_dist {
                    eaten_food[fi] = true;
                    c.eat_plant(f.energy * plant_efficiency);
                    if self.events.len() < 120 {
                        self.events.push(VisualEvent::Eat { x: f.x, y: f.y });
                    }
                    if c.evolution_level > self.max_evo_level_ever {
                        self.max_evo_level_ever = c.evolution_level;
                    }
                    break;
                }
            }
        }
        let mut idx = 0;
        self.food.retain(|_| {
            let keep = !eaten_food[idx];
            idx += 1;
            keep
        });

        // 4. Predação & Canibalismo (comer alguém da própria espécie transforma em Predador!)
        if allow_predators {
            let len = self.creatures.len();
            let mut killed = vec![false; len];

            for i in 0..len {
                if killed[i] {
                    continue;
                }
                let is_pred = self.creatures[i].genome.is_predator();
                let is_cannibal = self.creatures[i].state == CreatureState::Cannibalizing;

                if !is_pred && !is_cannibal {
                    continue;
                }
                if is_pred && self.creatures[i].energy_ratio() >= 0.88 {
                    continue;
                }

                let px = self.creatures[i].x;
                let py = self.creatures[i].y;
                let psize = self.creatures[i].genome.size;
                let pspecies = self.creatures[i].genome.species;
                let pdiet = self.creatures[i].genome.diet;

                for j in 0..len {
                    if i == j || killed[j] {
                        continue;
                    }
                    let prey_species = self.creatures[j].genome.species;
                    let prey_size = self.creatures[j].genome.size;
                    let prey_energy = self.creatures[j].energy;
                    let prey_x = self.creatures[j].x;
                    let prey_y = self.creatures[j].y;

                    if is_pred {
                        if prey_species == Species::Predator {
                            continue;
                        }
                        let max_prey = if prey_species == Species::Titan {
                            psize * 1.05
                        } else {
                            psize * 1.22
                        };
                        if prey_size > max_prey {
                            continue;
                        }
                    } else {
                        // Canibalismo por fome: come um membro da própria espécie!
                        if prey_species != pspecies || prey_size > psize * 1.05 {
                            continue;
                        }
                    }

                    let (dx, dy) = toroidal_delta(px, py, prey_x, prey_y, world_w, world_h);
                    let catch_dist = psize + prey_size * 0.82;
                    if dx * dx + dy * dy <= catch_dist * catch_dist {
                        killed[j] = true;
                        let same_species = prey_species == pspecies;
                        let meat_gain = (26.0 + prey_energy * 0.40) * (0.65 + 0.35 * pdiet);
                        let turned =
                            self.creatures[i].eat_creature(meat_gain, same_species, allow_predators);
                        if turned {
                            self.cannibal_conversions += 1;
                            if self.events.len() < 120 {
                                self.events.push(VisualEvent::CannibalTransform { x: px, y: py });
                            }
                        } else if self.events.len() < 120 {
                            self.events.push(VisualEvent::Kill { x: prey_x, y: prey_y });
                        }
                        if self.creatures[i].evolution_level > self.max_evo_level_ever {
                            self.max_evo_level_ever = self.creatures[i].evolution_level;
                        }
                        break;
                    }
                }
            }

            let mut ci = 0;
            let mut deaths = 0u64;
            self.creatures.retain(|_| {
                let alive = !killed[ci];
                if !alive {
                    deaths += 1;
                }
                ci += 1;
                alive
            });
            self.total_deaths += deaths;
        }

        // 5. Reprodução
        let mut newborns = Vec::new();
        let current_pop = self.creatures.len();
        let mut remaining_slots = MAX_CREATURES.saturating_sub(current_pop);

        for c in &mut self.creatures {
            if remaining_slots == 0 {
                break;
            }
            if c.can_reproduce() {
                let child_id = self.next_id;
                self.next_id += 1;
                let child = c.reproduce(
                    child_id,
                    self.config.mutation_rate,
                    allow_predators,
                    world_w,
                    world_h,
                    rng,
                );
                if child.generation > self.max_generation_ever {
                    self.max_generation_ever = child.generation;
                }
                if self.events.len() < 120 {
                    self.events.push(VisualEvent::Birth {
                        x: child.x,
                        y: child.y,
                        species: child.genome.species,
                    });
                }
                newborns.push(child);
                remaining_slots -= 1;
            }
        }
        self.total_births += newborns.len() as u64;
        self.creatures.extend(newborns);

        // 6. Remoção de mortos (fome ou velhice) — devolve nutrientes ao solo
        let mut organic_drops = Vec::new();
        let before = self.creatures.len();
        self.creatures.retain(|c| {
            if c.is_alive() {
                true
            } else {
                organic_drops.push((c.x, c.y, 18.0 + c.genome.size * 1.4));
                false
            }
        });
        let natural_deaths = (before - self.creatures.len()) as u64;
        self.total_deaths += natural_deaths;

        for (x, y, energy) in organic_drops {
            if rng.gen::<f32>() < 0.65 {
                self.spawn_food_at(x, y, energy);
            }
        }

        // 7. Proteção contra extinção total (opcional)
        if self.config.auto_reseed && self.creatures.len() < 8 {
            self.spawn_random_herbivore_mix(12, rng);
        }

        // 8. Coleta periódica de métricas para gráficos (a cada 1s => 4 min no gráfico)
        self.stats_timer += dt;
        if self.stats_timer >= 1.0 {
            self.stats_timer = 0.0;
            self.record_stats();
        }
    }

    pub fn current_stats(&self) -> StatsSample {
        let count = self.creatures.len();
        if count == 0 {
            return StatsSample {
                time: self.sim_time,
                food_count: self.food.len(),
                max_generation: self.max_generation_ever,
                ..Default::default()
            };
        }

        let mut foragers = 0usize;
        let mut titans = 0usize;
        let mut swarmers = 0usize;
        let mut predators = 0usize;
        let mut sum_speed = 0.0f32;
        let mut sum_vision = 0.0f32;
        let mut sum_size = 0.0f32;
        let mut sum_evo = 0.0f32;
        let mut max_gen = 1u32;

        for c in &self.creatures {
            match c.genome.species {
                Species::Forager => foragers += 1,
                Species::Titan => titans += 1,
                Species::Swarmer => swarmers += 1,
                Species::Predator => predators += 1,
            }
            sum_speed += c.genome.speed;
            sum_vision += c.genome.vision_radius;
            sum_size += c.genome.size;
            sum_evo += c.evolution_level as f32;
            if c.generation > max_gen {
                max_gen = c.generation;
            }
        }

        let inv = 1.0 / count as f32;
        StatsSample {
            time: self.sim_time,
            foragers,
            titans,
            swarmers,
            predators,
            food_count: self.food.len(),
            avg_speed: sum_speed * inv,
            avg_vision: sum_vision * inv,
            avg_size: sum_size * inv,
            avg_evo_level: sum_evo * inv,
            max_generation: max_gen,
        }
    }

    fn record_stats(&mut self) {
        let sample = self.current_stats();
        if self.history.len() >= MAX_HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(sample);
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
}

/// Menor deslocamento (dx, dy) entre dois pontos em um espaço toroidal.
pub fn toroidal_delta(x1: f32, y1: f32, x2: f32, y2: f32, w: f32, h: f32) -> (f32, f32) {
    let mut dx = x2 - x1;
    let mut dy = y2 - y1;

    if dx > w * 0.5 {
        dx -= w;
    } else if dx < -w * 0.5 {
        dx += w;
    }

    if dy > h * 0.5 {
        dy -= h;
    } else if dy < -h * 0.5 {
        dy += h;
    }

    (dx, dy)
}

fn nearest_food(
    x: f32,
    y: f32,
    vision_sq: f32,
    world_w: f32,
    world_h: f32,
    food: &[Food],
) -> Option<(f32, f32, f32, f32)> {
    let mut best: Option<(f32, f32, f32, f32, f32)> = None;
    for f in food {
        let (dx, dy) = toroidal_delta(x, y, f.x, f.y, world_w, world_h);
        let dist_sq = dx * dx + dy * dy;
        if dist_sq <= vision_sq && best.map_or(true, |b| dist_sq < b.0) {
            best = Some((dist_sq, dx, dy, f.x, f.y));
        }
    }
    best.map(|(_, dx, dy, fx, fy)| (dx, dy, fx, fy))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::SmallRng;
    use rand::SeedableRng;

    #[test]
    fn multi_species_evolution_and_cannibalism_test() {
        let mut rng = SmallRng::seed_from_u64(42);
        let mut world = World::new(950.0, 760.0, SimConfig::default(), &mut rng);
        for sec in 0..240 {
            for _ in 0..30 {
                world.update(1.0 / 30.0, &mut rng);
            }
            if sec % 40 == 0 || sec == 239 {
                let s = world.current_stats();
                println!(
                    "t={:3}s | F:{:3} T:{:2} E:{:3} P:{:2} | genMax={:2} evoMax={} evoAvg={:.2} | canib->P={} | spd={:5.1} vis={:5.1} sz={:4.2}",
                    sec,
                    s.foragers,
                    s.titans,
                    s.swarmers,
                    s.predators,
                    world.max_generation_ever,
                    world.max_evo_level_ever,
                    s.avg_evo_level,
                    world.cannibal_conversions,
                    s.avg_speed,
                    s.avg_vision,
                    s.avg_size
                );
            }
        }
        assert!(!world.creatures.is_empty());
        assert!(world.max_evo_level_ever >= 2);
        assert!(world.max_generation_ever >= 4);
    }
}
