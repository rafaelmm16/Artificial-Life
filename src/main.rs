mod creature;
mod genome;
mod ui;
mod world;

use creature::Creature;
use genome::Species;
use macroquad::prelude::*;
use ui::{draw_side_panel, UiAction, UiState, PANEL_WIDTH};
use world::{SimConfig, World};

fn window_conf() -> Conf {
    Conf {
        window_title: "Vida Artificial - Ecossistema Evolutivo".to_owned(),
        window_width: 1280,
        window_height: 760,
        high_dpi: true,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    use ::rand::SeedableRng;
    let seed = (macroquad::miniquad::date::now() * 1_000_000.0) as u64;
    let mut rng = ::rand::rngs::SmallRng::seed_from_u64(seed);
    let mut ui = UiState::default();

    let world_w = (screen_width() - PANEL_WIDTH).max(320.0);
    let world_h = screen_height().max(320.0);
    let mut world = World::new(world_w, world_h, SimConfig::default(), &mut rng);

    loop {
        // Ajusta o tamanho do mundo caso a janela seja redimensionada ou o HUD ocultado
        let target_world_w = if ui.show_hud {
            (screen_width() - PANEL_WIDTH).max(320.0)
        } else {
            screen_width().max(320.0)
        };
        let target_world_h = screen_height().max(320.0);
        if (world.width - target_world_w).abs() > 1.0 || (world.height - target_world_h).abs() > 1.0
        {
            world.resize(target_world_w, target_world_h);
        }

        // Atalhos de teclado
        handle_keyboard(&mut world, &mut ui, &mut rng);

        // Interação com mouse na área do mundo
        let (mx, my) = mouse_position();
        if mx < world.width {
            if is_mouse_button_pressed(MouseButton::Left) {
                ui.selected_id = world.find_creature_at(mx, my);
            }
            if is_mouse_button_down(MouseButton::Right) {
                world.spawn_food_at(mx, my, 32.0);
            }
        }

        // Atualização da simulação (substeps fixos para estabilidade mesmo em 10x)
        if !ui.paused {
            let frame_dt = get_frame_time().min(0.05);
            let substeps = ui.speed_mult;
            for _ in 0..substeps {
                world.update(frame_dt, &mut rng);
            }
        }

        // Limpa seleção se a criatura morreu
        if let Some(id) = ui.selected_id {
            if world.get_creature(id).is_none() {
                ui.selected_id = None;
            }
        }

        // Renderização do mundo
        clear_background(Color::new(0.045, 0.055, 0.075, 1.0));
        draw_world_grid(world.width, world.height);
        draw_food(&world);
        draw_creatures(&world, &ui);

        // Renderização do HUD e tratamento de cliques nos botões
        if ui.show_hud {
            let action = draw_side_panel(&world, &ui);
            apply_ui_action(action, &mut world, &mut ui, &mut rng);
        } else {
            draw_text(
                "Pressione [H] para mostrar o painel",
                14.0,
                24.0,
                16.0,
                Color::new(0.65, 0.72, 0.80, 0.75),
            );
        }

        next_frame().await;
    }
}

fn handle_keyboard<R: ::rand::Rng>(world: &mut World, ui: &mut UiState, rng: &mut R) {
    if is_key_pressed(KeyCode::Space) {
        ui.paused = !ui.paused;
    }
    if is_key_pressed(KeyCode::Key1) {
        ui.speed_mult = 1;
    }
    if is_key_pressed(KeyCode::Key2) {
        ui.speed_mult = 2;
    }
    if is_key_pressed(KeyCode::Key3) {
        ui.speed_mult = 5;
    }
    if is_key_pressed(KeyCode::Key4) {
        ui.speed_mult = 10;
    }
    if is_key_pressed(KeyCode::V) {
        ui.show_vision = !ui.show_vision;
    }
    if is_key_pressed(KeyCode::P) {
        world.config.allow_predators = !world.config.allow_predators;
    }
    if is_key_pressed(KeyCode::H) {
        ui.show_hud = !ui.show_hud;
    }
    if is_key_pressed(KeyCode::Equal) || is_key_pressed(KeyCode::KpAdd) {
        world.config.food_spawn_rate = (world.config.food_spawn_rate + 2.0).clamp(2.0, 60.0);
    }
    if is_key_pressed(KeyCode::Minus) || is_key_pressed(KeyCode::KpSubtract) {
        world.config.food_spawn_rate = (world.config.food_spawn_rate - 2.0).clamp(2.0, 60.0);
    }
    if is_key_pressed(KeyCode::S) {
        world.spawn_random_herbivore_mix(10, rng);
    }
    if is_key_pressed(KeyCode::R) {
        *world = World::new(world.width, world.height, world.config.clone(), rng);
        ui.selected_id = None;
    }
}

fn apply_ui_action<R: ::rand::Rng>(
    action: UiAction,
    world: &mut World,
    ui: &mut UiState,
    rng: &mut R,
) {
    match action {
        UiAction::None => {}
        UiAction::TogglePause => ui.paused = !ui.paused,
        UiAction::SetSpeed(s) => ui.speed_mult = s,
        UiAction::ToggleVision => ui.show_vision = !ui.show_vision,
        UiAction::TogglePredators => {
            world.config.allow_predators = !world.config.allow_predators;
        }
        UiAction::ChangeFoodRate(delta) => {
            world.config.food_spawn_rate =
                (world.config.food_spawn_rate + delta as f32).clamp(2.0, 60.0);
        }
        UiAction::SpawnFoodBurst => {
            for _ in 0..25 {
                world.spawn_random_food(rng);
            }
        }
        UiAction::SeedCreatures => {
            world.spawn_random_herbivore_mix(10, rng);
        }
        UiAction::SpawnPredators => {
            world.config.allow_predators = true;
            for _ in 0..3 {
                world.spawn_species(Species::Predator, rng);
            }
        }
        UiAction::ResetWorld => {
            *world = World::new(world.width, world.height, world.config.clone(), rng);
            ui.selected_id = None;
        }
    }
}

fn draw_world_grid(w: f32, h: f32) {
    let step = 64.0;
    let grid_color = Color::new(0.08, 0.10, 0.14, 0.7);
    let mut x = step;
    while x < w {
        draw_line(x, 0.0, x, h, 1.0, grid_color);
        x += step;
    }
    let mut y = step;
    while y < h {
        draw_line(0.0, y, w, y, 1.0, grid_color);
        y += step;
    }
}

fn draw_food(world: &World) {
    for f in &world.food {
        draw_circle(f.x, f.y, f.radius * 1.85, Color::new(0.45, 0.90, 0.35, 0.14));
        draw_circle(f.x, f.y, f.radius, Color::new(0.60, 0.96, 0.42, 0.92));
    }
}

fn draw_creatures(world: &World, ui: &UiState) {
    for c in &world.creatures {
        let is_selected = ui.selected_id == Some(c.id);

        if ui.show_vision || is_selected {
            let alpha = if is_selected { 0.35 } else { 0.09 };
            let ring_color = Color::new(
                c.genome.color().r,
                c.genome.color().g,
                c.genome.color().b,
                alpha,
            );
            draw_circle_lines(c.x, c.y, c.genome.vision_radius, 1.0, ring_color);
        }

        if is_selected {
            if let Some((tx, ty)) = c.target_pos {
                let dx = tx - c.x;
                let dy = ty - c.y;
                if dx * dx + dy * dy <= c.genome.vision_radius * c.genome.vision_radius * 1.2 {
                    draw_line(c.x, c.y, tx, ty, 1.4, Color::new(1.0, 1.0, 1.0, 0.45));
                }
            }
        }

        draw_single_creature(c, is_selected);
    }
}

fn draw_single_creature(c: &Creature, is_selected: bool) {
    let color = c.genome.color();
    let r = c.genome.size;
    let dir = vec2(c.angle.cos(), c.angle.sin());
    let perp = vec2(-dir.y, dir.x);
    let pos = vec2(c.x, c.y);

    // Aura sutil quando está quase pronto para reproduzir
    if c.energy_ratio() >= c.genome.repro_threshold * 0.92 {
        draw_circle_lines(c.x, c.y, r + 3.0, 1.1, Color::new(1.0, 1.0, 1.0, 0.32));
    }

    // Cauda/propulsor cresce conforme a velocidade evolui
    let speed_t = ((c.genome.speed - genome::MIN_SPEED) / (genome::MAX_SPEED - genome::MIN_SPEED))
        .clamp(0.0, 1.0);
    let tail_len = r * (0.55 + 1.85 * speed_t);
    let tail_tip = pos - dir * (r + tail_len);
    let tail_left = pos - dir * (r * 0.45) + perp * (r * 0.45);
    let tail_right = pos - dir * (r * 0.45) - perp * (r * 0.45);
    draw_triangle(
        tail_tip,
        tail_left,
        tail_right,
        Color::new(color.r, color.g, color.b, 0.55),
    );

    // Aletas/espinhos evolutivos: aparecem conforme o ser come e sobe de evolution_level!
    if c.evolution_level >= 2 {
        let fin_pairs = (c.evolution_level - 1).min(4);
        let fin_color = Color::new(
            (color.r + 0.25).min(1.0),
            (color.g + 0.25).min(1.0),
            (color.b + 0.25).min(1.0),
            0.85,
        );
        for k in 0..fin_pairs {
            let offset_back = -0.15 + (k as f32) * 0.28;
            let base = pos - dir * (r * offset_back);
            let span = r * (1.28 + 0.14 * k as f32);
            let tip_l = base + perp * span - dir * (r * 0.25);
            let tip_r = base - perp * span - dir * (r * 0.25);
            draw_line(base.x, base.y, tip_l.x, tip_l.y, 1.5, fin_color);
            draw_line(base.x, base.y, tip_r.x, tip_r.y, 1.5, fin_color);
        }
    }

    // Corpo distinto por espécie
    match c.genome.species {
        Species::Forager => {
            draw_circle(c.x, c.y, r, color);
        }
        Species::Titan => {
            // Hexágono blindado com carapaça destacada
            draw_poly(c.x, c.y, 6, r * 1.08, c.angle.to_degrees(), color);
            draw_poly_lines(
                c.x,
                c.y,
                6,
                r * 1.12,
                c.angle.to_degrees(),
                1.8,
                Color::new(0.70, 0.88, 1.0, 0.80),
            );
        }
        Species::Swarmer => {
            // Losango aerodinâmico
            let nose = pos + dir * (r * 1.35);
            let side_l = pos + perp * (r * 0.82);
            let side_r = pos - perp * (r * 0.82);
            let back = pos - dir * (r * 1.05);
            draw_triangle(nose, side_l, back, color);
            draw_triangle(nose, back, side_r, color);
        }
        Species::Predator => {
            // Flecha agressiva com mandíbulas frontais
            let nose = pos + dir * (r * 1.45);
            let back_l = pos - dir * (r * 0.85) + perp * (r * 0.98);
            let back_r = pos - dir * (r * 0.85) - perp * (r * 0.98);
            draw_triangle(nose, back_l, back_r, color);

            // Se virou predador por canibalismo, ganha contorno laranja-fogo!
            if c.turned_predator {
                let fire = Color::new(1.0, 0.58, 0.15, 0.95);
                draw_line(nose.x, nose.y, back_l.x, back_l.y, 1.6, fire);
                draw_line(nose.x, nose.y, back_r.x, back_r.y, 1.6, fire);
            }

            let jaw_base_l = pos + dir * (r * 0.95) + perp * (r * 0.35);
            let jaw_base_r = pos + dir * (r * 0.95) - perp * (r * 0.35);
            let jaw_tip_l = pos + dir * (r * 1.78) + perp * (r * 0.14);
            let jaw_tip_r = pos + dir * (r * 1.78) - perp * (r * 0.14);
            draw_line(jaw_base_l.x, jaw_base_l.y, jaw_tip_l.x, jaw_tip_l.y, 1.6, WHITE);
            draw_line(jaw_base_r.x, jaw_base_r.y, jaw_tip_r.x, jaw_tip_r.y, 1.6, WHITE);
        }
    }

    // Olhos frontais: crescem conforme o campo de visão evolui
    let vision_t = ((c.genome.vision_radius - genome::MIN_VISION)
        / (genome::MAX_VISION - genome::MIN_VISION))
        .clamp(0.0, 1.0);
    let eye_forward = pos + dir * (r * 0.48);
    let eye_offset = perp * (r * 0.38);
    let eye_r = (r * (0.18 + 0.20 * vision_t)).max(1.5);
    let pupil_r = (eye_r * 0.48).max(0.8);

    let eye_l = eye_forward + eye_offset;
    let eye_r_pos = eye_forward - eye_offset;
    draw_circle(eye_l.x, eye_l.y, eye_r, WHITE);
    draw_circle(eye_r_pos.x, eye_r_pos.y, eye_r, WHITE);
    draw_circle(
        eye_l.x + dir.x * (eye_r * 0.25),
        eye_l.y + dir.y * (eye_r * 0.25),
        pupil_r,
        Color::new(0.05, 0.06, 0.08, 1.0),
    );
    draw_circle(
        eye_r_pos.x + dir.x * (eye_r * 0.25),
        eye_r_pos.y + dir.y * (eye_r * 0.25),
        pupil_r,
        Color::new(0.05, 0.06, 0.08, 1.0),
    );

    if is_selected {
        draw_circle_lines(c.x, c.y, r + 6.0, 2.0, WHITE);
    }
}
