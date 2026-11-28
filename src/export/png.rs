use std::collections::HashMap;
use std::path::{Path, PathBuf};
use anyhow::{Context, Result};
use image::{ImageBuffer, Rgba, RgbaImage};

use crate::data::field_mapping::resolve_text_for_record;
use crate::model::element::TextElement;
use crate::model::project::CertificateProject;
use crate::render::layout::mm_to_px;

/// PNG export result for a single certificate.
#[derive(Debug)]
pub struct PngExportResult {
    pub output_path: PathBuf,
    pub record_idx: Option<usize>,
    pub width_px: u32,
    pub height_px: u32,
}

/// Options for PNG export.
#[derive(Debug, Clone)]
pub struct PngExportOptions {
    /// Output DPI resolution (96=screen, 150=low-res print, 300=standard print, 600=high-res)
    pub dpi: f32,
    /// Output directory
    pub output_dir: PathBuf,
    /// Filename sanitization prefix
    pub filename_prefix: String,
    /// Overwrite existing files without warning
    pub overwrite: bool,
}

impl Default for PngExportOptions {
    fn default() -> Self {
        Self {
            dpi: 300.0,
            output_dir: PathBuf::from("."),
            filename_prefix: "certificate".to_string(),
            overwrite: false,
        }
    }
}

/// Sanitize a filename: replace spaces, remove special chars
pub fn sanitize_filename(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' | '.' => c,
            ' ' => '_',
            _ => '-',
        })
        .collect();
    // Remove consecutive dashes
    let mut result = String::new();
    let mut prev_dash = false;
    for c in safe.chars() {
        if c == '-' || c == '_' {
            if !prev_dash {
                result.push(c);
            }
            prev_dash = true;
        } else {
            prev_dash = false;
            result.push(c);
        }
    }
    result.trim_matches(|c| c == '-' || c == '_').to_string()
}

/// Build an output filename that doesn't collide with existing files.
pub fn build_output_path(dir: &Path, base_name: &str, ext: &str, overwrite: bool) -> PathBuf {
    let sanitized = sanitize_filename(base_name);
    let candidate = dir.join(format!("{}.{}", sanitized, ext));
    if overwrite || !candidate.exists() {
        return candidate;
    }

    // Append counter suffix to avoid overwrite
    for i in 1..=9999 {
        let versioned = dir.join(format!("{}_{}.{}", sanitized, i, ext));
        if !versioned.exists() {
            return versioned;
        }
    }
    candidate // Fallback (shouldn't reach here)
}

/// Pre-decoded and pre-resized PNG rendering resources shared across a batch export.
/// Decoding/resizing the background image and parsing fonts once avoids redundant
/// CPU work and repeated full-resolution memory allocations for each participant.
pub struct PreparedPngResources {
    pub dpi: f32,
    pub width_px: u32,
    pub height_px: u32,
    /// Pre-composited white backdrop + resized background image (if any).
    pub base_canvas: RgbaImage,
    pub fonts: HashMap<String, fontdue::Font>,
    pub default_font: fontdue::Font,
}

impl PreparedPngResources {
    pub fn prepare(
        project: &CertificateProject,
        background_bytes: Option<&[u8]>,
        font_data: &HashMap<String, Vec<u8>>,
        dpi: f32,
    ) -> Result<Self> {
        let width_px = mm_to_px(project.width_mm, dpi).round() as u32;
        let height_px = mm_to_px(project.height_mm, dpi).round() as u32;

        let mut base_canvas: RgbaImage =
            ImageBuffer::from_pixel(width_px, height_px, Rgba([255, 255, 255, 255]));

        if let Some(bytes) = background_bytes {
            let bg_img = image::load_from_memory(bytes)
                .context("Failed to decode background image for PNG export")?
                .to_rgba8();

            if bg_img.width() == width_px && bg_img.height() == height_px {
                image::imageops::overlay(&mut base_canvas, &bg_img, 0, 0);
            } else {
                let bg_resized = image::imageops::resize(
                    &bg_img,
                    width_px,
                    height_px,
                    image::imageops::FilterType::Lanczos3,
                );
                image::imageops::overlay(&mut base_canvas, &bg_resized, 0, 0);
                // `bg_resized` is dropped here
            }
            // `bg_img` is dropped here
        }

        let default_bytes = default_fallback_font_bytes();
        let default_font = fontdue::Font::from_bytes(
            default_bytes.as_slice(),
            fontdue::FontSettings::default(),
        )
        .map_err(|e| anyhow::anyhow!("Failed to load default fallback font: {}", e))?;

        let mut fonts = HashMap::new();
        for (name, bytes) in font_data {
            if bytes.is_empty() {
                continue;
            }
            if let Ok(parsed) =
                fontdue::Font::from_bytes(bytes.as_slice(), fontdue::FontSettings::default())
            {
                fonts.insert(name.clone(), parsed);
            }
        }

        Ok(Self {
            dpi,
            width_px,
            height_px,
            base_canvas,
            fonts,
            default_font,
        })
    }

    fn font_for_element(&self, element: &TextElement) -> &fontdue::Font {
        if element.font_family != "Default" {
            if let Some(font) = self.fonts.get(&element.font_family) {
                return font;
            }
        }
        &self.default_font
    }
}

/// Render a single certificate as an RGBA image using pre-prepared resources.
pub fn render_certificate_with_resources(
    project: &CertificateProject,
    resources: &PreparedPngResources,
    record: Option<&HashMap<String, String>>,
) -> Result<RgbaImage> {
    let mut canvas = resources.base_canvas.clone();
    let dpi = resources.dpi;

    for element in &project.elements {
        if !element.is_visible {
            continue;
        }

        let display_text = if let Some(rec) = record {
            resolve_text_for_record(&element.text, element.field_key.as_deref(), rec)
        } else {
            element.text.clone()
        };

        if display_text.is_empty() || display_text.trim().is_empty() {
            continue;
        }

        let font = resources.font_for_element(element);
        let font_size_px = (element.font_size_pt * dpi / 72.0).max(6.0);

        let elem_x_px = mm_to_px(element.pos_mm[0], dpi) as i64;
        let elem_y_px = mm_to_px(element.pos_mm[1], dpi) as i64;
        let elem_w_px = mm_to_px(element.size_mm[0], dpi) as u32;

        render_text_onto_canvas(
            &mut canvas,
            &display_text,
            font,
            font_size_px,
            elem_x_px,
            elem_y_px,
            elem_w_px,
            element.color_rgba,
            &element.alignment,
        );
    }

    Ok(canvas)
}

/// Render a single certificate as a PNG image in memory.
/// Returns an RGBA image buffer.
pub fn render_certificate_to_rgba(
    project: &CertificateProject,
    background_bytes: Option<&[u8]>,
    font_data: &HashMap<String, Vec<u8>>,
    record: Option<&HashMap<String, String>>,
    dpi: f32,
) -> Result<RgbaImage> {
    let resources = PreparedPngResources::prepare(project, background_bytes, font_data, dpi)?;
    render_certificate_with_resources(project, &resources, record)
}

/// Render text string onto an RGBA image canvas using fontdue glyph rasterization.
#[allow(clippy::too_many_arguments)]
fn render_text_onto_canvas(
    canvas: &mut RgbaImage,
    text: &str,
    font: &fontdue::Font,
    font_size_px: f32,
    elem_x: i64,
    elem_y: i64,
    elem_w_px: u32,
    color_rgba: [u8; 4],
    alignment: &crate::model::element::TextAlignment,
) {
    use crate::model::element::TextAlignment;

    // Measure line width for alignment
    let glyphs: Vec<(char, fontdue::Metrics, Vec<u8>)> = text
        .chars()
        .map(|c| {
            let (metrics, bitmap) = font.rasterize(c, font_size_px);
            (c, metrics, bitmap)
        })
        .collect();

    let total_width: i32 = glyphs.iter().map(|(_, m, _)| m.advance_width as i32).sum();
    let line_height = font_size_px as i64;

    let start_x: i64 = match alignment {
        TextAlignment::Left => elem_x,
        TextAlignment::Center => elem_x + (elem_w_px as i64 / 2) - (total_width as i64 / 2),
        TextAlignment::Right => elem_x + elem_w_px as i64 - total_width as i64,
    };

    let baseline_y = elem_y + line_height;

    let mut cursor_x = start_x;

    for (_, metrics, bitmap) in &glyphs {
        let glyph_x = cursor_x + metrics.xmin as i64;
        let glyph_y = baseline_y - metrics.ymin as i64 - metrics.height as i64;

        for gy in 0..metrics.height {
            for gx in 0..metrics.width {
                let alpha = bitmap[gy * metrics.width + gx];
                if alpha == 0 {
                    cursor_x += 0; // no-op, avoid dead_code warning
                    continue;
                }

                let px = glyph_x + gx as i64;
                let py = glyph_y + gy as i64;

                if px < 0 || py < 0 || px >= canvas.width() as i64 || py >= canvas.height() as i64 {
                    continue;
                }

                let existing = canvas.get_pixel(px as u32, py as u32);
                let blended = blend_pixel(existing, color_rgba, alpha);
                canvas.put_pixel(px as u32, py as u32, blended);
            }
        }

        cursor_x += metrics.advance_width as i64;
    }
}

/// Alpha-blend a source color onto an existing destination pixel.
fn blend_pixel(dst: &Rgba<u8>, src_color: [u8; 4], src_alpha: u8) -> Rgba<u8> {
    let a = src_alpha as f32 / 255.0;
    let inv_a = 1.0 - a;

    let r = (src_color[0] as f32 * a + dst[0] as f32 * inv_a) as u8;
    let g = (src_color[1] as f32 * a + dst[1] as f32 * inv_a) as u8;
    let b = (src_color[2] as f32 * a + dst[2] as f32 * inv_a) as u8;

    Rgba([r, g, b, 255])
}

/// Retrieve egui's built-in Ubuntu Light font bytes as a fallback.
fn default_fallback_font_bytes() -> Vec<u8> {
    eframe::egui::FontDefinitions::default()
        .font_data
        .get("Ubuntu-Light")
        .map(|fd| (*fd.font).as_ref().to_vec())
        .unwrap_or_default()
}

/// Export a single PNG using pre-prepared resources (for fast batch export).
pub fn export_single_png_with_resources(
    project: &CertificateProject,
    resources: &PreparedPngResources,
    record: Option<&HashMap<String, String>>,
    record_idx: Option<usize>,
    options: &PngExportOptions,
    base_filename: &str,
) -> Result<PngExportResult> {
    let canvas = render_certificate_with_resources(project, resources, record)?;
    let width_px = canvas.width();
    let height_px = canvas.height();

    let output_path = build_output_path(&options.output_dir, base_filename, "png", options.overwrite);
    canvas
        .save(&output_path)
        .with_context(|| format!("Failed to save PNG to {:?}", output_path))?;

    Ok(PngExportResult {
        output_path,
        record_idx,
        width_px,
        height_px,
    })
}

/// Export a single PNG for a given record (or no record = template mode).
pub fn export_single_png(
    project: &CertificateProject,
    background_bytes: Option<&[u8]>,
    font_data: &HashMap<String, Vec<u8>>,
    record: Option<&HashMap<String, String>>,
    record_idx: Option<usize>,
    options: &PngExportOptions,
    base_filename: &str,
) -> Result<PngExportResult> {
    let resources = PreparedPngResources::prepare(project, background_bytes, font_data, options.dpi)?;
    export_single_png_with_resources(project, &resources, record, record_idx, options, base_filename)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_filename() {
        assert_eq!(sanitize_filename("Aarav Patil"), "Aarav_Patil");
        assert_eq!(sanitize_filename("Hello/World<>"), "Hello-World");
        assert_eq!(sanitize_filename("  test  "), "test");
    }

    #[test]
    fn test_render_certificate_to_rgba_dimensions() {
        let mut project = CertificateProject::default();
        project.add_element(TextElement::new_default(
            "Title",
            "Hello Certificate",
            [10.0, 20.0],
        ));
        let img = render_certificate_to_rgba(&project, None, &HashMap::new(), None, 96.0)
            .expect("RGBA render should succeed");
        let expected_w = mm_to_px(project.width_mm, 96.0).round() as u32;
        let expected_h = mm_to_px(project.height_mm, 96.0).round() as u32;
        assert_eq!(img.width(), expected_w);
        assert_eq!(img.height(), expected_h);
    }

    #[test]
    fn test_build_output_path_no_collision() {
        let dir = std::env::temp_dir();
        let path = build_output_path(&dir, "test certificate", "png", true);
        assert_eq!(path.extension().unwrap(), "png");
        assert!(path.to_str().unwrap().contains("test_certificate"));
    }
}
