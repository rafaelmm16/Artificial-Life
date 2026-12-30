use crate::creature::Creature;
use crate::genome::{Species, MAX_SIZE, MAX_SPEED, MAX_VISION, MIN_SIZE, MIN_SPEED, MIN_VISION};
use crate::world::{StatsSample, World, WorldEventKind};
use macroquad::prelude::*;
use std::collections::VecDeque;

pub const PANEL_WIDTH: f32 = 332.0;

// Paleta moderna (tema científico escuro / bioluminescente)
const BG_PANEL: Color = Color::new(0.065, 0.080, 0.112, 0.96);
const BG_CARD: Color = Color::new(0.095, 0.118, 0.165, 0.96);
const BG_GLASS: Color = Color::new(0.055, 0.070, 0.102, 0.86);
const BORDER_SUBTLE: Color = Color::new(0.18, 0.23, 0.32, 0.95);
const TEXT_MUTED: Color = Color::new(0.58, 0.65, 0.75, 1.0);
const TEXT_PRIMARY: Color = Color::new(0.92, 0.95, 0.99, 1.0);
const ACCENT_TEAL: Color = Color::new(0.32, 0.92, 0.78, 1.0);

/// Abas do painel lateral.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelTab {
    Overview,
    Charts,
    WorldCtrl,
}

impl PanelTab {
    pub fn label(self) -> &'static str {
        match self {
            PanelTab::Overview => "Resumo",
            PanelTab::Charts => "Graficos",
            PanelTab::WorldCtrl => "Mundo",
        }
    }
}

/// Ferramenta ativa no clique direito sobre o mapa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrushMode {
    Food,
    Obstacle,
    Predator,
    Toxin,
}

impl BrushMode {
    pub fn label(self) -> &'static str {
        match self {
            BrushMode::Food => "Comida",
            BrushMode::Obstacle => "Rocha",
            BrushMode::Predator => "Predador",
            BrushMode::Toxin => "Veneno",
        }
    }

    pub fn accent(self) -> Color {
        match self {
            BrushMode::Food => Color::new(0.45, 0.96, 0.48, 1.0),
            BrushMode::Obstacle => Color::new(0.62, 0.72, 0.86, 1.0),
            BrushMode::Predator => Color::new(0.98, 0.34, 0.44, 1.0),
            BrushMode::Toxin => Color::new(0.68, 0.98, 0.24, 1.0),
        }
    }

    pub fn next(self) -> Self {
        match self {
            BrushMode::Food => BrushMode::Obstacle,
            BrushMode::Obstacle => BrushMode::Predator,
            BrushMode::Predator => BrushMode::Toxin,
            BrushMode::Toxin => BrushMode::Food,
        }
    }
}

/// Ações disparadas pela interface (barras flutuantes ou painel lateral).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAction {
    None,
    TogglePause,
    SetSpeed(u32),
    ToggleVision,
    TogglePredators,
    ToggleHud,
    SetTab(PanelTab),
    ChangeFoodRate(i32),
    SpawnFoodBurst,
    SeedCreatures,
    SpawnPredators,
    ResetWorld,
    SetBrush(BrushMode),
    TriggerEvent(WorldEventKind),
    FocusChampion,
    ToggleFollow,
    ClearSelection,
    ResetCamera,
}

pub struct UiState {
    pub paused: bool,
    pub speed_mult: u32,
    pub show_vision: bool,
    pub show_hud: bool,
    pub active_tab: PanelTab,
    pub selected_id: Option<u64>,
    pub brush: BrushMode,
    pub cam_target: Vec2,
    pub cam_zoom: f32,
    pub follow_selected: bool,
}

impl UiState {
    pub fn new(world_w: f32, world_h: f32) -> Self {
        Self {
            paused: false,
            speed_mult: 1,
            show_vision: false,
            show_hud: true,
            active_tab: PanelTab::Overview,
            selected_id: None,
            brush: BrushMode::Food,
            cam_target: vec2(world_w * 0.5, world_h * 0.5),
            cam_zoom: 1.0,
            follow_selected: false,
        }
    }

    /// Retorna true se o cursor está sobre qualquer elemento da UI (painel ou barras flutuantes).
    pub fn is_pointer_over_ui(&self, mx: f32, my: f32) -> bool {
        let sw = screen_width();
        let sh = screen_height();
        if self.show_hud && mx >= sw - PANEL_WIDTH {
            return true;
        }
        let view_w = if self.show_hud {
            (sw - PANEL_WIDTH).max(320.0)
        } else {
            sw
        };
        // Barra superior flutuante
        let top_bar_w = 560.0_f32.min(view_w - 24.0);
        let top_bar_x = (view_w - top_bar_w) * 0.5;
        if mx >= top_bar_x && mx <= top_bar_x + top_bar_w && my >= 10.0 && my <= 46.0 {
            return true;
        }
        // Dock inferior de pincéis
        let dock_w = 340.0_f32.min(view_w - 24.0);
        let dock_x = (view_w - dock_w) * 0.5;
        if mx >= dock_x && mx <= dock_x + dock_w && my >= sh - 46.0 && my <= sh - 10.0 {
            return true;
        }
        false
    }
}

/// Desenha as barras flutuantes sobre o mapa (Barra Superior de Tempo/Câmera + Dock de Pincéis + Banner de Evento).
pub fn draw_world_overlay(world: &World, ui: &UiState) -> UiAction {
    let sw = screen_width();
    let sh = screen_height();
    let view_w = if ui.show_hud {
        (sw - PANEL_WIDTH).max(320.0)
    } else {
        sw
    };
    let mut action = UiAction::None;

    // 1. Barra Superior Flutuante (Glassmorphism)
    let bar_h = 34.0;
    let bar_w = 560.0_f32.min(view_w - 24.0);
    let bar_x = (view_w - bar_w) * 0.5;
    let bar_y = 10.0;

    draw_rectangle(bar_x, bar_y, bar_w, bar_h, BG_GLASS);
    draw_rectangle_lines(bar_x, bar_y, bar_w, bar_h, 1.0, BORDER_SUBTLE);

    let mut cx = bar_x + 6.0;
    let by = bar_y + 5.0;
    let bh = 24.0;

    // Play / Pause
    let pause_lbl = if ui.paused { "PLAY" } else { "PAUSE" };
    if draw_pill_button(cx, by, 58.0, bh, pause_lbl, ui.paused, ACCENT_TEAL) {
        action = UiAction::TogglePause;
    }
    cx += 63.0;

    // Velocidades 1x 2x 5x 10x
    for &spd in &[1u32, 2, 5, 10] {
        let w = if spd >= 10 { 34.0 } else { 28.0 };
        if draw_pill_button(
            cx,
            by,
            w,
            bh,
            &format!("{}x", spd),
            ui.speed_mult == spd,
            ACCENT_TEAL,
        ) {
            action = UiAction::SetSpeed(spd);
        }
        cx += w + 4.0;
    }

    // Separador vertical
    cx += 3.0;
    draw_line(cx, bar_y + 7.0, cx, bar_y + bar_h - 7.0, 1.0, BORDER_SUBTLE);
    cx += 8.0;

    // Estação + Tempo + Geração
    let stats = world.current_stats();
    let total_pop = stats.foragers + stats.titans + stats.swarmers + stats.scavengers + stats.predators;
    let status_txt = format!(
        "{} {:.0}s  |  {} seres  |  G{}",
        world.season_name(),
        world.sim_time,
        total_pop,
        world.max_generation_ever
    );
    draw_text(&status_txt, cx, bar_y + 21.0, 13.5, TEXT_PRIMARY);

    // Botões rápidos à direita da barra: Alfa, 1:1, HUD
    let mut rx = bar_x + bar_w - 6.0;
    let hud_lbl = if ui.show_hud { "HUD>" } else { "<HUD" };
    rx -= 46.0;
    if draw_pill_button(rx, by, 46.0, bh, hud_lbl, !ui.show_hud, ACCENT_TEAL) {
        action = UiAction::ToggleHud;
    }
    rx -= 48.0;
    if draw_pill_button(rx, by, 44.0, bh, "1:1", (ui.cam_zoom - 1.0).abs() > 0.05, ACCENT_TEAL) {
        action = UiAction::ResetCamera;
    }
    rx -= 48.0;
    if draw_pill_button(
        rx,
        by,
        44.0,
        bh,
        "Alfa",
        ui.follow_selected && ui.selected_id == world.champion_id && world.champion_id.is_some(),
        Color::new(1.0, 0.85, 0.25, 1.0),
    ) {
        action = UiAction::FocusChampion;
    }

    // 2. Banner de Evento "Modo Deus" ativo (abaixo da barra superior)
    if let Some(ev) = world.active_event {
        let col = match ev.kind {
            WorldEventKind::IceAge => Color::new(0.45, 0.84, 1.0, 1.0),
            WorldEventKind::AlgaeBloom => Color::new(0.42, 0.98, 0.55, 1.0),
            WorldEventKind::RadiationStorm => Color::new(0.92, 0.44, 1.0, 1.0),
        };
        let msg = format!("EVENTO ATIVO: {} ({:.0}s)", ev.kind.label(), ev.remaining.ceil());
        let bw = (msg.len() as f32 * 7.6 + 24.0).max(210.0);
        let bx = (view_w - bw) * 0.5;
        let ey = bar_y + bar_h + 8.0;
        draw_rectangle(bx, ey, bw, 24.0, BG_GLASS);
        draw_rectangle_lines(bx, ey, bw, 24.0, 1.3, col);
        draw_text(&msg, bx + 12.0, ey + 16.5, 13.5, col);
    }

    // 3. Dock Inferior Flutuante de Pincéis (Clique Direito)
    let dock_h = 34.0;
    let dock_w = 340.0_f32.min(view_w - 24.0);
    let dock_x = (view_w - dock_w) * 0.5;
    let dock_y = sh - dock_h - 10.0;

    draw_rectangle(dock_x, dock_y, dock_w, dock_h, BG_GLASS);
    draw_rectangle_lines(dock_x, dock_y, dock_w, dock_h, 1.0, BORDER_SUBTLE);

    let brushes = [
        BrushMode::Food,
        BrushMode::Obstacle,
        BrushMode::Predator,
        BrushMode::Toxin,
    ];
    let pad = 6.0;
    let gap = 5.0;
    let bw = (dock_w - pad * 2.0 - gap * 3.0) / 4.0;
    for (i, &b) in brushes.iter().enumerate() {
        let bx = dock_x + pad + i as f32 * (bw + gap);
        if draw_pill_button(bx, dock_y + 5.0, bw, 24.0, b.label(), ui.brush == b, b.accent()) {
            action = UiAction::SetBrush(b);
        }
    }

    // Dica sutil no canto inferior esquerdo
    let hint = format!(
        "Zoom {:.1}x | Dir.: {} [B] | Scroll: Zoom | WASD: Cam",
        ui.cam_zoom,
        ui.brush.label()
    );
    draw_text(&hint, 12.0, sh - 16.0, 12.5, Color::new(0.65, 0.72, 0.82, 0.75));

    action
}

/// Desenha o painel lateral direito moderno com abas, cards e inspetor visual.
pub fn draw_side_panel(world: &World, ui: &UiState) -> UiAction {
    let sw = screen_width();
    let sh = screen_height();
    let px = sw - PANEL_WIDTH;

    draw_rectangle(px, 0.0, PANEL_WIDTH, sh, BG_PANEL);
    draw_line(px, 0.0, px, sh, 1.5, BORDER_SUBTLE);

    let pad = 14.0;
    let x = px + pad;
    let w = PANEL_WIDTH - pad * 2.0;
    let mut y = 24.0;
    let mut action = UiAction::None;

    // Cabeçalho do Painel
    draw_text("VIDA ARTIFICIAL", x, y, 20.0, ACCENT_TEAL);
    let fps_txt = format!("{} FPS", get_fps());
    draw_text(
        &fps_txt,
        x + w - (fps_txt.len() as f32 * 6.8),
        y - 1.0,
        13.5,
        TEXT_MUTED,
    );
    y += 14.0;

    // Barra de Abas (Resumo | Graficos | Mundo)
    let tabs = [PanelTab::Overview, PanelTab::Charts, PanelTab::WorldCtrl];
    let tab_h = 26.0;
    let tab_gap = 6.0;
    let tab_w = (w - tab_gap * 2.0) / 3.0;
    for (i, &tab) in tabs.iter().enumerate() {
        let tx = x + i as f32 * (tab_w + tab_gap);
        if draw_tab_button(tx, y, tab_w, tab_h, tab.label(), ui.active_tab == tab) {
            action = UiAction::SetTab(tab);
        }
    }
    y += tab_h + 12.0;

    // Área reservada no rodapé se houver criatura selecionada (Inspetor Visual)
    let selected_creature = ui.selected_id.and_then(|id| world.get_creature(id));
    let inspector_h = if selected_creature.is_some() { 196.0 } else { 0.0 };
    let content_bottom = sh - pad - inspector_h - if inspector_h > 0.0 { 10.0 } else { 0.0 };

    // Conteúdo da aba ativa
    match ui.active_tab {
        PanelTab::Overview => {
            draw_overview_tab(x, y, w, content_bottom, world);
        }
        PanelTab::Charts => {
            draw_charts_tab(x, y, w, content_bottom, world);
        }
        PanelTab::WorldCtrl => {
            let sub = draw_world_tab(x, y, w, world, ui);
            if sub != UiAction::None {
                action = sub;
            }
        }
    }

    // Inspetor Visual da Criatura Selecionada (fixo no rodapé do painel)
    if let Some(c) = selected_creature {
        let iy = sh - pad - inspector_h;
        let insp_action = draw_creature_inspector(
            x,
            iy,
            w,
            inspector_h,
            c,
            world.champion_id == Some(c.id),
            ui.follow_selected,
        );
        if insp_action != UiAction::None {
            action = insp_action;
        }
    }

    action
}

fn draw_overview_tab(x: f32, mut y: f32, w: f32, bottom_y: f32, world: &World) {
    let stats = world.current_stats();
    let total = (stats.foragers
        + stats.titans
        + stats.swarmers
        + stats.scavengers
        + stats.predators)
        .max(1);

    // Card 1: Distribuição das 5 Espécies com barras proporcionais
    let sp_card_h = 148.0;
    draw_card(x, y, w, sp_card_h, "POPULACAO POR ESPECIE");
    let rows = [
        (Species::Forager, stats.foragers),
        (Species::Titan, stats.titans),
        (Species::Swarmer, stats.swarmers),
        (Species::Scavenger, stats.scavengers),
        (Species::Predator, stats.predators),
    ];
    let mut ry = y + 32.0;
    for (sp, count) in rows {
        let pct = count as f32 / total as f32;
        let col = sp.ui_color();
        draw_circle(x + 14.0, ry - 3.5, 4.0, col);
        draw_text(sp.label(), x + 24.0, ry, 13.0, TEXT_PRIMARY);

        // Barra horizontal proporcional
        let bar_x = x + 108.0;
        let bar_w = w - 166.0;
        draw_rectangle(bar_x, ry - 9.0, bar_w, 9.0, Color::new(0.05, 0.06, 0.09, 1.0));
        draw_rectangle(bar_x, ry - 9.0, bar_w * pct, 9.0, col);

        let num_txt = format!("{:>3}", count);
        draw_text(&num_txt, x + w - 48.0, ry, 13.0, col);
        ry += 22.0;
    }
    y += sp_card_h + 10.0;

    // Card 2: Evolução Média (com barras normalizadas + delta desde G1)
    let evo_card_h = 136.0;
    draw_card(x, y, w, evo_card_h, "EVOLUCAO GENETICA");
    let mut ey = y + 32.0;

    let d_spd = stats.avg_speed - world.initial_avg_speed;
    let d_vis = stats.avg_vision - world.initial_avg_vision;
    let d_sz = stats.avg_size - world.initial_avg_size;

    draw_metric_bar(
        x + 10.0,
        ey,
        w - 20.0,
        "Velocidade",
        &format!("{:.0} ({:+.0})", stats.avg_speed, d_spd),
        ((stats.avg_speed - MIN_SPEED) / (MAX_SPEED - MIN_SPEED)).clamp(0.0, 1.0),
        Color::new(1.0, 0.68, 0.30, 1.0),
    );
    ey += 26.0;

    draw_metric_bar(
        x + 10.0,
        ey,
        w - 20.0,
        "Visao",
        &format!("{:.0} ({:+.0})", stats.avg_vision, d_vis),
        ((stats.avg_vision - MIN_VISION) / (MAX_VISION - MIN_VISION)).clamp(0.0, 1.0),
        Color::new(0.45, 0.78, 1.0, 1.0),
    );
    ey += 26.0;

    draw_metric_bar(
        x + 10.0,
        ey,
        w - 20.0,
        "Tamanho",
        &format!("{:.1} ({:+.1})", stats.avg_size, d_sz),
        ((stats.avg_size - MIN_SIZE) / (MAX_SIZE - MIN_SIZE)).clamp(0.0, 1.0),
        Color::new(0.80, 0.55, 1.0, 1.0),
    );
    ey += 26.0;

    // Linha de resumo rápido (Nv. evo + Canibais->Pred)
    draw_kv(
        x + 10.0,
        ey + 4.0,
        "Nv. evo:",
        &format!("{:.1} (max {})", stats.avg_evo_level, world.max_evo_level_ever),
        Color::new(0.75, 0.96, 0.55, 1.0),
    );
    draw_kv(
        x + w * 0.54,
        ey + 4.0,
        "Canib->P:",
        &format!("{}", world.cannibal_conversions),
        Color::new(1.0, 0.55, 0.25, 1.0),
    );
    y += evo_card_h + 10.0;

    // Card 3: Mini-gráfico de tendências (ocupa o espaço restante até o inspetor!)
    let avail_h = (bottom_y - y).max(0.0);
    if avail_h >= 88.0 {
        let chart_h = avail_h.min(165.0);
        draw_population_chart(x, y, w, chart_h, &world.history);
    }
}

fn draw_charts_tab(x: f32, mut y: f32, w: f32, bottom_y: f32, world: &World) {
    let avail = (bottom_y - y).max(200.0);
    let stats_h = 84.0;
    let chart_h = ((avail - stats_h - 20.0) * 0.5).clamp(90.0, 185.0);

    draw_population_chart(x, y, w, chart_h, &world.history);
    y += chart_h + 10.0;

    draw_genes_chart(x, y, w, chart_h, &world.history);
    y += chart_h + 10.0;

    let stats = world.current_stats();
    draw_card(x, y, w, stats_h, "HISTORICO GLOBAL");
    let col2 = x + w * 0.52;
    draw_kv(
        x + 10.0,
        y + 34.0,
        "Nascimentos:",
        &format!("{}", world.total_births),
        ACCENT_TEAL,
    );
    draw_kv(
        col2,
        y + 34.0,
        "Mortes:",
        &format!("{}", world.total_deaths),
        Color::new(0.95, 0.45, 0.50, 1.0),
    );
    draw_kv(
        x + 10.0,
        y + 54.0,
        "Canib->Pred:",
        &format!("{}", world.cannibal_conversions),
        Color::new(1.0, 0.58, 0.22, 1.0),
    );
    draw_kv(
        col2,
        y + 54.0,
        "Comida:",
        &format!("{}", stats.food_count),
        Color::new(0.65, 0.96, 0.45, 1.0),
    );
    draw_kv(
        x + 10.0,
        y + 72.0,
        "Geracao Max:",
        &format!("G{}", world.max_generation_ever),
        YELLOW,
    );
    draw_kv(
        col2,
        y + 72.0,
        "Nivel Max:",
        &format!("Nv.{}", world.max_evo_level_ever),
        Color::new(0.75, 0.96, 0.55, 1.0),
    );
}

fn draw_world_tab(x: f32, mut y: f32, w: f32, world: &World, ui: &UiState) -> UiAction {
    let mut action = UiAction::None;

    // Card 1: Ambiente & Regras
    let env_h = 132.0;
    draw_card(x, y, w, env_h, "AMBIENTE & REGRAS");

    // Controle de taxa de comida com barra visual
    let fy = y + 30.0;
    draw_text(
        &format!("Taxa de Comida: {:.0}/s", world.config.food_spawn_rate),
        x + 10.0,
        fy + 2.0,
        13.0,
        TEXT_PRIMARY,
    );
    if draw_pill_button(x + w - 98.0, fy - 11.0, 88.0, 22.0, "+25 Comida", false, Color::new(0.55, 0.96, 0.45, 1.0)) {
        action = UiAction::SpawnFoodBurst;
    }

    let slider_y = fy + 18.0;
    if draw_pill_button(x + 10.0, slider_y, 30.0, 22.0, "-", false, ACCENT_TEAL) {
        action = UiAction::ChangeFoodRate(-2);
    }
    let bar_x = x + 46.0;
    let bar_w = w - 92.0;
    let food_t = ((world.config.food_spawn_rate - 2.0) / 58.0).clamp(0.0, 1.0);
    draw_rectangle(bar_x, slider_y + 6.0, bar_w, 10.0, Color::new(0.05, 0.06, 0.09, 1.0));
    draw_rectangle(bar_x, slider_y + 6.0, bar_w * food_t, 10.0, Color::new(0.52, 0.92, 0.45, 1.0));
    if draw_pill_button(x + w - 40.0, slider_y, 30.0, 22.0, "+", false, ACCENT_TEAL) {
        action = UiAction::ChangeFoodRate(2);
    }

    // Toggles Visão & Predação
    let ty = slider_y + 32.0;
    let half_w = (w - 28.0) * 0.5;
    if draw_pill_button(
        x + 10.0,
        ty,
        half_w,
        26.0,
        if ui.show_vision { "Visao [V]: ON" } else { "Visao [V]: OFF" },
        ui.show_vision,
        Color::new(0.45, 0.78, 1.0, 1.0),
    ) {
        action = UiAction::ToggleVision;
    }
    if draw_pill_button(
        x + 18.0 + half_w,
        ty,
        half_w,
        26.0,
        if world.config.allow_predators { "Predacao [P]: ON" } else { "Predacao [P]: OFF" },
        world.config.allow_predators,
        Species::Predator.ui_color(),
    ) {
        action = UiAction::TogglePredators;
    }
    y += env_h + 10.0;

    // Card 2: Eventos "Modo Deus"
    let ev_h = 136.0;
    draw_card(x, y, w, ev_h, "EVENTOS MODO DEUS (18s)");
    let active_ev = world.active_event.map(|e| e.kind);
    let mut ey = y + 28.0;
    if draw_event_button(
        x + 10.0,
        ey,
        w - 20.0,
        28.0,
        "Era Glacial",
        "Menos comida + frio global",
        active_ev == Some(WorldEventKind::IceAge),
        Color::new(0.45, 0.84, 1.0, 1.0),
    ) {
        action = UiAction::TriggerEvent(WorldEventKind::IceAge);
    }
    ey += 34.0;
    if draw_event_button(
        x + 10.0,
        ey,
        w - 20.0,
        28.0,
        "Explosao de Plancton",
        "Abundancia 3x de nutrientes",
        active_ev == Some(WorldEventKind::AlgaeBloom),
        Color::new(0.42, 0.98, 0.55, 1.0),
    ) {
        action = UiAction::TriggerEvent(WorldEventKind::AlgaeBloom);
    }
    ey += 34.0;
    if draw_event_button(
        x + 10.0,
        ey,
        w - 20.0,
        28.0,
        "Tempestade Radioativa",
        "Mutacao extrema 3x em todo mapa",
        active_ev == Some(WorldEventKind::RadiationStorm),
        Color::new(0.92, 0.44, 1.0, 1.0),
    ) {
        action = UiAction::TriggerEvent(WorldEventKind::RadiationStorm);
    }
    y += ev_h + 10.0;

    // Card 3: Semear & Reiniciar
    let pop_h = 74.0;
    draw_card(x, y, w, pop_h, "INTERVENCAO POPULACIONAL");
    let third = (w - 32.0) / 3.0;
    let py = y + 32.0;
    if draw_pill_button(x + 10.0, py, third, 28.0, "+10 Seres", false, ACCENT_TEAL) {
        action = UiAction::SeedCreatures;
    }
    if draw_pill_button(
        x + 16.0 + third,
        py,
        third,
        28.0,
        "+3 Pred",
        false,
        Species::Predator.ui_color(),
    ) {
        action = UiAction::SpawnPredators;
    }
    if draw_pill_button(
        x + 22.0 + third * 2.0,
        py,
        third,
        28.0,
        "Reset [R]",
        false,
        Color::new(0.95, 0.40, 0.40, 1.0),
    ) {
        action = UiAction::ResetWorld;
    }

    action
}

fn draw_creature_inspector(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    c: &Creature,
    is_champion: bool,
    following: bool,
) -> UiAction {
    let mut action = UiAction::None;
    let sp_col = c.genome.species.ui_color();

    draw_rectangle(x, y, w, h, BG_CARD);
    draw_rectangle_lines(x, y, w, h, 1.4, sp_col);

    // Barra superior colorida do card
    draw_rectangle(x, y, w, 26.0, Color::new(sp_col.r * 0.22, sp_col.g * 0.22, sp_col.b * 0.22, 0.95));
    draw_text(
        &format!("#{} {}  Nv.{}", c.id, c.genome.species.label(), c.evolution_level),
        x + 10.0,
        y + 17.5,
        14.0,
        TEXT_PRIMARY,
    );

    if draw_pill_button(x + w - 26.0, y + 3.0, 22.0, 20.0, "X", false, Color::new(0.9, 0.4, 0.4, 1.0)) {
        action = UiAction::ClearSelection;
    }
    if draw_pill_button(
        x + w - 98.0,
        y + 3.0,
        68.0,
        20.0,
        if following { "Seguindo" } else { "Seguir[F]" },
        following,
        ACCENT_TEAL,
    ) {
        action = UiAction::ToggleFollow;
    }

    let mut cy = y + 42.0;
    if c.turned_predator {
        draw_text("EX-CANIBAL -> VIROU PREDADOR", x + 10.0, cy, 12.0, Color::new(1.0, 0.58, 0.22, 1.0));
        cy += 15.0;
    } else if is_champion {
        draw_text("CAMPEAO ALFA DO ECOSSISTEMA", x + 10.0, cy, 12.0, Color::new(1.0, 0.86, 0.25, 1.0));
        cy += 15.0;
    }

    let col2 = x + w * 0.52;
    draw_kv(x + 10.0, cy, "Estado:", c.state.label(), TEXT_PRIMARY);
    draw_kv(col2, cy, "Fam/Ger:", &format!("#{} G{}", c.lineage_id, c.generation), YELLOW);
    cy += 16.0;

    draw_kv(
        x + 10.0,
        cy,
        "Idade:",
        &format!("{:.0}/{:.0}s", c.age, c.max_age),
        TEXT_MUTED,
    );
    draw_kv(
        col2,
        cy,
        "Com/Abat/Fil:",
        &format!("{}/{}/{}", c.food_eaten, c.kills, c.offspring),
        TEXT_MUTED,
    );
    cy += 18.0;

    // Barras visuais de Energia + 3 Genes principais
    draw_metric_bar(
        x + 10.0,
        cy,
        w - 20.0,
        "Energia",
        &format!("{:.0}/{:.0}", c.energy, c.genome.max_energy()),
        c.energy_ratio(),
        Color::new(0.35, 0.94, 0.58, 1.0),
    );
    cy += 24.0;

    draw_metric_bar(
        x + 10.0,
        cy,
        w - 20.0,
        "Velocidade",
        &format!("{:.0}", c.genome.speed),
        ((c.genome.speed - MIN_SPEED) / (MAX_SPEED - MIN_SPEED)).clamp(0.0, 1.0),
        Color::new(1.0, 0.68, 0.30, 1.0),
    );
    cy += 24.0;

    draw_metric_bar(
        x + 10.0,
        cy,
        w - 20.0,
        "Visao",
        &format!("{:.0}", c.genome.vision_radius),
        ((c.genome.vision_radius - MIN_VISION) / (MAX_VISION - MIN_VISION)).clamp(0.0, 1.0),
        Color::new(0.45, 0.78, 1.0, 1.0),
    );
    cy += 24.0;

    draw_metric_bar(
        x + 10.0,
        cy,
        w - 20.0,
        "Tamanho",
        &format!("{:.1} ({:.0}% carne)", c.genome.size, c.genome.diet * 100.0),
        ((c.genome.size - MIN_SIZE) / (MAX_SIZE - MIN_SIZE)).clamp(0.0, 1.0),
        Color::new(0.80, 0.55, 1.0, 1.0),
    );

    action
}

fn draw_population_chart(x: f32, y: f32, w: f32, h: f32, history: &VecDeque<StatsSample>) {
    draw_rectangle(x, y, w, h, BG_CARD);
    draw_rectangle_lines(x, y, w, h, 1.0, BORDER_SUBTLE);

    draw_text("ESPECIES", x + 10.0, y + 16.0, 12.0, TEXT_MUTED);
    draw_text("Forr", x + 82.0, y + 16.0, 12.0, Species::Forager.ui_color());
    draw_text("Tita", x + 118.0, y + 16.0, 12.0, Species::Titan.ui_color());
    draw_text("Enx", x + 152.0, y + 16.0, 12.0, Species::Swarmer.ui_color());
    draw_text("Necr", x + 184.0, y + 16.0, 12.0, Species::Scavenger.ui_color());
    draw_text("Pred", x + 222.0, y + 16.0, 12.0, Species::Predator.ui_color());

    if history.len() < 2 {
        return;
    }

    let plot_x = x + 8.0;
    let plot_y = y + 24.0;
    let plot_w = w - 16.0;
    let plot_h = h - 32.0;

    draw_rectangle(plot_x, plot_y, plot_w, plot_h, Color::new(0.045, 0.056, 0.082, 1.0));
    for i in 1..=2 {
        let gy = plot_y + plot_h * (i as f32 / 3.0);
        draw_line(plot_x, gy, plot_x + plot_w, gy, 1.0, Color::new(0.14, 0.18, 0.24, 0.7));
    }

    let max_val = history
        .iter()
        .map(|s| {
            s.foragers
                .max(s.titans)
                .max(s.swarmers)
                .max(s.scavengers)
                .max(s.predators)
        })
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
        seg(a.scavengers, b.scavengers, Species::Scavenger.ui_color());
        seg(a.predators, b.predators, Species::Predator.ui_color());
    }

    draw_text(
        &format!("{:.0}", max_val),
        plot_x + plot_w - 26.0,
        plot_y + 12.0,
        11.0,
        TEXT_MUTED,
    );
}

fn draw_genes_chart(x: f32, y: f32, w: f32, h: f32, history: &VecDeque<StatsSample>) {
    draw_rectangle(x, y, w, h, BG_CARD);
    draw_rectangle_lines(x, y, w, h, 1.0, BORDER_SUBTLE);

    draw_text("GENES (MED)", x + 10.0, y + 16.0, 12.0, TEXT_MUTED);
    draw_text("Vel", x + 108.0, y + 16.0, 12.0, Color::new(1.0, 0.68, 0.30, 1.0));
    draw_text("Visao", x + 144.0, y + 16.0, 12.0, Color::new(0.45, 0.78, 1.0, 1.0));
    draw_text("Tam", x + 194.0, y + 16.0, 12.0, Color::new(0.80, 0.55, 1.0, 1.0));

    if history.len() < 2 {
        return;
    }

    let plot_x = x + 8.0;
    let plot_y = y + 24.0;
    let plot_w = w - 16.0;
    let plot_h = h - 32.0;

    draw_rectangle(plot_x, plot_y, plot_w, plot_h, Color::new(0.045, 0.056, 0.082, 1.0));
    for i in 1..=2 {
        let gy = plot_y + plot_h * (i as f32 / 3.0);
        draw_line(plot_x, gy, plot_x + plot_w, gy, 1.0, Color::new(0.14, 0.18, 0.24, 0.7));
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
        draw_line(x1, yv1, x2, yv2, 1.8, Color::new(0.45, 0.78, 1.0, 1.0));

        let yz1 = plot_y + plot_h - norm(a.avg_size, MIN_SIZE, MAX_SIZE) * plot_h;
        let yz2 = plot_y + plot_h - norm(b.avg_size, MIN_SIZE, MAX_SIZE) * plot_h;
        draw_line(x1, yz1, x2, yz2, 1.8, Color::new(0.80, 0.55, 1.0, 1.0));
    }
}

// ============================================================================
// Componentes de UI reutilizáveis (Cards, Barras, Botões, Abas)
// ============================================================================

fn draw_card(x: f32, y: f32, w: f32, h: f32, title: &str) {
    draw_rectangle(x, y, w, h, BG_CARD);
    draw_rectangle_lines(x, y, w, h, 1.0, BORDER_SUBTLE);
    draw_text(title, x + 10.0, y + 16.0, 11.5, TEXT_MUTED);
    draw_line(x + 10.0, y + 21.0, x + w - 10.0, y + 21.0, 1.0, Color::new(0.15, 0.19, 0.27, 0.9));
}

fn draw_metric_bar(x: f32, y: f32, w: f32, label: &str, value_txt: &str, ratio: f32, color: Color) {
    draw_text(label, x, y, 12.5, TEXT_MUTED);
    let val_w = value_txt.len() as f32 * 6.3;
    draw_text(value_txt, x + w - val_w, y, 12.5, color);

    let bar_y = y + 4.0;
    draw_rectangle(x, bar_y, w, 6.0, Color::new(0.05, 0.06, 0.09, 1.0));
    draw_rectangle(x, bar_y, w * ratio.clamp(0.0, 1.0), 6.0, color);
}

fn draw_kv(x: f32, y: f32, key: &str, val: &str, val_color: Color) {
    draw_text(key, x, y, 12.5, TEXT_MUTED);
    let offset = key.len() as f32 * 6.1 + 4.0;
    draw_text(val, x + offset, y, 12.5, val_color);
}

fn draw_tab_button(x: f32, y: f32, w: f32, h: f32, label: &str, active: bool) -> bool {
    let (mx, my) = mouse_position();
    let hovered = mx >= x && mx <= x + w && my >= y && my <= y + h;

    let bg = if active {
        Color::new(0.13, 0.22, 0.28, 1.0)
    } else if hovered {
        Color::new(0.12, 0.15, 0.21, 1.0)
    } else {
        Color::new(0.08, 0.10, 0.14, 1.0)
    };
    draw_rectangle(x, y, w, h, bg);
    draw_rectangle_lines(
        x,
        y,
        w,
        h,
        1.0,
        if active { ACCENT_TEAL } else { BORDER_SUBTLE },
    );
    if active {
        draw_rectangle(x + 1.0, y + h - 2.5, w - 2.0, 2.5, ACCENT_TEAL);
    }

    let approx_w = label.len() as f32 * 6.5;
    let tx = x + ((w - approx_w) * 0.5).max(4.0);
    draw_text(
        label,
        tx,
        y + h * 0.5 + 4.5,
        13.5,
        if active { TEXT_PRIMARY } else { TEXT_MUTED },
    );

    hovered && is_mouse_button_pressed(MouseButton::Left)
}

fn draw_pill_button(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    active: bool,
    accent: Color,
) -> bool {
    let (mx, my) = mouse_position();
    let hovered = mx >= x && mx <= x + w && my >= y && my <= y + h;

    let bg = if active {
        Color::new(accent.r * 0.28, accent.g * 0.28, accent.b * 0.28, 0.96)
    } else if hovered {
        Color::new(0.17, 0.21, 0.29, 0.96)
    } else {
        Color::new(0.11, 0.14, 0.20, 0.92)
    };
    let border = if active {
        accent
    } else if hovered {
        Color::new(0.32, 0.38, 0.50, 1.0)
    } else {
        BORDER_SUBTLE
    };

    draw_rectangle(x, y, w, h, bg);
    draw_rectangle_lines(x, y, w, h, 1.0, border);

    let approx_w = label.len() as f32 * 6.2;
    let tx = x + ((w - approx_w) * 0.5).max(3.0);
    let ty = y + h * 0.5 + 4.2;
    draw_text(
        label,
        tx,
        ty,
        13.0,
        if active { TEXT_PRIMARY } else { Color::new(0.84, 0.88, 0.94, 1.0) },
    );

    hovered && is_mouse_button_pressed(MouseButton::Left)
}

fn draw_event_button(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title: &str,
    subtitle: &str,
    active: bool,
    accent: Color,
) -> bool {
    let (mx, my) = mouse_position();
    let hovered = mx >= x && mx <= x + w && my >= y && my <= y + h;

    let bg = if active {
        Color::new(accent.r * 0.24, accent.g * 0.24, accent.b * 0.24, 1.0)
    } else if hovered {
        Color::new(0.15, 0.19, 0.26, 1.0)
    } else {
        Color::new(0.08, 0.10, 0.14, 1.0)
    };
    draw_rectangle(x, y, w, h, bg);
    draw_rectangle(x, y, 3.5, h, accent);
    draw_rectangle_lines(x, y, w, h, 1.0, if active { accent } else { BORDER_SUBTLE });

    draw_text(title, x + 10.0, y + 13.0, 13.0, if active { accent } else { TEXT_PRIMARY });
    draw_text(subtitle, x + 10.0, y + 24.5, 11.0, TEXT_MUTED);

    hovered && is_mouse_button_pressed(MouseButton::Left)
}
