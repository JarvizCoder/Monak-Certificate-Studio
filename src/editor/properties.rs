//! Right-hand tabbed Properties / Appearance / Data Inspector for Monak.

use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Stroke, Ui, Vec2};
use uuid::Uuid;

use crate::editor::interactions::CanvasTransform;
use crate::model::element::{TextAlignment, TextElement};
use crate::model::project::CertificateProject;
use crate::render::layout::{A4_LANDSCAPE_HEIGHT_MM, A4_LANDSCAPE_WIDTH_MM};
use crate::theme::{drawer_tab_btn, mini_step_btn, MonakTheme};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RightTab {
    #[default]
    Properties,
    Appearance,
    Data,
}

#[derive(Debug, Default)]
pub struct InspectorResult {
    pub project_modified: bool,
    pub fit_requested: bool,
    pub actual_size_requested: bool,
    pub manual_zoom_changed: bool,
}

pub struct PropertiesPanel;

impl PropertiesPanel {
    /// Render the tabbed Right Inspector.
    pub fn show(
        ui: &mut Ui,
        active_tab: &mut RightTab,
        project: &mut CertificateProject,
        selected_element_id: &mut Option<Uuid>,
        transform: &mut CanvasTransform,
        available_fonts: &[String],
        available_csv_columns: &[String],
    ) -> InspectorResult {
        let mut res = InspectorResult::default();

        // Tab header bar matching reference
        Frame::new()
            .fill(MonakTheme::BG_PANEL_DARK)
            .stroke(Stroke::new(1.0, MonakTheme::BORDER_SUBTLE))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    drawer_tab_btn(ui, "Properties", *active_tab == RightTab::Properties, || {
                        *active_tab = RightTab::Properties;
                    });
                    ui.add_space(14.0);
                    drawer_tab_btn(ui, "Appearance", *active_tab == RightTab::Appearance, || {
                        *active_tab = RightTab::Appearance;
                    });
                    ui.add_space(14.0);
                    drawer_tab_btn(ui, "Data", *active_tab == RightTab::Data, || {
                        *active_tab = RightTab::Data;
                    });
                });
            });

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(10.0);
                Frame::new()
                    .inner_margin(Margin::symmetric(12, 0))
                    .show(ui, |ui| match *active_tab {
                        RightTab::Properties => {
                            Self::show_properties_tab(
                                ui,
                                project,
                                selected_element_id,
                                transform,
                                available_fonts,
                                &mut res,
                            );
                        }
                        RightTab::Appearance => {
                            Self::show_appearance_tab(
                                ui,
                                project,
                                selected_element_id,
                                &mut res,
                            );
                        }
                        RightTab::Data => {
                            Self::show_data_tab(
                                ui,
                                project,
                                selected_element_id,
                                available_csv_columns,
                                &mut res,
                            );
                        }
                    });
                ui.add_space(14.0);
            });

        res
    }

    fn show_properties_tab(
        ui: &mut Ui,
        project: &mut CertificateProject,
        selected_element_id: &mut Option<Uuid>,
        transform: &mut CanvasTransform,
        available_fonts: &[String],
        res: &mut InspectorResult,
    ) {
        // --- Document Settings ---
        MonakTheme::section_heading(ui, "Document Settings");
        ui.add_space(8.0);

        let is_landscape = project.width_mm >= project.height_mm;
        let is_a4_land = (project.width_mm - A4_LANDSCAPE_WIDTH_MM).abs() < 0.5
            && (project.height_mm - A4_LANDSCAPE_HEIGHT_MM).abs() < 0.5;
        let is_a4_port = (project.width_mm - A4_LANDSCAPE_HEIGHT_MM).abs() < 0.5
            && (project.height_mm - A4_LANDSCAPE_WIDTH_MM).abs() < 0.5;
        let preset_label = if is_a4_land {
            "A4 Landscape"
        } else if is_a4_port {
            "A4 Portrait"
        } else {
            "Custom Size"
        };

        // Page Size row
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(70.0, 42.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Page Size")
                            .size(12.0)
                            .color(MonakTheme::TEXT_SECONDARY),
                    );
                },
            );

            ui.vertical(|ui| {
                egui::ComboBox::from_id_salt("prop_page_size")
                    .selected_text(RichText::new(preset_label).size(12.0))
                    .width(138.0)
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(is_a4_land, "A4 Landscape").clicked() {
                            project.width_mm = A4_LANDSCAPE_WIDTH_MM;
                            project.height_mm = A4_LANDSCAPE_HEIGHT_MM;
                            res.project_modified = true;
                        }
                        if ui.selectable_label(is_a4_port, "A4 Portrait").clicked() {
                            project.width_mm = A4_LANDSCAPE_HEIGHT_MM;
                            project.height_mm = A4_LANDSCAPE_WIDTH_MM;
                            res.project_modified = true;
                        }
                    });
                ui.add_space(2.0);
                MonakTheme::muted_label(
                    ui,
                    &format!("({:.0} × {:.0} mm)", project.width_mm, project.height_mm),
                );
            });
        });

        ui.add_space(6.0);

        // Orientation row
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Orientation")
                    .size(12.0)
                    .color(MonakTheme::TEXT_SECONDARY),
            );
            ui.add_space(10.0);

            let land_btn = egui::Button::new(
                RichText::new("▭").size(14.0).color(if is_landscape {
                    Color32::WHITE
                } else {
                    MonakTheme::TEXT_SECONDARY
                }),
            )
            .fill(if is_landscape {
                MonakTheme::ACCENT_BLUE_ACTIVE
            } else {
                MonakTheme::BG_CONTROL
            })
            .stroke(Stroke::new(
                1.0,
                if is_landscape {
                    MonakTheme::ACCENT_BLUE_BORDER
                } else {
                    MonakTheme::BORDER_CONTROL
                },
            ))
            .min_size(Vec2::new(34.0, 26.0));
            if ui
                .add(land_btn)
                .on_hover_text("Landscape orientation")
                .clicked()
                && !is_landscape
            {
                std::mem::swap(&mut project.width_mm, &mut project.height_mm);
                res.project_modified = true;
            }

            ui.add_space(4.0);

            let port_btn = egui::Button::new(
                RichText::new("▯").size(14.0).color(if !is_landscape {
                    Color32::WHITE
                } else {
                    MonakTheme::TEXT_SECONDARY
                }),
            )
            .fill(if !is_landscape {
                MonakTheme::ACCENT_BLUE_ACTIVE
            } else {
                MonakTheme::BG_CONTROL
            })
            .stroke(Stroke::new(
                1.0,
                if !is_landscape {
                    MonakTheme::ACCENT_BLUE_BORDER
                } else {
                    MonakTheme::BORDER_CONTROL
                },
            ))
            .min_size(Vec2::new(34.0, 26.0));
            if ui
                .add(port_btn)
                .on_hover_text("Portrait orientation")
                .clicked()
                && is_landscape
            {
                std::mem::swap(&mut project.width_mm, &mut project.height_mm);
                res.project_modified = true;
            }
        });

        ui.add_space(6.0);

        // Custom Width/Height + Project Name
        egui::Grid::new("doc_custom_dims")
            .num_columns(4)
            .spacing([6.0, 5.0])
            .show(ui, |ui| {
                ui.label(RichText::new("W").size(11.5).color(MonakTheme::TEXT_SECONDARY));
                if ui
                    .add(
                        egui::DragValue::new(&mut project.width_mm)
                            .speed(1.0)
                            .range(50.0..=1000.0)
                            .suffix(" mm"),
                    )
                    .changed()
                {
                    res.project_modified = true;
                }
                ui.label(RichText::new("H").size(11.5).color(MonakTheme::TEXT_SECONDARY));
                if ui
                    .add(
                        egui::DragValue::new(&mut project.height_mm)
                            .speed(1.0)
                            .range(50.0..=1000.0)
                            .suffix(" mm"),
                    )
                    .changed()
                {
                    res.project_modified = true;
                }
                ui.end_row();
            });

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Title").size(11.5).color(MonakTheme::TEXT_SECONDARY));
            ui.add_space(10.0);
            if ui
                .add(egui::TextEdit::singleline(&mut project.name).desired_width(156.0))
                .changed()
            {
                res.project_modified = true;
            }
        });

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(8.0);

        // --- Canvas Section ---
        MonakTheme::section_heading(ui, "Canvas");
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.label(RichText::new("Zoom").size(12.0).color(MonakTheme::TEXT_SECONDARY));
            ui.add_space(36.0);
            ui.label(
                RichText::new(format!("{:.0}%", transform.zoom * 100.0))
                    .size(12.0)
                    .strong(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if mini_step_btn(ui, "+").on_hover_text("Zoom in").clicked() {
                    transform.zoom = (transform.zoom * 1.15).min(5.0);
                    res.manual_zoom_changed = true;
                }
                if mini_step_btn(ui, "—").on_hover_text("Zoom out").clicked() {
                    transform.zoom = (transform.zoom * 0.85).max(0.05);
                    res.manual_zoom_changed = true;
                }
            });
        });

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let fit_btn = egui::Button::new(RichText::new("Fit to Screen").size(11.5))
                .min_size(Vec2::new(105.0, 26.0));
            if ui.add(fit_btn).clicked() {
                res.fit_requested = true;
            }
            ui.add_space(4.0);
            let actual_btn = egui::Button::new(RichText::new("Actual Size").size(11.5))
                .min_size(Vec2::new(105.0, 26.0));
            if ui.add(actual_btn).clicked() {
                res.actual_size_requested = true;
            }
        });

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(8.0);

        // --- Selection & Typography Sections ---
        if let Some(id) = *selected_element_id {
            let mut delete_requested = false;
            if let Some(elem) = project.get_element_mut(&id) {
                MonakTheme::section_heading(ui, "Selection");
                ui.add_space(6.0);

                egui::Grid::new("elem_transform_grid")
                    .num_columns(4)
                    .spacing([6.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("X").size(11.5).color(MonakTheme::TEXT_SECONDARY));
                        if ui
                            .add(egui::DragValue::new(&mut elem.pos_mm[0]).speed(0.5).suffix(" mm"))
                            .changed()
                        {
                            res.project_modified = true;
                        }
                        ui.label(RichText::new("W").size(11.5).color(MonakTheme::TEXT_SECONDARY));
                        if ui
                            .add(
                                egui::DragValue::new(&mut elem.size_mm[0])
                                    .speed(0.5)
                                    .range(5.0..=500.0)
                                    .suffix(" mm"),
                            )
                            .changed()
                        {
                            res.project_modified = true;
                        }
                        ui.end_row();

                        ui.label(RichText::new("Y").size(11.5).color(MonakTheme::TEXT_SECONDARY));
                        if ui
                            .add(egui::DragValue::new(&mut elem.pos_mm[1]).speed(0.5).suffix(" mm"))
                            .changed()
                        {
                            res.project_modified = true;
                        }
                        ui.label(RichText::new("H").size(11.5).color(MonakTheme::TEXT_SECONDARY));
                        if ui
                            .add(
                                egui::DragValue::new(&mut elem.size_mm[1])
                                    .speed(0.5)
                                    .range(5.0..=500.0)
                                    .suffix(" mm"),
                            )
                            .changed()
                        {
                            res.project_modified = true;
                        }
                        ui.end_row();
                    });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Label").size(11.5).color(MonakTheme::TEXT_SECONDARY));
                    if ui
                        .add(egui::TextEdit::singleline(&mut elem.name).desired_width(160.0))
                        .changed()
                    {
                        res.project_modified = true;
                    }
                });
                ui.add_space(4.0);
                MonakTheme::muted_label(ui, "Text (supports {{column}}):");
                if ui
                    .add(
                        egui::TextEdit::multiline(&mut elem.text)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    res.project_modified = true;
                }

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);

                // --- Typography ---
                MonakTheme::section_heading(ui, "Typography");
                ui.add_space(6.0);

                egui::Grid::new("elem_typo_grid")
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Font").size(12.0).color(MonakTheme::TEXT_SECONDARY));
                        egui::ComboBox::from_id_salt("font_family_combo")
                            .selected_text(&elem.font_family)
                            .width(142.0)
                            .show_ui(ui, |ui| {
                                for font in available_fonts {
                                    if ui
                                        .selectable_value(&mut elem.font_family, font.clone(), font)
                                        .changed()
                                    {
                                        res.project_modified = true;
                                    }
                                }
                            });
                        ui.end_row();

                        ui.label(RichText::new("Size").size(12.0).color(MonakTheme::TEXT_SECONDARY));
                        if ui
                            .add(
                                egui::DragValue::new(&mut elem.font_size_pt)
                                    .speed(0.5)
                                    .range(6.0..=144.0)
                                    .suffix(" pt"),
                            )
                            .changed()
                        {
                            res.project_modified = true;
                        }
                        ui.end_row();

                        ui.label(
                            RichText::new("Alignment")
                                .size(12.0)
                                .color(MonakTheme::TEXT_SECONDARY),
                        );
                        ui.horizontal(|ui| {
                            for (opt, lbl) in [
                                (TextAlignment::Left, "L"),
                                (TextAlignment::Center, "C"),
                                (TextAlignment::Right, "R"),
                            ] {
                                let active = elem.alignment == opt;
                                let btn = egui::Button::new(RichText::new(lbl).size(11.5).color(
                                    if active {
                                        Color32::WHITE
                                    } else {
                                        MonakTheme::TEXT_SECONDARY
                                    },
                                ))
                                .fill(if active {
                                    MonakTheme::ACCENT_BLUE_ACTIVE
                                } else {
                                    MonakTheme::BG_CONTROL
                                })
                                .stroke(Stroke::new(
                                    1.0,
                                    if active {
                                        MonakTheme::ACCENT_BLUE_BORDER
                                    } else {
                                        MonakTheme::BORDER_CONTROL
                                    },
                                ))
                                .min_size(Vec2::new(26.0, 24.0));
                                if ui.add(btn).clicked() {
                                    elem.alignment = opt;
                                    res.project_modified = true;
                                }
                            }

                            ui.add_space(4.0);
                            let mut color = Color32::from_rgba_unmultiplied(
                                elem.color_rgba[0],
                                elem.color_rgba[1],
                                elem.color_rgba[2],
                                elem.color_rgba[3],
                            );
                            if egui::color_picker::color_edit_button_srgba(
                                ui,
                                &mut color,
                                egui::color_picker::Alpha::Opaque,
                            )
                            .changed()
                            {
                                elem.color_rgba = [color.r(), color.g(), color.b(), color.a()];
                                res.project_modified = true;
                            }
                        });
                        ui.end_row();
                    });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(
                            elem.is_visible,
                            if elem.is_visible { "Visible" } else { "Hidden" },
                        )
                        .clicked()
                    {
                        elem.is_visible = !elem.is_visible;
                        res.project_modified = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if MonakTheme::danger_button(ui, "Delete")
                            .on_hover_text("Delete selected element (Del / Backspace)")
                            .clicked()
                        {
                            delete_requested = true;
                        }
                    });
                });
            } else {
                *selected_element_id = None;
            }

            if delete_requested {
                project.remove_element(&id);
                *selected_element_id = None;
                res.project_modified = true;
            }
        } else {
            MonakTheme::section_heading(ui, "Selection");
            ui.add_space(4.0);
            MonakTheme::muted_label(ui, "No element selected. Click an element on the canvas to edit position, size, and typography.");
        }
    }

    fn show_appearance_tab(
        ui: &mut Ui,
        project: &mut CertificateProject,
        selected_element_id: &mut Option<Uuid>,
        res: &mut InspectorResult,
    ) {
        MonakTheme::section_heading(ui, "Appearance");
        ui.add_space(8.0);

        if let Some(id) = *selected_element_id {
            if let Some(elem) = project.get_element_mut(&id) {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Text Color")
                            .size(12.0)
                            .color(MonakTheme::TEXT_SECONDARY),
                    );
                    ui.add_space(16.0);
                    let mut color = Color32::from_rgba_unmultiplied(
                        elem.color_rgba[0],
                        elem.color_rgba[1],
                        elem.color_rgba[2],
                        elem.color_rgba[3],
                    );
                    if egui::color_picker::color_edit_button_srgba(
                        ui,
                        &mut color,
                        egui::color_picker::Alpha::Opaque,
                    )
                    .changed()
                    {
                        elem.color_rgba = [color.r(), color.g(), color.b(), color.a()];
                        res.project_modified = true;
                    }
                });

                ui.add_space(8.0);
                if ui.checkbox(&mut elem.is_visible, "Element Visible").changed() {
                    res.project_modified = true;
                }
            } else {
                *selected_element_id = None;
            }
        } else {
            MonakTheme::muted_label(ui, "Select an element on the canvas to adjust color and visibility.");
        }
    }

    fn show_data_tab(
        ui: &mut Ui,
        project: &mut CertificateProject,
        selected_element_id: &mut Option<Uuid>,
        available_csv_columns: &[String],
        res: &mut InspectorResult,
    ) {
        MonakTheme::section_heading(ui, "Data Binding (CSV)");
        ui.add_space(8.0);

        if let Some(id) = *selected_element_id {
            if let Some(elem) = project.get_element_mut(&id) {
                Self::show_element_data_binding(ui, elem, available_csv_columns, res);
            } else {
                *selected_element_id = None;
            }
        } else {
            MonakTheme::muted_label(ui, "Select a text element to bind it to a CSV column or insert {{placeholder}} tags.");
        }
    }

    fn show_element_data_binding(
        ui: &mut Ui,
        elem: &mut TextElement,
        available_csv_columns: &[String],
        res: &mut InspectorResult,
    ) {
        if !available_csv_columns.is_empty() {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Field")
                        .size(12.0)
                        .color(MonakTheme::TEXT_SECONDARY),
                );
                let current_col = elem.field_key.clone().unwrap_or_else(|| "None".to_string());
                egui::ComboBox::from_id_salt("csv_col_picker")
                    .selected_text(&current_col)
                    .width(150.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(elem.field_key.is_none(), "None")
                            .clicked()
                        {
                            elem.field_key = None;
                            res.project_modified = true;
                        }
                        for col in available_csv_columns {
                            let is_sel = elem.field_key.as_ref() == Some(col);
                            if ui.selectable_label(is_sel, col).clicked() {
                                elem.field_key = Some(col.clone());
                                res.project_modified = true;
                            }
                        }
                    });
            });

            ui.add_space(8.0);
            MonakTheme::muted_label(ui, "Insert placeholder tag:");
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for col in available_csv_columns {
                    let btn_label = format!("+ {{{{{}}}}}", col);
                    if ui.small_button(btn_label).clicked() {
                        elem.text.push_str(&format!(" {{{{{}}}}}", col));
                        res.project_modified = true;
                    }
                }
            });
        } else {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Key")
                        .size(12.0)
                        .color(MonakTheme::TEXT_SECONDARY),
                );
                let mut key = elem.field_key.clone().unwrap_or_default();
                if ui.text_edit_singleline(&mut key).changed() {
                    elem.field_key = if key.trim().is_empty() {
                        None
                    } else {
                        Some(key.trim().to_string())
                    };
                    res.project_modified = true;
                }
            });
            ui.add_space(4.0);
            MonakTheme::muted_label(ui, "Import a CSV file from the Assets drawer to pick columns.");
        }

        if let Some(ref k) = elem.field_key {
            ui.add_space(8.0);
            Frame::new()
                .fill(MonakTheme::BG_CONTROL)
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("Bound to {{{{{}}}}}", k))
                            .size(11.5)
                            .color(MonakTheme::ACCENT_GOLD),
                    );
                });
        }
    }
}
