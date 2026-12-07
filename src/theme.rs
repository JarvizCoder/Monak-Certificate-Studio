//! Centralized visual design system and reusable studio UI helpers for Monak.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Response, RichText, Sense,
    Stroke, StrokeKind, Ui, Vec2, epaint::PathShape,
};

pub struct MonakTheme;

impl MonakTheme {
    // Dark studio chrome palette
    pub const BG_WINDOW_BAR: Color32 = Color32::from_rgb(20, 20, 22);
    pub const BG_TOP_BAR: Color32 = Color32::from_rgb(27, 27, 30);
    pub const BG_PANEL: Color32 = Color32::from_rgb(31, 31, 35);
    pub const BG_PANEL_DARK: Color32 = Color32::from_rgb(25, 25, 28);
    pub const BG_CONTROL: Color32 = Color32::from_rgb(41, 41, 46);
    pub const BG_CONTROL_HOVER: Color32 = Color32::from_rgb(52, 52, 58);
    pub const BG_CANVAS_VOID: Color32 = Color32::from_rgb(17, 17, 19);
    pub const BG_RULER: Color32 = Color32::from_rgb(24, 24, 27);

    pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(46, 46, 52);
    pub const BORDER_CONTROL: Color32 = Color32::from_rgb(58, 58, 66);

    pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(235, 235, 240);
    pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(162, 162, 172);
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(112, 112, 122);

    pub const ACCENT_GOLD: Color32 = Color32::from_rgb(198, 162, 92);
    pub const ACCENT_GOLD_DARK: Color32 = Color32::from_rgb(156, 122, 62);
    pub const ACCENT_GOLD_BG: Color32 = Color32::from_rgb(46, 39, 26);
    pub const ACCENT_BLUE_ACTIVE: Color32 = Color32::from_rgb(44, 72, 112);
    pub const ACCENT_BLUE_BORDER: Color32 = Color32::from_rgb(86, 138, 210);
    pub const UNSAVED_AMBER: Color32 = Color32::from_rgb(225, 175, 75);

    pub const SUCCESS: Color32 = Color32::from_rgb(74, 222, 128);
    pub const DANGER: Color32 = Color32::from_rgb(239, 83, 80);

    /// Apply Monak's dark studio theme to the egui context once at startup.
    pub fn apply(ctx: &egui::Context) {
        ctx.set_theme(egui::Theme::Dark);
        let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();

        style.spacing.item_spacing = Vec2::new(6.0, 5.0);
        style.spacing.button_padding = Vec2::new(8.0, 4.0);
        style.spacing.window_margin = Margin::same(14);
        style.spacing.indent = 12.0;
        style.spacing.interact_size = Vec2::new(32.0, 24.0);

        let mut visuals = egui::Visuals::dark();
        visuals.dark_mode = true;
        visuals.panel_fill = Self::BG_PANEL;
        visuals.window_fill = Self::BG_PANEL;
        visuals.extreme_bg_color = Self::BG_CANVAS_VOID;
        visuals.faint_bg_color = Self::BG_CONTROL;
        visuals.code_bg_color = Self::BG_CONTROL;

        visuals.window_corner_radius = CornerRadius::same(6);
        visuals.menu_corner_radius = CornerRadius::same(4);
        visuals.window_stroke = Stroke::new(1.0, Self::BORDER_CONTROL);

        visuals.selection.bg_fill = Self::ACCENT_BLUE_ACTIVE;
        visuals.selection.stroke = Stroke::new(1.0, Self::ACCENT_BLUE_BORDER);

        visuals.widgets.noninteractive.bg_fill = Self::BG_CONTROL;
        visuals.widgets.noninteractive.weak_bg_fill = Self::BG_CONTROL;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Self::BORDER_SUBTLE);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, Self::TEXT_PRIMARY);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(4);

        visuals.widgets.inactive.bg_fill = Self::BG_CONTROL;
        visuals.widgets.inactive.weak_bg_fill = Self::BG_CONTROL;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, Self::BORDER_CONTROL);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, Self::TEXT_PRIMARY);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(4);

        visuals.widgets.hovered.bg_fill = Self::BG_CONTROL_HOVER;
        visuals.widgets.hovered.weak_bg_fill = Self::BG_CONTROL_HOVER;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, Self::ACCENT_GOLD);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(4);

        visuals.widgets.active.bg_fill = Self::BG_CONTROL_HOVER;
        visuals.widgets.active.weak_bg_fill = Self::BG_CONTROL_HOVER;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, Self::ACCENT_GOLD);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
        visuals.widgets.active.corner_radius = CornerRadius::same(4);

        style.visuals = visuals;
        ctx.set_style_of(egui::Theme::Dark, style);
    }

    pub fn gold_export_button(ui: &mut Ui, label: &str) -> Response {
        let btn = egui::Button::new(
            RichText::new(label)
                .size(12.5)
                .strong()
                .color(Self::ACCENT_GOLD),
        )
        .fill(Self::ACCENT_GOLD_BG)
        .stroke(Stroke::new(1.0, Self::ACCENT_GOLD))
        .corner_radius(CornerRadius::same(5))
        .min_size(Vec2::new(94.0, 26.0));
        ui.add(btn)
    }

    pub fn primary_button(ui: &mut Ui, label: &str) -> Response {
        let btn = egui::Button::new(RichText::new(label).strong().color(Color32::WHITE))
            .fill(Self::ACCENT_BLUE_ACTIVE)
            .stroke(Stroke::new(1.0, Self::ACCENT_BLUE_BORDER))
            .corner_radius(CornerRadius::same(4));
        ui.add(btn)
    }

    pub fn danger_button(ui: &mut Ui, label: &str) -> Response {
        let btn = egui::Button::new(RichText::new(label).color(Self::DANGER))
            .fill(Self::BG_CONTROL)
            .stroke(Stroke::new(1.0, Self::BORDER_CONTROL))
            .corner_radius(CornerRadius::same(4));
        ui.add(btn)
    }

    pub fn section_heading(ui: &mut Ui, title: &str) {
        ui.label(
            RichText::new(title)
                .size(12.5)
                .strong()
                .color(Self::TEXT_PRIMARY),
        );
    }

    pub fn muted_label(ui: &mut Ui, text: &str) {
        ui.label(RichText::new(text).size(11.5).color(Self::TEXT_MUTED));
    }
}

/// Draw the geometric faceted "M" Monak emblem.
pub fn draw_monak_m_logo(painter: &egui::Painter, rect: Rect, light: Color32, dark: Color32) {
    let w = rect.width();
    let h = rect.height();
    let pt = |nx: f32, ny: f32| Pos2::new(rect.min.x + nx * w, rect.min.y + ny * h);

    painter.add(PathShape::convex_polygon(
        vec![pt(0.08, 0.12), pt(0.26, 0.28), pt(0.26, 0.90), pt(0.08, 0.76)],
        dark,
        Stroke::NONE,
    ));
    painter.add(PathShape::convex_polygon(
        vec![pt(0.08, 0.12), pt(0.50, 0.48), pt(0.50, 0.72), pt(0.08, 0.36)],
        light,
        Stroke::NONE,
    ));
    painter.add(PathShape::convex_polygon(
        vec![pt(0.92, 0.12), pt(0.50, 0.48), pt(0.50, 0.72), pt(0.92, 0.36)],
        dark,
        Stroke::NONE,
    ));
    painter.add(PathShape::convex_polygon(
        vec![pt(0.92, 0.12), pt(0.74, 0.28), pt(0.74, 0.90), pt(0.92, 0.76)],
        light,
        Stroke::NONE,
    ));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptionIcon {
    Minimize,
    Maximize,
    Restore,
    Close,
}

/// Crisp Windows-style vector window caption button (42×34 px hit area, 1px vector strokes).
pub fn window_caption_btn(ui: &mut Ui, icon: CaptionIcon) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(42.0, 34.0), Sense::click());
    if resp.hovered() {
        let bg = if icon == CaptionIcon::Close {
            Color32::from_rgb(196, 43, 28)
        } else {
            MonakTheme::BG_CONTROL_HOVER
        };
        ui.painter().rect_filled(rect, CornerRadius::ZERO, bg);
    }

    let color = if resp.hovered() {
        Color32::WHITE
    } else {
        MonakTheme::TEXT_SECONDARY
    };
    let stroke = Stroke::new(1.1, color);
    let c = rect.center();

    match icon {
        CaptionIcon::Minimize => {
            ui.painter().line_segment(
                [Pos2::new(c.x - 5.0, c.y), Pos2::new(c.x + 5.0, c.y)],
                stroke,
            );
        }
        CaptionIcon::Maximize => {
            let box_rect = Rect::from_center_size(c, Vec2::splat(9.5));
            ui.painter().rect_stroke(
                box_rect,
                CornerRadius::ZERO,
                stroke,
                StrokeKind::Inside,
            );
        }
        CaptionIcon::Restore => {
            // Overlapping back + front squares (Windows Restore icon)
            let back = Rect::from_min_size(Pos2::new(c.x - 2.5, c.y - 5.0), Vec2::splat(7.5));
            let front = Rect::from_min_size(Pos2::new(c.x - 5.0, c.y - 2.5), Vec2::splat(7.5));
            ui.painter().line_segment(
                [Pos2::new(back.min.x, back.min.y), Pos2::new(back.max.x, back.min.y)],
                stroke,
            );
            ui.painter().line_segment(
                [Pos2::new(back.max.x, back.min.y), Pos2::new(back.max.x, back.max.y)],
                stroke,
            );
            ui.painter().rect_stroke(
                front,
                CornerRadius::ZERO,
                stroke,
                StrokeKind::Inside,
            );
        }
        CaptionIcon::Close => {
            let r = 4.5;
            ui.painter().line_segment(
                [Pos2::new(c.x - r, c.y - r), Pos2::new(c.x + r, c.y + r)],
                stroke,
            );
            ui.painter().line_segment(
                [Pos2::new(c.x - r, c.y + r), Pos2::new(c.x + r, c.y - r)],
                stroke,
            );
        }
    }

    resp
}

pub fn action_text_btn(ui: &mut Ui, icon: &str, label: &str) -> Response {
    let text = if icon.is_empty() {
        label.to_string()
    } else {
        format!("{}  {}", icon, label)
    };
    let btn = egui::Button::new(RichText::new(text).size(12.0).color(MonakTheme::TEXT_PRIMARY))
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(4))
        .min_size(Vec2::new(0.0, 26.0));
    ui.add(btn)
}

pub fn icon_toolbar_btn(ui: &mut Ui, glyph: &str, tooltip: &str, active: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(26.0, 24.0), Sense::click());
    if active || resp.hovered() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(4),
            if active {
                MonakTheme::BG_CONTROL_HOVER
            } else {
                MonakTheme::BG_CONTROL
            },
        );
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        FontId::proportional(13.5),
        if active || resp.hovered() {
            MonakTheme::TEXT_PRIMARY
        } else {
            MonakTheme::TEXT_SECONDARY
        },
    );
    resp.on_hover_text(tooltip)
}

pub fn drawer_tab_btn(ui: &mut Ui, label: &str, active: bool, mut on_click: impl FnMut()) {
    let resp = ui.add(
        egui::Button::new(
            RichText::new(label)
                .size(12.0)
                .strong()
                .color(if active {
                    MonakTheme::TEXT_PRIMARY
                } else {
                    MonakTheme::TEXT_SECONDARY
                }),
        )
        .frame(false),
    );
    if active {
        let r = resp.rect;
        ui.painter().line_segment(
            [
                Pos2::new(r.min.x, r.max.y + 5.0),
                Pos2::new(r.max.x, r.max.y + 5.0),
            ],
            Stroke::new(2.0, MonakTheme::ACCENT_GOLD),
        );
    }
    if resp.clicked() {
        on_click();
    }
}

pub fn square_plus_button(ui: &mut Ui, size: Vec2, tooltip: &str) -> Response {
    let btn = egui::Button::new(RichText::new("+").size(16.0).color(MonakTheme::TEXT_SECONDARY))
        .fill(MonakTheme::BG_CONTROL)
        .stroke(Stroke::new(1.0, MonakTheme::BORDER_CONTROL))
        .corner_radius(CornerRadius::same(5))
        .min_size(size);
    ui.add(btn).on_hover_text(tooltip)
}

pub fn mini_step_btn(ui: &mut Ui, label: &str) -> Response {
    let btn = egui::Button::new(RichText::new(label).size(12.0).color(MonakTheme::TEXT_PRIMARY))
        .fill(MonakTheme::BG_CONTROL)
        .stroke(Stroke::new(1.0, MonakTheme::BORDER_CONTROL))
        .corner_radius(CornerRadius::same(4))
        .min_size(Vec2::new(24.0, 24.0));
    ui.add(btn)
}

pub fn vertical_divider(ui: &mut Ui, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(2.0, height), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.center().x, rect.min.y),
            Pos2::new(rect.center().x, rect.max.y),
        ],
        Stroke::new(1.0, MonakTheme::BORDER_SUBTLE),
    );
}

pub fn draw_control_box(painter: &egui::Painter, rect: Rect) {
    painter.rect(
        rect,
        CornerRadius::same(4),
        MonakTheme::BG_CONTROL,
        Stroke::new(1.0, MonakTheme::BORDER_CONTROL),
        StrokeKind::Inside,
    );
}
