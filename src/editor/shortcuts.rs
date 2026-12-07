//! Centralized keyboard shortcut handler for Monak.

use eframe::egui::{self, Key, Modifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppShortcutAction {
    Undo,
    Redo,
    DeleteSelected,
    Save,
    SaveAs,
    Open,
    New,
    SelectAll,
    Escape,
}

/// Evaluate global keyboard shortcuts for the current frame.
///
/// Respects active text editing focus (`ctx.egui_wants_keyboard_input()`):
/// - When a text field / multiline editor / numeric input has focus, editing keys
///   (`Ctrl+Z`, `Ctrl+Y`, `Ctrl+Shift+Z`, `Delete`, `Backspace`, `Ctrl+A`) are
///   left for the widget to handle normally.
/// - Consumes matched keys so they cannot trigger twice.
pub fn poll_shortcut(ctx: &egui::Context, modal_blocking: bool) -> Option<AppShortcutAction> {
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        return Some(AppShortcutAction::Escape);
    }

    if modal_blocking {
        return None;
    }

    let text_input_focused = ctx.egui_wants_keyboard_input();

    ctx.input_mut(|i| {
        // File operations (always safe, Shift checked before non-Shift)
        if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::S) {
            return Some(AppShortcutAction::SaveAs);
        }
        if i.consume_key(Modifiers::COMMAND, Key::S) {
            return Some(AppShortcutAction::Save);
        }
        if i.consume_key(Modifiers::COMMAND, Key::O) {
            return Some(AppShortcutAction::Open);
        }
        if i.consume_key(Modifiers::COMMAND, Key::N) {
            return Some(AppShortcutAction::New);
        }

        // Canvas/editing shortcuts: skip when a text field has keyboard focus
        if text_input_focused {
            return None;
        }

        if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) {
            return Some(AppShortcutAction::Redo);
        }
        if i.consume_key(Modifiers::COMMAND, Key::Y) {
            return Some(AppShortcutAction::Redo);
        }
        if i.consume_key(Modifiers::COMMAND, Key::Z) {
            return Some(AppShortcutAction::Undo);
        }
        if i.consume_key(Modifiers::COMMAND, Key::A) {
            return Some(AppShortcutAction::SelectAll);
        }
        if i.consume_key(Modifiers::NONE, Key::Delete)
            || i.consume_key(Modifiers::NONE, Key::Backspace)
        {
            return Some(AppShortcutAction::DeleteSelected);
        }

        None
    })
}
