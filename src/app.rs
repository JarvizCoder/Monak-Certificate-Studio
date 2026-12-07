use std::collections::HashMap;
use std::path::PathBuf;
use eframe::egui::{self, Color32, Panel, CentralPanel, RichText, TextureHandle, Ui, Window};
use uuid::Uuid;

use crate::data::csv_import::CsvDataset;
use crate::data::field_mapping::extract_placeholders;
use crate::editor::canvas::{CanvasTool, CertificateCanvas};
use crate::editor::history::ProjectHistory;
use crate::editor::interactions::{CanvasTransform, InteractionMode};
use crate::editor::properties::{PropertiesPanel, RightTab};
use crate::editor::shortcuts::{poll_shortcut, AppShortcutAction};
use crate::fonts::manager::FontManager;
use crate::export::batch::{
    spawn_batch_export_job, BatchExportOptions, BatchProgress, ExportJobHandle,
};
use crate::model::element::TextElement;
use crate::model::persistence::{load_project_bundle, save_project_bundle};
use crate::model::project::CertificateProject;
use crate::render::layout::{A4_LANDSCAPE_HEIGHT_MM, A4_LANDSCAPE_WIDTH_MM};
use crate::theme::{
    action_text_btn, draw_control_box, draw_monak_m_logo, drawer_tab_btn, icon_toolbar_btn,
    square_plus_button, vertical_divider, window_caption_btn, CaptionIcon, MonakTheme,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftTab {
    Assets,
    Elements,
    Layers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingAction {
    CloseApp,
    NewProject,
    OpenProject,
}

pub struct CertificateStudioApp {
    pub project: CertificateProject,
    pub current_project_path: Option<PathBuf>,
    pub is_dirty: bool,
    pub history: ProjectHistory,
    pub transform: CanvasTransform,
    pub font_manager: FontManager,
    pub selected_element_id: Option<Uuid>,
    pub interaction_mode: InteractionMode,
    pub status_hover_coord_mm: Option<[f32; 2]>,
    pub bg_texture: Option<TextureHandle>,
    pub bg_dimensions: Option<(u32, u32)>,
    pub status_message: String,
    pub auto_fit: bool,
    pub show_left_panel: bool,
    pub show_right_panel: bool,
    pub active_tool: CanvasTool,
    pub left_tab: LeftTab,
    pub right_tab: RightTab,
    pub is_maximized: bool,
    // Milestone 4: CSV Data & Personalization
    pub csv_dataset: Option<CsvDataset>,
    pub preview_record_idx: Option<usize>,
    pub show_csv_table_window: bool,
    pub validation_summary: Option<String>,
    // Milestone 5: Batch Export
    pub show_export_window: bool,
    pub export_png_enabled: bool,
    pub export_individual_pdf_enabled: bool,
    pub export_combined_pdf_enabled: bool,
    pub export_dpi: f32,
    pub export_output_dir: Option<PathBuf>,
    pub export_filename_field: Option<String>,
    pub export_overwrite: bool,
    pub last_batch_result: Option<BatchProgress>,
    pub active_export_job: Option<ExportJobHandle>,
    // Unsaved changes protection
    pub pending_unsaved_action: Option<PendingAction>,
    pub allow_close_now: bool,
}

impl Default for CertificateStudioApp {
    fn default() -> Self {
        Self {
            project: CertificateProject::default(),
            current_project_path: None,
            is_dirty: false,
            history: ProjectHistory::default(),
            transform: CanvasTransform::default(),
            font_manager: FontManager::default(),
            selected_element_id: None,
            interaction_mode: InteractionMode::default(),
            status_hover_coord_mm: None,
            bg_texture: None,
            bg_dimensions: None,
            status_message: "Ready. Import a background image or add text to begin.".to_string(),
            auto_fit: true,
            show_left_panel: true,
            show_right_panel: true,
            active_tool: CanvasTool::Select,
            left_tab: LeftTab::Assets,
            right_tab: RightTab::Properties,
            is_maximized: false,
            csv_dataset: None,
            preview_record_idx: None,
            show_csv_table_window: false,
            validation_summary: None,
            show_export_window: false,
            export_png_enabled: true,
            export_individual_pdf_enabled: false,
            export_combined_pdf_enabled: true,
            export_dpi: 300.0,
            export_output_dir: None,
            export_filename_field: None,
            export_overwrite: false,
            last_batch_result: None,
            active_export_job: None,
            pending_unsaved_action: None,
            allow_close_now: false,
        }
    }
}

impl CertificateStudioApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        MonakTheme::apply(&cc.egui_ctx);
        Self::default()
    }

    pub fn new_project(&mut self) {
        self.history.clear();
        self.project = CertificateProject::default();
        self.current_project_path = None;
        self.bg_texture = None;
        self.bg_dimensions = None;
        self.selected_element_id = None;
        self.is_dirty = false;
        self.auto_fit = true;
        self.validation_summary = None;
        self.status_message = "Created new project.".to_string();
    }

    pub fn request_new_project(&mut self) {
        if self.is_dirty {
            self.pending_unsaved_action = Some(PendingAction::NewProject);
        } else {
            self.new_project();
        }
    }

    pub fn request_open_project(&mut self, ctx: &egui::Context) {
        if self.is_dirty {
            self.pending_unsaved_action = Some(PendingAction::OpenProject);
        } else {
            self.open_project(ctx);
        }
    }

    pub fn save_project(&mut self) -> bool {
        if let Some(ref path) = self.current_project_path.clone() {
            match save_project_bundle(&self.project, path, &self.font_manager) {
                Ok(()) => {
                    self.is_dirty = false;
                    let fname = path.file_name().and_then(|f| f.to_str()).unwrap_or("project");
                    self.status_message = format!("Saved project to '{}'", fname);
                    true
                }
                Err(err) => {
                    self.status_message = format!("Failed to save project: {}", err);
                    false
                }
            }
        } else {
            self.save_project_as()
        }
    }

    pub fn save_project_as(&mut self) -> bool {
        let suggested_name = format!("{}.mo", self.project.name.to_lowercase().replace(' ', "_"));
        let dialog = rfd::FileDialog::new()
            .set_title("Save Monak Project As")
            .set_file_name(&suggested_name)
            .add_filter("Monak Project (*.mo)", &["mo"])
            .add_filter("Legacy Project (*.sd, *.certproj, *.json)", &["sd", "certproj", "json"]);

        if let Some(path) = dialog.save_file() {
            match save_project_bundle(&self.project, &path, &self.font_manager) {
                Ok(()) => {
                    self.current_project_path = Some(path.clone());
                    self.is_dirty = false;
                    let fname = path.file_name().and_then(|f| f.to_str()).unwrap_or("project");
                    self.status_message = format!("Saved project to '{}'", fname);
                    true
                }
                Err(err) => {
                    self.status_message = format!("Failed to save project: {}", err);
                    false
                }
            }
        } else {
            false
        }
    }

    pub fn open_project(&mut self, ctx: &egui::Context) {
        let dialog = rfd::FileDialog::new()
            .set_title("Open Monak Project")
            .add_filter("Monak Project (*.mo, *.sd, *.certproj, *.json)", &["mo", "sd", "certproj", "json"]);

        if let Some(path) = dialog.pick_file() {
            match load_project_bundle(&path) {
                Ok(loaded) => {
                    self.project = loaded.project;
                    // Resolve relative background path against opened project's directory
                    // so Save As and exports can locate the asset on disk.
                    if let (Some(parent), Some(rel_bg)) =
                        (path.parent(), self.project.background_image_path.clone())
                    {
                        if rel_bg.is_relative() {
                            self.project.background_image_path = Some(parent.join(rel_bg));
                        }
                    }
                    self.current_project_path = Some(path.clone());
                    self.selected_element_id = None;
                    self.history.clear();
                    self.is_dirty = false;
                    self.auto_fit = true;

                    // Restore background image if present
                    if let Some(bytes) = loaded.background_bytes {
                        if let Ok(dyn_img) = image::load_from_memory(&bytes) {
                            let (w, h) = (dyn_img.width(), dyn_img.height());
                            let rgba = dyn_img.to_rgba8();
                            let color_image = egui::ColorImage::from_rgba_unmultiplied(
                                [w as usize, h as usize],
                                rgba.as_flat_samples().as_slice(),
                            );
                            let texture = ctx.load_texture(
                                "certificate_bg",
                                color_image,
                                egui::TextureOptions::LINEAR,
                            );
                            self.bg_texture = Some(texture);
                            self.bg_dimensions = Some((w, h));
                        }
                    } else {
                        self.bg_texture = None;
                        self.bg_dimensions = None;
                    }

                    // Restore custom fonts
                    for (font_name, (font_path, font_bytes)) in loaded.fonts {
                        self.font_manager.loaded_fonts.insert(
                            font_name.clone(),
                            crate::fonts::manager::CustomFontEntry {
                                name: font_name,
                                path: font_path,
                                bytes: font_bytes,
                            },
                        );
                    }
                    self.font_manager.sync_with_egui(ctx);

                    let fname = path.file_name().and_then(|f| f.to_str()).unwrap_or("project");
                    if !loaded.warnings.is_empty() {
                        self.status_message = format!(
                            "Opened '{}' with {} warnings: {}",
                            fname,
                            loaded.warnings.len(),
                            loaded.warnings.join("; ")
                        );
                    } else {
                        self.status_message = format!("Opened project '{}'", fname);
                    }
                }
                Err(err) => {
                    self.status_message = format!("Failed to open project: {}", err);
                }
            }
        }
    }

    /// Open native file dialog to import a background certificate image (PNG / JPG)
    pub fn import_background(&mut self, ctx: &egui::Context) {
        let dialog = rfd::FileDialog::new()
            .set_title("Select Certificate Background Image")
            .add_filter("Image Files", &["png", "jpg", "jpeg", "webp", "bmp"]);

        if let Some(path) = dialog.pick_file() {
            self.history.push_snapshot(&self.project);
            self.is_dirty = true;
            self.load_background_from_path(ctx, path);
        }
    }

    pub fn load_background_from_path(&mut self, ctx: &egui::Context, path: PathBuf) {
        match std::fs::read(&path) {
            Ok(bytes) => match image::load_from_memory(&bytes) {
                Ok(dyn_img) => {
                    let (w, h) = (dyn_img.width(), dyn_img.height());
                    let rgba = dyn_img.to_rgba8();
                    let color_image = egui::ColorImage::from_rgba_unmultiplied(
                        [w as usize, h as usize],
                        rgba.as_flat_samples().as_slice(),
                    );

                    let texture = ctx.load_texture(
                        "certificate_bg",
                        color_image,
                        egui::TextureOptions::LINEAR,
                    );

                    self.bg_texture = Some(texture);
                    self.bg_dimensions = Some((w, h));
                    self.project.background_image_path = Some(path.clone());

                    let file_name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("image");

                    self.status_message = format!(
                        "Loaded background '{}' ({} × {} px)",
                        file_name, w, h
                    );
                }
                Err(err) => {
                    self.status_message = format!("Failed to decode image: {}", err);
                }
            },
            Err(err) => {
                self.status_message = format!("Failed to read file: {}", err);
            }
        }
    }

    /// Open native file dialog to import custom TTF or OTF fonts
    pub fn import_font(&mut self, ctx: &egui::Context) {
        let dialog = rfd::FileDialog::new()
            .set_title("Select Font File")
            .add_filter("TrueType & OpenType Fonts", &["ttf", "otf"]);

        if let Some(path) = dialog.pick_file() {
            match self.font_manager.load_font_from_path(&path, ctx) {
                Ok(font_name) => {
                    self.is_dirty = true;
                    self.status_message = format!("Successfully imported font '{}'", font_name);
                }
                Err(err) => {
                    self.status_message = format!("Font import error: {}", err);
                }
            }
        }
    }

    /// Open native file dialog to import a CSV dataset
    pub fn import_csv(&mut self) {
        let dialog = rfd::FileDialog::new()
            .set_title("Import CSV Dataset")
            .add_filter("CSV Files (*.csv)", &["csv"]);

        if let Some(path) = dialog.pick_file() {
            match CsvDataset::parse_from_path(&path) {
                Ok(dataset) => {
                    let total = dataset.total_records();
                    let cols = dataset.headers.len();
                    let fname = dataset.filename.clone();
                    self.preview_record_idx = if total > 0 { Some(0) } else { None };
                    self.csv_dataset = Some(dataset);
                    self.validation_summary = None;
                    self.status_message = format!("Imported CSV '{}': {} records, {} columns", fname, total, cols);
                }
                Err(err) => {
                    self.status_message = format!("CSV Import Error: {}", err);
                }
            }
        }
    }

    pub fn validate_current_dataset(&mut self) {
        if let Some(ref dataset) = self.csv_dataset {
            // Collect all required placeholder keys and field bindings from project
            let mut required_keys = Vec::new();
            for elem in &self.project.elements {
                if let Some(ref k) = elem.field_key {
                    if !required_keys.contains(k) {
                        required_keys.push(k.clone());
                    }
                }
                for placeholder in extract_placeholders(&elem.text) {
                    if !required_keys.contains(&placeholder) {
                        required_keys.push(placeholder);
                    }
                }
            }

            if required_keys.is_empty() {
                self.validation_summary = Some("No dynamic fields bound yet. Bind text elements to CSV columns to test records.".to_string());
                return;
            }

            let failures = dataset.validate_required_keys(&required_keys);
            if failures.is_empty() {
                self.validation_summary = Some(format!(
                    "✅ All {} records valid! All bound fields ({}) are present.",
                    dataset.total_records(),
                    required_keys.join(", ")
                ));
            } else {
                let first_few = failures
                    .iter()
                    .take(3)
                    .map(|(row, missing)| format!("Row {}: missing [{}]", row, missing.join(", ")))
                    .collect::<Vec<_>>()
                    .join("; ");
                self.validation_summary = Some(format!(
                    "⚠️ {} of {} records have missing values: {}{}",
                    failures.len(),
                    dataset.total_records(),
                    first_few,
                    if failures.len() > 3 { "..." } else { "" }
                ));
            }
        }
    }

    /// Retrieve the currently selected CSV record for canvas live preview
    pub fn current_preview_record(&self) -> Option<HashMap<String, String>> {
        let idx = self.preview_record_idx?;
        let dataset = self.csv_dataset.as_ref()?;
        dataset.row_as_map(idx)
    }

    pub fn add_sample_text(&mut self) {
        self.history.push_snapshot(&self.project);
        self.is_dirty = true;
        let count = self.project.elements.len() + 1;
        let x = (self.project.width_mm - 120.0) / 2.0;
        let y = 50.0 + (count as f32 * 15.0).min(self.project.height_mm - 60.0);
        let new_elem = TextElement::new_default(
            format!("Text Element {}", count),
            "Certificate of Excellence",
            [x, y],
        );
        let id = new_elem.id;
        self.project.add_element(new_elem);
        self.selected_element_id = Some(id);
        self.status_message = format!("Added text element {}", count);
    }

    pub fn pick_export_folder(&mut self) {
        if let Some(dir) = rfd::FileDialog::new()
            .set_title("Select Export Output Folder")
            .pick_folder()
        {
            self.export_output_dir = Some(dir);
        }
    }

    pub fn run_export(&mut self, ctx: &egui::Context) {
        if self.active_export_job.is_some() {
            return;
        }

        if !self.export_png_enabled
            && !self.export_individual_pdf_enabled
            && !self.export_combined_pdf_enabled
        {
            self.status_message = "Select at least one export format (PNG or PDF).".to_string();
            return;
        }

        if self.export_output_dir.is_none() {
            self.pick_export_folder();
        }
        let Some(ref output_dir) = self.export_output_dir else {
            self.status_message = "Export cancelled: no output folder selected.".to_string();
            return;
        };

        let background_bytes = self
            .project
            .background_image_path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok());

        let font_data: HashMap<String, Vec<u8>> = self
            .font_manager
            .loaded_fonts
            .iter()
            .map(|(k, v)| (k.clone(), v.bytes.clone()))
            .collect();

        let opts = BatchExportOptions {
            export_png: self.export_png_enabled,
            export_individual_pdf: self.export_individual_pdf_enabled,
            export_combined_pdf: self.export_combined_pdf_enabled,
            dpi: self.export_dpi,
            output_dir: output_dir.clone(),
            filename_field: self.export_filename_field.clone(),
            overwrite: self.export_overwrite,
        };

        self.last_batch_result = None;
        let ctx_clone = ctx.clone();
        let handle = spawn_batch_export_job(
            self.project.clone(),
            background_bytes,
            font_data,
            self.csv_dataset.clone(),
            opts,
            move || {
                ctx_clone.request_repaint();
            },
        );
        self.active_export_job = Some(handle);
        self.status_message = "Exporting certificates in background...".to_string();
    }

    pub fn center_selected_horizontally(&mut self) {
        let Some(id) = self.selected_element_id else {
            return;
        };
        self.history.push_snapshot(&self.project);
        let doc_w = self.project.width_mm;
        if let Some(elem) = self.project.get_element_mut(&id) {
            elem.pos_mm[0] = (doc_w - elem.size_mm[0]) * 0.5;
            self.is_dirty = true;
            self.status_message = "Centered element horizontally.".to_string();
        }
    }

    pub fn center_selected_vertically(&mut self) {
        let Some(id) = self.selected_element_id else {
            return;
        };
        self.history.push_snapshot(&self.project);
        let doc_h = self.project.height_mm;
        if let Some(elem) = self.project.get_element_mut(&id) {
            elem.pos_mm[1] = (doc_h - elem.size_mm[1]) * 0.5;
            self.is_dirty = true;
            self.status_message = "Centered element vertically.".to_string();
        }
    }

    pub fn align_selected_left(&mut self) {
        let Some(id) = self.selected_element_id else { return; };
        self.history.push_snapshot(&self.project);
        if let Some(elem) = self.project.get_element_mut(&id) {
            elem.pos_mm[0] = 10.0;
            self.is_dirty = true;
            self.status_message = "Aligned element left.".to_string();
        }
    }

    pub fn align_selected_right(&mut self) {
        let Some(id) = self.selected_element_id else { return; };
        self.history.push_snapshot(&self.project);
        let doc_w = self.project.width_mm;
        if let Some(elem) = self.project.get_element_mut(&id) {
            elem.pos_mm[0] = (doc_w - elem.size_mm[0] - 10.0).max(0.0);
            self.is_dirty = true;
            self.status_message = "Aligned element right.".to_string();
        }
    }

    pub fn align_selected_top(&mut self) {
        let Some(id) = self.selected_element_id else { return; };
        self.history.push_snapshot(&self.project);
        if let Some(elem) = self.project.get_element_mut(&id) {
            elem.pos_mm[1] = 10.0;
            self.is_dirty = true;
            self.status_message = "Aligned element top.".to_string();
        }
    }

    pub fn align_selected_bottom(&mut self) {
        let Some(id) = self.selected_element_id else { return; };
        self.history.push_snapshot(&self.project);
        let doc_h = self.project.height_mm;
        if let Some(elem) = self.project.get_element_mut(&id) {
            elem.pos_mm[1] = (doc_h - elem.size_mm[1] - 10.0).max(0.0);
            self.is_dirty = true;
            self.status_message = "Aligned element bottom.".to_string();
        }
    }

    pub fn center_selected_on_page(&mut self) {
        let Some(id) = self.selected_element_id else { return; };
        self.history.push_snapshot(&self.project);
        let doc_w = self.project.width_mm;
        let doc_h = self.project.height_mm;
        if let Some(elem) = self.project.get_element_mut(&id) {
            elem.pos_mm[0] = (doc_w - elem.size_mm[0]) * 0.5;
            elem.pos_mm[1] = (doc_h - elem.size_mm[1]) * 0.5;
            self.is_dirty = true;
            self.status_message = "Centered element on page.".to_string();
        }
    }

    pub fn duplicate_selected_element(&mut self) {
        let Some(id) = self.selected_element_id else {
            return;
        };
        let Some(orig) = self.project.get_element_mut(&id).cloned() else {
            return;
        };
        self.history.push_snapshot(&self.project);
        let mut copy = orig;
        copy.id = Uuid::new_v4();
        copy.name = format!("{} (Copy)", copy.name);
        copy.pos_mm[0] += 8.0;
        copy.pos_mm[1] += 8.0;
        let new_id = copy.id;
        self.project.add_element(copy);
        self.selected_element_id = Some(new_id);
        self.is_dirty = true;
        self.status_message = "Duplicated element.".to_string();
    }

    pub fn delete_selected_element(&mut self) {
        let Some(id) = self.selected_element_id else {
            return;
        };
        self.history.push_snapshot(&self.project);
        self.project.remove_element(&id);
        self.selected_element_id = None;
        self.is_dirty = true;
        self.status_message = "Deleted selected element.".to_string();
    }

    pub fn handle_shortcut_action(&mut self, action: AppShortcutAction, ctx: &egui::Context) {
        match action {
            AppShortcutAction::Undo => {
                if self.history.undo(&mut self.project) {
                    self.is_dirty = true;
                    self.status_message = "Undo".to_string();
                }
            }
            AppShortcutAction::Redo => {
                if self.history.redo(&mut self.project) {
                    self.is_dirty = true;
                    self.status_message = "Redo".to_string();
                }
            }
            AppShortcutAction::DeleteSelected => {
                self.delete_selected_element();
            }
            AppShortcutAction::Save => {
                self.save_project();
            }
            AppShortcutAction::SaveAs => {
                self.save_project_as();
            }
            AppShortcutAction::Open => {
                self.request_open_project(ctx);
            }
            AppShortcutAction::New => {
                self.request_new_project();
            }
            AppShortcutAction::SelectAll => {
                // Current selection architecture supports single-element selection;
                // select the topmost element if none is selected.
                if self.selected_element_id.is_none() {
                    if let Some(last) = self.project.elements.last() {
                        self.selected_element_id = Some(last.id);
                    }
                }
            }
            AppShortcutAction::Escape => {
                if self.pending_unsaved_action.is_some() {
                    self.pending_unsaved_action = None;
                } else if self.show_export_window {
                    self.show_export_window = false;
                } else if self.show_csv_table_window {
                    self.show_csv_table_window = false;
                } else if self.interaction_mode != InteractionMode::None {
                    self.interaction_mode = InteractionMode::None;
                } else {
                    self.selected_element_id = None;
                }
            }
        }
    }

    fn show_unsaved_changes_modal(&mut self, ctx: &egui::Context) {
        let Some(action) = self.pending_unsaved_action else {
            return;
        };

        let mut close_dialog = false;
        let mut execute_after = false;

        Window::new("Unsaved Changes")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .fixed_size([380.0, 140.0])
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label(
                    RichText::new("You have unsaved changes to this certificate.")
                        .size(13.0)
                        .strong()
                        .color(MonakTheme::TEXT_PRIMARY),
                );
                ui.add_space(4.0);
                let prompt = match action {
                    PendingAction::CloseApp => {
                        "Would you like to save your changes before closing?"
                    }
                    PendingAction::NewProject => {
                        "Would you like to save your changes before creating a new project?"
                    }
                    PendingAction::OpenProject => {
                        "Would you like to save your changes before opening another project?"
                    }
                };
                ui.label(
                    RichText::new(prompt)
                        .size(12.0)
                        .color(MonakTheme::TEXT_SECONDARY),
                );

                ui.add_space(14.0);
                ui.separator();
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    if MonakTheme::danger_button(ui, "Don't Save").clicked() {
                        self.is_dirty = false;
                        close_dialog = true;
                        execute_after = true;
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if MonakTheme::primary_button(ui, "Save").clicked() {
                            if self.save_project() {
                                close_dialog = true;
                                execute_after = true;
                            } else {
                                // Save failed or was cancelled; keep app open
                                close_dialog = true;
                                execute_after = false;
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            close_dialog = true;
                            execute_after = false;
                        }
                    });
                });
            });

        if close_dialog {
            self.pending_unsaved_action = None;
        }
        if execute_after {
            match action {
                PendingAction::CloseApp => {
                    self.allow_close_now = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                PendingAction::NewProject => {
                    self.new_project();
                }
                PendingAction::OpenProject => {
                    self.open_project(ctx);
                }
            }
        }
    }

    // =========================================================================
    // 1. CUSTOM FRAMELESS WINDOW TITLE BAR
    // =========================================================================
    fn ui_window_title_bar(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        Panel::top("window_title_bar")
            .exact_size(36.0)
            .frame(
                egui::Frame::new()
                    .fill(MonakTheme::BG_WINDOW_BAR)
                    .inner_margin(egui::Margin::symmetric(12, 0)),
            )
            .show(ui, |ui| {
                let bar_rect = ui.max_rect();
                let drag_resp = ui.interact(bar_rect, egui::Id::new("title_drag"), egui::Sense::drag());
                if drag_resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                ui.horizontal_centered(|ui| {
                    let (logo_rect, _) =
                        ui.allocate_exact_size(egui::Vec2::new(20.0, 20.0), egui::Sense::hover());
                    draw_monak_m_logo(
                        ui.painter(),
                        logo_rect,
                        MonakTheme::ACCENT_GOLD,
                        MonakTheme::ACCENT_GOLD_DARK,
                    );

                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Monak")
                            .size(13.5)
                            .strong()
                            .color(MonakTheme::TEXT_PRIMARY),
                    );

                    ui.add_space(6.0);
                    ui.label(RichText::new("|").size(13.0).color(MonakTheme::BORDER_CONTROL));
                    ui.add_space(6.0);

                    ui.label(
                        RichText::new(&self.project.name)
                            .size(12.5)
                            .color(MonakTheme::TEXT_PRIMARY),
                    );

                    if self.is_dirty {
                        ui.add_space(4.0);
                        ui.label(RichText::new("•").size(12.0).color(MonakTheme::TEXT_MUTED));
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Unsaved")
                                .size(12.0)
                                .color(MonakTheme::UNSAVED_AMBER),
                        );
                        let (dot_r, _) =
                            ui.allocate_exact_size(egui::Vec2::new(8.0, 14.0), egui::Sense::hover());
                        ui.painter().circle_filled(
                            dot_r.center(),
                            2.5,
                            MonakTheme::UNSAVED_AMBER,
                        );
                    }

                    // Right window controls (Minimize, Maximize/Restore, Close)
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if window_caption_btn(ui, CaptionIcon::Close)
                            .on_hover_text("Close")
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        let max_icon = if self.is_maximized {
                            CaptionIcon::Restore
                        } else {
                            CaptionIcon::Maximize
                        };
                        if window_caption_btn(ui, max_icon)
                            .on_hover_text(if self.is_maximized {
                                "Restore"
                            } else {
                                "Maximize"
                            })
                            .clicked()
                        {
                            self.is_maximized = !self.is_maximized;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(
                                self.is_maximized,
                            ));
                        }
                        if window_caption_btn(ui, CaptionIcon::Minimize)
                            .on_hover_text("Minimize")
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                    });
                });
            });
    }

    // =========================================================================
    // 2. PRIMARY ACTION BAR
    // =========================================================================
    fn ui_primary_action_bar(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        Panel::top("primary_action_bar")
            .exact_size(42.0)
            .frame(
                egui::Frame::new()
                    .fill(MonakTheme::BG_TOP_BAR)
                    .stroke(egui::Stroke::new(1.0, MonakTheme::BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(12, 6)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    if icon_toolbar_btn(
                        ui,
                        "⇤",
                        "Toggle Left Assets Drawer",
                        self.show_left_panel,
                    )
                    .clicked()
                    {
                        self.show_left_panel = !self.show_left_panel;
                    }
                    if icon_toolbar_btn(ui, "✛", "Fit Certificate to Screen", self.auto_fit)
                        .clicked()
                    {
                        self.auto_fit = true;
                    }
                    if icon_toolbar_btn(
                        ui,
                        "⇥",
                        "Toggle Right Inspector",
                        self.show_right_panel,
                    )
                    .clicked()
                    {
                        self.show_right_panel = !self.show_right_panel;
                    }

                    ui.add_space(6.0);
                    vertical_divider(ui, 20.0);
                    ui.add_space(6.0);

                    if action_text_btn(ui, "📄", "New")
                        .on_hover_text("New project (Ctrl+N)")
                        .clicked()
                    {
                        self.request_new_project();
                    }
                    ui.add_space(4.0);
                    if action_text_btn(ui, "📂", "Open")
                        .on_hover_text("Open project (Ctrl+O)")
                        .clicked()
                    {
                        self.request_open_project(ctx);
                    }
                    ui.add_space(4.0);
                    if action_text_btn(ui, "💾", "Save")
                        .on_hover_text("Save project (Ctrl+S)")
                        .clicked()
                    {
                        self.save_project();
                    }
                    ui.add_space(2.0);
                    if action_text_btn(ui, "", "Save As")
                        .on_hover_text("Save project as .mo (Ctrl+Shift+S)")
                        .clicked()
                    {
                        self.save_project_as();
                    }

                    ui.add_space(6.0);
                    vertical_divider(ui, 20.0);
                    ui.add_space(6.0);

                    ui.add_enabled_ui(self.history.can_undo(), |ui| {
                        if icon_toolbar_btn(ui, "↶", "Undo (Ctrl+Z)", false).clicked()
                            && self.history.undo(&mut self.project)
                        {
                            self.is_dirty = true;
                            self.status_message = "Undo".to_string();
                        }
                    });
                    ui.add_enabled_ui(self.history.can_redo(), |ui| {
                        if icon_toolbar_btn(ui, "↷", "Redo (Ctrl+Y)", false).clicked()
                            && self.history.redo(&mut self.project)
                        {
                            self.is_dirty = true;
                            self.status_message = "Redo".to_string();
                        }
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if MonakTheme::gold_export_button(ui, "📤  Export...")
                            .on_hover_text("Export certificates as PNG or PDF")
                            .clicked()
                        {
                            self.show_export_window = true;
                        }
                    });
                });
            });
    }

    // =========================================================================
    // 3. SECONDARY CONTEXT TOOLBAR
    // =========================================================================
    fn ui_context_toolbar(&mut self, ui: &mut Ui) {
        Panel::top("context_toolbar")
            .exact_size(36.0)
            .frame(
                egui::Frame::new()
                    .fill(MonakTheme::BG_PANEL_DARK)
                    .stroke(egui::Stroke::new(1.0, MonakTheme::BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(12, 4)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let is_a4_land = (self.project.width_mm - A4_LANDSCAPE_WIDTH_MM).abs() < 0.5
                        && (self.project.height_mm - A4_LANDSCAPE_HEIGHT_MM).abs() < 0.5;
                    let is_a4_port = (self.project.width_mm - A4_LANDSCAPE_HEIGHT_MM).abs() < 0.5
                        && (self.project.height_mm - A4_LANDSCAPE_WIDTH_MM).abs() < 0.5;
                    let size_label = if is_a4_land {
                        "A4 Landscape (297 × 210 mm)".to_string()
                    } else if is_a4_port {
                        "A4 Portrait (210 × 297 mm)".to_string()
                    } else {
                        format!(
                            "Custom ({:.0} × {:.0} mm)",
                            self.project.width_mm, self.project.height_mm
                        )
                    };

                    egui::ComboBox::from_id_salt("top_page_size")
                        .selected_text(
                            RichText::new(&size_label)
                                .size(12.0)
                                .color(MonakTheme::TEXT_PRIMARY),
                        )
                        .width(188.0)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(is_a4_land, "A4 Landscape (297 × 210 mm)")
                                .clicked()
                            {
                                self.project.width_mm = A4_LANDSCAPE_WIDTH_MM;
                                self.project.height_mm = A4_LANDSCAPE_HEIGHT_MM;
                                self.is_dirty = true;
                            }
                            if ui
                                .selectable_label(is_a4_port, "A4 Portrait (210 × 297 mm)")
                                .clicked()
                            {
                                self.project.width_mm = A4_LANDSCAPE_HEIGHT_MM;
                                self.project.height_mm = A4_LANDSCAPE_WIDTH_MM;
                                self.is_dirty = true;
                            }
                        });

                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("mm")
                            .size(12.0)
                            .color(MonakTheme::TEXT_SECONDARY),
                    );

                    ui.add_space(8.0);
                    vertical_divider(ui, 18.0);
                    ui.add_space(6.0);

                    // Element alignment actions (enabled when an element is selected)
                    let has_sel = self.selected_element_id.is_some();
                    ui.add_enabled_ui(has_sel, |ui| {
                        if icon_toolbar_btn(ui, "⇤", "Align Left", false).clicked() {
                            self.align_selected_left();
                        }
                        if icon_toolbar_btn(ui, "⇥", "Center Horizontally", false).clicked() {
                            self.center_selected_horizontally();
                        }
                        if icon_toolbar_btn(ui, "⫶", "Align Right", false).clicked() {
                            self.align_selected_right();
                        }

                        ui.add_space(4.0);
                        vertical_divider(ui, 18.0);
                        ui.add_space(4.0);

                        if icon_toolbar_btn(ui, "⊤", "Align Top", false).clicked() {
                            self.align_selected_top();
                        }
                        if icon_toolbar_btn(ui, "⊥", "Align Bottom", false).clicked() {
                            self.align_selected_bottom();
                        }
                        if icon_toolbar_btn(ui, "⫯", "Center Vertically", false).clicked() {
                            self.center_selected_vertically();
                        }

                        ui.add_space(4.0);
                        vertical_divider(ui, 18.0);
                        ui.add_space(4.0);

                        if icon_toolbar_btn(ui, "⊠", "Center on Page", false).clicked() {
                            self.center_selected_on_page();
                        }
                        if icon_toolbar_btn(ui, "⧉", "Duplicate Selected", false).clicked() {
                            self.duplicate_selected_element();
                        }
                    });

                    // CSV Live Preview switcher
                    if let Some(ref ds) = self.csv_dataset {
                        let total = ds.total_records();
                        if total > 0 {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .button("Table")
                                    .on_hover_text("Open CSV dataset table")
                                    .clicked()
                                {
                                    self.show_csv_table_window = true;
                                }

                                let mut is_previewing = self.preview_record_idx.is_some();
                                if ui
                                    .checkbox(&mut is_previewing, "Preview")
                                    .on_hover_text("Toggle live CSV placeholder replacement")
                                    .clicked()
                                {
                                    self.preview_record_idx =
                                        if is_previewing { Some(0) } else { None };
                                }

                                let current_idx = self.preview_record_idx.unwrap_or(0);
                                if ui.button("▶").on_hover_text("Next record").clicked() {
                                    self.preview_record_idx = Some((current_idx + 1) % total);
                                }
                                ui.label(
                                    RichText::new(format!("{}/{}", current_idx + 1, total))
                                        .size(11.5)
                                        .strong()
                                        .color(MonakTheme::ACCENT_GOLD),
                                );
                                if ui.button("◀").on_hover_text("Previous record").clicked() {
                                    let next_idx = if current_idx == 0 {
                                        total - 1
                                    } else {
                                        current_idx - 1
                                    };
                                    self.preview_record_idx = Some(next_idx);
                                }
                            });
                        }
                    }
                });
            });
    }

    // =========================================================================
    // 4. BOTTOM STATUS BAR
    // =========================================================================
    fn ui_status_bar(&self, ui: &mut Ui) {
        Panel::bottom("status_bar")
            .exact_size(26.0)
            .frame(
                egui::Frame::new()
                    .fill(MonakTheme::BG_WINDOW_BAR)
                    .stroke(egui::Stroke::new(1.0, MonakTheme::BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(12, 0)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new(&self.status_message)
                            .size(11.5)
                            .color(MonakTheme::TEXT_SECONDARY),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let rec_count = self
                            .csv_dataset
                            .as_ref()
                            .map(|d| d.total_records())
                            .unwrap_or(0);
                        ui.label(
                            RichText::new(format!("🗄  {} records", rec_count))
                                .size(11.5)
                                .color(MonakTheme::TEXT_SECONDARY),
                        );
                        ui.add_space(6.0);
                        ui.label(RichText::new("|").size(11.0).color(MonakTheme::BORDER_CONTROL));
                        ui.add_space(6.0);

                        ui.label(
                            RichText::new(format!(
                                "{:.0} × {:.0} mm",
                                self.project.width_mm, self.project.height_mm
                            ))
                            .size(11.5)
                            .color(MonakTheme::TEXT_SECONDARY),
                        );
                        ui.add_space(6.0);
                        ui.label(RichText::new("|").size(11.0).color(MonakTheme::BORDER_CONTROL));
                        ui.add_space(6.0);

                        ui.label(
                            RichText::new(format!("Zoom: {:.0}%", self.transform.zoom * 100.0))
                                .size(11.5)
                                .color(MonakTheme::TEXT_SECONDARY),
                        );

                        if let Some([x, y]) = self.status_hover_coord_mm {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("|")
                                    .size(11.0)
                                    .color(MonakTheme::BORDER_CONTROL),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(format!("X: {:.1} mm  Y: {:.1} mm", x, y))
                                    .size(11.5)
                                    .color(MonakTheme::TEXT_SECONDARY),
                            );
                        }
                    });
                });
            });
    }

    // =========================================================================
    // 5. LEFT VERTICAL TOOL RAIL
    // =========================================================================
    fn ui_tool_rail(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        Panel::left("tool_rail")
            .resizable(false)
            .exact_size(44.0)
            .frame(
                egui::Frame::new()
                    .fill(MonakTheme::BG_PANEL_DARK)
                    .stroke(egui::Stroke::new(1.0, MonakTheme::BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(4, 8)),
            )
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    let rail_tools = [
                        (Some(CanvasTool::Select), "➤", "Select & Resize (V)"),
                        (None, "T", "Add Text Element"),
                        (None, "🖼", "Import Background Image"),
                        (Some(CanvasTool::Hand), "✋", "Hand Pan Tool"),
                        (Some(CanvasTool::Zoom), "🔍", "Zoom Click Tool (Shift+Click to zoom out)"),
                    ];

                    for (tool_opt, glyph, tooltip) in rail_tools {
                        let selected = tool_opt.map(|t| self.active_tool == t).unwrap_or(false);
                        let (rect, resp) = ui.allocate_exact_size(
                            egui::Vec2::new(34.0, 32.0),
                            egui::Sense::click(),
                        );
                        if resp.clicked() {
                            match tool_opt {
                                Some(t) => self.active_tool = t,
                                None if glyph == "T" => {
                                    self.add_sample_text();
                                    self.active_tool = CanvasTool::Select;
                                }
                                None => {
                                    self.import_background(ctx);
                                }
                            }
                        }

                        let bg = if selected {
                            MonakTheme::BG_CONTROL_HOVER
                        } else if resp.hovered() {
                            MonakTheme::BG_CONTROL
                        } else {
                            Color32::TRANSPARENT
                        };

                        ui.painter().rect(
                            rect,
                            egui::CornerRadius::same(5),
                            bg,
                            if selected {
                                egui::Stroke::new(1.0, MonakTheme::BORDER_CONTROL)
                            } else {
                                egui::Stroke::NONE
                            },
                            egui::StrokeKind::Inside,
                        );

                        let color = if selected {
                            MonakTheme::ACCENT_GOLD
                        } else if resp.hovered() {
                            MonakTheme::TEXT_PRIMARY
                        } else {
                            MonakTheme::TEXT_SECONDARY
                        };

                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            glyph,
                            egui::FontId::proportional(15.0),
                            color,
                        );

                        resp.on_hover_text(tooltip);
                        ui.add_space(4.0);
                    }
                });
            });
    }

    // =========================================================================
    // 6. LEFT ASSETS / ELEMENTS / LAYERS DRAWER
    // =========================================================================
    fn ui_left_drawer(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        Panel::left("left_assets_drawer")
            .resizable(false)
            .exact_size(214.0)
            .frame(
                egui::Frame::new()
                    .fill(MonakTheme::BG_PANEL)
                    .stroke(egui::Stroke::new(1.0, MonakTheme::BORDER_SUBTLE))
                    .inner_margin(egui::Margin::ZERO),
            )
            .show(ui, |ui| {
                // Tab strip header
                egui::Frame::new()
                    .fill(MonakTheme::BG_PANEL_DARK)
                    .stroke(egui::Stroke::new(1.0, MonakTheme::BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            drawer_tab_btn(
                                ui,
                                "Assets",
                                self.left_tab == LeftTab::Assets,
                                || self.left_tab = LeftTab::Assets,
                            );
                            ui.add_space(10.0);
                            drawer_tab_btn(
                                ui,
                                "Elements",
                                self.left_tab == LeftTab::Elements,
                                || self.left_tab = LeftTab::Elements,
                            );
                            ui.add_space(10.0);
                            drawer_tab_btn(
                                ui,
                                "Layers",
                                self.left_tab == LeftTab::Layers,
                                || self.left_tab = LeftTab::Layers,
                            );

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let close = ui.add(
                                        egui::Button::new(
                                            RichText::new("×")
                                                .size(14.0)
                                                .color(MonakTheme::TEXT_MUTED),
                                        )
                                        .frame(false),
                                    );
                                    if close.on_hover_text("Hide drawer").clicked() {
                                        self.show_left_panel = false;
                                    }
                                },
                            );
                        });
                    });

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(12.0);
                        egui::Frame::new()
                            .inner_margin(egui::Margin::symmetric(12, 0))
                            .show(ui, |ui| match self.left_tab {
                                LeftTab::Assets => self.ui_left_assets_content(ui, ctx),
                                LeftTab::Elements => self.ui_left_elements_content(ui),
                                LeftTab::Layers => self.ui_left_layers_content(ui),
                            });
                        ui.add_space(12.0);
                    });
            });
    }

    fn ui_left_assets_content(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        // Section 1: Backgrounds
        MonakTheme::section_heading(ui, "Backgrounds");
        ui.add_space(8.0);

        ui.horizontal(|ui| {
            let (thumb_rect, resp) =
                ui.allocate_exact_size(egui::Vec2::new(136.0, 74.0), egui::Sense::click());

            if let Some(ref tex) = self.bg_texture {
                ui.painter().image(
                    tex.id(),
                    thumb_rect,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                ui.painter().rect_stroke(
                    thumb_rect,
                    egui::CornerRadius::same(6),
                    egui::Stroke::new(1.0, MonakTheme::BORDER_CONTROL),
                    egui::StrokeKind::Inside,
                );
            } else {
                draw_control_box(ui.painter(), thumb_rect);
                ui.painter().text(
                    thumb_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "No Background",
                    egui::FontId::proportional(11.5),
                    MonakTheme::TEXT_MUTED,
                );
            }

            if resp.hovered() {
                ui.painter().rect_stroke(
                    thumb_rect,
                    egui::CornerRadius::same(6),
                    egui::Stroke::new(1.5, MonakTheme::ACCENT_GOLD),
                    egui::StrokeKind::Inside,
                );
            }
            if resp
                .on_hover_text("Click to import/replace background image")
                .clicked()
            {
                self.import_background(ctx);
            }

            ui.add_space(6.0);
            if square_plus_button(ui, egui::Vec2::new(36.0, 36.0), "Import Background").clicked()
            {
                self.import_background(ctx);
            }
        });

        if let Some(ref path) = self.project.background_image_path.clone() {
            ui.add_space(6.0);
            let fname = path.file_name().and_then(|f| f.to_str()).unwrap_or("image");
            ui.horizontal(|ui| {
                MonakTheme::muted_label(ui, fname);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Remove").clicked() {
                        self.history.push_snapshot(&self.project);
                        self.is_dirty = true;
                        self.bg_texture = None;
                        self.bg_dimensions = None;
                        self.project.background_image_path = None;
                        self.status_message = "Background image removed.".to_string();
                    }
                });
            });
        }

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(10.0);

        // Section 2: Fonts
        MonakTheme::section_heading(ui, "Fonts");
        ui.add_space(8.0);

        let mut custom_font_names: Vec<String> =
            self.font_manager.loaded_fonts.keys().cloned().collect();
        custom_font_names.sort();

        ui.horizontal(|ui| {
            let (badge_rect, _) =
                ui.allocate_exact_size(egui::Vec2::new(34.0, 34.0), egui::Sense::hover());
            draw_control_box(ui.painter(), badge_rect);
            ui.painter().text(
                badge_rect.center(),
                egui::Align2::CENTER_CENTER,
                "Aa",
                egui::FontId::proportional(14.0),
                MonakTheme::TEXT_PRIMARY,
            );

            ui.add_space(6.0);
            let font_summary = if custom_font_names.is_empty() {
                "Default".to_string()
            } else {
                custom_font_names[0].clone()
            };
            ui.label(
                RichText::new(font_summary)
                    .size(12.5)
                    .color(MonakTheme::TEXT_PRIMARY),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if square_plus_button(ui, egui::Vec2::new(34.0, 34.0), "Import Font (.ttf / .otf)")
                    .clicked()
                {
                    self.import_font(ctx);
                }
            });
        });

        if !custom_font_names.is_empty() {
            ui.add_space(6.0);
            let mut remove_font_name = None;
            for font_name in &custom_font_names {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(font_name)
                            .size(11.5)
                            .color(MonakTheme::TEXT_SECONDARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button("×")
                            .on_hover_text("Remove font")
                            .clicked()
                        {
                            remove_font_name = Some(font_name.clone());
                        }
                    });
                });
            }
            if let Some(name) = remove_font_name {
                self.is_dirty = true;
                self.font_manager.remove_font(&name, ctx);
                self.status_message = format!("Removed font '{}'", name);
            }
        }

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(10.0);

        // Section 3: Recipients (CSV)
        MonakTheme::section_heading(ui, "Recipients (CSV)");
        ui.add_space(8.0);

        let rec_count = self
            .csv_dataset
            .as_ref()
            .map(|d| d.total_records())
            .unwrap_or(0);

        ui.horizontal(|ui| {
            let (badge_rect, _) =
                ui.allocate_exact_size(egui::Vec2::new(34.0, 34.0), egui::Sense::hover());
            draw_control_box(ui.painter(), badge_rect);
            ui.painter().text(
                badge_rect.center(),
                egui::Align2::CENTER_CENTER,
                "▦",
                egui::FontId::proportional(14.0),
                MonakTheme::TEXT_SECONDARY,
            );

            ui.add_space(6.0);
            ui.label(
                RichText::new(if rec_count > 0 {
                    format!("{} records", rec_count)
                } else {
                    "No CSV".to_string()
                })
                .size(12.5)
                .color(MonakTheme::TEXT_PRIMARY),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if square_plus_button(ui, egui::Vec2::new(34.0, 34.0), "Import CSV Dataset")
                    .clicked()
                {
                    self.import_csv();
                }
            });
        });

        if self.csv_dataset.is_some() {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.small_button("Table").clicked() {
                    self.show_csv_table_window = true;
                }
                if ui.small_button("Validate").clicked() {
                    self.validate_current_dataset();
                }
                if ui.small_button("Clear").clicked() {
                    self.csv_dataset = None;
                    self.preview_record_idx = None;
                    self.validation_summary = None;
                    self.status_message = "Cleared CSV dataset.".to_string();
                }
            });
            if let Some(ref summary) = self.validation_summary {
                ui.add_space(4.0);
                ui.label(RichText::new(summary).size(11.0));
            }
        }
    }

    fn ui_left_elements_content(&mut self, ui: &mut Ui) {
        MonakTheme::section_heading(ui, "Add Elements");
        ui.add_space(8.0);
        if ui
            .button("+ Add Text Element")
            .on_hover_text("Insert a new text element onto the certificate")
            .clicked()
        {
            self.add_sample_text();
        }
        ui.add_space(6.0);
        if self.selected_element_id.is_some() {
            if ui.button("Duplicate Selected").clicked() {
                self.duplicate_selected_element();
            }
            if ui.button("Center on Page").clicked() {
                self.center_selected_on_page();
            }
        }
    }

    fn ui_left_layers_content(&mut self, ui: &mut Ui) {
        MonakTheme::section_heading(ui, &format!("Layers ({})", self.project.elements.len()));
        ui.add_space(8.0);

        if self.project.elements.is_empty() {
            MonakTheme::muted_label(ui, "No elements on canvas yet.");
            return;
        }

        let mut delete_id = None;
        for elem in &mut self.project.elements {
            let is_sel = self.selected_element_id == Some(elem.id);
            ui.horizontal(|ui| {
                let eye_label = if elem.is_visible { "👁" } else { "🚫" };
                if ui
                    .small_button(eye_label)
                    .on_hover_text("Toggle visibility")
                    .clicked()
                {
                    elem.is_visible = !elem.is_visible;
                    self.is_dirty = true;
                }
                if ui.selectable_label(is_sel, &elem.name).clicked() {
                    self.selected_element_id = Some(elem.id);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("🗑")
                        .on_hover_text("Delete element")
                        .clicked()
                    {
                        delete_id = Some(elem.id);
                    }
                });
            });
        }
        if let Some(del_id) = delete_id {
            self.history.push_snapshot(&self.project);
            self.is_dirty = true;
            self.project.remove_element(&del_id);
            if self.selected_element_id == Some(del_id) {
                self.selected_element_id = None;
            }
        }
    }
}

impl eframe::App for CertificateStudioApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // Poll active background export job
        let mut export_progress_snapshot: Option<(usize, usize)> = None;
        let mut finished_job = false;
        if let Some(ref job) = self.active_export_job {
            if let Ok(mut guard) = job.state.lock() {
                if guard.is_finished {
                    finished_job = true;
                    match guard.result.take() {
                        Some(Ok(progress)) => {
                            let count = progress.generated_files.len();
                            let fail_count = progress.failures.len();
                            self.status_message = if progress.cancelled {
                                format!(
                                    "Export cancelled after {} / {} certificate(s) ({} file(s) saved).",
                                    progress.completed, progress.total, count
                                )
                            } else if fail_count == 0 {
                                format!("Exported {} file(s) successfully.", count)
                            } else {
                                format!(
                                    "Exported {} file(s) with {} failure(s).",
                                    count, fail_count
                                )
                            };
                            self.last_batch_result = Some(progress);
                        }
                        Some(Err(err)) => {
                            self.status_message = format!("Export failed: {}", err);
                        }
                        None => {}
                    }
                } else {
                    export_progress_snapshot = Some((guard.completed, guard.total));
                    self.status_message = format!(
                        "Exporting: {} / {} certificates...",
                        guard.completed, guard.total
                    );
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
            }
        }
        if finished_job {
            self.active_export_job = None;
        }

        // Intercept native window close (X) when there are unsaved changes
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close_now && self.is_dirty {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending_unsaved_action = Some(PendingAction::CloseApp);
        }

        // Centralized keyboard shortcut handler
        let modal_blocking = self.pending_unsaved_action.is_some();
        if let Some(action) = poll_shortcut(&ctx, modal_blocking) {
            self.handle_shortcut_action(action, &ctx);
        }

        // --- 1. Custom Frameless Window Title Bar ---
        self.ui_window_title_bar(ui, &ctx);

        // --- 2. Primary Action Bar ---
        self.ui_primary_action_bar(ui, &ctx);

        // --- 3. Secondary Context Toolbar ---
        self.ui_context_toolbar(ui);

        // --- 4. Bottom Status Bar ---
        self.ui_status_bar(ui);

        // --- 5. Left Vertical Tool Rail ---
        self.ui_tool_rail(ui, &ctx);

        // --- 6. Left Assets / Elements / Layers Drawer ---
        if self.show_left_panel {
            self.ui_left_drawer(ui, &ctx);
        }

        // --- 7. Right Properties / Appearance / Data Inspector ---
        if self.show_right_panel {
            Panel::right("right_inspector")
                .resizable(false)
                .exact_size(248.0)
                .frame(
                    egui::Frame::new()
                        .fill(MonakTheme::BG_PANEL)
                        .stroke(egui::Stroke::new(1.0, MonakTheme::BORDER_SUBTLE))
                        .inner_margin(egui::Margin::ZERO),
                )
                .show(ui, |ui| {
                    let available_fonts = self.font_manager.available_fonts();
                    let available_csv_cols = self
                        .csv_dataset
                        .as_ref()
                        .map(|d| d.headers.clone())
                        .unwrap_or_default();

                    let insp = PropertiesPanel::show(
                        ui,
                        &mut self.right_tab,
                        &mut self.project,
                        &mut self.selected_element_id,
                        &mut self.transform,
                        &available_fonts,
                        &available_csv_cols,
                    );
                    if insp.project_modified {
                        self.is_dirty = true;
                    }
                    if insp.fit_requested {
                        self.auto_fit = true;
                    }
                    if insp.actual_size_requested {
                        self.auto_fit = false;
                        self.transform.zoom = 1.0;
                        self.transform.pan = egui::Vec2::ZERO;
                    }
                    if insp.manual_zoom_changed {
                        self.auto_fit = false;
                    }
                });
        }

        // --- 8. Center Rulers + Certificate Design Canvas ---
        CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(MonakTheme::BG_CANVAS_VOID)
                    .inner_margin(egui::Margin::ZERO),
            )
            .show(ui, |ui| {
                if self.auto_fit {
                    let stage = CertificateCanvas::stage_rect_for(ui.available_rect_before_wrap());
                    self.transform.fit_to_viewport(
                        stage,
                        self.project.width_mm,
                        self.project.height_mm,
                    );
                }

                let active_record = self.current_preview_record();

                let canvas_res = CertificateCanvas::show(
                    ui,
                    &mut self.project,
                    self.bg_texture.as_ref(),
                    &mut self.transform,
                    &mut self.selected_element_id,
                    &mut self.interaction_mode,
                    &mut self.history,
                    active_record.as_ref(),
                    &mut self.status_hover_coord_mm,
                    self.active_tool,
                );

                if canvas_res.manual_view_changed {
                    self.auto_fit = false;
                }
                if canvas_res.project_modified {
                    self.is_dirty = true;
                }
            });

        // --- 6. CSV Data Table Modal Window ---
        if self.show_csv_table_window {
            let mut is_open = self.show_csv_table_window;
            let ds_opt = self.csv_dataset.clone();

            Window::new("CSV Dataset Preview")
                .open(&mut is_open)
                .default_size([700.0, 400.0])
                .show(&ctx, |ui| {
                    if let Some(ref ds) = ds_opt {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("File: {}", ds.filename)).strong());
                            ui.label(format!("({} records, {} columns)", ds.total_records(), ds.headers.len()));
                        });
                        ui.separator();

                        egui::ScrollArea::both().show(ui, |ui| {
                            egui::Grid::new("csv_preview_grid")
                                .striped(true)
                                .spacing([12.0, 6.0])
                                .show(ui, |ui| {
                                    ui.label(RichText::new("#").strong());
                                    for h in &ds.headers {
                                        ui.label(RichText::new(h).strong().color(Color32::from_rgb(120, 180, 240)));
                                    }
                                    ui.end_row();

                                    for (i, row) in ds.rows.iter().enumerate() {
                                        let is_current = self.preview_record_idx == Some(i);
                                        let num_label = if is_current {
                                            RichText::new(format!("▶ {}", i + 1)).strong().color(Color32::from_rgb(100, 220, 100))
                                        } else {
                                            RichText::new(format!("{}", i + 1)).color(Color32::from_gray(160))
                                        };

                                        if ui.selectable_label(is_current, num_label).on_hover_text("Click to preview on canvas").clicked() {
                                            self.preview_record_idx = Some(i);
                                        }

                                        for cell in row {
                                            ui.label(cell);
                                        }
                                        ui.end_row();
                                    }
                                });
                        });
                    }
                });
            self.show_csv_table_window = is_open;
        }

        // --- 7. Batch Export Modal Window ---
        if self.show_export_window {
            let mut is_open = self.show_export_window;
            let mut trigger_export = false;
            let mut trigger_browse = false;

            let record_count = self
                .csv_dataset
                .as_ref()
                .map(|d| d.total_records())
                .unwrap_or(0);
            let csv_headers = self
                .csv_dataset
                .as_ref()
                .map(|d| d.headers.clone())
                .unwrap_or_default();

            Window::new("Export Certificates")
                .open(&mut is_open)
                .default_size([420.0, 360.0])
                .resizable(false)
                .show(&ctx, |ui| {
                    if record_count > 0 {
                        ui.label(
                            RichText::new(format!(
                                "Bulk mode: {} CSV record(s) will be exported.",
                                record_count
                            ))
                            .strong()
                            .color(Color32::from_rgb(120, 200, 120)),
                        );
                    } else {
                        ui.label(
                            RichText::new("Template mode: no CSV loaded (exports 1 template certificate).")
                                .italics()
                                .color(Color32::from_gray(170)),
                        );
                    }

                    ui.add_space(6.0);
                    ui.separator();
                    ui.label(RichText::new("Output Formats").strong());
                    ui.checkbox(&mut self.export_png_enabled, "PNG Images (Individual)");
                    ui.checkbox(&mut self.export_individual_pdf_enabled, "PDF Documents (Individual)");
                    ui.checkbox(&mut self.export_combined_pdf_enabled, "Combined Multi-Page PDF");

                    if self.export_png_enabled {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("PNG DPI:");
                            egui::ComboBox::from_id_salt("export_dpi_combo")
                                .selected_text(format!("{:.0} DPI", self.export_dpi))
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut self.export_dpi, 96.0, "96 DPI (Screen)");
                                    ui.selectable_value(&mut self.export_dpi, 150.0, "150 DPI (Draft Print)");
                                    ui.selectable_value(&mut self.export_dpi, 300.0, "300 DPI (Standard Print)");
                                    ui.selectable_value(&mut self.export_dpi, 600.0, "600 DPI (High Res)");
                                });
                        });
                    }

                    if !csv_headers.is_empty() {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Filename Field:");
                            let selected_label = self
                                .export_filename_field
                                .as_deref()
                                .unwrap_or("Default (certificate_001)");
                            egui::ComboBox::from_id_salt("export_filename_field_combo")
                                .selected_text(selected_label)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut self.export_filename_field,
                                        None,
                                        "Default (certificate_001)",
                                    );
                                    for h in &csv_headers {
                                        ui.selectable_value(
                                            &mut self.export_filename_field,
                                            Some(h.clone()),
                                            h,
                                        );
                                    }
                                });
                        });
                    }

                    ui.add_space(6.0);
                    ui.separator();
                    ui.label(RichText::new("Destination Folder").strong());
                    ui.horizontal(|ui| {
                        let folder_text = self
                            .export_output_dir
                            .as_ref()
                            .and_then(|p| p.to_str())
                            .unwrap_or("Not selected (will prompt on export)");
                        ui.label(RichText::new(folder_text).size(11.0).color(Color32::from_gray(180)));
                        if ui.button("Browse...").clicked() {
                            trigger_browse = true;
                        }
                    });

                    ui.checkbox(&mut self.export_overwrite, "Overwrite existing files");

                    ui.add_space(8.0);
                    let is_exporting = export_progress_snapshot.is_some();
                    let any_format = self.export_png_enabled
                        || self.export_individual_pdf_enabled
                        || self.export_combined_pdf_enabled;

                    if let Some((completed, total)) = export_progress_snapshot {
                        let fraction = if total > 0 {
                            completed as f32 / total as f32
                        } else {
                            0.0
                        };
                        ui.add(
                            egui::ProgressBar::new(fraction)
                                .text(format!("{} / {} certificates", completed, total))
                                .animate(true),
                        );
                        ui.add_space(4.0);
                        if ui.button("⏹ Cancel Export").clicked() {
                            if let Some(ref job) = self.active_export_job {
                                job.cancel();
                            }
                        }
                    } else {
                        ui.add_enabled_ui(any_format && !is_exporting, |ui| {
                            if ui.button("🚀 Generate Certificates").clicked() {
                                trigger_export = true;
                            }
                        });
                    }

                    if let Some(ref res) = self.last_batch_result {
                        ui.add_space(8.0);
                        ui.separator();
                        let summary_text = if res.cancelled {
                            format!(
                                "Cancelled ({} / {}): {} file(s) saved, {} failure(s).",
                                res.completed,
                                res.total,
                                res.generated_files.len(),
                                res.failures.len()
                            )
                        } else {
                            format!(
                                "Last run: {} file(s) generated, {} failure(s).",
                                res.generated_files.len(),
                                res.failures.len()
                            )
                        };
                        ui.label(RichText::new(summary_text).strong());
                        if !res.failures.is_empty() {
                            egui::ScrollArea::vertical().max_height(80.0).show(ui, |ui| {
                                for (row, err) in &res.failures {
                                    ui.label(
                                        RichText::new(format!("Row {}: {}", row, err))
                                            .size(11.0)
                                            .color(Color32::from_rgb(240, 110, 110)),
                                    );
                                }
                            });
                        }
                    }
                });

            self.show_export_window = is_open;
            if trigger_browse {
                self.pick_export_folder();
            }
            if trigger_export {
                self.run_export(&ctx);
            }
        }

        // --- 8. Unsaved Changes Confirmation Modal ---
        self.show_unsaved_changes_modal(&ctx);
    }
}
