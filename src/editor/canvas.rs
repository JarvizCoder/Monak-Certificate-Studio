use eframe::egui::{
    self, Color32, CursorIcon, FontFamily, FontId, Pos2, Rect, Sense, Stroke, TextureHandle,
    Ui, Vec2,
};
use uuid::Uuid;
use crate::editor::history::ProjectHistory;
use crate::editor::interactions::{CanvasTransform, InteractionMode, ResizeHandle};
use crate::model::element::TextAlignment;
use crate::model::project::CertificateProject;
use crate::theme::MonakTheme;

pub const RULER_THICKNESS: f32 = 22.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CanvasTool {
    #[default]
    Select,
    Hand,
    Zoom,
}

pub struct CanvasFrameResult {
    pub manual_view_changed: bool,
    pub project_modified: bool,
}

pub struct CertificateCanvas;

impl CertificateCanvas {
    /// Compute the drawable stage rect inside the 22px top & left rulers.
    pub fn stage_rect_for(viewport: Rect) -> Rect {
        Rect::from_min_max(
            Pos2::new(
                (viewport.min.x + RULER_THICKNESS).min(viewport.max.x),
                (viewport.min.y + RULER_THICKNESS).min(viewport.max.y),
            ),
            viewport.max,
        )
    }

    /// Render the interactive certificate canvas with millimetre rulers.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        ui: &mut Ui,
        project: &mut CertificateProject,
        bg_texture: Option<&TextureHandle>,
        transform: &mut CanvasTransform,
        selected_element_id: &mut Option<Uuid>,
        interaction_mode: &mut InteractionMode,
        history: &mut ProjectHistory,
        active_record: Option<&std::collections::HashMap<String, String>>,
        status_hover_coord_mm: &mut Option<[f32; 2]>,
        active_tool: CanvasTool,
    ) -> CanvasFrameResult {
        let (response, painter) = ui.allocate_painter(
            ui.available_size_before_wrap(),
            Sense::click_and_drag(),
        );
        let viewport = response.rect;
        let stage_rect = Self::stage_rect_for(viewport);
        let stage_painter = painter.with_clip_rect(stage_rect);
        let scale = transform.current_scale();
        let mut manual_view_changed = false;
        let mut project_modified = false;

        // --- Handle Pan & Zoom ---
        // Mouse wheel zoom
        let scroll_delta = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_delta != 0.0 && response.hovered() {
            let zoom_factor = (1.0 + scroll_delta * 0.0015).clamp(0.85, 1.15);
            transform.zoom = (transform.zoom * zoom_factor).clamp(0.05, 5.0);
            manual_view_changed = true;
        }

        // Middle mouse button, Alt+drag, or active Hand tool pan
        let is_hand_drag =
            active_tool == CanvasTool::Hand && response.dragged_by(egui::PointerButton::Primary);
        if response.dragged_by(egui::PointerButton::Middle)
            || (response.dragged_by(egui::PointerButton::Primary) && ui.input(|i| i.modifiers.alt))
            || is_hand_drag
        {
            transform.pan += response.drag_delta();
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            manual_view_changed = true;
        } else if active_tool == CanvasTool::Hand && response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }

        // Active Zoom tool click
        if active_tool == CanvasTool::Zoom && response.clicked() {
            let factor = if ui.input(|i| i.modifiers.shift) {
                0.85
            } else {
                1.18
            };
            transform.zoom = (transform.zoom * factor).clamp(0.05, 5.0);
            manual_view_changed = true;
        } else if active_tool == CanvasTool::Zoom && response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::ZoomIn);
        }

        // Background canvas fill (deep void)
        stage_painter.rect_filled(stage_rect, 0.0, MonakTheme::BG_CANVAS_VOID);

        // Calculate document page rectangle inside stage
        let doc_rect = transform.compute_doc_rect(stage_rect, project.width_mm, project.height_mm);
        let doc_origin = doc_rect.min;

        // Hover coordinate tracking
        if let Some(hover_pos) = response.hover_pos() {
            if doc_rect.contains(hover_pos) {
                let mm = transform.screen_to_doc_mm(doc_origin, hover_pos);
                *status_hover_coord_mm = Some([mm[0].max(0.0), mm[1].max(0.0)]);
            } else {
                *status_hover_coord_mm = None;
            }
        } else {
            *status_hover_coord_mm = None;
        }

        // Soft drop shadow behind certificate page
        let shadow_rect = doc_rect.translate(Vec2::new(0.0, 6.0));
        stage_painter.rect_filled(shadow_rect, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 140));

        // Draw document page background (white paper)
        stage_painter.rect_filled(doc_rect, 0.0, Color32::WHITE);
        stage_painter.rect_stroke(
            doc_rect,
            0.0,
            Stroke::new(1.0, Color32::from_rgb(75, 75, 82)),
            egui::StrokeKind::Outside,
        );

        // Render certificate background image if loaded
        if let Some(texture) = bg_texture {
            stage_painter.image(
                texture.id(),
                doc_rect,
                Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        } else if project.elements.is_empty() {
            // Subtle empty-state hint only when canvas is completely blank
            let center = doc_rect.center();
            stage_painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                "Blank Certificate\nImport a background or click '+ Add Text' to begin",
                FontId::proportional(13.5),
                Color32::from_gray(165),
            );
        }

        let mouse_pos = response.hover_pos();
        let is_primary_down = ui.input(|i| i.pointer.primary_down());
        let drag_delta = response.drag_delta();

        // 1. Process active drag / resize interaction
        if active_tool == CanvasTool::Select
            && response.dragged_by(egui::PointerButton::Primary)
            && !ui.input(|i| i.modifiers.alt)
            && scale > 0.0
        {
            match *interaction_mode {
                InteractionMode::DraggingElement(id) => {
                    if let Some(elem) = project.get_element_mut(&id) {
                        elem.pos_mm[0] += drag_delta.x / scale;
                        elem.pos_mm[1] += drag_delta.y / scale;
                        ui.ctx().set_cursor_icon(CursorIcon::Move);
                    }
                }
                InteractionMode::ResizingElement(id, handle) => {
                    if let Some(elem) = project.get_element_mut(&id) {
                        let dx = drag_delta.x / scale;
                        let dy = drag_delta.y / scale;

                        match handle {
                            ResizeHandle::Right => {
                                elem.size_mm[0] = (elem.size_mm[0] + dx).max(10.0);
                            }
                            ResizeHandle::Bottom => {
                                elem.size_mm[1] = (elem.size_mm[1] + dy).max(5.0);
                            }
                            ResizeHandle::Left => {
                                let new_w = (elem.size_mm[0] - dx).max(10.0);
                                elem.pos_mm[0] += elem.size_mm[0] - new_w;
                                elem.size_mm[0] = new_w;
                            }
                            ResizeHandle::Top => {
                                let new_h = (elem.size_mm[1] - dy).max(5.0);
                                elem.pos_mm[1] += elem.size_mm[1] - new_h;
                                elem.size_mm[1] = new_h;
                            }
                            ResizeHandle::BottomRight => {
                                elem.size_mm[0] = (elem.size_mm[0] + dx).max(10.0);
                                elem.size_mm[1] = (elem.size_mm[1] + dy).max(5.0);
                            }
                            ResizeHandle::BottomLeft => {
                                let new_w = (elem.size_mm[0] - dx).max(10.0);
                                elem.pos_mm[0] += elem.size_mm[0] - new_w;
                                elem.size_mm[0] = new_w;
                                elem.size_mm[1] = (elem.size_mm[1] + dy).max(5.0);
                            }
                            ResizeHandle::TopRight => {
                                elem.size_mm[0] = (elem.size_mm[0] + dx).max(10.0);
                                let new_h = (elem.size_mm[1] - dy).max(5.0);
                                elem.pos_mm[1] += elem.size_mm[1] - new_h;
                                elem.size_mm[1] = new_h;
                            }
                            ResizeHandle::TopLeft => {
                                let new_w = (elem.size_mm[0] - dx).max(10.0);
                                elem.pos_mm[0] += elem.size_mm[0] - new_w;
                                elem.size_mm[0] = new_w;
                                let new_h = (elem.size_mm[1] - dy).max(5.0);
                                elem.pos_mm[1] += elem.size_mm[1] - new_h;
                                elem.size_mm[1] = new_h;
                            }
                        }
                        ui.ctx().set_cursor_icon(handle.cursor_icon());
                    }
                }
                InteractionMode::None => {}
            }
        }

        // Finish drag / resize when mouse released
        if !is_primary_down && *interaction_mode != InteractionMode::None {
            *interaction_mode = InteractionMode::None;
            history.push_snapshot(project);
            project_modified = true;
        }

        // 2. Render text elements & handles
        let mut hovered_handle = None;
        let mut element_clicked = None;
        let mut hovered_element_id = None;

        for element in &project.elements {
            if !element.is_visible {
                continue;
            }

            let elem_pos = transform.doc_mm_to_screen(doc_origin, element.pos_mm);
            let elem_size = transform.doc_size_to_screen(element.size_mm);
            let elem_rect = Rect::from_min_size(elem_pos, elem_size);

            let is_selected = *selected_element_id == Some(element.id);
            let is_hovered = mouse_pos.map(|p| elem_rect.contains(p)).unwrap_or(false);

            if is_hovered {
                hovered_element_id = Some(element.id);
            }

            if response.clicked() && is_hovered {
                element_clicked = Some(element.id);
            }

            // Element boundary highlights
            if is_selected {
                stage_painter.rect_stroke(
                    elem_rect.expand(2.0),
                    2.0,
                    Stroke::new(1.5, MonakTheme::ACCENT_BLUE_BORDER),
                    egui::StrokeKind::Outside,
                );

                // Define 8 resize handles
                let handle_defs = [
                    (ResizeHandle::TopLeft, elem_rect.left_top()),
                    (ResizeHandle::Top, Pos2::new(elem_rect.center().x, elem_rect.top())),
                    (ResizeHandle::TopRight, elem_rect.right_top()),
                    (ResizeHandle::Right, Pos2::new(elem_rect.right(), elem_rect.center().y)),
                    (ResizeHandle::BottomRight, elem_rect.right_bottom()),
                    (ResizeHandle::Bottom, Pos2::new(elem_rect.center().x, elem_rect.bottom())),
                    (ResizeHandle::BottomLeft, elem_rect.left_bottom()),
                    (ResizeHandle::Left, Pos2::new(elem_rect.left(), elem_rect.center().y)),
                ];

                for (handle, pt) in &handle_defs {
                    let handle_rect = Rect::from_center_size(*pt, Vec2::splat(8.0));
                    let is_handle_hovered = mouse_pos.map(|p| handle_rect.contains(p)).unwrap_or(false);

                    if active_tool == CanvasTool::Select
                        && is_handle_hovered
                        && *interaction_mode == InteractionMode::None
                    {
                        hovered_handle = Some((element.id, *handle));
                        ui.ctx().set_cursor_icon(handle.cursor_icon());
                    }

                    // Draw handle square
                    let fill_color = if is_handle_hovered {
                        MonakTheme::ACCENT_GOLD
                    } else {
                        Color32::WHITE
                    };
                    stage_painter.rect_filled(handle_rect, 1.0, fill_color);
                    stage_painter.rect_stroke(
                        handle_rect,
                        1.0,
                        Stroke::new(1.5, MonakTheme::ACCENT_BLUE_BORDER),
                        egui::StrokeKind::Outside,
                    );
                }
            } else if is_hovered && active_tool == CanvasTool::Select {
                stage_painter.rect_stroke(
                    elem_rect,
                    1.0,
                    Stroke::new(1.0, Color32::from_rgb(100, 160, 220)),
                    egui::StrokeKind::Outside,
                );
            }

            // Text rendering with selected font family
            let text_color = Color32::from_rgba_unmultiplied(
                element.color_rgba[0],
                element.color_rgba[1],
                element.color_rgba[2],
                element.color_rgba[3],
            );

            let screen_font_size = element.font_size_pt * (scale / 2.8346);
            let font_family = if element.font_family == "Default" {
                FontFamily::Proportional
            } else {
                FontFamily::Name(element.font_family.as_str().into())
            };
            let font_id = FontId::new(screen_font_size.max(6.0), font_family);

            let text_align = match element.alignment {
                TextAlignment::Left => egui::Align2::LEFT_CENTER,
                TextAlignment::Center => egui::Align2::CENTER_CENTER,
                TextAlignment::Right => egui::Align2::RIGHT_CENTER,
            };

            let anchor = match element.alignment {
                TextAlignment::Left => Pos2::new(elem_rect.left() + 4.0, elem_rect.center().y),
                TextAlignment::Center => elem_rect.center(),
                TextAlignment::Right => Pos2::new(elem_rect.right() - 4.0, elem_rect.center().y),
            };

            let display_text = if let Some(record) = active_record {
                crate::data::field_mapping::resolve_text_for_record(
                    &element.text,
                    element.field_key.as_deref(),
                    record,
                )
            } else {
                element.text.clone()
            };

            stage_painter.text(anchor, text_align, &display_text, font_id, text_color);
        }

        // 3. Initiate drag / resize on mouse press
        if active_tool == CanvasTool::Select
            && response.drag_started_by(egui::PointerButton::Primary)
            && !ui.input(|i| i.modifiers.alt)
        {
            history.push_snapshot(project);

            if let Some((elem_id, handle)) = hovered_handle {
                *interaction_mode = InteractionMode::ResizingElement(elem_id, handle);
            } else if let Some(elem_id) = hovered_element_id {
                *selected_element_id = Some(elem_id);
                *interaction_mode = InteractionMode::DraggingElement(elem_id);
            }
        }

        // Selection updates
        if active_tool == CanvasTool::Select {
            if let Some(id) = element_clicked {
                *selected_element_id = Some(id);
            } else if response.clicked() && hovered_handle.is_none() && hovered_element_id.is_none() {
                *selected_element_id = None;
            }
        }

        // 4. Draw Top & Left Millimetre Rulers aligned to doc_rect
        Self::draw_rulers(&painter, viewport, doc_rect, project.width_mm, project.height_mm);

        CanvasFrameResult {
            manual_view_changed,
            project_modified,
        }
    }

    fn draw_rulers(
        painter: &egui::Painter,
        viewport: Rect,
        doc_rect: Rect,
        doc_w_mm: f32,
        doc_h_mm: f32,
    ) {
        let corner = Rect::from_min_max(
            viewport.min,
            Pos2::new(
                (viewport.min.x + RULER_THICKNESS).min(viewport.max.x),
                (viewport.min.y + RULER_THICKNESS).min(viewport.max.y),
            ),
        );
        let top = Rect::from_min_max(
            Pos2::new(corner.max.x, viewport.min.y),
            Pos2::new(viewport.max.x, corner.max.y),
        );
        let left = Rect::from_min_max(
            Pos2::new(viewport.min.x, corner.max.y),
            Pos2::new(corner.max.x, viewport.max.y),
        );

        painter.rect_filled(corner, 0.0, MonakTheme::BG_RULER);
        painter.rect_filled(top, 0.0, MonakTheme::BG_RULER);
        painter.rect_filled(left, 0.0, MonakTheme::BG_RULER);

        painter.line_segment(
            [Pos2::new(top.min.x, top.max.y), Pos2::new(top.max.x, top.max.y)],
            Stroke::new(1.0, MonakTheme::BORDER_SUBTLE),
        );
        painter.line_segment(
            [Pos2::new(left.max.x, left.min.y), Pos2::new(left.max.x, left.max.y)],
            Stroke::new(1.0, MonakTheme::BORDER_SUBTLE),
        );

        if doc_w_mm <= 0.0 || doc_h_mm <= 0.0 {
            return;
        }
        let px_per_mm_x = doc_rect.width() / doc_w_mm;
        let px_per_mm_y = doc_rect.height() / doc_h_mm;
        if px_per_mm_x <= 0.0 || px_per_mm_y <= 0.0 {
            return;
        }

        let top_painter = painter.with_clip_rect(top);
        let max_x_mm = doc_w_mm.ceil() as i32 + 20;
        for mm in (-20..=max_x_mm).step_by(5) {
            let x = doc_rect.min.x + (mm as f32) * px_per_mm_x;
            if x < top.min.x || x > top.max.x {
                continue;
            }
            let is_major = mm % 50 == 0 && mm >= 0;
            let is_mid = mm % 10 == 0;
            let tick_h = if is_major {
                10.0
            } else if is_mid {
                6.0
            } else {
                3.5
            };
            top_painter.line_segment(
                [Pos2::new(x, top.max.y - tick_h), Pos2::new(x, top.max.y)],
                Stroke::new(1.0, MonakTheme::TEXT_MUTED),
            );
            if is_major {
                top_painter.text(
                    Pos2::new(x + 3.0, top.min.y + 3.0),
                    egui::Align2::LEFT_TOP,
                    format!("{}", mm),
                    FontId::proportional(10.0),
                    MonakTheme::TEXT_SECONDARY,
                );
            }
        }

        let left_painter = painter.with_clip_rect(left);
        let max_y_mm = doc_h_mm.ceil() as i32 + 20;
        for mm in (-20..=max_y_mm).step_by(5) {
            let y = doc_rect.min.y + (mm as f32) * px_per_mm_y;
            if y < left.min.y || y > left.max.y {
                continue;
            }
            let is_major = mm % 50 == 0 && mm >= 0;
            let is_mid = mm % 10 == 0;
            let tick_w = if is_major {
                10.0
            } else if is_mid {
                6.0
            } else {
                3.5
            };
            left_painter.line_segment(
                [Pos2::new(left.max.x - tick_w, y), Pos2::new(left.max.x, y)],
                Stroke::new(1.0, MonakTheme::TEXT_MUTED),
            );
            if is_major {
                let lbl = if mm == 0 {
                    "00".to_string()
                } else {
                    format!("{}", mm)
                };
                left_painter.text(
                    Pos2::new(left.min.x + 2.0, y + 2.0),
                    egui::Align2::LEFT_TOP,
                    lbl,
                    FontId::proportional(9.5),
                    MonakTheme::TEXT_SECONDARY,
                );
            }
        }
    }
}
