mod creature;
mod genome;
mod spatial;
mod ui;
mod visuals;
mod world;

use genome::Species;
use macroquad::prelude::*;
use ui::{draw_side_panel, draw_world_overlay, BrushMode, UiAction, UiState, PANEL_WIDTH};
use visuals::Visuals;
use world::{FoodKind, PheromoneKind, SimConfig, World};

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
    let mut visuals = Visuals::new();
    let mut visual_time = 0.0_f32;

    let init_w = (screen_width() - PANEL_WIDTH).max(400.0);
    let init_h = screen_height().max(400.0);
    let mut ui = UiState::new(init_w, init_h);
    let mut world = World::new(init_w, init_h, SimConfig::default(), &mut rng);

    let mut last_pan_mouse: Option<Vec2> = None;

    loop {
        let frame_dt = get_frame_time().min(0.05);
        visual_time += frame_dt;

        let sw = screen_width();
        let sh = screen_height();
        let view_w = if ui.show_hud {
            (sw - PANEL_WIDTH).max(320.0)
        } else {
            sw.max(320.0)
        };
        let view_h = sh.max(320.0);

        // Redimensiona o mundo apenas quando a janela muda em zoom 1x
        if (world.width - view_w).abs() > 2.0 || (world.height - view_h).abs() > 2.0 {
            let old_w = world.width;
            let old_h = world.height;
            world.resize(view_w, view_h);
            ui.cam_target.x = (ui.cam_target.x * (view_w / old_w)).clamp(0.0, world.width);
            ui.cam_target.y = (ui.cam_target.y * (view_h / old_h)).clamp(0.0, world.height);
        }

        // Atalhos de teclado
        handle_keyboard(&mut world, &mut ui, &mut rng, frame_dt);

        // Monta a câmera 2D atual (centrada na área à esquerda do painel HUD)
        let camera = build_camera(&ui, sw, sh);

        // Interação com mouse na área do mundo (ignora quando cursor está sobre barras/painel UI)
        let (mx, my) = mouse_position();
        let mouse_in_world = !ui.is_pointer_over_ui(mx, my);

        if mouse_in_world {
            // Zoom com roda do mouse focado no cursor
            let (_, wheel_y) = mouse_wheel();
            if wheel_y.abs() > 0.01 {
                let before = camera.screen_to_world(vec2(mx, my));
                let factor = if wheel_y > 0.0 { 1.15 } else { 1.0 / 1.15 };
                ui.cam_zoom = (ui.cam_zoom * factor).clamp(0.65, 4.2);
                let new_cam = build_camera(&ui, sw, sh);
                let after = new_cam.screen_to_world(vec2(mx, my));
                if !ui.follow_selected {
                    ui.cam_target += before - after;
                }
            }

            // Pan arrastando com botão do meio
            if is_mouse_button_down(MouseButton::Middle) {
                let cur = vec2(mx, my);
                if let Some(prev) = last_pan_mouse {
                    let delta = (cur - prev) / ui.cam_zoom;
                    ui.cam_target -= delta;
                    ui.follow_selected = false;
                }
                last_pan_mouse = Some(cur);
            } else {
                last_pan_mouse = None;
            }

            let world_pt = build_camera(&ui, sw, sh).screen_to_world(vec2(mx, my));

            // Clique esquerdo: selecionar/inspecionar criatura
            if is_mouse_button_pressed(MouseButton::Left) {
                ui.selected_id = world.find_creature_at(world_pt.x, world_pt.y);
                if ui.selected_id.is_none() {
                    ui.follow_selected = false;
                }
            }

            // Clique direito: aplica pincel selecionado
            match ui.brush {
                BrushMode::Food => {
                    if is_mouse_button_down(MouseButton::Right) {
                        world.spawn_food_at(world_pt.x, world_pt.y, 32.0, FoodKind::Plant);
                    }
                }
                BrushMode::Obstacle => {
                    if is_mouse_button_pressed(MouseButton::Right) {
                        world.toggle_obstacle_at(world_pt.x, world_pt.y);
                    }
                }
                BrushMode::Predator => {
                    if is_mouse_button_pressed(MouseButton::Right) {
                        world.config.allow_predators = true;
                        world.spawn_species_at(Species::Predator, world_pt.x, world_pt.y, &mut rng);
                    }
                }
                BrushMode::Toxin => {
                    if is_mouse_button_down(MouseButton::Right) {
                        world.emit_pheromone(world_pt.x, world_pt.y, PheromoneKind::Toxin);
                    }
                }
            }
        } else {
            last_pan_mouse = None;
        }

        // Atualização da simulação (substeps para manter estabilidade em 10x)
        if !ui.paused {
            for _ in 0..ui.speed_mult {
                world.update(frame_dt, &mut rng);
            }
        }
        visuals.update(frame_dt, &mut world);

        // Limpa seleção se a criatura morreu
        if let Some(id) = ui.selected_id {
            if let Some(c) = world.get_creature(id) {
                if ui.follow_selected {
                    let target = vec2(c.x, c.y);
                    // Evita pulo suave longo quando cruza a borda toroidal
                    if (target - ui.cam_target).length() > world.width * 0.4 {
                        ui.cam_target = target;
                    } else {
                        ui.cam_target = ui.cam_target.lerp(target, (frame_dt * 8.0).min(1.0));
                    }
                }
            } else {
                ui.selected_id = None;
                ui.follow_selected = false;
            }
        }

        ui.cam_target.x = ui.cam_target.x.clamp(0.0, world.width);
        ui.cam_target.y = ui.cam_target.y.clamp(0.0, world.height);

        // 1. Renderização do Mundo sob Camera2D (Zoom + Pan + Seguir)
        clear_background(Color::new(0.02, 0.028, 0.045, 1.0));
        let active_cam = build_camera(&ui, sw, sh);
        set_camera(&active_cam);
        visuals.draw_background(&world, visual_time);
        visuals.draw_world(&world, &ui, visual_time);

        // 2. Renderização da UI e rótulos de biomas em coordenadas de tela (sem inversão nem distorção)
        set_default_camera();
        draw_biome_labels(&world, &active_cam, ui.show_hud);
        let overlay_action = draw_world_overlay(&world, &ui);
        apply_ui_action(overlay_action, &mut world, &mut ui, &mut rng);
        if ui.show_hud {
            let panel_action = draw_side_panel(&world, &ui);
            apply_ui_action(panel_action, &mut world, &mut ui, &mut rng);
        }

        next_frame().await;
    }
}

fn draw_biome_labels(world: &World, camera: &Camera2D, show_hud: bool) {
    let max_x = if show_hud {
        screen_width() - PANEL_WIDTH - 24.0
    } else {
        screen_width() - 24.0
    };
    for z in &world.zones {
        let (label, col) = match z.kind {
            world::ZoneKind::Oasis => ("OASIS", Color::new(0.38, 0.96, 0.64, 0.72)),
            world::ZoneKind::Frost => ("GLACIAL", Color::new(0.55, 0.86, 1.0, 0.72)),
            world::ZoneKind::Radiation => ("RADIACAO", Color::new(0.92, 0.48, 1.0, 0.75)),
        };
        let screen_pos = camera.world_to_screen(vec2(z.x, z.y - z.radius + 16.0));
        let tx = screen_pos.x - (label.len() as f32 * 3.4);
        if tx > 8.0 && tx < max_x && screen_pos.y > 48.0 && screen_pos.y < screen_height() - 48.0 {
            draw_text(label, tx, screen_pos.y, 12.5, col);
        }
    }
}

fn build_camera(ui: &UiState, sw: f32, sh: f32) -> Camera2D {
    let offset_x = if ui.show_hud { -PANEL_WIDTH / sw } else { 0.0 };
    Camera2D {
        target: ui.cam_target,
        zoom: vec2(2.0 * ui.cam_zoom / sw, -2.0 * ui.cam_zoom / sh),
        offset: vec2(offset_x, 0.0),
        ..Default::default()
    }
}

fn handle_keyboard<R: ::rand::Rng>(
    world: &mut World,
    ui: &mut UiState,
    rng: &mut R,
    dt: f32,
) {
    // Pan com WASD / Setas
    let pan_speed = 420.0 / ui.cam_zoom;
    let mut pan = Vec2::ZERO;
    if is_key_down(KeyCode::W) || is_key_down(KeyCode::Up) {
        pan.y -= 1.0;
    }
    if is_key_down(KeyCode::S) || is_key_down(KeyCode::Down) {
        pan.y += 1.0;
    }
    if is_key_down(KeyCode::A) || is_key_down(KeyCode::Left) {
        pan.x -= 1.0;
    }
    if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) {
        pan.x += 1.0;
    }
    if pan != Vec2::ZERO {
        ui.cam_target += pan.normalize() * pan_speed * dt;
        ui.follow_selected = false;
    }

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
    if is_key_pressed(KeyCode::Key0) {
        ui.cam_zoom = 1.0;
        ui.cam_target = vec2(world.width * 0.5, world.height * 0.5);
        ui.follow_selected = false;
    }
    if is_key_pressed(KeyCode::B) {
        ui.brush = ui.brush.next();
    }
    if is_key_pressed(KeyCode::F) && ui.selected_id.is_some() {
        ui.follow_selected = !ui.follow_selected;
        if ui.follow_selected && ui.cam_zoom < 1.8 {
            ui.cam_zoom = 2.2;
        }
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
    if is_key_pressed(KeyCode::R) {
        *world = World::new(world.width, world.height, world.config.clone(), rng);
        ui.selected_id = None;
        ui.follow_selected = false;
        ui.cam_zoom = 1.0;
        ui.cam_target = vec2(world.width * 0.5, world.height * 0.5);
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
        UiAction::ToggleHud => ui.show_hud = !ui.show_hud,
        UiAction::SetTab(tab) => ui.active_tab = tab,
        UiAction::ClearSelection => {
            ui.selected_id = None;
            ui.follow_selected = false;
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
        UiAction::SetBrush(b) => ui.brush = b,
        UiAction::TriggerEvent(kind) => world.trigger_event(kind, rng),
        UiAction::FocusChampion => {
            if let Some(cid) = world.champion_id {
                ui.selected_id = Some(cid);
                ui.follow_selected = true;
                if ui.cam_zoom < 1.8 {
                    ui.cam_zoom = 2.2;
                }
            }
        }
        UiAction::ToggleFollow => {
            if ui.selected_id.is_some() {
                ui.follow_selected = !ui.follow_selected;
                if ui.follow_selected && ui.cam_zoom < 1.8 {
                    ui.cam_zoom = 2.2;
                }
            }
        }
        UiAction::ResetCamera => {
            ui.cam_zoom = 1.0;
            ui.cam_target = vec2(world.width * 0.5, world.height * 0.5);
            ui.follow_selected = false;
        }
        UiAction::ResetWorld => {
            *world = World::new(world.width, world.height, world.config.clone(), rng);
            ui.selected_id = None;
            ui.follow_selected = false;
            ui.cam_zoom = 1.0;
            ui.cam_target = vec2(world.width * 0.5, world.height * 0.5);
        }
    }
}
