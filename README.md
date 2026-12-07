# Monak (*Mo-nak*)

**Turn gratitude into recognition that lasts.**

Inspired by *Manak* — meaning standard, benchmark, and exact criterion — **Monak** is a native desktop certificate designer and bulk generator written in **Rust**. Designed for educators, event organizers, and institutions, it provides millimeter-accurate visual layout, custom typography, CSV-driven personalization, and bulk PNG/PDF generation.

---

## Technology Stack

Verified against `Cargo.toml`:

- **GUI Framework**: `eframe` `0.37.0` / `egui` (native desktop UI, no Electron or webview overhead)
- **Image Processing & PNG Export**: `image` `0.25.10`
- **Font Parsing & Rasterization**: `fontdue` `0.9.5` (`.ttf` and `.otf` validation and glyph rendering)
- **PDF Generation**: `printpdf` `0.12.8` (with `images`, `png`, `jpeg`, `webp`, and `bmp` features enabled)
- **CSV Dataset Import**: `csv` `1.4.0`
- **Serialization**: `serde` `1.0` & `serde_json` `1.0`
- **Native File Dialogs**: `rfd` `0.17.2`
- **Identifiers & Diagnostics**: `uuid` `1.28.0`, `anyhow` `1.0`, `thiserror` `2.0`, `tracing` `0.1`, `tracing-subscriber` `0.3`

---

## Implemented Features

- **Native Desktop GUI**: Built directly in Rust with `eframe` and `egui`.
- **Millimeter Document Coordinates**: Element positions and page sizes are stored strictly in **millimeters** (`mm`), with A4 Landscape (`297 × 210 mm`), A4 Portrait (`210 × 297 mm`), and custom page dimensions (`50–1000 mm`).
- **Background Image Import**: Native file picker for `png`, `jpg`, `jpeg`, `webp`, and `bmp` certificate backgrounds.
- **Interactive Canvas Editor**: Drag-to-move, 8-handle resizing, zoom/fit/pan controls, and live pointer coordinates (`X, Y mm`) in the status bar.
- **Custom Font Management**: Load and validate `.ttf` and `.otf` fonts via `fontdue` with per-element font selection, size (`6–144 pt`), alignment, and RGBA color.
- **Snapshot Undo / Redo**: Full history stack supporting `Ctrl+Z` (Undo) and `Ctrl+Y` / `Ctrl+Shift+Z` (Redo).
- **Project Persistence (`.mo`)**: Save and reopen projects as `.mo` JSON manifests with bundled companion asset directories (backward-compatible with `.sd`, `.certproj`, and `.json`).
- **CSV Import & Dynamic Placeholders**:
  - Import participant CSV files and inspect them in an interactive data table window.
  - Replace dynamic `{{placeholder}}` tokens (such as `{{name}}`, `{{event}}`, or any CSV header column, matched case-insensitively) as well as direct `field_key` bindings.
  - Validate datasets against bound fields/placeholders and preview any CSV row live on the canvas.
- **Asynchronous Batch Export**:
  - Background worker thread (`std::thread`) with live progress bar (`completed / total certificates`), cancellation support, and overwrite protection.
  - Export individual PNGs (`96`, `150`, `300`, or `600` DPI), individual PDFs, and combined multi-page PDFs.

---

## Project Files (`.mo`)

- **Native Extension**: `.mo` (backward-compatible when opening `.sd`, `.certproj`, and `.json` files; legacy projects can be re-saved as `.mo` via **Save As**).
- **Save / Open Workflow**: Handled by `save_project_bundle` and `load_project_bundle` in `src/model/persistence.rs`.
- **Asset Storage**: Saving `<project>.mo` writes a pretty-printed JSON manifest and packages referenced assets into a companion `<project>_assets/` directory next to the `.mo` file:
  - `<project>_assets/background.<ext>` — copied background image
  - `<project>_assets/fonts/<font_name>.<ext>` — packaged custom font files

---

## Development Roadmap

- [x] **Milestone 1**: Application foundation, native `eframe` window, layout shell, background image loader.
- [x] **Milestone 2**: 8-handle element resizing, custom TTF/OTF font loading with `fontdue`, full undo/redo stack.
- [x] **Milestone 3**: Project persistence (`.mo` Serde JSON; backward-compatible with `.sd` and `.certproj`) with bundled font/image asset directories.
- [x] **Milestone 4**: CSV import, dynamic placeholder replacement (`{{name}}`, `{{event}}`, and any CSV column), dataset validation, and live record preview.
- [x] **Milestone 5**: PDF/PNG export engine (individual PNG, individual PDF, combined multi-page PDF) with background worker, progress tracking, and cancellation.
- [ ] **Milestone 6** *(In Progress)*: Final Windows packaging/distribution and edge-case QA (release size optimization profile already configured in `Cargo.toml`).

---

## Building Monak

### Prerequisites

- [Rust Toolchain](https://rustup.rs/) (Edition 2024)
- On Windows with GCC/MinGW (e.g., MSYS2 `ucrt64`):
  ```powershell
  rustup default stable-x86_64-pc-windows-gnu
  ```

### Development & Release Builds

Run in development mode:

```powershell
cargo run
```

Build the optimized release binary:

```powershell
cargo build --release
```

`Cargo.toml` configures `[profile.release]` with `opt-level = "s"`, `lto = "thin"`, `codegen-units = 1`, `strip = true`, and `panic = "abort"`. The resulting binary is written to `target/release/certificate-studio.exe` (preserving the internal crate name `certificate-studio`) and requires standard Windows graphics/runtime support (e.g., GPU drivers for `wgpu`) along with any `.mo` project asset folders.

---

## License

MIT License.
