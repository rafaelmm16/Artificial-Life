use crate::genome::{
    Genome, Species, MAX_SIZE, MAX_SPEED, MAX_TURN_RATE, MAX_VISION,
};
use rand::Rng;
use std::f32::consts::TAU;

/// Quantas refeições fazem a criatura subir um nível de evolução individual.
pub const MEALS_PER_EVOLUTION: u32 = 3;
pub const MAX_EVOLUTION_LEVEL: u32 = 8;

/// Estado comportamental atual da criatura (útil para inspeção visual).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreatureState {
    Wandering,
    Foraging,
    Hunting,
    Cannibalizing,
    Fleeing,
}

impl CreatureState {
    pub fn label(self) -> &'static str {
        match self {
            CreatureState::Wandering => "Explorando",
            CreatureState::Foraging => "Forrageando",
            CreatureState::Hunting => "Cacando",
            CreatureState::Cannibalizing => "Canibalismo!",
            CreatureState::Fleeing => "Fugindo",
        }
    }
}

/// Uma criatura individual no ecossistema.
#[derive(Debug, Clone)]
pub struct Creature {
    pub id: u64,
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub current_speed: f32,
    pub energy: f32,
    pub age: f32,
    pub max_age: f32,
    pub generation: u32,
    pub evolution_level: u32,
    pub offspring: u32,
    pub food_eaten: u32,
    pub kills: u32,
    pub turned_predator: bool,
    pub genome: Genome,
    pub state: CreatureState,
    pub target_pos: Option<(f32, f32)>,
    wander_timer: f32,
    wander_angle: f32,
}

impl Creature {
    pub fn new<R: Rng>(
        id: u64,
        x: f32,
        y: f32,
        genome: Genome,
        generation: u32,
        initial_energy: f32,
        rng: &mut R,
    ) -> Self {
        let angle = rng.gen_range(0.0..TAU);
        let species_age_bonus = match genome.species {
            Species::Titan => 30.0,
            Species::Predator => 12.0,
            Species::Forager => 5.0,
            Species::Swarmer => -8.0,
        };
        let max_age = 75.0 + genome.size * 4.5 + species_age_bonus + rng.gen_range(-10.0..=15.0);

        Self {
            id,
            x,
            y,
            angle,
            current_speed: genome.speed * 0.5,
            energy: initial_energy.min(genome.max_energy()),
            age: 0.0,
            max_age,
            generation,
            evolution_level: 1,
            offspring: 0,
            food_eaten: 0,
            kills: 0,
            turned_predator: false,
            genome,
            state: CreatureState::Wandering,
            target_pos: None,
            wander_timer: rng.gen_range(0.2..1.5),
            wander_angle: angle,
        }
    }

    pub fn is_alive(&self) -> bool {
        self.energy > 0.0 && self.age < self.max_age
    }

    pub fn energy_ratio(&self) -> f32 {
        (self.energy / self.genome.max_energy()).clamp(0.0, 1.0)
    }

    /// Verifica se a criatura está madura e com energia suficiente para se reproduzir.
    pub fn can_reproduce(&self) -> bool {
        let min_age = match self.genome.species {
            Species::Predator => 12.0,
            Species::Titan => 7.0,
            Species::Forager => 4.5,
            Species::Swarmer => 3.5,
        };
        self.age >= min_age && self.energy >= self.genome.max_energy() * self.genome.repro_threshold
    }

    /// Alimenta-se de planta e evolui fisicamente a cada `MEALS_PER_EVOLUTION` refeições.
    pub fn eat_plant(&mut self, energy_gain: f32) {
        self.energy = (self.energy + energy_gain).min(self.genome.max_energy());
        self.food_eaten += 1;

        let target_level = (1 + self.food_eaten / MEALS_PER_EVOLUTION).min(MAX_EVOLUTION_LEVEL);
        if target_level > self.evolution_level {
            self.evolve_step();
        }
    }

    /// Alimenta-se de outra criatura. Se for da mesma espécie (canibalismo),
    /// desperta o instinto predador e transforma o ser em `Species::Predator`!
    pub fn eat_creature(&mut self, energy_gain: f32, same_species: bool, allow_predators: bool) -> bool {
        self.energy = (self.energy + energy_gain).min(self.genome.max_energy());
        self.food_eaten += 1;
        self.kills += 1;

        let mut just_turned_predator = false;
        if same_species && allow_predators && !self.genome.is_predator() {
            self.genome.species = Species::Predator;
            self.genome.diet = (self.genome.diet + 0.55).clamp(0.68, 1.0);
            self.turned_predator = true;
            just_turned_predator = true;
            // Transformação predatória traz salto imediato de vigor
            self.evolve_step();
        } else if self.evolution_level < MAX_EVOLUTION_LEVEL && self.kills % 2 == 0 {
            self.evolve_step();
        }

        just_turned_predator
    }

    /// Evolução individual conforme o ser come e acumula energia/experiência:
    /// cresce de tamanho, aumenta velocidade, visão, agilidade e longevidade.
    fn evolve_step(&mut self) {
        if self.evolution_level >= MAX_EVOLUTION_LEVEL {
            return;
        }
        self.evolution_level += 1;
        self.genome.speed = (self.genome.speed * 1.06 + 3.0).min(MAX_SPEED);
        self.genome.vision_radius = (self.genome.vision_radius * 1.06 + 3.5).min(MAX_VISION);
        self.genome.size = (self.genome.size + 0.45).min(MAX_SIZE);
        self.genome.turn_rate = (self.genome.turn_rate * 1.04 + 0.15).min(MAX_TURN_RATE);
        self.max_age += 8.0;
    }

    /// Gira suavemente em direção a `desired_angle` respeitando `genome.turn_rate`.
    pub fn steer_toward(&mut self, desired_angle: f32, dt: f32) {
        let diff = shortest_angle_diff(self.angle, desired_angle);
        let max_step = self.genome.turn_rate * dt;
        self.angle = (self.angle + diff.clamp(-max_step, max_step)).rem_euclid(TAU);
    }

    /// Atualiza o comportamento de exploração suave quando não há estímulos no campo de visão.
    pub fn update_wander<R: Rng>(&mut self, dt: f32, rng: &mut R) {
        self.wander_timer -= dt;
        if self.wander_timer <= 0.0 {
            self.wander_timer = rng.gen_range(0.4..1.8);
            self.wander_angle = (self.angle + rng.gen_range(-1.1..=1.1)).rem_euclid(TAU);
        }
        self.steer_toward(self.wander_angle, dt);
    }

    /// Move a criatura e desconta o gasto energético proporcional ao esforço real.
    pub fn step_physics(&mut self, dt: f32, speed_factor: f32, world_w: f32, world_h: f32) {
        let clamped_factor = speed_factor.clamp(0.25, 1.0);
        self.current_speed = self.genome.speed * clamped_factor;

        self.x = (self.x + self.angle.cos() * self.current_speed * dt).rem_euclid(world_w);
        self.y = (self.y + self.angle.sin() * self.current_speed * dt).rem_euclid(world_h);

        let cost = self.genome.energy_cost_per_sec(clamped_factor) * dt;
        self.energy -= cost;
        self.age += dt;
    }

    /// Cria um filho herdando parte dos traços evoluídos do progenitor + mutação genética.
    pub fn reproduce<R: Rng>(
        &mut self,
        child_id: u64,
        mutation_rate: f32,
        allow_predators: bool,
        world_w: f32,
        world_h: f32,
        rng: &mut R,
    ) -> Creature {
        let child_energy = self.energy * 0.45;
        self.energy *= 0.50;
        self.offspring += 1;

        let mut child_genome = self.genome.mutate(rng, mutation_rate, allow_predators);
        // Filhote nasce menor e menos desenvolvido que o adulto evoluído, mas herda parte do ganho
        let gained = self.evolution_level.saturating_sub(1) as f32;
        child_genome.size = (child_genome.size - 0.32 * gained).clamp(4.5, MAX_SIZE);
        child_genome.speed = (child_genome.speed - 3.0 * gained).clamp(30.0, MAX_SPEED);
        child_genome.vision_radius = (child_genome.vision_radius - 3.5 * gained).clamp(25.0, MAX_VISION);

        let offset_angle = rng.gen_range(0.0..TAU);
        let offset_dist = self.genome.size + child_genome.size + 2.0;
        let cx = (self.x + offset_angle.cos() * offset_dist).rem_euclid(world_w);
        let cy = (self.y + offset_angle.sin() * offset_dist).rem_euclid(world_h);

        Creature::new(
            child_id,
            cx,
            cy,
            child_genome,
            self.generation + 1,
            child_energy,
            rng,
        )
    }
}

/// Diferença angular mínima entre dois ângulos em radianos no intervalo [-PI, PI].
pub fn shortest_angle_diff(from: f32, to: f32) -> f32 {
    let mut diff = (to - from).rem_euclid(TAU);
    if diff > std::f32::consts::PI {
        diff -= TAU;
    }
    diff
}
