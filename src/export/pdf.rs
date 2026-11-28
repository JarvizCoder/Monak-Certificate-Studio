//! PDF rendering and export pipeline using printpdf 0.12.

use std::collections::HashMap;
use std::path::PathBuf;
use anyhow::{Context, Result};
use printpdf::{
    BuiltinFont, Color, FontId, Mm, Op, ParsedFont, PdfDocument, PdfFontHandle, PdfPage,
    PdfSaveOptions, Point, Pt, Px, RawImage, Rgb, TextItem, XObjectId, XObjectTransform,
};

use crate::data::field_mapping::resolve_text_for_record;
use crate::export::png::build_output_path;
use crate::model::element::{TextAlignment, TextElement};
use crate::model::project::CertificateProject;
use crate::render::layout::mm_to_pt;

/// PDF export result for a single file (single certificate or combined multi-page).
#[derive(Debug)]
pub struct PdfExportResult {
    pub output_path: PathBuf,
    pub page_count: usize,
    pub record_idx: Option<usize>,
}

/// Options for PDF export.
#[derive(Debug, Clone)]
pub struct PdfExportOptions {
    pub output_dir: PathBuf,
    pub overwrite: bool,
}

impl Default for PdfExportOptions {
    fn default() -> Self {
        Self {
            output_dir: PathBuf::from("."),
            overwrite: false,
        }
    }
}

/// Prepared document-level resources (background XObject + embedded fonts)
/// shared across all pages of a PDF document.
struct PdfResourceCache {
    bg_xobject: Option<(XObjectId, usize, usize)>,
    font_handles: HashMap<String, PdfFontHandle>,
    default_font: PdfFontHandle,
    fontdue_fonts: HashMap<String, fontdue::Font>,
    default_fontdue: Option<fontdue::Font>,
}

impl PdfResourceCache {
    fn prepare(
        doc: &mut PdfDocument,
        background_bytes: Option<&[u8]>,
        font_data: &HashMap<String, Vec<u8>>,
    ) -> Result<Self> {
        let mut warnings = Vec::new();

        // 1. Register background image XObject once
        let bg_xobject = if let Some(bytes) = background_bytes {
            let raw_image = RawImage::decode_from_bytes(bytes, &mut warnings)
                .map_err(|e| anyhow::anyhow!("Failed to decode background image for PDF: {}", e))?;
            let w = raw_image.width;
            let h = raw_image.height;
            let id = doc.add_image(&raw_image);
            Some((id, w, h))
        } else {
            None
        };

        // 2. Register default fallback font (egui's built-in Ubuntu-Light or BuiltinFont::Helvetica)
        let default_bytes = eframe::egui::FontDefinitions::default()
            .font_data
            .get("Ubuntu-Light")
            .map(|fd| (*fd.font).as_ref().to_vec())
            .unwrap_or_default();

        let mut font_warnings = Vec::new();
        let default_font = if !default_bytes.is_empty() {
            if let Some(parsed) = ParsedFont::from_bytes(&default_bytes, 0, &mut font_warnings) {
                PdfFontHandle::External(doc.add_font(&parsed))
            } else {
                PdfFontHandle::Builtin(BuiltinFont::Helvetica)
            }
        } else {
            PdfFontHandle::Builtin(BuiltinFont::Helvetica)
        };

        let default_fontdue = if !default_bytes.is_empty() {
            fontdue::Font::from_bytes(default_bytes.as_slice(), fontdue::FontSettings::default()).ok()
        } else {
            None
        };

        // 3. Register all custom fonts
        let mut font_handles = HashMap::new();
        let mut fontdue_fonts = HashMap::new();
        for (name, bytes) in font_data {
            if bytes.is_empty() {
                continue;
            }
            let mut fw = Vec::new();
            if let Some(parsed) = ParsedFont::from_bytes(bytes, 0, &mut fw) {
                let fid: FontId = doc.add_font(&parsed);
                font_handles.insert(name.clone(), PdfFontHandle::External(fid));
            }
            if let Ok(fd_font) =
                fontdue::Font::from_bytes(bytes.as_slice(), fontdue::FontSettings::default())
            {
                fontdue_fonts.insert(name.clone(), fd_font);
            }
        }

        Ok(Self {
            bg_xobject,
            font_handles,
            default_font,
            fontdue_fonts,
            default_fontdue,
        })
    }

    fn font_handle_for(&self, element: &TextElement) -> PdfFontHandle {
        if element.font_family != "Default" {
            if let Some(handle) = self.font_handles.get(&element.font_family) {
                return handle.clone();
            }
        }
        self.default_font.clone()
    }

    fn measure_text_width_pt(&self, element: &TextElement, text: &str) -> f32 {
        let font_opt = if element.font_family != "Default" {
            self.fontdue_fonts
                .get(&element.font_family)
                .or(self.default_fontdue.as_ref())
        } else {
            self.default_fontdue.as_ref()
        };

        if let Some(font) = font_opt {
            // At 72 DPI, 1 pt == 1 px
            text.chars()
                .map(|c| font.metrics(c, element.font_size_pt).advance_width)
                .sum()
        } else {
            // Rough fallback estimate
            text.chars().count() as f32 * element.font_size_pt * 0.5
        }
    }
}

/// Build PDF page operations for one certificate record.
fn build_page_for_record(
    project: &CertificateProject,
    resources: &PdfResourceCache,
    record: Option<&HashMap<String, String>>,
) -> PdfPage {
    let mut ops = Vec::new();
    let page_w_pt = mm_to_pt(project.width_mm);
    let page_h_pt = mm_to_pt(project.height_mm);

    // 1. Background image (stretch-fit to page dimensions)
    if let Some((ref img_id, img_w_px, img_h_px)) = resources.bg_xobject {
        let base_dpi = 300.0_f32;
        let unscaled_w_pt = Px(img_w_px).into_pt(base_dpi).0;
        let unscaled_h_pt = Px(img_h_px).into_pt(base_dpi).0;
        let scale_x = if unscaled_w_pt > 0.0 {
            page_w_pt / unscaled_w_pt
        } else {
            1.0
        };
        let scale_y = if unscaled_h_pt > 0.0 {
            page_h_pt / unscaled_h_pt
        } else {
            1.0
        };

        ops.push(Op::UseXobject {
            id: img_id.clone(),
            transform: XObjectTransform {
                translate_x: Some(Pt(0.0)),
                translate_y: Some(Pt(0.0)),
                rotate: None,
                scale_x: Some(scale_x),
                scale_y: Some(scale_y),
                dpi: Some(base_dpi),
                no_auto_scale: false,
            },
        });
    }

    // 2. Render each visible text element
    for element in &project.elements {
        if !element.is_visible {
            continue;
        }

        let display_text = if let Some(rec) = record {
            resolve_text_for_record(&element.text, element.field_key.as_deref(), rec)
        } else {
            element.text.clone()
        };

        if display_text.trim().is_empty() {
            continue;
        }

        let font_handle = resources.font_handle_for(element);
        let text_width_pt = resources.measure_text_width_pt(element, &display_text);

        let elem_x_pt = mm_to_pt(element.pos_mm[0]);
        let elem_w_pt = mm_to_pt(element.size_mm[0]);
        let x_pt = match element.alignment {
            TextAlignment::Left => elem_x_pt + 2.0,
            TextAlignment::Center => elem_x_pt + (elem_w_pt - text_width_pt) * 0.5,
            TextAlignment::Right => elem_x_pt + elem_w_pt - text_width_pt - 2.0,
        };

        // Convert top-down mm box center to bottom-up PDF baseline pt
        let elem_center_from_top_mm = element.pos_mm[1] + element.size_mm[1] * 0.5;
        let elem_center_from_bottom_pt = mm_to_pt(project.height_mm - elem_center_from_top_mm);
        let baseline_y_pt = elem_center_from_bottom_pt - (element.font_size_pt * 0.35);

        let r = element.color_rgba[0] as f32 / 255.0;
        let g = element.color_rgba[1] as f32 / 255.0;
        let b = element.color_rgba[2] as f32 / 255.0;

        ops.push(Op::StartTextSection);
        ops.push(Op::SetFont {
            font: font_handle,
            size: Pt(element.font_size_pt),
        });
        ops.push(Op::SetFillColor {
            col: Color::Rgb(Rgb::new(r, g, b, None)),
        });
        ops.push(Op::SetTextCursor {
            pos: Point {
                x: Pt(x_pt),
                y: Pt(baseline_y_pt),
            },
        });
        ops.push(Op::ShowText {
            items: vec![TextItem::Text(display_text)],
        });
        ops.push(Op::EndTextSection);
    }

    PdfPage::new(Mm(project.width_mm), Mm(project.height_mm), ops)
}

/// Export a single certificate as a PDF file.
pub fn export_single_pdf(
    project: &CertificateProject,
    background_bytes: Option<&[u8]>,
    font_data: &HashMap<String, Vec<u8>>,
    record: Option<&HashMap<String, String>>,
    record_idx: Option<usize>,
    options: &PdfExportOptions,
    base_filename: &str,
) -> Result<PdfExportResult> {
    let mut doc = PdfDocument::new(&project.name);
    let resources = PdfResourceCache::prepare(&mut doc, background_bytes, font_data)?;
    let page = build_page_for_record(project, &resources, record);
    doc.with_pages(vec![page]);

    let mut save_warnings = Vec::new();
    let pdf_bytes = doc.save(&PdfSaveOptions::default(), &mut save_warnings);

    let output_path = build_output_path(&options.output_dir, base_filename, "pdf", options.overwrite);
    std::fs::write(&output_path, &pdf_bytes)
        .with_context(|| format!("Failed to save PDF to {:?}", output_path))?;

    Ok(PdfExportResult {
        output_path,
        page_count: 1,
        record_idx,
    })
}

/// Export multiple certificates into a single combined multi-page PDF file.
pub fn export_combined_pdf(
    project: &CertificateProject,
    background_bytes: Option<&[u8]>,
    font_data: &HashMap<String, Vec<u8>>,
    records: &[HashMap<String, String>],
    options: &PdfExportOptions,
    base_filename: &str,
) -> Result<PdfExportResult> {
    let mut doc = PdfDocument::new(&project.name);
    let resources = PdfResourceCache::prepare(&mut doc, background_bytes, font_data)?;

    let pages: Vec<PdfPage> = if records.is_empty() {
        vec![build_page_for_record(project, &resources, None)]
    } else {
        records
            .iter()
            .map(|rec| build_page_for_record(project, &resources, Some(rec)))
            .collect()
    };
    let page_count = pages.len();
    doc.with_pages(pages);

    let mut save_warnings = Vec::new();
    let pdf_bytes = doc.save(&PdfSaveOptions::default(), &mut save_warnings);

    let output_path = build_output_path(&options.output_dir, base_filename, "pdf", options.overwrite);
    std::fs::write(&output_path, &pdf_bytes)
        .with_context(|| format!("Failed to save combined PDF to {:?}", output_path))?;

    Ok(PdfExportResult {
        output_path,
        page_count,
        record_idx: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_export_single_blank_pdf() {
        let mut project = CertificateProject::default();
        project.add_element(TextElement::new_default(
            "Title",
            "Certificate of Completion",
            [20.0, 40.0],
        ));

        let temp_dir = std::env::temp_dir().join("cert_studio_pdf_test");
        std::fs::create_dir_all(&temp_dir).unwrap();
        let opts = PdfExportOptions {
            output_dir: temp_dir.clone(),
            overwrite: true,
        };

        let result = export_single_pdf(
            &project,
            None,
            &HashMap::new(),
            None,
            None,
            &opts,
            "test_single_cert",
        )
        .expect("PDF export should succeed");

        assert!(result.output_path.exists());
        let bytes = std::fs::read(&result.output_path).unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
        assert_eq!(result.page_count, 1);

        let _ = std::fs::remove_file(&result.output_path);
    }
}
