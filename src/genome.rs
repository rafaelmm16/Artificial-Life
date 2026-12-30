use macroquad::color::Color;
use rand::Rng;

/// Limites biológicos dos genes para manter a simulação estável e interessante.
pub const MIN_SPEED: f32 = 30.0;
pub const MAX_SPEED: f32 = 230.0;

pub const MIN_VISION: f32 = 25.0;
pub const MAX_VISION: f32 = 225.0;

pub const MIN_SIZE: f32 = 4.5;
pub const MAX_SIZE: f32 = 16.0;

pub const MIN_TURN_RATE: f32 = 1.8;
pub const MAX_TURN_RATE: f32 = 8.5;

pub const MIN_REPRO_THRESHOLD: f32 = 0.52;
pub const MAX_REPRO_THRESHOLD: f32 = 0.90;

/// Espécies distintas no ecossistema, cada uma com nicho e anatomia própria.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Species {
    /// Herbívoro equilibrado e ágil (verde/ciano).
    Forager,
    /// Herbívoro grande e blindado, resistente ao frio e a predadores pequenos (azul/índigo).
    Titan,
    /// Criatura pequena, veloz e social que se move em cardumes (amarelo/dourado).
    Swarmer,
    /// Necrófago / Reciclador com visão aguçada para restos orgânicos (violeta/roxo).
    Scavenger,
    /// Caçador carnívoro — pode nascer assim ou surgir de canibalismo (vermelho/magenta).
    Predator,
}

impl Species {
    pub fn label(self) -> &'static str {
        match self {
            Species::Forager => "Forrageiro",
            Species::Titan => "Tita",
            Species::Swarmer => "Enxame",
            Species::Scavenger => "Necrofago",
            Species::Predator => "Predador",
        }
    }

    pub fn ui_color(self) -> Color {
        match self {
            Species::Forager => Color::new(0.32, 0.90, 0.68, 1.0),
            Species::Titan => Color::new(0.36, 0.64, 0.98, 1.0),
            Species::Swarmer => Color::new(0.98, 0.84, 0.28, 1.0),
            Species::Scavenger => Color::new(0.76, 0.45, 0.98, 1.0),
            Species::Predator => Color::new(0.98, 0.30, 0.42, 1.0),
        }
    }

    pub fn random_non_predator<R: Rng>(rng: &mut R) -> Self {
        match rng.gen_range(0..12) {
            0..=3 => Species::Forager,
            4..=5 => Species::Titan,
            6..=8 => Species::Swarmer,
            _ => Species::Scavenger,
        }
    }
}

/// Genoma de uma criatura digital.
#[derive(Debug, Clone, Copy)]
pub struct Genome {
    pub species: Species,
    pub speed: f32,
    pub vision_radius: f32,
    pub size: f32,
    pub turn_rate: f32,
    pub repro_threshold: f32,
    pub diet: f32,
}

impl Genome {
    /// Gera um genoma inicial apropriado para a espécie escolhida.
    pub fn for_species<R: Rng>(species: Species, rng: &mut R) -> Self {
        match species {
            Species::Forager => Self {
                species,
                speed: rng.gen_range(46.0..=84.0),
                vision_radius: rng.gen_range(44.0..=80.0),
                size: rng.gen_range(6.0..=8.5),
                turn_rate: rng.gen_range(2.8..=5.0),
                repro_threshold: rng.gen_range(0.62..=0.80),
                diet: rng.gen_range(0.0..=0.18),
            },
            Species::Titan => Self {
                species,
                speed: rng.gen_range(34.0..=58.0),
                vision_radius: rng.gen_range(45.0..=80.0),
                size: rng.gen_range(9.5..=12.2),
                turn_rate: rng.gen_range(2.0..=3.6),
                repro_threshold: rng.gen_range(0.68..=0.85),
                diet: rng.gen_range(0.0..=0.12),
            },
            Species::Swarmer => Self {
                species,
                speed: rng.gen_range(68.0..=104.0),
                vision_radius: rng.gen_range(42.0..=76.0),
                size: rng.gen_range(4.8..=6.4),
                turn_rate: rng.gen_range(4.2..=6.8),
                repro_threshold: rng.gen_range(0.56..=0.72),
                diet: rng.gen_range(0.0..=0.20),
            },
            Species::Scavenger => Self {
                species,
                speed: rng.gen_range(54.0..=88.0),
                vision_radius: rng.gen_range(75.0..=125.0),
                size: rng.gen_range(5.8..=8.2),
                turn_rate: rng.gen_range(3.2..=5.6),
                repro_threshold: rng.gen_range(0.60..=0.78),
                diet: rng.gen_range(0.18..=0.38),
            },
            Species::Predator => Self {
                species,
                speed: rng.gen_range(64.0..=94.0),
                vision_radius: rng.gen_range(68.0..=105.0),
                size: rng.gen_range(8.2..=10.8),
                turn_rate: rng.gen_range(3.0..=5.2),
                repro_threshold: rng.gen_range(0.68..=0.84),
                diet: rng.gen_range(0.72..=0.94),
            },
        }
    }

    /// Produz um genoma filho aplicando mutações aleatórias (amplificadas em zonas/tempestades radioativas).
    pub fn mutate<R: Rng>(
        &self,
        rng: &mut R,
        mutation_rate: f32,
        strength_mult: f32,
        allow_predators: bool,
    ) -> Self {
        let mut child = *self;
        let leap = if rng.gen::<f32>() < (0.12 * strength_mult).min(0.45) {
            2.0 * strength_mult
        } else {
            strength_mult
        };

        if rng.gen::<f32>() < mutation_rate {
            child.speed = (child.speed + rng.gen_range(-18.0..=18.0) * leap)
                .clamp(MIN_SPEED, MAX_SPEED);
        }
        if rng.gen::<f32>() < mutation_rate {
            child.vision_radius = (child.vision_radius + rng.gen_range(-20.0..=20.0) * leap)
                .clamp(MIN_VISION, MAX_VISION);
        }
        if rng.gen::<f32>() < mutation_rate {
            child.size =
                (child.size + rng.gen_range(-1.1..=1.1) * leap).clamp(MIN_SIZE, MAX_SIZE);
        }
        if rng.gen::<f32>() < mutation_rate {
            child.turn_rate = (child.turn_rate + rng.gen_range(-0.8..=0.8) * leap)
                .clamp(MIN_TURN_RATE, MAX_TURN_RATE);
        }
        if rng.gen::<f32>() < mutation_rate {
            child.repro_threshold = (child.repro_threshold + rng.gen_range(-0.07..=0.07) * leap)
                .clamp(MIN_REPRO_THRESHOLD, MAX_REPRO_THRESHOLD);
        }

        if allow_predators && rng.gen::<f32>() < mutation_rate * 0.55 {
            child.diet = (child.diet + rng.gen_range(-0.12..=0.12) * strength_mult).clamp(0.0, 1.0);
        } else if !allow_predators {
            child.diet = 0.0;
        }

        if allow_predators && child.diet >= 0.50 {
            child.species = Species::Predator;
        } else if child.species == Species::Predator && (!allow_predators || child.diet < 0.45) {
            child.species = Species::Forager;
        } else if rng.gen::<f32>() < (0.025 * strength_mult).min(0.15) {
            child.species = Species::random_non_predator(rng);
        }

        child
    }

    pub fn is_predator(&self) -> bool {
        self.species == Species::Predator || self.diet >= 0.50
    }

    pub fn max_energy(&self) -> f32 {
        let base = 48.0 + self.size * self.size * 1.35;
        if self.species == Species::Titan {
            base * 1.22
        } else {
            base
        }
    }

    pub fn energy_cost_per_sec(&self, speed_ratio: f32) -> f32 {
        let size_norm = self.size / 8.0;
        let speed_norm = (self.speed * speed_ratio) / 118.0;
        let vision_norm = self.vision_radius / 135.0;

        let basal = 1.40 * size_norm.powf(1.30);
        let movement = 2.65 * size_norm * speed_norm * speed_norm;
        let sensory = 0.95 * vision_norm;

        let species_mult = match self.species {
            Species::Forager => 1.0,
            Species::Titan => 0.86,
            Species::Swarmer => 0.94,
            Species::Scavenger => 0.92,
            Species::Predator => 1.22,
        };

        (basal + movement + sensory) * species_mult
    }

    pub fn color(&self) -> Color {
        let speed_t = ((self.speed - MIN_SPEED) / (MAX_SPEED - MIN_SPEED)).clamp(0.0, 1.0);
        let vision_t =
            ((self.vision_radius - MIN_VISION) / (MAX_VISION - MIN_VISION)).clamp(0.0, 1.0);

        match self.species {
            Species::Forager => Color::new(
                (0.14 + 0.35 * speed_t).clamp(0.0, 1.0),
                (0.68 + 0.30 * (0.5 * speed_t + 0.5 * vision_t)).clamp(0.0, 1.0),
                (0.48 + 0.42 * vision_t).clamp(0.0, 1.0),
                1.0,
            ),
            Species::Titan => Color::new(
                (0.18 + 0.28 * speed_t).clamp(0.0, 1.0),
                (0.45 + 0.35 * vision_t).clamp(0.0, 1.0),
                (0.82 + 0.18 * (0.5 * speed_t + 0.5 * vision_t)).clamp(0.0, 1.0),
                1.0,
            ),
            Species::Swarmer => Color::new(
                (0.88 + 0.12 * speed_t).clamp(0.0, 1.0),
                (0.70 + 0.28 * (0.5 * speed_t + 0.5 * vision_t)).clamp(0.0, 1.0),
                (0.12 + 0.26 * vision_t).clamp(0.0, 1.0),
                1.0,
            ),
            Species::Scavenger => Color::new(
                (0.62 + 0.28 * speed_t).clamp(0.0, 1.0),
                (0.32 + 0.28 * vision_t).clamp(0.0, 1.0),
                (0.84 + 0.16 * (0.5 * speed_t + 0.5 * vision_t)).clamp(0.0, 1.0),
                1.0,
            ),
            Species::Predator => Color::new(
                (0.90 + 0.10 * speed_t).clamp(0.0, 1.0),
                (0.16 + 0.32 * speed_t).clamp(0.0, 1.0),
                (0.24 + 0.46 * vision_t).clamp(0.0, 1.0),
                1.0,
            ),
        }
    }
}
