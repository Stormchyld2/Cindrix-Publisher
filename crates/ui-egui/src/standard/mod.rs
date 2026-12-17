//! Standard Mode: the Cindrix author interface (mockups in `mockups/`) over the same session, document and command
//! history as Expert Mode. Dashboard, Assembly, Design and Publishing are four workspaces of one window. Every control
//! runs a registered command or shows an existing panel, so the two modes edit one document, one undo history and one
//! file. Nothing here keeps a document of its own. Switching modes changes only how the window is laid out; the
//! Expert Mode layout is untouched.

pub(crate) mod assembly;
pub(crate) mod dashboard;
pub(crate) mod design;
pub(crate) mod image_tools;
pub(crate) mod layers;
pub(crate) mod library;
pub(crate) mod nav;
pub(crate) mod properties;
pub(crate) mod publishing;
pub(crate) mod skin;
pub(crate) mod book_record;
mod structure;
pub(crate) mod tray;

use egui::Ui;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{DesignApp, chrome};

/// Which Standard Mode workspace is showing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Workspace {
    /// The studio: start cards and the Publication Library.
    #[default]
    Dashboard,
    /// Chapters, theme and Assemble Book.
    Assembly,
    /// The page canvas with tools, assets, Properties and Layers.
    Design,
    /// Checks and output.
    Publish,
}

/// The side panels as the author left them. Saved with the preferences; panels collapse independently.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StandardPanels {
    pub assets_open: bool,
    pub properties_open: bool,
    pub layers_open: bool,
    pub pages_open: bool,
    /// Assembly's workflow, Book Structure and Publication Settings trays; Publishing's navigation and settings trays.
    pub asm_steps_open: bool,
    pub asm_structure_open: bool,
    pub asm_settings_open: bool,
    pub pub_nav_open: bool,
    pub pub_settings_open: bool,
    /// 0 Assets, 1 Themes, 2 Styles.
    pub left_tab: u8,
    /// 0 Properties, 1 Adjustments, 2 Effects.
    pub right_tab: u8,
    /// 0 Layers, 1 Pages, 2 Outline.
    pub layers_tab: u8,
}

impl Default for StandardPanels {
    fn default() -> Self {
        Self { assets_open: true, properties_open: true, layers_open: true, pages_open: true, asm_steps_open: true, asm_structure_open: true, asm_settings_open: true, pub_nav_open: true, pub_settings_open: true, left_tab: 0, right_tab: 0, layers_tab: 0 }
    }
}

/// Standard Mode's session-only state. It holds no document data.
#[derive(Clone, Debug, Default)]
pub struct StandardUi {
    /// Standard Mode is the window layout (Expert Mode when false, the default).
    pub mode: bool,
    /// The workspace showing.
    pub workspace: Workspace,
    pub panels: StandardPanels,
    pub library: library::Library,
    pub assembly: assembly::AssemblyState,
    pub publish: publishing::PublishState,
    pub design: design::DesignUi,
}

pub(crate) fn tr_str(text: &str, lang: &str) -> String {
    crate::i18n::tr(lang, text).to_string()
}

pub(crate) fn tr(app: &DesignApp, text: &str) -> String {
    crate::i18n::tr(&app.ui.language, text).to_string()
}

/// Lays out the whole window in Standard Mode.
pub(crate) fn show(app: &mut DesignApp, ui: &mut Ui) {
    chrome::standard_title_bar(app, ui);
    skin::apply(ui);
    book_record::track(app);
    let workspace = app.ui.standard.workspace;
    nav::show(app, ui, workspace == Workspace::Design);
    // Ctrl+T (Cmd+T on macOS) is Free Transform here, as in the creative tools Standard Mode follows. Expert Mode
    // keeps Ctrl+T for the Character panel, so the DesignCraft shortcut set is untouched.
    if workspace == Workspace::Design && !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.modifiers.command && !i.modifiers.shift && !i.modifiers.alt && i.key_pressed(egui::Key::T)) {
        let _ = app.run("tool.select", json!({"tool": "freeTransform"}));
    }
    match workspace {
        Workspace::Dashboard => dashboard::show(app, ui),
        Workspace::Assembly => assembly::show(app, ui),
        Workspace::Design => design::show(app, ui),
        Workspace::Publish => publishing::show(app, ui),
    }
    // Remember the panels for the next launch.
    if app.ui.standard_panels != Some(app.ui.standard.panels) {
        app.ui.standard_panels = Some(app.ui.standard.panels);
    }
}

/// The page canvas as a clean preview (Assembly and Publishing): no document tabs, rulers, guides, frame edges or
/// selection handles. The author's own view settings are put back after the frame.
pub(crate) fn clean_canvas(app: &mut DesignApp, ui: &mut Ui) {
    let (mode, rulers) = (app.ui.screen_mode, app.ui.rulers);
    app.ui.screen_mode = crate::state::ScreenMode::Preview;
    app.ui.rulers = false;
    app.ui.preview_only = true;
    app.canvas_area(ui, true);
    app.ui.preview_only = false;
    app.ui.screen_mode = mode;
    app.ui.rulers = rulers;
}
