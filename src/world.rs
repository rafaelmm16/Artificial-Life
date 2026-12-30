use crate::creature::{Creature, CreatureState};
use crate::genome::{Genome, Species};
use crate::spatial::SpatialGrid;
use rand::Rng;
use std::collections::VecDeque;
use std::f32::consts::TAU;

pub const MAX_HISTORY: usize = 240;
pub const MAX_CREATURES: usize = 650;
pub const MAX_FOOD: usize = 750;
pub const MAX_PHEROMONES: usize = 280;
pub const SEASON_PERIOD: f32 = 90.0;
const GRID_CELL_SIZE: f32 = 80.0;

/// Tipo de alimento no ecossistema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoodKind {
    Plant,
    /// Resto orgânico deixado por criaturas mortas (muito valorizado por Necrófagos).
    Carrion,
}

#[derive(Debug, Clone, Copy)]
pub struct Food {
    pub x: f32,
    pub y: f32,
    pub energy: f32,
    pub radius: f32,
    pub kind: FoodKind,
}

/// Bioma / Zona especial no mapa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneKind {
    /// Oásis fértil: gera 3x mais comida com mais energia.
    Oasis,
    /// Abismo glacial: reduz velocidade e eleva gasto energético (favorece Titãs).
    Frost,
    /// Zona radioativa: mutação 3x mais forte ao reproduzir dentro dela.
    Radiation,
}

#[derive(Debug, Clone, Copy)]
pub struct Zone {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub kind: ZoneKind,
}

/// Obstáculo físico (rocha/barreira) que criaturas contornam e ricocheteiam.
#[derive(Debug, Clone, Copy)]
pub struct Obstacle {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
}

/// Feromônio / rastro químico temporário no ambiente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PheromoneKind {
    FoodTrail,
    Alarm,
    Toxin,
}

#[derive(Debug, Clone, Copy)]
pub struct Pheromone {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub life: f32,
    pub max_life: f32,
    pub kind: PheromoneKind,
}

/// Evento global de "Modo Deus" temporário.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldEventKind {
    IceAge,
    AlgaeBloom,
    RadiationStorm,
}

impl WorldEventKind {
    pub fn label(self) -> &'static str {
        match self {
            WorldEventKind::IceAge => "ERA GLACIAL",
            WorldEventKind::AlgaeBloom => "EXPLOSAO DE PLANCTON",
            WorldEventKind::RadiationStorm => "TEMPESTADE RADIOATIVA",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ActiveEvent {
    pub kind: WorldEventKind,
    pub remaining: f32,
}

/// Foto estatística periódica para alimentar os gráficos em tempo real.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, Default)]
pub struct StatsSample {
    pub time: f32,
    pub foragers: usize,
    pub titans: usize,
    pub swarmers: usize,
    pub scavengers: usize,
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
    pub food_spawn_rate: f32,
    pub mutation_rate: f32,
    pub allow_predators: bool,
    pub auto_reseed: bool,
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            food_spawn_rate: 18.0,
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
    pub zones: Vec<Zone>,
    pub obstacles: Vec<Obstacle>,
    pub pheromones: Vec<Pheromone>,
    pub events: Vec<VisualEvent>,
    pub active_event: Option<ActiveEvent>,
    pub config: SimConfig,
    pub sim_time: f32,
    pub total_births: u64,
    pub total_deaths: u64,
    pub cannibal_conversions: u64,
    pub max_generation_ever: u32,
    pub max_evo_level_ever: u32,
    pub champion_id: Option<u64>,
    pub initial_avg_speed: f32,
    pub initial_avg_vision: f32,
    pub initial_avg_size: f32,
    pub history: VecDeque<StatsSample>,
    creature_grid: SpatialGrid,
    food_grid: SpatialGrid,
    next_id: u64,
    next_lineage_id: u32,
    food_accumulator: f32,
    stats_timer: f32,
}

impl World {
    pub fn new<R: Rng>(width: f32, height: f32, config: SimConfig, rng: &mut R) -> Self {
        let w = width.max(300.0);
        let h = height.max(300.0);
        let mut world = Self {
            width: w,
            height: h,
            creatures: Vec::with_capacity(256),
            food: Vec::with_capacity(MAX_FOOD),
            zones: Vec::with_capacity(6),
            obstacles: Vec::with_capacity(16),
            pheromones: Vec::with_capacity(MAX_PHEROMONES),
            events: Vec::with_capacity(128),
            active_event: None,
            config,
            sim_time: 0.0,
            total_births: 0,
            total_deaths: 0,
            cannibal_conversions: 0,
            max_generation_ever: 1,
            max_evo_level_ever: 1,
            champion_id: None,
            initial_avg_speed: 0.0,
            initial_avg_vision: 0.0,
            initial_avg_size: 0.0,
            history: VecDeque::with_capacity(MAX_HISTORY),
            creature_grid: SpatialGrid::new(w, h, GRID_CELL_SIZE),
            food_grid: SpatialGrid::new(w, h, GRID_CELL_SIZE),
            next_id: 1,
            next_lineage_id: 1,
            food_accumulator: 0.0,
            stats_timer: 0.0,
        };

        world.generate_biomes_and_obstacles(rng);
        let pred_count = if world.config.allow_predators { 4 } else { 0 };
        world.seed_initial(24, 12, 18, 12, pred_count, 200, rng);
        let init = world.current_stats();
        world.initial_avg_speed = init.avg_speed;
        world.initial_avg_vision = init.avg_vision;
        world.initial_avg_size = init.avg_size;
        world.record_stats();
        world
    }

    fn generate_biomes_and_obstacles<R: Rng>(&mut self, rng: &mut R) {
        let min_dim = self.width.min(self.height);
        let zone_r = (min_dim * 0.16).clamp(72.0, 125.0);

        // Posiciona 3 biomas distintos bem espaçados pelo mapa
        self.zones.push(Zone {
            x: self.width * rng.gen_range(0.18..0.32),
            y: self.height * rng.gen_range(0.22..0.42),
            radius: zone_r * 1.1,
            kind: ZoneKind::Oasis,
        });
        self.zones.push(Zone {
            x: self.width * rng.gen_range(0.66..0.82),
            y: self.height * rng.gen_range(0.58..0.78),
            radius: zone_r,
            kind: ZoneKind::Frost,
        });
        self.zones.push(Zone {
            x: self.width * rng.gen_range(0.62..0.80),
            y: self.height * rng.gen_range(0.18..0.36),
            radius: zone_r * 0.85,
            kind: ZoneKind::Radiation,
        });

        // 4 rochas/obstáculos naturais
        for _ in 0..4 {
            let ox = self.width * rng.gen_range(0.12..0.88);
            let oy = self.height * rng.gen_range(0.12..0.88);
            let or = rng.gen_range(18.0..30.0);
            self.obstacles.push(Obstacle {
                x: ox,
                y: oy,
                radius: or,
            });
        }
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        let new_w = width.max(300.0);
        let new_h = height.max(300.0);
        let sx = new_w / self.width;
        let sy = new_h / self.height;
        self.width = new_w;
        self.height = new_h;
        self.creature_grid.resize(new_w, new_h);
        self.food_grid.resize(new_w, new_h);

        for z in &mut self.zones {
            z.x = (z.x * sx).clamp(20.0, new_w - 20.0);
            z.y = (z.y * sy).clamp(20.0, new_h - 20.0);
        }
        for o in &mut self.obstacles {
            o.x = (o.x * sx).clamp(20.0, new_w - 20.0);
            o.y = (o.y * sy).clamp(20.0, new_h - 20.0);
        }
        for c in &mut self.creatures {
            c.x = c.x.rem_euclid(new_w);
            c.y = c.y.rem_euclid(new_h);
        }
        for f in &mut self.food {
            f.x = f.x.rem_euclid(new_w);
            f.y = f.y.rem_euclid(new_h);
        }
    }

    pub fn seed_initial<R: Rng>(
        &mut self,
        foragers: usize,
        titans: usize,
        swarmers: usize,
        scavengers: usize,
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
        for _ in 0..scavengers {
            self.spawn_species(Species::Scavenger, rng);
        }
        for _ in 0..predators {
            self.spawn_species(Species::Predator, rng);
        }
        for _ in 0..food_count {
            self.spawn_random_food(rng);
        }
    }

    pub fn spawn_species<R: Rng>(&mut self, species: Species, rng: &mut R) {
        let x = rng.gen_range(0.0..self.width);
        let y = rng.gen_range(0.0..self.height);
        self.spawn_species_at(species, x, y, rng);
    }

    pub fn spawn_species_at<R: Rng>(&mut self, species: Species, x: f32, y: f32, rng: &mut R) {
        if self.creatures.len() >= MAX_CREATURES {
            return;
        }
        let actual_species = if species == Species::Predator && !self.config.allow_predators {
            Species::Forager
        } else {
            species
        };
        let genome = Genome::for_species(actual_species, rng);
        let initial_energy = genome.max_energy() * 0.72;
        let id = self.alloc_id();
        let lineage = self.alloc_lineage();
        self.creatures.push(Creature::new(
            id,
            lineage,
            x.rem_euclid(self.width),
            y.rem_euclid(self.height),
            genome,
            1,
            initial_energy,
            rng,
        ));
        self.total_births += 1;
    }

    pub fn spawn_random_herbivore_mix<R: Rng>(&mut self, count: usize, rng: &mut R) {
        for _ in 0..count {
            let sp = Species::random_non_predator(rng);
            self.spawn_species(sp, rng);
        }
    }

    pub fn spawn_random_food<R: Rng>(&mut self, rng: &mut R) {
        if self.food.len() >= MAX_FOOD {
            return;
        }
        // 35% de chance de nascer dentro de um Oásis fértil!
        let oasis = self.zones.iter().find(|z| z.kind == ZoneKind::Oasis).copied();
        let (x, y, bonus_energy) = if let Some(o) = oasis {
            if rng.gen::<f32>() < 0.35 {
                let a = rng.gen_range(0.0..TAU);
                let dist = rng.gen::<f32>().sqrt() * o.radius * 0.92;
                (
                    (o.x + a.cos() * dist).rem_euclid(self.width),
                    (o.y + a.sin() * dist).rem_euclid(self.height),
                    1.30,
                )
            } else {
                self.pick_cluster_or_random_pos(rng)
            }
        } else {
            self.pick_cluster_or_random_pos(rng)
        };

        self.food.push(Food {
            x,
            y,
            energy: rng.gen_range(26.0..=38.0) * bonus_energy,
            radius: 3.4,
            kind: FoodKind::Plant,
        });
    }

    fn pick_cluster_or_random_pos<R: Rng>(&self, rng: &mut R) -> (f32, f32, f32) {
        if !self.food.is_empty() && rng.gen::<f32>() < 0.38 {
            let anchor = self.food[rng.gen_range(0..self.food.len())];
            let dx = rng.gen_range(-46.0..=46.0);
            let dy = rng.gen_range(-46.0..=46.0);
            (
                (anchor.x + dx).rem_euclid(self.width),
                (anchor.y + dy).rem_euclid(self.height),
                1.0,
            )
        } else {
            (
                rng.gen_range(0.0..self.width),
                rng.gen_range(0.0..self.height),
                1.0,
            )
        }
    }

    pub fn spawn_food_at(&mut self, x: f32, y: f32, energy: f32, kind: FoodKind) {
        if self.food.len() >= MAX_FOOD {
            return;
        }
        self.food.push(Food {
            x: x.rem_euclid(self.width),
            y: y.rem_euclid(self.height),
            energy,
            radius: if kind == FoodKind::Carrion { 4.3 } else { 3.6 },
            kind,
        });
    }

    /// Alterna/coloca obstáculo no clique do pincel "Rocha" (se clicar em cima de uma existente, remove).
    pub fn toggle_obstacle_at(&mut self, x: f32, y: f32) {
        if let Some(pos) = self.obstacles.iter().position(|o| {
            let dx = o.x - x;
            let dy = o.y - y;
            dx * dx + dy * dy <= (o.radius + 10.0) * (o.radius + 10.0)
        }) {
            self.obstacles.remove(pos);
        } else if self.obstacles.len() < 24 {
            self.obstacles.push(Obstacle {
                x: x.clamp(24.0, self.width - 24.0),
                y: y.clamp(24.0, self.height - 24.0),
                radius: 24.0,
            });
        }
    }

    /// Espalha nuvem de toxina / feromônio no ponto escolhido.
    pub fn emit_pheromone(&mut self, x: f32, y: f32, kind: PheromoneKind) {
        if self.pheromones.len() >= MAX_PHEROMONES {
            self.pheromones.remove(0);
        }
        let (radius, life) = match kind {
            PheromoneKind::FoodTrail => (26.0, 5.5),
            PheromoneKind::Alarm => (44.0, 4.0),
            PheromoneKind::Toxin => (48.0, 9.0),
        };
        self.pheromones.push(Pheromone {
            x: x.rem_euclid(self.width),
            y: y.rem_euclid(self.height),
            radius,
            life,
            max_life: life,
            kind,
        });
    }

    /// Dispara um evento global de "Modo Deus" por 18 segundos.
    pub fn trigger_event<R: Rng>(&mut self, kind: WorldEventKind, rng: &mut R) {
        self.active_event = Some(ActiveEvent {
            kind,
            remaining: 18.0,
        });
        if kind == WorldEventKind::AlgaeBloom {
            for _ in 0..75 {
                self.spawn_random_food(rng);
            }
        }
    }

    pub fn season_norm(&self) -> f32 {
        (self.sim_time % SEASON_PERIOD) / SEASON_PERIOD
    }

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

    /// Avança a simulação em `dt` segundos usando Spatial Hash Grids.
    pub fn update<R: Rng>(&mut self, dt: f32, rng: &mut R) {
        self.sim_time += dt;

        // Atualiza evento de Modo Deus ativo
        let active_kind = if let Some(ev) = &mut self.active_event {
            ev.remaining -= dt;
            if ev.remaining <= 0.0 {
                self.active_event = None;
                None
            } else {
                Some(ev.kind)
            }
        } else {
            None
        };

        // Atualiza decaimento dos feromônios / toxinas
        for ph in &mut self.pheromones {
            ph.life -= dt;
        }
        self.pheromones.retain(|ph| ph.life > 0.0);

        // 1. Crescimento contínuo de comida modulado pelas estações + eventos
        let event_food_mult = match active_kind {
            Some(WorldEventKind::IceAge) => 0.35,
            Some(WorldEventKind::AlgaeBloom) => 2.8,
            _ => 1.0,
        };
        let effective_food_rate =
            self.config.food_spawn_rate * self.season_multiplier() * event_food_mult;
        self.food_accumulator += effective_food_rate * dt;
        while self.food_accumulator >= 1.0 {
            self.food_accumulator -= 1.0;
            self.spawn_random_food(rng);
        }

        // Reconstrói Spatial Hash Grids em O(N) sem alocações
        self.creature_grid.clear();
        for (i, c) in self.creatures.iter().enumerate() {
            self.creature_grid.insert(c.x, c.y, i);
        }
        self.food_grid.clear();
        for (i, f) in self.food.iter().enumerate() {
            self.food_grid.insert(f.x, f.y, i);
        }

        // Snapshot leve para decisões sensoriais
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
        let mut new_pheromones: Vec<(f32, f32, PheromoneKind)> = Vec::new();

        // 2. Percepção (via Spatial Hash Grid!), decisão e movimento
        for c in &mut self.creatures {
            let vision = c.genome.vision_radius;
            let vision_sq = vision * vision;
            let is_pred = allow_predators && c.genome.is_predator();

            let mut desired_angle: Option<f32> = None;
            let mut speed_factor = 0.55_f32;
            c.target_pos = None;

            if is_pred {
                let hungry = c.energy_ratio() < 0.85;
                let mut best_prey: Option<(f32, f32, f32, f32, f32)> = None;
                if hungry {
                    self.creature_grid.query_radius(c.x, c.y, vision, |idx| {
                        let (oid, ox, oy, osize, osp, _) = snapshots[idx];
                        if oid == c.id || osp == Species::Predator {
                            return;
                        }
                        let max_prey_size = if osp == Species::Titan {
                            c.genome.size * 1.05
                        } else {
                            c.genome.size * 1.22
                        };
                        if osize > max_prey_size {
                            return;
                        }
                        let (dx, dy) = toroidal_delta(c.x, c.y, ox, oy, world_w, world_h);
                        let dist_sq = dx * dx + dy * dy;
                        if dist_sq <= vision_sq && best_prey.map_or(true, |b| dist_sq < b.0) {
                            best_prey = Some((dist_sq, dx, dy, ox, oy));
                        }
                    });
                }

                if let Some((_, dx, dy, tx, ty)) = best_prey {
                    desired_angle = Some(dy.atan2(dx));
                    speed_factor = 1.0;
                    c.state = CreatureState::Hunting;
                    c.target_pos = Some((tx, ty));
                } else {
                    speed_factor = 0.48;
                    c.state = CreatureState::Wandering;
                }
            } else {
                // Verifica ameaças (predadores próximos via Spatial Grid)
                let mut threat: Option<(f32, f32, f32)> = None;
                if allow_predators {
                    self.creature_grid.query_radius(c.x, c.y, vision, |idx| {
                        let (oid, ox, oy, osize, osp, _) = snapshots[idx];
                        if oid == c.id || osp != Species::Predator {
                            return;
                        }
                        let danger_size = if c.genome.species == Species::Titan {
                            c.genome.size * 0.92
                        } else {
                            c.genome.size * 0.78
                        };
                        if osize < danger_size {
                            return;
                        }
                        let (dx, dy) = toroidal_delta(c.x, c.y, ox, oy, world_w, world_h);
                        let dist_sq = dx * dx + dy * dy;
                        if dist_sq <= vision_sq && threat.map_or(true, |t| dist_sq < t.0) {
                            threat = Some((dist_sq, dx, dy));
                        }
                    });
                }

                // Busca comida próxima via Spatial Grid (Necrófagos priorizam Carrion!)
                let prefer_carrion = c.genome.species == Species::Scavenger;
                let mut best_food: Option<(f32, f32, f32, f32, f32)> = None;
                self.food_grid.query_radius(c.x, c.y, vision, |fi| {
                    let f = self.food[fi];
                    let (dx, dy) = toroidal_delta(c.x, c.y, f.x, f.y, world_w, world_h);
                    let dist_sq = dx * dx + dy * dy;
                    if dist_sq <= vision_sq {
                        // Necrófagos dão forte prioridade a cadáveres (distância efetiva 4x menor)
                        let score = if prefer_carrion && f.kind == FoodKind::Carrion {
                            dist_sq * 0.25
                        } else {
                            dist_sq
                        };
                        if best_food.map_or(true, |b| score < b.0) {
                            best_food = Some((score, dx, dy, f.x, f.y));
                        }
                    }
                });

                if let Some((_, dx, dy)) = threat {
                    desired_angle = Some((-dy).atan2(-dx));
                    speed_factor = 1.0;
                    c.state = CreatureState::Fleeing;
                    if rng.gen::<f32>() < 0.04 {
                        new_pheromones.push((c.x, c.y, PheromoneKind::Alarm));
                    }
                } else if let Some((_, dx, dy, fx, fy)) = best_food {
                    desired_angle = Some(dy.atan2(dx));
                    speed_factor = if c.energy_ratio() < 0.50 { 0.98 } else { 0.84 };
                    c.state = CreatureState::Foraging;
                    c.target_pos = Some((fx, fy));
                } else if allow_predators && c.energy_ratio() < 0.28 {
                    // Fome crítica sem comida: tenta canibalismo contra membro da própria espécie
                    let mut kin_prey: Option<(f32, f32, f32, f32, f32)> = None;
                    self.creature_grid.query_radius(c.x, c.y, vision, |idx| {
                        let (oid, ox, oy, osize, osp, oenergy) = snapshots[idx];
                        if oid == c.id || osp != c.genome.species {
                            return;
                        }
                        if osize <= c.genome.size * 1.02 && oenergy <= c.energy_ratio() + 0.25 {
                            let (dx, dy) = toroidal_delta(c.x, c.y, ox, oy, world_w, world_h);
                            let dist_sq = dx * dx + dy * dy;
                            if dist_sq <= vision_sq && kin_prey.map_or(true, |k| dist_sq < k.0) {
                                kin_prey = Some((dist_sq, dx, dy, ox, oy));
                            }
                        }
                    });

                    if let Some((_, dx, dy, tx, ty)) = kin_prey {
                        desired_angle = Some(dy.atan2(dx));
                        speed_factor = 1.0;
                        c.state = CreatureState::Cannibalizing;
                        c.target_pos = Some((tx, ty));
                    } else {
                        c.state = CreatureState::Wandering;
                    }
                } else {
                    // Reação a feromônios próximos (alarme repele, rastro de comida atrai)
                    for ph in &self.pheromones {
                        let (dx, dy) = toroidal_delta(c.x, c.y, ph.x, ph.y, world_w, world_h);
                        let d2 = dx * dx + dy * dy;
                        let r = ph.radius + c.genome.size;
                        if d2 <= r * r {
                            match ph.kind {
                                PheromoneKind::Alarm => {
                                    desired_angle = Some((-dy).atan2(-dx));
                                    speed_factor = 0.88;
                                    break;
                                }
                                PheromoneKind::FoodTrail => {
                                    desired_angle = Some(dy.atan2(dx));
                                    speed_factor = 0.72;
                                }
                                PheromoneKind::Toxin => {
                                    desired_angle = Some((-dy).atan2(-dx));
                                    speed_factor = 0.95;
                                    break;
                                }
                            }
                        }
                    }

                    // Cardume de Enxame (Swarmer) via Spatial Grid
                    if desired_angle.is_none() && c.genome.species == Species::Swarmer {
                        let mut sum_dx = 0.0f32;
                        let mut sum_dy = 0.0f32;
                        let mut neighbors = 0u32;
                        self.creature_grid.query_radius(c.x, c.y, vision, |idx| {
                            let (oid, ox, oy, _, osp, _) = snapshots[idx];
                            if oid == c.id || osp != Species::Swarmer {
                                return;
                            }
                            let (dx, dy) = toroidal_delta(c.x, c.y, ox, oy, world_w, world_h);
                            let dist_sq = dx * dx + dy * dy;
                            if dist_sq > 25.0 * 25.0 && dist_sq <= vision_sq {
                                sum_dx += dx;
                                sum_dy += dy;
                                neighbors += 1;
                            }
                        });
                        if neighbors > 0 {
                            desired_angle = Some(sum_dy.atan2(sum_dx));
                            speed_factor = 0.68;
                        }
                    }
                    c.state = CreatureState::Wandering;
                }
            }

            // Desvio suave de obstáculos (rochas)
            for obs in &self.obstacles {
                let dx = c.x - obs.x;
                let dy = c.y - obs.y;
                let avoid_r = obs.radius + c.genome.size + 16.0;
                let d2 = dx * dx + dy * dy;
                if d2 < avoid_r * avoid_r && d2 > 0.01 {
                    desired_angle = Some(dy.atan2(dx));
                }
            }

            if let Some(angle) = desired_angle {
                c.steer_toward(angle, dt);
            } else {
                c.update_wander(dt, rng);
            }

            // Efeitos ambientais (Zona Glacial + Era Glacial + Nuvem de Toxina)
            let mut env_speed = 1.0_f32;
            let mut env_cost = 1.0_f32;
            if let Some(ZoneKind::Frost) = zone_at(&self.zones, c.x, c.y) {
                env_speed *= 0.82;
                // Titãs resistem melhor ao frio!
                env_cost *= if c.genome.species == Species::Titan {
                    1.15
                } else {
                    1.55
                };
            }
            if active_kind == Some(WorldEventKind::IceAge) {
                env_speed *= 0.88;
                env_cost *= 1.35;
            }
            for ph in &self.pheromones {
                if ph.kind == PheromoneKind::Toxin {
                    let dx = c.x - ph.x;
                    let dy = c.y - ph.y;
                    if dx * dx + dy * dy <= ph.radius * ph.radius {
                        c.energy -= 22.0 * dt;
                    }
                }
            }

            c.step_physics(dt, speed_factor, env_speed, env_cost, world_w, world_h);

            // Empurra criatura para fora caso encoste fisicamente em uma rocha
            for obs in &self.obstacles {
                let dx = c.x - obs.x;
                let dy = c.y - obs.y;
                let min_d = obs.radius + c.genome.size;
                let d2 = dx * dx + dy * dy;
                if d2 < min_d * min_d && d2 > 0.0001 {
                    let d = d2.sqrt();
                    c.x = (obs.x + (dx / d) * min_d).rem_euclid(world_w);
                    c.y = (obs.y + (dy / d) * min_d).rem_euclid(world_h);
                    c.angle = dy.atan2(dx);
                }
            }
        }

        for (px, py, kind) in new_pheromones {
            self.emit_pheromone(px, py, kind);
        }

        // 3. Alimentação (plantas + carniça via Spatial Grid!)
        let mut eaten_food = vec![false; self.food.len()];
        let mut food_trails = Vec::new();
        for c in &mut self.creatures {
            if c.genome.is_predator() {
                continue;
            }
            let query_r = c.genome.size + 6.0;
            let mut ate = false;
            self.food_grid.query_radius(c.x, c.y, query_r, |fi| {
                if ate || eaten_food[fi] {
                    return;
                }
                let f = self.food[fi];
                let (dx, dy) = toroidal_delta(c.x, c.y, f.x, f.y, world_w, world_h);
                let eat_dist = c.genome.size + f.radius;
                if dx * dx + dy * dy <= eat_dist * eat_dist {
                    eaten_food[fi] = true;
                    ate = true;
                    let eff = match (c.genome.species, f.kind) {
                        (Species::Scavenger, FoodKind::Carrion) => 1.85,
                        (Species::Scavenger, FoodKind::Plant) => 0.72,
                        (_, FoodKind::Carrion) => 0.90,
                        (_, FoodKind::Plant) => (1.0 - c.genome.diet * 1.1).max(0.35),
                    };
                    c.eat_food(f.energy * eff);
                    if self.events.len() < 120 {
                        self.events.push(VisualEvent::Eat { x: f.x, y: f.y });
                    }
                    if rng.gen::<f32>() < 0.25 {
                        food_trails.push((f.x, f.y));
                    }
                    if c.evolution_level > self.max_evo_level_ever {
                        self.max_evo_level_ever = c.evolution_level;
                    }
                }
            });
        }
        for (tx, ty) in food_trails {
            self.emit_pheromone(tx, ty, PheromoneKind::FoodTrail);
        }

        let mut idx = 0;
        self.food.retain(|_| {
            let keep = !eaten_food[idx];
            idx += 1;
            keep
        });

        // 4. Predação & Canibalismo (via Spatial Grid!)
        if allow_predators {
            // Re-indexa posições após movimento
            self.creature_grid.clear();
            for (i, c) in self.creatures.iter().enumerate() {
                self.creature_grid.insert(c.x, c.y, i);
            }

            let len = self.creatures.len();
            let mut killed = vec![false; len];
            let mut alarm_spots = Vec::new();

            for i in 0..len {
                if killed[i] {
                    continue;
                }
                let is_pred = self.creatures[i].genome.is_predator();
                let is_cannibal = self.creatures[i].state == CreatureState::Cannibalizing;
                if (!is_pred && !is_cannibal)
                    || (is_pred && self.creatures[i].energy_ratio() >= 0.88)
                {
                    continue;
                }

                let px = self.creatures[i].x;
                let py = self.creatures[i].y;
                let psize = self.creatures[i].genome.size;
                let pspecies = self.creatures[i].genome.species;
                let pdiet = self.creatures[i].genome.diet;

                let mut caught: Option<usize> = None;
                self.creature_grid
                    .query_radius(px, py, psize + 18.0, |j| {
                        if caught.is_some() || i == j || killed[j] {
                            return;
                        }
                        let prey = &self.creatures[j];
                        let prey_species = prey.genome.species;
                        let prey_size = prey.genome.size;

                        if is_pred {
                            if prey_species == Species::Predator {
                                return;
                            }
                            let max_prey = if prey_species == Species::Titan {
                                psize * 1.05
                            } else {
                                psize * 1.22
                            };
                            if prey_size > max_prey {
                                return;
                            }
                        } else if prey_species != pspecies || prey_size > psize * 1.05 {
                            return;
                        }

                        let (dx, dy) = toroidal_delta(px, py, prey.x, prey.y, world_w, world_h);
                        let catch_dist = psize + prey_size * 0.82;
                        if dx * dx + dy * dy <= catch_dist * catch_dist {
                            caught = Some(j);
                        }
                    });

                if let Some(j) = caught {
                    killed[j] = true;
                    let prey_species = self.creatures[j].genome.species;
                    let prey_energy = self.creatures[j].energy;
                    let prey_x = self.creatures[j].x;
                    let prey_y = self.creatures[j].y;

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
                    alarm_spots.push((prey_x, prey_y));
                    if self.creatures[i].evolution_level > self.max_evo_level_ever {
                        self.max_evo_level_ever = self.creatures[i].evolution_level;
                    }
                }
            }

            for (ax, ay) in alarm_spots {
                self.emit_pheromone(ax, ay, PheromoneKind::Alarm);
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

        // 5. Reprodução (com bônus de mutação em Zonas Radioativas ou Tempestade Radioativa!)
        let mut newborns = Vec::new();
        let current_pop = self.creatures.len();
        let mut remaining_slots = MAX_CREATURES.saturating_sub(current_pop);
        let storm_rad = active_kind == Some(WorldEventKind::RadiationStorm);

        // Pré-calcula zona radioativa de cada criatura para evitar borrow simultâneo
        let rad_flags: Vec<bool> = self
            .creatures
            .iter()
            .map(|c| storm_rad || zone_at(&self.zones, c.x, c.y) == Some(ZoneKind::Radiation))
            .collect();

        for (idx, c) in self.creatures.iter_mut().enumerate() {
            if remaining_slots == 0 {
                break;
            }
            if c.can_reproduce() {
                let child_id = self.next_id;
                self.next_id += 1;
                let (m_rate, m_str) = if rad_flags[idx] {
                    ((self.config.mutation_rate * 1.7).min(0.96), 1.8)
                } else {
                    (self.config.mutation_rate, 1.0)
                };
                let child =
                    c.reproduce(child_id, m_rate, m_str, allow_predators, world_w, world_h, rng);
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

        // 6. Remoção de mortos — devolve Carrion (matéria orgânica rica para Necrófagos!)
        let mut organic_drops = Vec::new();
        let before = self.creatures.len();
        self.creatures.retain(|c| {
            if c.is_alive() {
                true
            } else {
                organic_drops.push((c.x, c.y, 26.0 + c.genome.size * 2.0));
                false
            }
        });
        let natural_deaths = (before - self.creatures.len()) as u64;
        self.total_deaths += natural_deaths;

        for (x, y, energy) in organic_drops {
            if rng.gen::<f32>() < 0.72 {
                self.spawn_food_at(x, y, energy, FoodKind::Carrion);
            }
        }

        // 7. Proteção contra extinção total
        if self.config.auto_reseed && self.creatures.len() < 10 {
            self.spawn_random_herbivore_mix(14, rng);
        }

        // 8. Atualiza Campeão ("Alfa") atual
        self.champion_id = self
            .creatures
            .iter()
            .max_by(|a, b| a.fitness_score().total_cmp(&b.fitness_score()))
            .map(|c| c.id);

        // 9. Coleta periódica de métricas para gráficos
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
        let mut scavengers = 0usize;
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
                Species::Scavenger => scavengers += 1,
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
            scavengers,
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

    fn alloc_lineage(&mut self) -> u32 {
        let id = self.next_lineage_id;
        self.next_lineage_id += 1;
        id
    }
}

fn zone_at(zones: &[Zone], x: f32, y: f32) -> Option<ZoneKind> {
    for z in zones {
        let dx = x - z.x;
        let dy = y - z.y;
        if dx * dx + dy * dy <= z.radius * z.radius {
            return Some(z.kind);
        }
    }
    None
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::SmallRng;
    use rand::SeedableRng;

    #[test]
    fn spatial_grid_biomes_and_five_species_test() {
        let mut rng = SmallRng::seed_from_u64(42);
        let mut world = World::new(950.0, 760.0, SimConfig::default(), &mut rng);
        for sec in 0..180 {
            if sec == 60 {
                world.trigger_event(WorldEventKind::RadiationStorm, &mut rng);
            }
            for _ in 0..30 {
                world.update(1.0 / 30.0, &mut rng);
            }
        }
        assert!(!world.creatures.is_empty());
        assert!(world.max_evo_level_ever >= 2);
        assert!(world.max_generation_ever >= 4);
        assert!(world.champion_id.is_some());
    }
}
