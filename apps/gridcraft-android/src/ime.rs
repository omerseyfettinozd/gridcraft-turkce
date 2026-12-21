//! Text from the soft keyboard, delivered by the Java activity (`android/java/.../MainActivity.java`).
//!
//! NativeActivity offers the keyboard no text connection, so Backspace from a soft keyboard was
//! lost and letters without a key code (Turkish ğ, ş, ı…) could not be typed. The activity owns
//! a real connection and calls the three `Java_…` functions below; the characters and keys wait
//! here until the next frame's [`drain`] puts them into egui's input, before the app sees it.
//!
//! The activity also asks [`Java_org_gridcraft_tr_MainActivity_nativeImeWanted`] whether a text
//! field wants the keyboard, so it can show and hide it; [`note_frame`] keeps that answer current.

use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

static PENDING: Mutex<Vec<egui::Event>> = Mutex::new(Vec::new());
static CONTEXT: OnceLock<egui::Context> = OnceLock::new();
/// 0 = no field wants the keyboard; otherwise a request number that changes on every new request.
static REQUEST: AtomicI32 = AtomicI32::new(0);

/// Lets keyboard input wake the app, which sleeps while nothing happens.
pub fn connect(ctx: &egui::Context) {
    let _ = CONTEXT.set(ctx.clone());
}

fn push(events: impl IntoIterator<Item = egui::Event>) {
    PENDING.lock().unwrap_or_else(PoisonError::into_inner).extend(events);
    if let Some(ctx) = CONTEXT.get() {
        ctx.request_repaint();
    }
}

fn key(key: egui::Key) -> [egui::Event; 2] {
    let event = |pressed| egui::Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: egui::Modifiers::NONE };
    [event(true), event(false)]
}

/// Keyboard input that arrived since the last frame, appended to this frame's events.
pub fn drain(raw: &mut egui::RawInput) {
    raw.events.append(&mut PENDING.lock().unwrap_or_else(PoisonError::into_inner));
}

/// What the activity reads to show or hide the keyboard: on when a field wants text input, and a
/// new request when it starts wanting it or the user taps while it does (so a keyboard the user
/// swiped away comes back when they tap the cell again).
#[derive(Default)]
pub struct Requests {
    wanted: bool,
    count: i32,
}

impl Requests {
    pub fn note_frame(&mut self, ctx: &egui::Context) {
        let wanted = ctx.output(|o| o.ime.is_some());
        let tapped = ctx.input(|i| i.pointer.any_released());
        if wanted && (!self.wanted || tapped) {
            self.count = self.count.wrapping_add(1).max(1);
        }
        self.wanted = wanted;
        REQUEST.store(if wanted { self.count } else { 0 }, Ordering::Relaxed);
    }
}

// Must match `MainActivity.java`.
fn named(code: i32) -> Option<egui::Key> {
    Some(match code {
        1 => egui::Key::Backspace,
        2 => egui::Key::Delete,
        3 => egui::Key::Enter,
        4 => egui::Key::Tab,
        5 => egui::Key::ArrowLeft,
        6 => egui::Key::ArrowRight,
        7 => egui::Key::ArrowUp,
        8 => egui::Key::ArrowDown,
        9 => egui::Key::Escape,
        _ => return None,
    })
}

/// A character the keyboard committed.
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_gridcraft_tr_MainActivity_nativeText(_env: *mut std::ffi::c_void, _class: *mut std::ffi::c_void, code_point: i32) {
    if let Some(c) = u32::try_from(code_point).ok().and_then(char::from_u32) {
        push([egui::Event::Text(c.to_string())]);
    }
}

/// An editing key (Backspace, Enter…) from the keyboard.
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_gridcraft_tr_MainActivity_nativeKey(_env: *mut std::ffi::c_void, _class: *mut std::ffi::c_void, code: i32) {
    if let Some(k) = named(code) {
        push(key(k));
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_gridcraft_tr_MainActivity_nativeImeWanted(_env: *mut std::ffi::c_void, _class: *mut std::ffi::c_void) -> i32 {
    REQUEST.load(Ordering::Relaxed)
}
