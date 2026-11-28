//! Bulk certificate batch generation orchestrator.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use anyhow::Result;

use crate::data::csv_import::CsvDataset;
use crate::export::pdf::{export_combined_pdf, export_single_pdf, PdfExportOptions};
use crate::export::png::{
    export_single_png_with_resources, PngExportOptions, PreparedPngResources,
};
use crate::model::project::CertificateProject;

/// Options configuring a batch export run.
#[derive(Debug, Clone)]
pub struct BatchExportOptions {
    pub export_png: bool,
    pub export_individual_pdf: bool,
    pub export_combined_pdf: bool,
    pub dpi: f32,
    pub output_dir: PathBuf,
    /// Optional CSV column name used for output filenames (e.g., "name" or "id").
    pub filename_field: Option<String>,
    pub overwrite: bool,
}

impl Default for BatchExportOptions {
    fn default() -> Self {
        Self {
            export_png: true,
            export_individual_pdf: false,
            export_combined_pdf: false,
            dpi: 300.0,
            output_dir: PathBuf::from("."),
            filename_field: None,
            overwrite: false,
        }
    }
}

/// Summary and progress of a batch export run.
#[derive(Debug, Clone, Default)]
pub struct BatchProgress {
    pub total: usize,
    pub completed: usize,
    pub cancelled: bool,
    pub generated_files: Vec<PathBuf>,
    /// 1-based record index (or 0 for combined/template) and error description.
    pub failures: Vec<(usize, String)>,
}

/// Shared state polled by the GUI while a background export job is running.
#[derive(Debug, Clone, Default)]
pub struct ExportProgressState {
    pub total: usize,
    pub completed: usize,
    pub is_finished: bool,
    pub cancelled: bool,
    pub result: Option<Result<BatchProgress, String>>,
}

/// Handle to a background export worker thread.
pub struct ExportJobHandle {
    pub state: Arc<Mutex<ExportProgressState>>,
    pub cancel_flag: Arc<AtomicBool>,
}

impl ExportJobHandle {
    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
    }
}

/// Spawn a background worker thread to execute a batch export without blocking the GUI.
pub fn spawn_batch_export_job<R>(
    project: CertificateProject,
    background_bytes: Option<Vec<u8>>,
    font_data: HashMap<String, Vec<u8>>,
    dataset: Option<CsvDataset>,
    options: BatchExportOptions,
    request_repaint: R,
) -> ExportJobHandle
where
    R: Fn() + Send + Sync + 'static,
{
    let total = dataset
        .as_ref()
        .map(|d| d.total_records().max(1))
        .unwrap_or(1);

    let state = Arc::new(Mutex::new(ExportProgressState {
        total,
        completed: 0,
        is_finished: false,
        cancelled: false,
        result: None,
    }));
    let cancel_flag = Arc::new(AtomicBool::new(false));

    let state_clone = Arc::clone(&state);
    let cancel_clone = Arc::clone(&cancel_flag);

    std::thread::spawn(move || {
        let res = run_batch_export_with_cancel(
            &project,
            background_bytes.as_deref(),
            &font_data,
            dataset.as_ref(),
            &options,
            Some(&cancel_clone),
            |completed, total| {
                if let Ok(mut guard) = state_clone.lock() {
                    guard.completed = completed;
                    guard.total = total;
                }
                request_repaint();
            },
        );

        // Explicitly drop large owned inputs before notifying completion
        drop(background_bytes);
        drop(font_data);
        drop(dataset);
        drop(project);

        if let Ok(mut guard) = state_clone.lock() {
            match res {
                Ok(progress) => {
                    guard.completed = progress.completed;
                    guard.total = progress.total;
                    guard.cancelled = progress.cancelled;
                    guard.result = Some(Ok(progress));
                }
                Err(err) => {
                    guard.result = Some(Err(err.to_string()));
                }
            }
            guard.is_finished = true;
        }
        request_repaint();
    });

    ExportJobHandle { state, cancel_flag }
}

/// Build a base filename for a given record using the configured filename column,
/// falling back to `certificate_<row>`.
pub fn resolve_record_filename(
    record: Option<&HashMap<String, String>>,
    record_idx: usize,
    filename_field: Option<&str>,
) -> String {
    if let (Some(rec), Some(field)) = (record, filename_field) {
        if let Some(val) = rec.get(field) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    format!("certificate_{:03}", record_idx + 1)
}

/// Run bulk certificate export for all records in `dataset` (or a single template if `dataset` is `None`).
pub fn run_batch_export<F>(
    project: &CertificateProject,
    background_bytes: Option<&[u8]>,
    font_data: &HashMap<String, Vec<u8>>,
    dataset: Option<&CsvDataset>,
    options: &BatchExportOptions,
    on_progress: F,
) -> Result<BatchProgress>
where
    F: FnMut(usize, usize),
{
    run_batch_export_with_cancel(
        project,
        background_bytes,
        font_data,
        dataset,
        options,
        None,
        on_progress,
    )
}

/// Run bulk certificate export with optional cancellation support.
pub fn run_batch_export_with_cancel<F>(
    project: &CertificateProject,
    background_bytes: Option<&[u8]>,
    font_data: &HashMap<String, Vec<u8>>,
    dataset: Option<&CsvDataset>,
    options: &BatchExportOptions,
    cancel_flag: Option<&AtomicBool>,
    mut on_progress: F,
) -> Result<BatchProgress>
where
    F: FnMut(usize, usize),
{
    std::fs::create_dir_all(&options.output_dir)?;

    let records: Vec<HashMap<String, String>> = match dataset {
        Some(ds) if ds.total_records() > 0 => (0..ds.total_records())
            .filter_map(|i| ds.row_as_map(i))
            .collect(),
        _ => Vec::new(),
    };

    let per_record_count = records.len().max(1);
    let mut progress = BatchProgress {
        total: per_record_count,
        completed: 0,
        cancelled: false,
        generated_files: Vec::new(),
        failures: Vec::new(),
    };

    let png_opts = PngExportOptions {
        dpi: options.dpi,
        output_dir: options.output_dir.clone(),
        filename_prefix: project.name.clone(),
        overwrite: options.overwrite,
    };

    let pdf_opts = PdfExportOptions {
        output_dir: options.output_dir.clone(),
        overwrite: options.overwrite,
    };

    // Prepare PNG resources once (decode & resize background once, parse fonts once)
    let mut png_resources = if options.export_png {
        Some(PreparedPngResources::prepare(
            project,
            background_bytes,
            font_data,
            options.dpi,
        )?)
    } else {
        None
    };

    let is_cancelled = || {
        cancel_flag
            .map(|f| f.load(Ordering::Relaxed))
            .unwrap_or(false)
    };

    if records.is_empty() {
        if is_cancelled() {
            progress.cancelled = true;
            return Ok(progress);
        }

        // Template-only single export
        let base_name = format!("{}_template", project.name.to_lowercase().replace(' ', "_"));
        if let Some(ref res_cache) = png_resources {
            match export_single_png_with_resources(
                project,
                res_cache,
                None,
                None,
                &png_opts,
                &base_name,
            ) {
                Ok(res) => progress.generated_files.push(res.output_path),
                Err(err) => progress
                    .failures
                    .push((0, format!("PNG export failed: {}", err))),
            }
        }
        if options.export_individual_pdf {
            match export_single_pdf(
                project,
                background_bytes,
                font_data,
                None,
                None,
                &pdf_opts,
                &base_name,
            ) {
                Ok(res) => progress.generated_files.push(res.output_path),
                Err(err) => progress
                    .failures
                    .push((0, format!("PDF export failed: {}", err))),
            }
        }
        progress.completed = 1;
        on_progress(1, 1);
    } else {
        for (idx, rec) in records.iter().enumerate() {
            if is_cancelled() {
                progress.cancelled = true;
                break;
            }

            let base_name = resolve_record_filename(
                Some(rec),
                idx,
                options.filename_field.as_deref(),
            );

            if let Some(ref res_cache) = png_resources {
                match export_single_png_with_resources(
                    project,
                    res_cache,
                    Some(rec),
                    Some(idx),
                    &png_opts,
                    &base_name,
                ) {
                    Ok(res) => progress.generated_files.push(res.output_path),
                    Err(err) => progress
                        .failures
                        .push((idx + 1, format!("PNG failed: {}", err))),
                }
            }

            if options.export_individual_pdf {
                match export_single_pdf(
                    project,
                    background_bytes,
                    font_data,
                    Some(rec),
                    Some(idx),
                    &pdf_opts,
                    &base_name,
                ) {
                    Ok(res) => progress.generated_files.push(res.output_path),
                    Err(err) => progress
                        .failures
                        .push((idx + 1, format!("PDF failed: {}", err))),
                }
            }

            progress.completed = idx + 1;
            on_progress(progress.completed, progress.total);
        }
    }

    // Release temporary pre-resized PNG canvas before combined PDF generation
    drop(png_resources.take());

    if options.export_combined_pdf && !progress.cancelled {
        let combined_name = format!("{}_combined", project.name.to_lowercase().replace(' ', "_"));
        match export_combined_pdf(
            project,
            background_bytes,
            font_data,
            &records,
            &pdf_opts,
            &combined_name,
        ) {
            Ok(res) => progress.generated_files.push(res.output_path),
            Err(err) => progress
                .failures
                .push((0, format!("Combined PDF failed: {}", err))),
        }
    }

    Ok(progress)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::element::TextElement;

    #[test]
    fn test_batch_export_png_and_combined_pdf() {
        let mut project = CertificateProject::default();
        project.add_element(TextElement::new_default(
            "Recipient",
            "Awarded to {{name}}",
            [20.0, 50.0],
        ));

        let dataset = CsvDataset {
            source_path: None,
            filename: "test.csv".to_string(),
            headers: vec!["name".to_string()],
            rows: vec![
                vec!["Alice Smith".to_string()],
                vec!["Bob Jones".to_string()],
            ],
        };

        let temp_dir = std::env::temp_dir().join("cert_studio_batch_test");
        let _ = std::fs::remove_dir_all(&temp_dir);

        let opts = BatchExportOptions {
            export_png: true,
            export_individual_pdf: true,
            export_combined_pdf: true,
            dpi: 96.0,
            output_dir: temp_dir.clone(),
            filename_field: Some("name".to_string()),
            overwrite: true,
        };

        let mut progress_calls = 0usize;
        let result = run_batch_export(
            &project,
            None,
            &HashMap::new(),
            Some(&dataset),
            &opts,
            |_, _| {
                progress_calls += 1;
            },
        )
        .expect("Batch export should succeed");

        assert_eq!(progress_calls, 2);
        assert_eq!(result.completed, 2);
        assert!(!result.cancelled);
        assert!(result.failures.is_empty());
        // 2 PNGs + 2 individual PDFs + 1 combined PDF = 5 files
        assert_eq!(result.generated_files.len(), 5);
        for path in &result.generated_files {
            assert!(path.exists(), "Missing exported file: {:?}", path);
        }

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_real_background_and_async_batch_export() {
        use std::io::Cursor;
        use std::sync::atomic::AtomicUsize;

        // 1. Create a reasonably large (2400x1700) real PNG background image in memory
        let bg_w = 2400u32;
        let bg_h = 1700u32;
        let mut bg_img = image::RgbaImage::new(bg_w, bg_h);
        for (x, y, pixel) in bg_img.enumerate_pixels_mut() {
            let border = x < 30 || y < 30 || x >= bg_w - 30 || y >= bg_h - 30;
            *pixel = if border {
                image::Rgba([20, 60, 120, 255])
            } else {
                image::Rgba([250, 248, 240, 255])
            };
        }
        let mut bg_bytes = Vec::new();
        image::DynamicImage::ImageRgba8(bg_img)
            .write_to(&mut Cursor::new(&mut bg_bytes), image::ImageFormat::Png)
            .expect("Encode test background PNG");

        // 2. Build project + multi-row CSV
        let mut project = CertificateProject::default();
        project.add_element(TextElement::new_default(
            "Recipient",
            "Awarded to {{name}}",
            [30.0, 70.0],
        ));
        project.add_element(TextElement::new_default(
            "Course",
            "For completing {{course}}",
            [30.0, 100.0],
        ));

        let dataset = CsvDataset {
            source_path: None,
            filename: "participants.csv".to_string(),
            headers: vec!["name".to_string(), "course".to_string()],
            rows: vec![
                vec!["Alice Johnson".to_string(), "Rust Systems".to_string()],
                vec!["Bob Smith".to_string(), "Rust Systems".to_string()],
                vec!["Charlie Lee".to_string(), "PDF Internals".to_string()],
                vec!["Diana Patel".to_string(), "UI Architecture".to_string()],
                vec!["Evan Wright".to_string(), "Batch Rendering".to_string()],
            ],
        };

        let temp_dir = std::env::temp_dir().join("cert_studio_real_bg_async_test");
        let _ = std::fs::remove_dir_all(&temp_dir);

        let opts = BatchExportOptions {
            export_png: true,
            export_individual_pdf: true,
            export_combined_pdf: true,
            dpi: 150.0,
            output_dir: temp_dir.clone(),
            filename_field: Some("name".to_string()),
            overwrite: true,
        };

        // 3. Launch background job and verify it returns immediately (non-blocking)
        let repaint_count = Arc::new(AtomicUsize::new(0));
        let repaint_clone = Arc::clone(&repaint_count);
        let start = std::time::Instant::now();
        let handle = spawn_batch_export_job(
            project,
            Some(bg_bytes),
            HashMap::new(),
            Some(dataset),
            opts,
            move || {
                repaint_clone.fetch_add(1, Ordering::Relaxed);
            },
        );
        let spawn_elapsed = start.elapsed();
        assert!(
            spawn_elapsed < std::time::Duration::from_millis(200),
            "spawn_batch_export_job should not block caller thread (took {:?})",
            spawn_elapsed
        );

        // 4. Poll until finished
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let final_progress = loop {
            if let Ok(mut guard) = handle.state.lock() {
                if guard.is_finished {
                    break guard.result.take().expect("Result must be present");
                }
            }
            assert!(
                std::time::Instant::now() < deadline,
                "Background export timed out"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        .expect("Batch export job should succeed");

        assert_eq!(final_progress.completed, 5);
        assert_eq!(final_progress.total, 5);
        assert!(!final_progress.cancelled);
        assert!(
            final_progress.failures.is_empty(),
            "Unexpected failures: {:?}",
            final_progress.failures
        );
        // 5 PNGs + 5 individual PDFs + 1 combined PDF = 11 files
        assert_eq!(final_progress.generated_files.len(), 11);
        assert!(repaint_count.load(Ordering::Relaxed) >= 5);

        for path in &final_progress.generated_files {
            let data = std::fs::read(path).expect("Read exported file");
            if path.extension().and_then(|e| e.to_str()) == Some("pdf") {
                assert!(data.starts_with(b"%PDF-"), "Invalid PDF: {:?}", path);
                assert!(data.len() > 5_000, "PDF seems too small (missing bg?): {:?}", path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("png") {
                assert!(
                    data.starts_with(&[0x89, b'P', b'N', b'G']),
                    "Invalid PNG: {:?}",
                    path
                );
            }
        }

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
