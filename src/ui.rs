use crate::creature::Creature;
use crate::genome::{Species, MAX_SIZE, MAX_SPEED, MAX_VISION, MIN_SIZE, MIN_SPEED, MIN_VISION};
use crate::world::{StatsSample, World};
use macroquad::prelude::*;
use std::collections::VecDeque;

pub const PANEL_WIDTH: f32 = 336.0;

/// Ações disparadas pelos botões do painel lateral.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAction {
    None,
    TogglePause,
    SetSpeed(u32),
    ToggleVision,
    TogglePredators,
    ChangeFoodRate(i32),
    SpawnFoodBurst,
    SeedCreatures,
    SpawnPredators,
    ResetWorld,
}

pub struct UiState {
    pub paused: bool,
    pub speed_mult: u32,
    pub show_vision: bool,
    pub show_hud: bool,
    pub selected_id: Option<u64>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            paused: false,
            speed_mult: 1,
            show_vision: false,
            show_hud: true,
            selected_id: None,
        }
    }
}

/// Desenha o painel lateral direito e retorna qualquer ação acionada por clique.
pub fn draw_side_panel(world: &World, ui: &UiState) -> UiAction {
    let sw = screen_width();
    let sh = screen_height();
    let px = sw - PANEL_WIDTH;

    // Fundo do painel
    draw_rectangle(px, 0.0, PANEL_WIDTH, sh, Color::new(0.08, 0.09, 0.12, 0.96));
    draw_line(px, 0.0, px, sh, 2.0, Color::new(0.18, 0.22, 0.30, 1.0));

    let pad = 14.0;
    let x = px + pad;
    let inner_w = PANEL_WIDTH - pad * 2.0;
    let mut y = 24.0;
    let mut action = UiAction::None;

    // Título
    draw_text("VIDA ARTIFICIAL", x, y, 21.0, Color::new(0.45, 0.92, 0.80, 1.0));
    draw_text(
        &format!("{} FPS", get_fps()),
        px + PANEL_WIDTH - 68.0,
        y - 2.0,
        14.0,
        Color::new(0.55, 0.60, 0.70, 1.0),
    );
    y += 14.0;
    draw_text(
        "Ecossistema Evolutivo Multi-Especies",
        x,
        y + 3.0,
        13.5,
        Color::new(0.60, 0.66, 0.75, 1.0),
    );
    y += 18.0;

    // Linha 1: Play/Pause + Velocidades
    let btn_h = 25.0;
    let pause_w = 76.0;
    let pause_label = if ui.paused { "PLAY" } else { "PAUSE" };
    if draw_button(x, y, pause_w, btn_h, pause_label, ui.paused) {
        action = UiAction::TogglePause;
    }

    let speeds = [1u32, 2, 5, 10];
    let gap = 5.0;
    let speed_x0 = x + pause_w + 8.0;
    let speed_w = (inner_w - pause_w - 8.0 - gap * 3.0) / 4.0;
    for (i, &spd) in speeds.iter().enumerate() {
        let bx = speed_x0 + i as f32 * (speed_w + gap);
        let label = format!("{}x", spd);
        if draw_button(bx, y, speed_w, btn_h, &label, ui.speed_mult == spd) {
            action = UiAction::SetSpeed(spd);
        }
    }
    y += btn_h + 6.0;

    // Linha 2: Visão + Predação
    let half_w = (inner_w - 6.0) * 0.5;
    let vis_label = if ui.show_vision {
        "Visao [V]: ON"
    } else {
        "Visao [V]: OFF"
    };
    if draw_button(x, y, half_w, btn_h, vis_label, ui.show_vision) {
        action = UiAction::ToggleVision;
    }

    let pred_label = if world.config.allow_predators {
        "Predacao [P]: ON"
    } else {
        "Predacao [P]: OFF"
    };
    if draw_button(
        x + half_w + 6.0,
        y,
        half_w,
        btn_h,
        pred_label,
        world.config.allow_predators,
    ) {
        action = UiAction::TogglePredators;
    }
    y += btn_h + 6.0;

    // Linha 3: Taxa de comida + Jogar comida no mapa
    let small_w = 28.0;
    if draw_button(x, y, small_w, btn_h, "-", false) {
        action = UiAction::ChangeFoodRate(-2);
    }
    draw_rectangle(
        x + small_w + 4.0,
        y,
        106.0,
        btn_h,
        Color::new(0.13, 0.15, 0.20, 1.0),
    );
    draw_text(
        &format!("Comida: {:.0}/s", world.config.food_spawn_rate),
        x + small_w + 10.0,
        y + 17.0,
        13.5,
        Color::new(0.85, 0.90, 0.70, 1.0),
    );
    if draw_button(x + small_w + 114.0, y, small_w, btn_h, "+", false) {
        action = UiAction::ChangeFoodRate(2);
    }

    let food_burst_x = x + small_w * 2.0 + 120.0;
    let food_burst_w = x + inner_w - food_burst_x;
    if draw_button(food_burst_x, y, food_burst_w, btn_h, "+25 Comida", false) {
        action = UiAction::SpawnFoodBurst;
    }
    y += btn_h + 6.0;

    // Linha 4: Semear espécies, soltar predadores e resetar
    let third_w = (inner_w - 10.0) / 3.0;
    if draw_button(x, y, third_w, btn_h, "+10 Seres", false) {
        action = UiAction::SeedCreatures;
    }
    if draw_button(x + third_w + 5.0, y, third_w, btn_h, "+3 Pred", false) {
        action = UiAction::SpawnPredators;
    }
    if draw_button(x + (third_w + 5.0) * 2.0, y, third_w, btn_h, "Reset", false) {
        action = UiAction::ResetWorld;
    }
    y += btn_h + 13.0;

    // Resumo numérico do ecossistema
    let stats = world.current_stats();
    draw_section_header(x, y, inner_w, "ECOSSISTEMA & ESPECIES");
    y += 17.0;

    let col2 = x + inner_w * 0.51;
    draw_kv(
        x,
        y,
        "Tempo:",
        &format!("{:.0}s ({})", world.sim_time, world.season_name()),
        WHITE,
    );
    draw_kv(
        col2,
        y,
        "Geracao:",
        &format!("G{} (max {})", stats.max_generation, world.max_generation_ever),
        Color::new(0.95, 0.82, 0.40, 1.0),
    );
    y += 16.5;

    // Contagem das 4 espécies
    draw_kv(
        x,
        y,
        "Forrageiro:",
        &format!("{}", stats.foragers),
        Species::Forager.ui_color(),
    );
    draw_kv(
        col2,
        y,
        "Tita:",
        &format!("{}", stats.titans),
        Species::Titan.ui_color(),
    );
    y += 16.5;

    draw_kv(
        x,
        y,
        "Enxame:",
        &format!("{}", stats.swarmers),
        Species::Swarmer.ui_color(),
    );
    draw_kv(
        col2,
        y,
        "Predador:",
        &format!("{}", stats.predators),
        Species::Predator.ui_color(),
    );
    y += 16.5;

    draw_kv(
        x,
        y,
        "Nv. evo:",
        &format!("{:.1} (max {})", stats.avg_evo_level, world.max_evo_level_ever),
        Color::new(0.75, 0.96, 0.55, 1.0),
    );
    draw_kv(
        col2,
        y,
        "Canib->Pred:",
        &format!("{}", world.cannibal_conversions),
        Color::new(1.0, 0.55, 0.25, 1.0),
    );
    y += 16.5;

    let d_spd = stats.avg_speed - world.initial_avg_speed;
    let d_vis = stats.avg_vision - world.initial_avg_vision;
    draw_kv(
        x,
        y,
        "Vel:",
        &format!("{:.0} ({:+.0})", stats.avg_speed, d_spd),
        Color::new(1.0, 0.68, 0.30, 1.0),
    );
    draw_kv(
        col2,
        y,
        "Visao:",
        &format!("{:.0} ({:+.0})", stats.avg_vision, d_vis),
        Color::new(0.45, 0.75, 1.0, 1.0),
    );
    y += 18.0;

    // Gráfico 1: População por Espécie
    let chart_h = 92.0;
    draw_population_chart(x, y, inner_w, chart_h, &world.history);
    y += chart_h + 10.0;

    // Gráfico 2: Evolução dos Genes
    draw_genes_chart(x, y, inner_w, chart_h, &world.history);
    y += chart_h + 12.0;

    // Inspetor de criatura selecionada OU legenda de atalhos
    if let Some(sel_id) = ui.selected_id {
        if let Some(creature) = world.get_creature(sel_id) {
            draw_creature_inspector(x, y, inner_w, creature);
        } else {
            draw_help_footer(x, y, inner_w);
        }
    } else {
        draw_help_footer(x, y, inner_w);
    }

    action
}

fn draw_population_chart(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    history: &VecDeque<StatsSample>,
) {
    draw_rectangle(x, y, w, h, Color::new(0.05, 0.06, 0.09, 1.0));
    draw_rectangle_lines(x, y, w, h, 1.0, Color::new(0.20, 0.24, 0.32, 1.0));

    draw_text("ESPECIES", x + 8.0, y + 14.0, 12.5, Color::new(0.75, 0.80, 0.88, 1.0));
    draw_text("Forr", x + 86.0, y + 14.0, 12.5, Species::Forager.ui_color());
    draw_text("Tita", x + 126.0, y + 14.0, 12.5, Species::Titan.ui_color());
    draw_text("Enx", x + 164.0, y + 14.0, 12.5, Species::Swarmer.ui_color());
    draw_text("Pred", x + 198.0, y + 14.0, 12.5, Species::Predator.ui_color());

    if history.len() < 2 {
        return;
    }

    let plot_x = x + 6.0;
    let plot_y = y + 20.0;
    let plot_w = w - 12.0;
    let plot_h = h - 25.0;

    for i in 1..=2 {
        let gy = plot_y + plot_h * (i as f32 / 3.0);
        draw_line(
            plot_x,
            gy,
            plot_x + plot_w,
            gy,
            1.0,
            Color::new(0.14, 0.17, 0.22, 0.8),
        );
    }

    let max_val = history
        .iter()
        .map(|s| s.foragers.max(s.titans).max(s.swarmers).max(s.predators))
        .max()
        .unwrap_or(20)
        .max(20) as f32;

    let n = history.len() - 1;
    for i in 0..n {
        let a = history[i];
        let b = history[i + 1];
        let x1 = plot_x + (i as f32 / n as f32) * plot_w;
        let x2 = plot_x + ((i + 1) as f32 / n as f32) * plot_w;

        let seg = |v1: usize, v2: usize, col: Color| {
            let y1 = plot_y + plot_h - (v1 as f32 / max_val) * plot_h;
            let y2 = plot_y + plot_h - (v2 as f32 / max_val) * plot_h;
            draw_line(x1, y1, x2, y2, 1.8, col);
        };

        seg(a.foragers, b.foragers, Species::Forager.ui_color());
        seg(a.titans, b.titans, Species::Titan.ui_color());
        seg(a.swarmers, b.swarmers, Species::Swarmer.ui_color());
        seg(a.predators, b.predators, Species::Predator.ui_color());
    }

    draw_text(
        &format!("{:.0}", max_val),
        x + w - 28.0,
        y + 30.0,
        11.5,
        Color::new(0.45, 0.50, 0.60, 1.0),
    );
}

fn draw_genes_chart(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    history: &VecDeque<StatsSample>,
) {
    draw_rectangle(x, y, w, h, Color::new(0.05, 0.06, 0.09, 1.0));
    draw_rectangle_lines(x, y, w, h, 1.0, Color::new(0.20, 0.24, 0.32, 1.0));

    draw_text("GENES (MED)", x + 8.0, y + 14.0, 12.5, Color::new(0.75, 0.80, 0.88, 1.0));
    draw_text("Vel", x + 106.0, y + 14.0, 12.5, Color::new(1.0, 0.68, 0.30, 1.0));
    draw_text("Visao", x + 140.0, y + 14.0, 12.5, Color::new(0.45, 0.75, 1.0, 1.0));
    draw_text("Tam", x + 188.0, y + 14.0, 12.5, Color::new(0.80, 0.55, 1.0, 1.0));

    if history.len() < 2 {
        return;
    }

    let plot_x = x + 6.0;
    let plot_y = y + 20.0;
    let plot_w = w - 12.0;
    let plot_h = h - 25.0;

    for i in 1..=2 {
        let gy = plot_y + plot_h * (i as f32 / 3.0);
        draw_line(
            plot_x,
            gy,
            plot_x + plot_w,
            gy,
            1.0,
            Color::new(0.14, 0.17, 0.22, 0.8),
        );
    }

    let norm = |v: f32, min: f32, max: f32| ((v - min) / (max - min)).clamp(0.0, 1.0);
    let n = history.len() - 1;

    for i in 0..n {
        let a = history[i];
        let b = history[i + 1];
        let x1 = plot_x + (i as f32 / n as f32) * plot_w;
        let x2 = plot_x + ((i + 1) as f32 / n as f32) * plot_w;

        let ys1 = plot_y + plot_h - norm(a.avg_speed, MIN_SPEED, MAX_SPEED) * plot_h;
        let ys2 = plot_y + plot_h - norm(b.avg_speed, MIN_SPEED, MAX_SPEED) * plot_h;
        draw_line(x1, ys1, x2, ys2, 1.8, Color::new(1.0, 0.68, 0.30, 1.0));

        let yv1 = plot_y + plot_h - norm(a.avg_vision, MIN_VISION, MAX_VISION) * plot_h;
        let yv2 = plot_y + plot_h - norm(b.avg_vision, MIN_VISION, MAX_VISION) * plot_h;
        draw_line(x1, yv1, x2, yv2, 1.8, Color::new(0.45, 0.75, 1.0, 1.0));

        let yz1 = plot_y + plot_h - norm(a.avg_size, MIN_SIZE, MAX_SIZE) * plot_h;
        let yz2 = plot_y + plot_h - norm(b.avg_size, MIN_SIZE, MAX_SIZE) * plot_h;
        draw_line(x1, yz1, x2, yz2, 1.8, Color::new(0.80, 0.55, 1.0, 1.0));
    }
}

fn draw_creature_inspector(x: f32, y: f32, w: f32, c: &Creature) {
    let box_h = 184.0;
    draw_rectangle(x, y, w, box_h, Color::new(0.10, 0.13, 0.18, 1.0));
    draw_rectangle_lines(x, y, w, box_h, 1.3, c.genome.color());

    let mut cy = y + 18.0;
    draw_text(
        &format!(
            "#{} {} | Nv.{}",
            c.id,
            c.genome.species.label(),
            c.evolution_level
        ),
        x + 10.0,
        cy,
        15.0,
        c.genome.species.ui_color(),
    );
    cy += 17.0;

    if c.turned_predator {
        draw_text(
            "EX-CANIBAL -> VIROU PREDADOR!",
            x + 10.0,
            cy,
            12.5,
            Color::new(1.0, 0.55, 0.20, 1.0),
        );
        cy += 16.0;
    }

    let col2 = x + w * 0.52;
    draw_kv(x + 10.0, cy, "Estado:", c.state.label(), WHITE);
    draw_kv(col2, cy, "Geracao:", &format!("G{}", c.generation), YELLOW);
    cy += 16.5;

    draw_kv(
        x + 10.0,
        cy,
        "Idade:",
        &format!("{:.0}/{:.0}s", c.age, c.max_age),
        LIGHTGRAY,
    );
    draw_kv(
        col2,
        cy,
        "Com/Abat:",
        &format!("{}/{}", c.food_eaten, c.kills),
        LIGHTGRAY,
    );
    cy += 18.0;

    // Barra de energia
    let bar_w = w - 20.0;
    let ratio = c.energy_ratio();
    draw_rectangle(x + 10.0, cy - 10.0, bar_w, 12.0, Color::new(0.18, 0.20, 0.25, 1.0));
    draw_rectangle(
        x + 10.0,
        cy - 10.0,
        bar_w * ratio,
        12.0,
        Color::new(0.35, 0.92, 0.55, 1.0),
    );
    draw_text(
        &format!("Energia: {:.0}/{:.0}", c.energy, c.genome.max_energy()),
        x + 14.0,
        cy,
        11.5,
        Color::new(0.05, 0.06, 0.08, 1.0),
    );
    cy += 17.0;

    // Genes
    draw_kv(
        x + 10.0,
        cy,
        "Vel:",
        &format!("{:.1}", c.genome.speed),
        Color::new(1.0, 0.68, 0.30, 1.0),
    );
    draw_kv(
        col2,
        cy,
        "Visao:",
        &format!("{:.1}", c.genome.vision_radius),
        Color::new(0.45, 0.75, 1.0, 1.0),
    );
    cy += 16.5;

    draw_kv(
        x + 10.0,
        cy,
        "Tam:",
        &format!("{:.2}", c.genome.size),
        Color::new(0.80, 0.55, 1.0, 1.0),
    );
    draw_kv(
        col2,
        cy,
        "Filhos:",
        &format!("{}", c.offspring),
        LIGHTGRAY,
    );
    cy += 16.5;

    draw_kv(
        x + 10.0,
        cy,
        "Giro:",
        &format!("{:.1} r/s", c.genome.turn_rate),
        LIGHTGRAY,
    );
    draw_kv(
        col2,
        cy,
        "Dieta:",
        &format!("{:.0}% carne", c.genome.diet * 100.0),
        Color::new(0.98, 0.45, 0.55, 1.0),
    );
}

fn draw_help_footer(x: f32, y: f32, w: f32) {
    draw_section_header(x, y, w, "CONTROLES & REGRAS");
    let lines = [
        "Clique esq.: Inspecionar criatura",
        "Clique dir.: Largar comida no mapa",
        "Comer +3x = sobe Nv. de evolucao!",
        "Fome extrema: canibal vira Predador!",
        "Espaco: Pause | 1-4: Vel | V: Visao",
        "P: Predacao | S: +10 Seres | R: Reset",
    ];
    let mut cy = y + 18.0;
    for line in lines {
        draw_text(line, x, cy, 13.0, Color::new(0.62, 0.68, 0.76, 1.0));
        cy += 16.0;
    }
}

fn draw_section_header(x: f32, y: f32, w: f32, title: &str) {
    draw_text(title, x, y, 12.5, Color::new(0.55, 0.65, 0.78, 1.0));
    draw_line(
        x,
        y + 4.0,
        x + w,
        y + 4.0,
        1.0,
        Color::new(0.20, 0.24, 0.32, 1.0),
    );
}

fn draw_kv(x: f32, y: f32, key: &str, val: &str, val_color: Color) {
    draw_text(key, x, y, 13.5, Color::new(0.62, 0.66, 0.74, 1.0));
    let offset = key.len() as f32 * 6.5 + 4.0;
    draw_text(val, x + offset, y, 13.5, val_color);
}

fn draw_button(x: f32, y: f32, w: f32, h: f32, label: &str, active: bool) -> bool {
    let (mx, my) = mouse_position();
    let hovered = mx >= x && mx <= x + w && my >= y && my <= y + h;

    let bg = if active {
        Color::new(0.18, 0.48, 0.45, 1.0)
    } else if hovered {
        Color::new(0.20, 0.24, 0.32, 1.0)
    } else {
        Color::new(0.13, 0.16, 0.22, 1.0)
    };
    let border = if active {
        Color::new(0.45, 0.92, 0.80, 1.0)
    } else {
        Color::new(0.24, 0.29, 0.38, 1.0)
    };

    draw_rectangle(x, y, w, h, bg);
    draw_rectangle_lines(x, y, w, h, 1.0, border);

    let font_size = 13.5;
    let approx_text_w = label.len() as f32 * 6.5;
    let tx = x + ((w - approx_text_w) * 0.5).max(4.0);
    let ty = y + h * 0.5 + 4.5;
    draw_text(label, tx, ty, font_size, WHITE);

    hovered && is_mouse_button_pressed(MouseButton::Left)
}
