mod creature;
mod genome;
mod ui;
mod visuals;
mod world;

use genome::Species;
use macroquad::prelude::*;
use ui::{draw_side_panel, UiAction, UiState, PANEL_WIDTH};
use visuals::Visuals;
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
    let mut visuals = Visuals::new();
    let mut visual_time = 0.0_f32;

    let world_w = (screen_width() - PANEL_WIDTH).max(320.0);
    let world_h = screen_height().max(320.0);
    let mut world = World::new(world_w, world_h, SimConfig::default(), &mut rng);

    loop {
        let frame_dt = get_frame_time().min(0.05);
        visual_time += frame_dt;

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
            for _ in 0..ui.speed_mult {
                world.update(frame_dt, &mut rng);
            }
        }
        visuals.update(frame_dt, &mut world);

        // Limpa seleção se a criatura morreu
        if let Some(id) = ui.selected_id {
            if world.get_creature(id).is_none() {
                ui.selected_id = None;
            }
        }

        // Renderização com shaders GLSL + sprites procedurais + partículas
        clear_background(Color::new(0.03, 0.04, 0.06, 1.0));
        visuals.draw_background(world.width, world.height, visual_time, world.season_norm());
        visuals.draw_world(&world, &ui, visual_time);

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
