//! GridCraft on Android (arm64-v8a): the real engine and egui shell, running on winit's
//! NativeActivity backend.
//!
//! # What this crate is
//!
//! A shell around the *unmodified* GridCraft crates — `gridcraft-engine` (the workbook model,
//! the formula engine, XLSX) and `gridcraft-ui-egui` (the ribbon, Backstage, grid, dialogs).
//! Nothing in those crates is patched. This crate supplies only what `apps/gridcraft` would
//! normally supply: the [`Services`] implementation, the preferences files, the window options
//! and the entry point. The same shape the PhotoCraft, VectorCraft and WordCraft ports used.
//!
//! # Why a separate crate, and not a feature on `apps/gridcraft`
//!
//! That crate cannot build for Android as written: it carries native dialogs (`rfd`), the OS
//! clipboard (`arboard`), a control server and a desktop appearance watcher. Verified with
//! `cargo check -p gridcraft --target aarch64-linux-android`: `arboard` stops first, with
//! `cannot find Set in module platform` — it has no Android backend at all — and `rfd` fails the
//! same way with `the trait bound FileDialog: FilePickerDialogImpl is not satisfied`.
//!
//! `gridcraft_ui_egui::Services` is a plain struct of `Option<Box<dyn Fn…>>` fields that derives
//! `Default`, so the fix is not to patch the app but to build a platform that supplies what it
//! can and omits the rest. Its `ui-egui` is Android-clean: `cargo check -p gridcraft-ui-egui
//! --target aarch64-linux-android` passes with no changes.
//!
//! # Which half of the seam this shell fills, and why it is not `pick_open`/`pick_save`
//!
//! GridCraft's dialogs come in two shapes. `pick_open` and `pick_save` are the *blocking* ones —
//! on the desktop they run `rfd` in line and return the chosen path immediately. That cannot
//! work here: a picker this shell has to *draw* needs the frame to end and come back, so a
//! function that must return a path now can never show one. Leaving both `None` is what makes
//! the app take its other branch, the one it already has for hosts that cannot block — the
//! browser build's:
//!
//! - **Open / Insert Picture** — `open_async` and `pick_picture_async` start the pick, and the
//!   file arrives later through `Services::inbox` as `(name, bytes)`, exactly as a browser
//!   file input delivers it. The app opens or inserts it on the next frame.
//! - **Save As / Export** — `download(name, bytes)` is handed the finished file, exactly as the
//!   browser is. Here it asks for a path first and writes there.
//!
//! So every dialog is reachable, and the only visible difference from the desktop is that Save
//! asks for the folder (the app is not the one holding a path afterwards — see "Gaps").
//!
//! # Feature notes
//!
//! - `android-native-activity` **must** be on. Without a backend feature, `android-activity` is
//!   pulled with no backend and the build fails with `file not found for module activity_impl`
//!   plus `Either "game-activity" or "native-activity" must be enabled as features`.
//! - `accesskit` **must** be off, and here it is unreachable: `ui-egui` has no eframe dependency
//!   at all, so this crate is the only eframe user in the graph and never asks for it.
//! - `NativeOptions::android_app` must be `Some(..)`: eframe hands it to
//!   `EventLoopBuilderExtAndroid::with_android_app` and returns an error without it.
//!
//! # What Android cannot do yet
//!
//! Honest gaps, not oversights:
//!
//! - **A saved workbook does not learn its own path.** The desktop's `pick_save` hands the path
//!   back to the app, which records it, so the next Ctrl+S writes silently to the same file.
//!   This shell is given the bytes instead (that is the seam), so the write happens here and the
//!   session keeps `path = None`: the title bar stays "Book1" and the next Save asks again. The
//!   bytes written are the document's, so nothing is lost — it is the remembering that is
//!   missing. Anything else would have to guess which document was active when the user
//!   answered, and saving the wrong workbook over a file is worse than asking twice.
//! - **No system clipboard.** `arboard` has no Android backend, so `copy_html` and `paste_html`
//!   stay `None`: Cut/Copy/Paste of cells falls back to whatever egui itself can do, and the
//!   HTML flavour that keeps pasted numbers numeric is gone with it.
//! - **No opening links.** `open_url` stays `None`, so the Discord/website/GitHub links in the
//!   credits and the Backstage do nothing — that needs an `Intent` through JNI.
//! - **No printing.** `print` stays `None`; File ▸ Print reports what GridCraft's own fallback
//!   says rather than handing a PDF to a print service.
//! - **No stylus pressure or tilt.** A pen degrades to ordinary touch.
//! - **No system title bar.** The app draws its own, which is what the tablet shows, fullscreen.
//!
//! The workbook model, the formula engine, the grid and the XLSX writer are platform-neutral and
//! unaffected, and the interface fonts are embedded, so text works with no system font folder.
//!
//! Everything here is Android-only; on other targets the crate is empty, so the workspace still
//! builds and tests on the desktop. The platform-neutral pieces (modifier tracking, two-finger
//! scrolling) also build for their unit tests.

#[cfg(target_os = "android")]
mod file_picker;
#[cfg(target_os = "android")]
mod ime;
#[cfg(any(target_os = "android", test))]
mod modifiers;
#[cfg(target_os = "android")]
mod prefs_watch;
#[cfg(target_os = "android")]
mod shell;
#[cfg(any(target_os = "android", test))]
mod touch_scroll;
