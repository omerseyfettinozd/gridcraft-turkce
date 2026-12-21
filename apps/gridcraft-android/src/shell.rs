//! Adapted from kanaaka/gridcraft-android (MIT OR Apache-2.0); modified (see NOTICE).
//!
//! The Android app: services, preferences, logging and the entry point (see the crate docs).

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use gridcraft_engine::Session;
use gridcraft_ui_egui::{Inbox, Services, SheetApp, UiState};

use crate::{file_picker, ime, modifiers, prefs_watch, touch_scroll};

/// The app's private data directory, captured in `android_main` before any service closure runs:
/// `<internal storage>/Android/data/org.gridcraft.tr/files`.
///
/// `internal_data_path()` needs no runtime permission — it is the app's own sandbox — which is
/// why the preferences and the log land here rather than in shared storage.
static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Messages the shell shows the user when work it started on a worker thread fails.
///
/// Reading a picked file and writing a Save happen off the frame, where nothing can raise a
/// dialog; without this a failed write to a folder the app may not touch would look like the
/// Save button doing nothing.
type Notices = Arc<Mutex<Vec<String>>>;

/// Mirrors the desktop `load_prefs`, with the settings directory replaced by the app's own.
fn load_prefs(app: &mut SheetApp) {
    let Some(dir) = DATA_DIR.get() else {
        return;
    };
    // First run: follow the device's language and appearance until the user chooses and saves.
    app.ui.language = gridcraft_ui_egui::i18n::Language::system();
    app.ui.system_theme = true;
    if let Ok(bytes) = std::fs::read(dir.join("ui.json"))
        && let Ok(ui) = serde_json::from_slice::<UiState>(&bytes)
    {
        let saved = serde_json::from_slice(&bytes).ok().and_then(|v| gridcraft_ui_egui::i18n::saved_language(&v));
        let language = saved.unwrap_or(app.ui.language);
        app.ui = ui;
        app.ui.language = language;
    }
    if let Ok(bytes) = std::fs::read(dir.join("prefs.json"))
        && let Ok(prefs) = serde_json::from_slice(&bytes)
    {
        app.session.prefs = prefs;
    }
}

/// How often the preferences are looked at; a change is written at the next look. Short enough
/// that nothing a user would miss is stale, long enough to cost nothing while the app is idle.
const PREFS_EVERY: Duration = Duration::from_secs(2);

/// What goes to `ui.json` — where the recent-documents list lives.
fn prefs_ui_bytes(app: &SheetApp) -> Vec<u8> {
    serde_json::to_vec_pretty(&app.ui).unwrap_or_default()
}

/// What goes to `prefs.json` — the engine's own preferences.
fn prefs_engine_bytes(app: &SheetApp) -> Vec<u8> {
    serde_json::to_vec_pretty(&app.session.prefs).unwrap_or_default()
}

/// The two files the desktop writes on its way out, in the app's own folder, which always exists.
fn prefs_files() -> (Option<PathBuf>, Option<PathBuf>) {
    let Some(dir) = DATA_DIR.get() else {
        return (None, None);
    };
    let _ = std::fs::create_dir_all(dir);
    (Some(dir.join("ui.json")), Some(dir.join("prefs.json")))
}

/// Write the preferences if they changed, at most every [`PREFS_EVERY`] (see [`prefs_watch`]).
fn save_prefs_if_due(app: &SheetApp, ui: &mut prefs_watch::Writer, engine: &mut prefs_watch::Writer) {
    if ui.due() {
        let bytes = prefs_ui_bytes(app);
        ui.store(&bytes);
    }
    if engine.due() {
        let bytes = prefs_engine_bytes(app);
        engine.store(&bytes);
    }
}

/// The workbooks Open offers, as on the desktop.
fn workbook_extensions() -> Option<Vec<String>> {
    file_picker::extensions(&[&["xlsx", "xlsm", "xls", "xlsb", "ods", "csv", "tsv", "txt", "json"]])
}

fn picture_extensions() -> Option<Vec<String>> {
    file_picker::extensions(&[&["png", "jpg", "jpeg"]])
}

/// Wait for a pick off the UI thread, read what it names and hand it to the app the way a
/// browser file input does: `(name, bytes)` pushed into the inbox the app polls each frame.
///
/// The desktop's `pick_open` returns a path instead, and `open_async` exists precisely for hosts
/// that cannot — on the web the bytes come from a `File` handle, here from the filesystem.
fn deliver(inbox: Inbox, ctx: egui::Context, picks: Receiver<Vec<PathBuf>>, notices: Notices) {
    let reading = std::thread::Builder::new().name("file read".into()).spawn(move || {
        let Ok(paths) = picks.recv() else {
            return;
        };
        let mut arrived = false;
        for path in paths {
            match std::fs::read(&path) {
                Ok(bytes) => {
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    log::info!("read {} ({} bytes)", path.display(), bytes.len());
                    inbox.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((name, bytes));
                    arrived = true;
                }
                Err(e) => {
                    log::error!("couldn't read {}: {e}", path.display());
                    notices.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(format!("Couldn't read {}: {e}", path.display()));
                }
            }
        }
        // The app is idle while it waits; wake it to use what arrived.
        if arrived {
            ctx.request_repaint();
        }
    });
    if let Err(e) = reading {
        log::error!("couldn't start the file-reading thread: {e}");
    }
}

/// Write the bytes the app handed to `download`, once the user has named a folder and file.
///
/// This is GridCraft's browser save path landing on a real filesystem: it asks where, then
/// writes there. The app's own folder (what Save suggests first) always works with no
/// permission at all; anywhere else under shared storage needs "All files access".
fn save(ctx: egui::Context, picks: Receiver<Vec<PathBuf>>, bytes: Vec<u8>, notices: Notices) {
    let writing = std::thread::Builder::new().name("file write".into()).spawn(move || {
        let Ok(paths) = picks.recv() else {
            return;
        };
        let Some(path) = paths.into_iter().next() else {
            return;
        };
        match std::fs::write(&path, &bytes) {
            Ok(()) => log::info!("wrote {} ({} bytes)", path.display(), bytes.len()),
            Err(e) => {
                log::error!("couldn't write {}: {e}", path.display());
                notices.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(format!("Couldn't write {}: {e}", path.display()));
            }
        }
        ctx.request_repaint();
    });
    if let Err(e) = writing {
        log::error!("couldn't start the file-writing thread: {e}");
    }
}

/// The Android `Services`: the asynchronous half of the desktop's, plus the picker.
///
/// Everything the desktop fills with a blocking dialog or a system integration stays `None`,
/// and that is deliberate on every field — see the module docs.
fn android_services(ctx: egui::Context, notices: Notices) -> Services {
    let inbox: Inbox = Inbox::default();

    let open_inbox = inbox.clone();
    let open_ctx = ctx.clone();
    let open_notices = notices.clone();
    let picture_ctx = ctx.clone();
    let picture_notices = notices.clone();
    let save_ctx = ctx.clone();
    let save_notices = notices.clone();

    Services {
        // File ▸ Open: the picked workbook arrives through the inbox.
        open_async: Some(Box::new(move || {
            let picks = file_picker::request(file_picker::Kind::Open, "Open \u{2014} Android", workbook_extensions(), None);
            deliver(open_inbox.clone(), open_ctx.clone(), picks, open_notices.clone());
        })),
        // Insert ▸ Pictures: its own inbox, so a cancelled pick cannot land in a later dialog.
        pick_picture_async: Some(Box::new(move |inbox: Inbox| {
            let picks = file_picker::request(file_picker::Kind::Open, "Insert Picture \u{2014} Android", picture_extensions(), None);
            deliver(inbox, picture_ctx.clone(), picks, picture_notices.clone());
        })),
        // File ▸ Save As, and every Backstage export: ask where, then write the bytes there.
        download: Some(Box::new(move |name: &str, bytes: &[u8]| {
            let picks = file_picker::request(file_picker::Kind::Save, "Save As \u{2014} Android", None, Some(name.to_string()));
            save(save_ctx.clone(), picks, bytes.to_vec(), save_notices.clone());
        })),
        inbox: Some(inbox),
        ..Default::default()
    }
}

/// A minimal file logger, so a sideloaded APK leaves a readable trace.
///
/// `logcat` is only reachable over adb; a file in the app's own data directory can be pulled with
/// any file manager, which is what a sideloaded build needs.
struct FileLogger {
    sink: Mutex<Option<std::fs::File>>,
}

impl log::Log for FileLogger {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, record: &log::Record) {
        if let Ok(mut guard) = self.sink.lock()
            && let Some(f) = guard.as_mut()
        {
            use std::io::Write;
            let _ = writeln!(f, "[{}] {} {}", record.level(), record.target(), record.args());
        }
    }
    fn flush(&self) {}
}

static LOGGER: OnceLock<FileLogger> = OnceLock::new();

fn init_logging(dir: &Path) {
    let Ok(file) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("gridcraft.log")) else {
        return;
    };
    let logger = LOGGER.get_or_init(|| FileLogger { sink: Mutex::new(None) });
    if let Ok(mut guard) = logger.sink.lock() {
        *guard = Some(file);
    }
    if log::set_logger(logger).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}

/// The Android entry point.
///
/// `android-activity` spawns a dedicated thread for this and calls it with the activity handle.
/// `#[unsafe(no_mangle)]` with the Rust ABI is the required shape (edition 2024 requires the
/// `unsafe(..)` wrapper around `no_mangle`), and it is the symbol the injected NativeActivity
/// looks for.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: winit::platform::android::activity::AndroidApp) {
    // Count this window while its loop runs (see `prefs_watch`).
    let _window = prefs_watch::counted_window();
    let data_dir = app.internal_data_path().unwrap_or_else(|| PathBuf::from("."));
    let _ = std::fs::create_dir_all(&data_dir);
    let _ = DATA_DIR.set(data_dir.clone());
    init_logging(&data_dir);
    log::info!("GridCraft {} starting on Android; data dir {}", env!("CARGO_PKG_VERSION"), data_dir.display());
    // The app's external files directory: always readable and writable with no permission, so the
    // picker offers it as a root and Save suggests it first (see `file_picker`).
    if let Some(ext) = app.external_data_path() {
        let _ = std::fs::create_dir_all(&ext);
        let _ = file_picker::EXT_DIR.set(ext);
    }
    // Fonts: a folder the user can drop a font file into over USB, pointed at where this app's font
    // scan looks (see `file_picker::register_fonts`).
    file_picker::register_fonts();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("GridCraft TR").with_app_id("org.gridcraft.tr"),
        // Required on Android: eframe hands this to
        // `EventLoopBuilderExtAndroid::with_android_app` and errors without it.
        android_app: Some(app),
        ..Default::default()
    };

    let result = eframe::run_native(
        "GridCraft",
        options,
        Box::new(|cc| {
            ime::connect(&cc.egui_ctx);
            let notices: Notices = Notices::default();
            let mut app = SheetApp::new(Session::new(), android_services(cc.egui_ctx.clone(), notices.clone()));
            load_prefs(&mut app);
            if let Some(rs) = &cc.wgpu_render_state {
                let info = rs.adapter.get_info();
                log::info!("wgpu adapter: {info:?}");
            } else {
                log::warn!("no wgpu render state");
            }
            let (ui_path, engine_path) = prefs_files();
            Ok(Box::new(Shell {
                inner: app,
                notices,
                modifiers: modifiers::Tracked::default(),
                keyboard: ime::Requests::default(),
                touch: touch_scroll::TouchScroll::default(),
                prefs_ui: prefs_watch::Writer::new(ui_path, PREFS_EVERY),
                prefs_engine: prefs_watch::Writer::new(engine_path, PREFS_EVERY),
            }))
        }),
    );

    match result {
        Ok(()) => log::info!("GridCraft exited normally"),
        Err(e) => log::error!("GridCraft stopped: {e}"),
    }
}

/// Wraps the real app so the platform can act on the frame around it: the picker, and the reports
/// of work that failed off the frame.
///
/// The same shape as the desktop shell (`apps/gridcraft/src/main.rs`) and the web build:
/// `SheetApp` stays untouched and the platform-specific layer hangs off the outside. Every method
/// is forwarded, so the app sees no difference.
struct Shell {
    inner: SheetApp,
    notices: Notices,
    /// Modifier keys, tracked here because the platform never reports them: winit's Android
    /// backend sends no `ModifiersChanged` at all, which is why Shift+click and every Ctrl
    /// shortcut are dead without this (see `modifiers`).
    modifiers: modifiers::Tracked,
    /// When the soft keyboard is wanted, for the Java activity (see [`ime`]).
    keyboard: ime::Requests,
    /// Two-finger scrolling, translated from touches into wheel events (see [`touch_scroll`]).
    touch: touch_scroll::TouchScroll,
    /// The preferences, written as the app runs rather than only on the way out: Android never
    /// gives that ending, so a swipe from Recents would otherwise take every preference with it
    /// (see [`prefs_watch`]). One writer per file, because they are two files.
    prefs_ui: prefs_watch::Writer,
    prefs_engine: prefs_watch::Writer,
}

impl Shell {
    /// Anything the picker's threads could not do, said out loud. Taking them one at a time means
    /// a repeated failure cannot pile up an unbounded list.
    fn show_notices(&mut self, ctx: &egui::Context) {
        let mut pending = self.notices.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(text) = pending.pop() else {
            return;
        };
        if !pending.is_empty() {
            pending.truncate(1);
        }
        drop(pending);
        egui::Window::new("GridCraft").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0)).show(
            ctx,
            |ui| {
                ui.spacing_mut().button_padding = egui::vec2(10.0, 8.0);
                ui.label(text);
                if ui.button("OK").clicked() {
                    *self.notices.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Vec::new();
                }
            },
        );
    }
}

impl eframe::App for Shell {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.inner.logic(ctx);
        save_prefs_if_due(&self.inner, &mut self.prefs_ui, &mut self.prefs_engine);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        // Before the app, so the frame it sees already has the modifiers a desktop backend would
        // have reported (see `modifiers`).
        // Keyboard text first, so the modifier tracking below stamps it like any other key.
        ime::drain(raw);
        let modifiers = self.modifiers.apply(raw);
        // Then the touches: winit's Android backend has no mouse and so sends no wheel events at
        // all, which is why nothing scrolled. A two-finger drag becomes one here (see
        // `touch_scroll`).
        self.touch.apply(raw, modifiers);
        self.inner.raw_input_hook(ctx, raw);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.inner.ui(ui);
        // After the app, so the picker and the report float above the grid.
        file_picker::draw(ui.ctx());
        self.show_notices(ui.ctx());
        self.keyboard.note_frame(ui.ctx());
    }

    fn on_exit(&mut self) {
        let (ui_bytes, engine_bytes) = (prefs_ui_bytes(&self.inner), prefs_engine_bytes(&self.inner));
        self.prefs_ui.store_now(&ui_bytes);
        self.prefs_engine.store_now(&engine_bytes);
    }
}
