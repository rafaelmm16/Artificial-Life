use crate::creature::{Creature, CreatureState};
use crate::genome::{self, Species};
use crate::ui::UiState;
use crate::world::{FoodKind, PheromoneKind, VisualEvent, World, WorldEventKind, ZoneKind};
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation};
use macroquad::prelude::*;
use std::f32::consts::TAU;

const DEFAULT_VERTEX_SHADER: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;

varying lowp vec2 uv;
varying lowp vec4 color;

uniform mat4 Model;
uniform mat4 Projection;

void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    color = color0 / 255.0;
    uv = texcoord;
}
"#;

/// Fragment shader do fundo: placa de Petri com caustics suaves,
/// resposta às estações, tintura de eventos globais e micro-grade.
const BACKGROUND_FRAGMENT_SHADER: &str = r#"#version 100
precision mediump float;

varying lowp vec2 uv;
varying lowp vec4 color;

uniform float u_time;
uniform vec2 u_resolution;
uniform float u_season;
uniform vec3 u_event_tint;

void main() {
    vec2 px = uv * u_resolution;
    vec2 p = px * 0.0085;

    float w1 = sin(p.x * 1.7 + u_time * 0.45 + cos(p.y * 1.3 - u_time * 0.30));
    float w2 = sin(p.y * 2.1 - u_time * 0.38 + cos(p.x * 1.6 + u_time * 0.25));
    float w3 = sin((p.x + p.y) * 1.2 + u_time * 0.22);
    float caustic = pow(clamp((w1 + w2 + w3) * 0.17 + 0.5, 0.0, 1.0), 3.0);

    float s = u_season * 6.2831853;
    vec3 base_dark = vec3(0.025, 0.036, 0.058);
    vec3 season_tint = vec3(
        0.015 + 0.012 * sin(s - 1.2),
        0.032 + 0.016 * sin(s),
        0.048 + 0.018 * cos(s)
    ) + u_event_tint;

    vec2 center = uv - 0.5;
    float dist = length(center * vec2(u_resolution.x / max(u_resolution.y, 1.0), 1.0));
    float vignette = clamp(1.0 - dist * 0.58, 0.42, 1.0);

    vec3 col = (base_dark + season_tint * (0.55 + caustic * 1.35)) * vignette;

    vec2 grid = abs(fract(px / 64.0 - 0.5) - 0.5) * 64.0;
    float line = 1.0 - smoothstep(0.0, 1.2, min(grid.x, grid.y));
    col += vec3(0.035, 0.060, 0.085) * line * 0.45 * vignette;

    gl_FragColor = vec4(col, 1.0);
}
"#;

const GLOW_FRAGMENT_SHADER: &str = r#"#version 100
precision mediump float;

varying lowp vec2 uv;
varying lowp vec4 color;

void main() {
    vec2 d = (uv - 0.5) * 2.0;
    float r2 = dot(d, d);
    float mask = clamp(1.0 - r2, 0.0, 1.0);
    float glow = exp(-r2 * 3.6) * mask;
    gl_FragColor = vec4(color.rgb, color.a * glow);
}
"#;

#[derive(Debug, Clone, Copy)]
struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    radius: f32,
    life: f32,
    max_life: f32,
    color: Color,
}

pub struct Visuals {
    bg_material: Material,
    glow_material: Material,
    tex_forager: Texture2D,
    tex_titan: Texture2D,
    tex_swarmer: Texture2D,
    tex_scavenger: Texture2D,
    tex_predator: Texture2D,
    tex_food: Texture2D,
    tex_rock: Texture2D,
    particles: Vec<Particle>,
}

impl Visuals {
    pub fn new() -> Self {
        let bg_material = load_material(
            ShaderSource::Glsl {
                vertex: DEFAULT_VERTEX_SHADER,
                fragment: BACKGROUND_FRAGMENT_SHADER,
            },
            MaterialParams {
                uniforms: vec![
                    UniformDesc::new("u_time", UniformType::Float1),
                    UniformDesc::new("u_resolution", UniformType::Float2),
                    UniformDesc::new("u_season", UniformType::Float1),
                    UniformDesc::new("u_event_tint", UniformType::Float3),
                ],
                ..Default::default()
            },
        )
        .expect("Falha ao compilar shader de fundo");

        let glow_material = load_material(
            ShaderSource::Glsl {
                vertex: DEFAULT_VERTEX_SHADER,
                fragment: GLOW_FRAGMENT_SHADER,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    color_blend: Some(BlendState::new(
                        Equation::Add,
                        BlendFactor::Value(BlendValue::SourceAlpha),
                        BlendFactor::One,
                    )),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .expect("Falha ao compilar shader de brilho");

        Self {
            bg_material,
            glow_material,
            tex_forager: build_forager_sprite(),
            tex_titan: build_titan_sprite(),
            tex_swarmer: build_swarmer_sprite(),
            tex_scavenger: build_scavenger_sprite(),
            tex_predator: build_predator_sprite(),
            tex_food: build_food_sprite(),
            tex_rock: build_rock_sprite(),
            particles: Vec::with_capacity(280),
        }
    }

    pub fn update(&mut self, dt: f32, world: &mut World) {
        let events: Vec<VisualEvent> = world.events.drain(..).collect();
        for ev in events {
            match ev {
                VisualEvent::Eat { x, y } => {
                    self.emit_burst(x, y, 4, 34.0, 0.35, 3.2, Color::new(0.55, 1.0, 0.45, 0.85));
                }
                VisualEvent::Birth { x, y, species } => {
                    let col = species.ui_color();
                    self.emit_burst(x, y, 6, 48.0, 0.50, 4.2, Color::new(col.r, col.g, col.b, 0.90));
                }
                VisualEvent::Kill { x, y } => {
                    self.emit_burst(x, y, 9, 68.0, 0.55, 4.8, Color::new(1.0, 0.25, 0.35, 0.95));
                }
                VisualEvent::CannibalTransform { x, y } => {
                    self.emit_burst(x, y, 16, 95.0, 0.85, 6.2, Color::new(1.0, 0.58, 0.12, 1.0));
                }
            }
        }

        for p in &mut self.particles {
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vx *= 1.0 - (2.8 * dt).min(0.9);
            p.vy *= 1.0 - (2.8 * dt).min(0.9);
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);
    }

    fn emit_burst(
        &mut self,
        x: f32,
        y: f32,
        count: usize,
        speed: f32,
        life: f32,
        radius: f32,
        color: Color,
    ) {
        if self.particles.len() >= 280 {
            return;
        }
        for i in 0..count {
            let angle = (i as f32 / count as f32) * TAU + (x * 0.13 + y * 0.07);
            let spd = speed * (0.55 + 0.45 * ((i * 37) % 10) as f32 / 10.0);
            self.particles.push(Particle {
                x,
                y,
                vx: angle.cos() * spd,
                vy: angle.sin() * spd,
                radius,
                life,
                max_life: life,
                color,
            });
        }
    }

    /// Renderiza o fundo fluido no espaço do mundo (acompanha câmera 2D).
    pub fn draw_background(&self, world: &World, time: f32) {
        let tint: (f32, f32, f32) = match world.active_event.map(|e| e.kind) {
            Some(WorldEventKind::IceAge) => (-0.01, 0.025, 0.065),
            Some(WorldEventKind::AlgaeBloom) => (-0.005, 0.055, 0.015),
            Some(WorldEventKind::RadiationStorm) => (0.055, -0.005, 0.065),
            None => (0.0, 0.0, 0.0),
        };
        self.bg_material.set_uniform("u_time", time);
        self.bg_material
            .set_uniform("u_resolution", (world.width, world.height));
        self.bg_material
            .set_uniform("u_season", world.season_norm());
        self.bg_material.set_uniform("u_event_tint", tint);

        gl_use_material(&self.bg_material);
        draw_rectangle(0.0, 0.0, world.width, world.height, WHITE);
        gl_use_default_material();

        // Borda sutil do limite do mundo (útil ao dar zoom/pan)
        draw_rectangle_lines(
            0.0,
            0.0,
            world.width,
            world.height,
            2.0,
            Color::new(0.22, 0.30, 0.42, 0.55),
        );
    }

    /// Renderiza biomas, obstáculos, feromônios, comida, partículas e criaturas.
    pub fn draw_world(&self, world: &World, ui: &UiState, time: f32) {
        // 1. Biomas / Zonas no chão
        for z in &world.zones {
            let pulse = 0.96 + 0.04 * (time * 1.8 + z.x * 0.01).sin();
            let (fill, ring) = match z.kind {
                ZoneKind::Oasis => (
                    Color::new(0.12, 0.65, 0.38, 0.11),
                    Color::new(0.32, 0.92, 0.58, 0.32),
                ),
                ZoneKind::Frost => (
                    Color::new(0.18, 0.52, 0.92, 0.12),
                    Color::new(0.48, 0.82, 1.0, 0.34),
                ),
                ZoneKind::Radiation => (
                    Color::new(0.62, 0.18, 0.82, 0.12),
                    Color::new(0.88, 0.38, 1.0, 0.38),
                ),
            };
            draw_circle(z.x, z.y, z.radius * pulse, fill);
            draw_circle_lines(z.x, z.y, z.radius * pulse, 1.4, ring);
        }

        // 2. Camada de brilho bioluminescente aditivo
        gl_use_material(&self.glow_material);

        // Feromônios e nuvens de toxina
        for ph in &world.pheromones {
            let t = (ph.life / ph.max_life).clamp(0.0, 1.0);
            let col = match ph.kind {
                PheromoneKind::FoodTrail => Color::new(0.28, 0.92, 0.72, 0.16 * t),
                PheromoneKind::Alarm => Color::new(1.0, 0.32, 0.25, 0.22 * t),
                PheromoneKind::Toxin => Color::new(0.62, 1.0, 0.18, 0.45 * t),
            };
            let r = ph.radius * (0.75 + 0.30 * (1.0 - t));
            draw_rectangle(ph.x - r, ph.y - r, r * 2.0, r * 2.0, col);
        }

        // Halos de comida (planta verde vs carniça dourada-violeta)
        for f in &world.food {
            let pulse = 0.85 + 0.20 * (time * 3.2 + f.x * 0.05 + f.y * 0.04).sin();
            let halo_r = f.radius * 3.4 * pulse;
            let col = match f.kind {
                FoodKind::Plant => Color::new(0.45, 0.98, 0.42, 0.34),
                FoodKind::Carrion => Color::new(0.95, 0.55, 0.92, 0.42),
            };
            draw_rectangle(f.x - halo_r, f.y - halo_r, halo_r * 2.0, halo_r * 2.0, col);
        }

        // Halos de criaturas evoluídas, ex-canibais, campeão e selecionada
        for c in &world.creatures {
            let col = c.genome.color();
            let is_selected = ui.selected_id == Some(c.id);
            let is_champion = world.champion_id == Some(c.id);
            let evo_factor = (c.evolution_level.saturating_sub(1) as f32 / 7.0).clamp(0.0, 1.0);

            if c.turned_predator {
                let pulse = 0.90 + 0.16 * (time * 5.5 + c.id as f32).sin();
                let halo = c.genome.size * 2.9 * pulse;
                draw_rectangle(
                    c.x - halo,
                    c.y - halo,
                    halo * 2.0,
                    halo * 2.0,
                    Color::new(1.0, 0.48, 0.12, 0.55),
                );
            } else if is_champion {
                let halo = c.genome.size * 3.1;
                draw_rectangle(
                    c.x - halo,
                    c.y - halo,
                    halo * 2.0,
                    halo * 2.0,
                    Color::new(1.0, 0.85, 0.25, 0.52),
                );
            } else if c.evolution_level >= 2 || is_selected {
                let halo = c.genome.size * (2.0 + 1.1 * evo_factor);
                let alpha = if is_selected {
                    0.55
                } else {
                    0.18 + 0.24 * evo_factor
                };
                draw_rectangle(
                    c.x - halo,
                    c.y - halo,
                    halo * 2.0,
                    halo * 2.0,
                    Color::new(col.r, col.g, col.b, alpha),
                );
            }
        }

        // Partículas
        for p in &self.particles {
            let t = (p.life / p.max_life).clamp(0.0, 1.0);
            let r = p.radius * (0.5 + 0.8 * t);
            draw_rectangle(
                p.x - r,
                p.y - r,
                r * 2.0,
                r * 2.0,
                Color::new(p.color.r, p.color.g, p.color.b, p.color.a * t),
            );
        }

        gl_use_default_material();

        // 3. Obstáculos / Rochas
        for obs in &world.obstacles {
            let sz = obs.radius * 2.15;
            draw_texture_ex(
                &self.tex_rock,
                obs.x - sz * 0.5,
                obs.y - sz * 0.5,
                Color::new(0.45, 0.52, 0.62, 0.96),
                DrawTextureParams {
                    dest_size: Some(vec2(sz, sz)),
                    ..Default::default()
                },
            );
        }

        // 4. Sprites de comida
        for f in &world.food {
            let pulse = 0.92 + 0.12 * (time * 3.2 + f.x * 0.05).sin();
            let sz = f.radius * 2.8 * pulse;
            let tint = match f.kind {
                FoodKind::Plant => Color::new(0.68, 1.0, 0.50, 0.95),
                FoodKind::Carrion => Color::new(1.0, 0.68, 0.92, 0.98),
            };
            draw_texture_ex(
                &self.tex_food,
                f.x - sz * 0.5,
                f.y - sz * 0.5,
                tint,
                DrawTextureParams {
                    dest_size: Some(vec2(sz, sz)),
                    ..Default::default()
                },
            );
        }

        // 5. Criaturas
        for c in &world.creatures {
            let is_selected = ui.selected_id == Some(c.id);
            let is_champion = world.champion_id == Some(c.id);

            if ui.show_vision || is_selected {
                let alpha = if is_selected { 0.36 } else { 0.09 };
                let col = c.genome.color();
                draw_circle_lines(
                    c.x,
                    c.y,
                    c.genome.vision_radius,
                    1.0,
                    Color::new(col.r, col.g, col.b, alpha),
                );
            }

            if is_selected {
                if let Some((tx, ty)) = c.target_pos {
                    let dx = tx - c.x;
                    let dy = ty - c.y;
                    if dx * dx + dy * dy <= c.genome.vision_radius * c.genome.vision_radius * 1.2 {
                        draw_line(c.x, c.y, tx, ty, 1.4, Color::new(1.0, 1.0, 1.0, 0.48));
                    }
                }
            }

            self.draw_creature(c, is_selected, is_champion, time);
        }
    }

    fn draw_creature(&self, c: &Creature, is_selected: bool, is_champion: bool, time: f32) {
        let color = c.genome.color();
        let r = c.genome.size;
        let dir = vec2(c.angle.cos(), c.angle.sin());
        let perp = vec2(-dir.y, dir.x);
        let pos = vec2(c.x, c.y);

        if c.energy_ratio() >= c.genome.repro_threshold * 0.92 {
            draw_circle_lines(c.x, c.y, r + 3.5, 1.2, Color::new(0.95, 1.0, 0.95, 0.36));
        }

        // Cauda articulada ondulante
        let speed_t = ((c.genome.speed - genome::MIN_SPEED)
            / (genome::MAX_SPEED - genome::MIN_SPEED))
            .clamp(0.0, 1.0);
        let swim_freq = 7.0 + speed_t * 11.0;
        let phase = time * swim_freq + (c.id as f32 * 1.7);
        let segs = 4usize;
        let total_len = r * (0.85 + 1.95 * speed_t);
        let mut prev = pos - dir * (r * 0.65);

        for s in 1..=segs {
            let frac = s as f32 / segs as f32;
            let wave = (phase - frac * 2.2).sin() * r * 0.32 * frac;
            let next = pos - dir * (r * 0.65 + total_len * frac) + perp * wave;
            let thickness = (r * 0.42 * (1.0 - frac * 0.72)).max(1.1);
            draw_line(
                prev.x,
                prev.y,
                next.x,
                next.y,
                thickness,
                Color::new(color.r, color.g, color.b, 0.72 * (1.0 - frac * 0.45)),
            );
            prev = next;
        }

        // Aletas evolutivas
        if c.evolution_level >= 2 {
            let fin_pairs = (c.evolution_level - 1).min(4);
            let fin_color = Color::new(
                (color.r + 0.30).min(1.0),
                (color.g + 0.30).min(1.0),
                (color.b + 0.30).min(1.0),
                0.85,
            );
            for k in 0..fin_pairs {
                let offset_back = -0.10 + (k as f32) * 0.26;
                let flutter = (phase * 0.8 + k as f32).sin() * 0.12;
                let base = pos - dir * (r * offset_back);
                let span = r * (1.28 + 0.14 * k as f32);
                let tip_l = base + perp * span - dir * (r * (0.28 + flutter));
                let tip_r = base - perp * span - dir * (r * (0.28 - flutter));
                draw_line(base.x, base.y, tip_l.x, tip_l.y, 1.6, fin_color);
                draw_line(base.x, base.y, tip_r.x, tip_r.y, 1.6, fin_color);
            }
        }

        let (tex, scale) = match c.genome.species {
            Species::Forager => (&self.tex_forager, 2.55),
            Species::Titan => (&self.tex_titan, 2.75),
            Species::Swarmer => (&self.tex_swarmer, 2.75),
            Species::Scavenger => (&self.tex_scavenger, 2.85),
            Species::Predator => (&self.tex_predator, 2.95),
        };
        let draw_sz = r * scale;
        draw_texture_ex(
            tex,
            c.x - draw_sz * 0.5,
            c.y - draw_sz * 0.5,
            color,
            DrawTextureParams {
                dest_size: Some(vec2(draw_sz, draw_sz)),
                rotation: c.angle,
                ..Default::default()
            },
        );

        // Mandíbulas animadas para predadores
        if c.genome.species == Species::Predator {
            let bite = if c.state == CreatureState::Hunting {
                0.22 + 0.16 * (time * 14.0 + c.id as f32).sin().abs()
            } else {
                0.15
            };
            let jaw_col = if c.turned_predator {
                Color::new(1.0, 0.72, 0.25, 0.98)
            } else {
                Color::new(1.0, 0.92, 0.92, 0.95)
            };
            let jaw_base_l = pos + dir * (r * 0.90) + perp * (r * 0.34);
            let jaw_base_r = pos + dir * (r * 0.90) - perp * (r * 0.34);
            let jaw_tip_l = pos + dir * (r * 1.72) + perp * (r * bite);
            let jaw_tip_r = pos + dir * (r * 1.72) - perp * (r * bite);
            draw_line(jaw_base_l.x, jaw_base_l.y, jaw_tip_l.x, jaw_tip_l.y, 1.8, jaw_col);
            draw_line(jaw_base_r.x, jaw_base_r.y, jaw_tip_r.x, jaw_tip_r.y, 1.8, jaw_col);
        }

        // Olhos frontais
        let vision_t = ((c.genome.vision_radius - genome::MIN_VISION)
            / (genome::MAX_VISION - genome::MIN_VISION))
            .clamp(0.0, 1.0);
        let eye_forward = pos + dir * (r * 0.46);
        let eye_offset = perp * (r * 0.36);
        let eye_r = (r * (0.19 + 0.19 * vision_t)).max(1.6);
        let pupil_r = (eye_r * 0.48).max(0.85);

        let eye_l = eye_forward + eye_offset;
        let eye_r_pos = eye_forward - eye_offset;
        draw_circle(eye_l.x, eye_l.y, eye_r, Color::new(0.96, 0.98, 1.0, 0.96));
        draw_circle(eye_r_pos.x, eye_r_pos.y, eye_r, Color::new(0.96, 0.98, 1.0, 0.96));
        draw_circle(
            eye_l.x + dir.x * (eye_r * 0.28),
            eye_l.y + dir.y * (eye_r * 0.28),
            pupil_r,
            Color::new(0.04, 0.05, 0.08, 1.0),
        );
        draw_circle(
            eye_r_pos.x + dir.x * (eye_r * 0.28),
            eye_r_pos.y + dir.y * (eye_r * 0.28),
            pupil_r,
            Color::new(0.04, 0.05, 0.08, 1.0),
        );

        // Coroa dourada flutuante sobre o Campeão ("Alfa") atual
        if is_champion {
            let bob = (time * 4.0).sin() * 1.6;
            let cy = c.y - r - 8.5 + bob;
            let gold = Color::new(1.0, 0.86, 0.24, 0.95);
            draw_line(c.x - 5.0, cy + 3.0, c.x + 5.0, cy + 3.0, 1.8, gold);
            draw_line(c.x - 5.0, cy + 3.0, c.x - 6.0, cy - 2.0, 1.6, gold);
            draw_line(c.x - 6.0, cy - 2.0, c.x - 2.0, cy + 0.5, 1.5, gold);
            draw_line(c.x - 2.0, cy + 0.5, c.x, cy - 3.5, 1.6, gold);
            draw_line(c.x, cy - 3.5, c.x + 2.0, cy + 0.5, 1.6, gold);
            draw_line(c.x + 2.0, cy + 0.5, c.x + 6.0, cy - 2.0, 1.5, gold);
            draw_line(c.x + 6.0, cy - 2.0, c.x + 5.0, cy + 3.0, 1.6, gold);
        }

        if is_selected {
            draw_circle_lines(c.x, c.y, r + 6.5, 2.0, WHITE);
        }
    }
}

// ============================================================================
// Geradores de Sprites Procedurais 64x64 RGBA
// ============================================================================

fn make_texture_from_fn<F: Fn(f32, f32) -> Color>(size: u16, f: F) -> Texture2D {
    let mut img = Image::gen_image_color(size, size, Color::new(0.0, 0.0, 0.0, 0.0));
    let inv = 2.0 / size as f32;
    for y in 0..size {
        let ny = (y as f32 + 0.5) * inv - 1.0;
        for x in 0..size {
            let nx = (x as f32 + 0.5) * inv - 1.0;
            img.set_pixel(x as u32, y as u32, f(nx, ny));
        }
    }
    let tex = Texture2D::from_image(&img);
    tex.set_filter(FilterMode::Linear);
    tex
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn build_forager_sprite() -> Texture2D {
    make_texture_from_fn(64, |x, y| {
        let rx = x * 0.92;
        let ry = y * 1.05;
        let d = (rx * rx + ry * ry).sqrt();
        let alpha = 1.0 - smoothstep(0.76, 0.88, d);
        if alpha <= 0.001 {
            return Color::new(0.0, 0.0, 0.0, 0.0);
        }
        let rim = smoothstep(0.55, 0.78, d);
        let core = 1.0 - smoothstep(0.0, 0.42, ((x + 0.08).powi(2) + y.powi(2)).sqrt());
        let highlight = 1.0 - smoothstep(0.0, 0.36, ((x - 0.24).powi(2) + (y + 0.24).powi(2)).sqrt());
        let shade = (0.62 + 0.38 * core + 0.35 * rim + 0.28 * highlight).clamp(0.0, 1.0);
        let a = alpha * (0.76 + 0.24 * rim + 0.18 * core).clamp(0.0, 1.0);
        Color::new(shade, shade, shade, a)
    })
}

fn build_titan_sprite() -> Texture2D {
    make_texture_from_fn(64, |x, y| {
        let ax = x.abs();
        let ay = y.abs();
        let d = (ax * 0.8660254 + ay * 0.5).max(ay);
        let alpha = 1.0 - smoothstep(0.74, 0.84, d);
        if alpha <= 0.001 {
            return Color::new(0.0, 0.0, 0.0, 0.0);
        }
        let bevel = smoothstep(0.56, 0.76, d);
        let ridge = 1.0 - smoothstep(0.0, 0.08, (d - 0.46).abs());
        let core = 1.0 - smoothstep(0.0, 0.35, (x * x + y * y).sqrt());
        let light = (0.68 + 0.30 * bevel + 0.25 * ridge + 0.25 * core - 0.12 * y).clamp(0.0, 1.0);
        Color::new(light, light, light, alpha)
    })
}

fn build_swarmer_sprite() -> Texture2D {
    make_texture_from_fn(64, |x, y| {
        let dx = if x > 0.0 { x * 0.90 } else { -x * 1.15 };
        let d = dx + y.abs() * 1.35;
        let alpha = 1.0 - smoothstep(0.76, 0.88, d);
        if alpha <= 0.001 {
            return Color::new(0.0, 0.0, 0.0, 0.0);
        }
        let dorsal = 1.0 - smoothstep(0.0, 0.22, y.abs());
        let rim = smoothstep(0.58, 0.78, d);
        let shade = (0.66 + 0.34 * dorsal + 0.22 * rim).clamp(0.0, 1.0);
        Color::new(shade, shade, shade, alpha)
    })
}

/// Sprite do Necrófago: estrela orgânica de 5 braços com núcleo bioluminescente.
fn build_scavenger_sprite() -> Texture2D {
    make_texture_from_fn(64, |x, y| {
        let r = (x * x + y * y).sqrt();
        let angle = y.atan2(x);
        let star_r = 0.64 + 0.22 * (angle * 5.0).cos();
        let alpha = 1.0 - smoothstep(star_r - 0.07, star_r + 0.05, r);
        if alpha <= 0.001 {
            return Color::new(0.0, 0.0, 0.0, 0.0);
        }
        let core = 1.0 - smoothstep(0.0, 0.36, r);
        let rim = smoothstep(star_r - 0.22, star_r, r);
        let shade = (0.62 + 0.38 * core + 0.28 * rim).clamp(0.0, 1.0);
        Color::new(shade, shade, shade, alpha)
    })
}

fn build_predator_sprite() -> Texture2D {
    make_texture_from_fn(64, |x, y| {
        let in_front = x <= 0.88;
        let slope = (0.88 - x) * 0.56;
        let side_d = y.abs() - slope;
        let back_cut = -0.62 + y.abs() * 0.32 - x;
        let d = side_d.max(back_cut).max(x - 0.88);

        let alpha = if in_front {
            1.0 - smoothstep(-0.04, 0.06, d)
        } else {
            0.0
        };
        if alpha <= 0.001 {
            return Color::new(0.0, 0.0, 0.0, 0.0);
        }
        let spine = 1.0 - smoothstep(0.0, 0.18, y.abs());
        let edge = 1.0 - smoothstep(-0.18, -0.02, d);
        let shade = (0.64 + 0.36 * spine + 0.24 * edge).clamp(0.0, 1.0);
        Color::new(shade, shade, shade, alpha)
    })
}

fn build_food_sprite() -> Texture2D {
    make_texture_from_fn(32, |x, y| {
        let d = (x * x + y * y).sqrt();
        let alpha = 1.0 - smoothstep(0.45, 0.92, d);
        if alpha <= 0.001 {
            return Color::new(0.0, 0.0, 0.0, 0.0);
        }
        let core = 1.0 - smoothstep(0.0, 0.45, d);
        let shade = (0.72 + 0.28 * core).clamp(0.0, 1.0);
        Color::new(shade, shade, shade, alpha)
    })
}

/// Sprite de Rocha/Obstáculo com textura orgânica e iluminação direcional 3D.
fn build_rock_sprite() -> Texture2D {
    make_texture_from_fn(64, |x, y| {
        let angle = y.atan2(x);
        let r = (x * x + y * y).sqrt();
        let edge = 0.80 + 0.08 * (angle * 3.0 + 0.7).sin() + 0.05 * (angle * 7.0).cos();
        let alpha = 1.0 - smoothstep(edge - 0.06, edge + 0.03, r);
        if alpha <= 0.001 {
            return Color::new(0.0, 0.0, 0.0, 0.0);
        }
        let light = (0.72 - 0.32 * (x * 0.5 + y * 0.8) + 0.14 * (1.0 - r)).clamp(0.28, 1.0);
        let crater = 1.0 - smoothstep(0.0, 0.26, ((x + 0.22).powi(2) + (y + 0.15).powi(2)).sqrt());
        let shade = (light - 0.18 * crater).clamp(0.22, 1.0);
        Color::new(shade, shade, shade, alpha)
    })
}
