use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use anyhow::{Context, Result};
use tracing::warn;

use super::project::CertificateProject;
use crate::fonts::manager::FontManager;

/// Result of loading a saved certificate project bundle.
#[derive(Debug)]
pub struct LoadedProjectBundle {
    pub project: CertificateProject,
    pub background_bytes: Option<Vec<u8>>,
    /// font_family_name -> (file_path, font_file_bytes)
    pub fonts: HashMap<String, (PathBuf, Vec<u8>)>,
    pub warnings: Vec<String>,
}

/// Save project manifest and package assets into a managed companion directory.
pub fn save_project_bundle(
    project: &CertificateProject,
    file_path: impl AsRef<Path>,
    font_manager: &FontManager,
) -> Result<()> {
    let file_path = file_path.as_ref();
    let parent_dir = file_path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("Invalid file path without parent directory"))?;

    let file_stem = file_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("project");

    let assets_dir_name = format!("{}_assets", file_stem);
    let assets_dir = parent_dir.join(&assets_dir_name);
    let fonts_dir = assets_dir.join("fonts");

    fs::create_dir_all(&fonts_dir)
        .with_context(|| format!("Failed to create asset directories at {:?}", fonts_dir))?;

    let mut saved_project = project.clone();
    saved_project.font_assets.clear();

    // 1. Package Background Image
    if let Some(ref bg_path) = project.background_image_path {
        let ext = bg_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png");
        let dest_bg_filename = format!("background.{}", ext);
        let dest_bg_path = assets_dir.join(&dest_bg_filename);

        // If not already saving onto itself, copy
        if bg_path.exists() && bg_path != &dest_bg_path {
            if let Err(err) = fs::copy(bg_path, &dest_bg_path) {
                warn!("Could not copy background image: {}", err);
            }
        }

        saved_project.background_image_path =
            Some(PathBuf::from(format!("{}/{}", assets_dir_name, dest_bg_filename)));
    }

    // 2. Package Custom Fonts
    for (font_name, entry) in &font_manager.loaded_fonts {
        let ext = entry
            .path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("ttf");
        let font_filename = format!("{}.{}", font_name, ext);
        let dest_font_path = fonts_dir.join(&font_filename);

        if !entry.bytes.is_empty() {
            if let Err(err) = fs::write(&dest_font_path, &entry.bytes) {
                warn!("Could not package font {}: {}", font_name, err);
            }
        } else if entry.path.exists() && entry.path != dest_font_path {
            if let Err(err) = fs::copy(&entry.path, &dest_font_path) {
                warn!("Could not copy font file {}: {}", font_name, err);
            }
        }

        let rel_font_path = PathBuf::from(format!("{}/fonts/{}", assets_dir_name, font_filename));
        saved_project
            .font_assets
            .insert(font_name.clone(), rel_font_path);
    }

    // 3. Write Project JSON Manifest
    let json_content = serde_json::to_string_pretty(&saved_project)
        .context("Failed to serialize project to JSON")?;

    fs::write(file_path, json_content)
        .with_context(|| format!("Failed to write project file to {:?}", file_path))?;

    Ok(())
}

/// Load project manifest and restore referenced background and font assets.
pub fn load_project_bundle(file_path: impl AsRef<Path>) -> Result<LoadedProjectBundle> {
    let file_path = file_path.as_ref();
    let parent_dir = file_path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("Invalid project file path"))?;

    let json_content = fs::read_to_string(file_path)
        .with_context(|| format!("Failed to read project file at {:?}", file_path))?;

    let project: CertificateProject = serde_json::from_str(&json_content)
        .context("Invalid project JSON schema or corrupted file")?;

    let mut warnings = Vec::new();

    // 1. Load Background Image
    let mut bg_bytes = None;
    if let Some(ref rel_bg_path) = project.background_image_path {
        let resolved_path = parent_dir.join(rel_bg_path);
        if resolved_path.exists() {
            match fs::read(&resolved_path) {
                Ok(bytes) => bg_bytes = Some(bytes),
                Err(err) => warnings.push(format!("Could not read background image: {}", err)),
            }
        } else {
            warnings.push(format!(
                "Background asset missing: {:?}",
                resolved_path.file_name().unwrap_or_default()
            ));
        }
    }

    // 2. Load Custom Fonts
    let mut fonts = HashMap::new();
    for (font_name, rel_font_path) in &project.font_assets {
        let resolved_path = parent_dir.join(rel_font_path);
        if resolved_path.exists() {
            match fs::read(&resolved_path) {
                Ok(bytes) => {
                    fonts.insert(font_name.clone(), (resolved_path, bytes));
                }
                Err(err) => warnings.push(format!("Could not read font '{}': {}", font_name, err)),
            }
        } else {
            warnings.push(format!("Custom font asset missing: '{}'", font_name));
        }
    }

    Ok(LoadedProjectBundle {
        project,
        background_bytes: bg_bytes,
        fonts,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::manager::CustomFontEntry;
    use crate::model::element::TextElement;

    #[test]
    fn test_save_and_reopen_bundle() {
        let temp_dir = std::env::temp_dir().join("cert_studio_test_bundle");
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).unwrap();

        let project_file = temp_dir.join("test_cert.certproj");

        let mut project = CertificateProject::new("Annual Award");
        project.width_mm = 297.0;
        project.height_mm = 210.0;
        project.add_element(TextElement::new_default("Recipient", "Alice Smith", [50.0, 80.0]));

        let mut font_manager = FontManager::new();
        // Register mock font bytes
        font_manager.loaded_fonts.insert(
            "MockFont".to_string(),
            CustomFontEntry {
                name: "MockFont".to_string(),
                path: PathBuf::from("MockFont.ttf"),
                bytes: vec![1, 2, 3, 4, 5],
            },
        );

        // Save bundle
        save_project_bundle(&project, &project_file, &font_manager).expect("Save bundle should succeed");

        assert!(project_file.exists());
        let assets_dir = temp_dir.join("test_cert_assets");
        assert!(assets_dir.exists());
        assert!(assets_dir.join("fonts").join("MockFont.ttf").exists());

        // Reopen bundle
        let loaded = load_project_bundle(&project_file).expect("Load bundle should succeed");
        assert_eq!(loaded.project.name, "Annual Award");
        assert_eq!(loaded.project.elements.len(), 1);
        assert_eq!(loaded.project.elements[0].name, "Recipient");
        assert!(loaded.fonts.contains_key("MockFont"));
        assert_eq!(loaded.fonts.get("MockFont").unwrap().1, vec![1, 2, 3, 4, 5]);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_sd_save_and_certproj_backward_compat() {
        let temp_dir = std::env::temp_dir().join("sanad_test_sd_compat");
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).unwrap();

        // Create a dummy background PNG file
        let src_bg_path = temp_dir.join("source_bg.png");
        let dummy_bg_bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        fs::write(&src_bg_path, &dummy_bg_bytes).unwrap();

        // 1. Save a new project using .sd
        let sd_new_file = temp_dir.join("new_project.sd");
        let mut project = CertificateProject::new("Sanad Award");
        project.width_mm = 297.0;
        project.height_mm = 210.0;
        project.background_image_path = Some(src_bg_path.clone());
        let mut elem = TextElement::new_default("Title", "Certificate of Merit", [40.0, 60.0]);
        elem.font_family = "MockFont".to_string();
        elem.font_size_pt = 28.0;
        project.add_element(elem);

        let mut font_manager = FontManager::new();
        font_manager.loaded_fonts.insert(
            "MockFont".to_string(),
            CustomFontEntry {
                name: "MockFont".to_string(),
                path: PathBuf::from("MockFont.ttf"),
                bytes: vec![10, 20, 30, 40],
            },
        );

        save_project_bundle(&project, &sd_new_file, &font_manager).expect("Save .sd should succeed");
        assert!(sd_new_file.exists());
        assert!(temp_dir.join("new_project_assets").join("background.png").exists());

        // 2. Create and open an existing .certproj project
        let legacy_file = temp_dir.join("legacy_project.certproj");
        save_project_bundle(&project, &legacy_file, &font_manager).expect("Save .certproj should succeed");
        let mut loaded_legacy = load_project_bundle(&legacy_file).expect("Open .certproj should succeed");
        assert_eq!(loaded_legacy.background_bytes.as_deref(), Some(dummy_bg_bytes.as_slice()));

        // Resolve relative background path just as open_project does in app.rs
        if let Some(rel_bg) = loaded_legacy.project.background_image_path.clone() {
            if rel_bg.is_relative() {
                loaded_legacy.project.background_image_path = Some(temp_dir.join(rel_bg));
            }
        }
        let mut migrated_fonts = FontManager::new();
        for (fname, (fpath, fbytes)) in loaded_legacy.fonts {
            migrated_fonts.loaded_fonts.insert(
                fname.clone(),
                CustomFontEntry {
                    name: fname,
                    path: fpath,
                    bytes: fbytes,
                },
            );
        }

        // 3. Save As .sd from the opened .certproj
        let migrated_sd_file = temp_dir.join("migrated_project.sd");
        save_project_bundle(&loaded_legacy.project, &migrated_sd_file, &migrated_fonts)
            .expect("Save As .sd should succeed");

        // 4. Close and reopen the .sd project and verify everything is preserved
        let reopened = load_project_bundle(&migrated_sd_file).expect("Reopen .sd should succeed");
        assert!(reopened.warnings.is_empty(), "Unexpected warnings: {:?}", reopened.warnings);
        assert_eq!(reopened.project.name, "Sanad Award");
        assert_eq!(reopened.project.width_mm, 297.0);
        assert_eq!(reopened.project.height_mm, 210.0);
        assert_eq!(reopened.background_bytes.as_deref(), Some(dummy_bg_bytes.as_slice()));
        assert_eq!(reopened.project.elements.len(), 1);
        assert_eq!(reopened.project.elements[0].name, "Title");
        assert_eq!(reopened.project.elements[0].text, "Certificate of Merit");
        assert_eq!(reopened.project.elements[0].font_family, "MockFont");
        assert_eq!(reopened.project.elements[0].font_size_pt, 28.0);
        assert_eq!(reopened.fonts.get("MockFont").unwrap().1, vec![10, 20, 30, 40]);

        let _ = fs::remove_dir_all(&temp_dir);
    }
}

