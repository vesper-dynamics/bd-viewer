//! Shared native controls and asynchronous decode, with generation-safe state.
mod render;
use bd_gui::{HeaderMenuIntent, HeaderMenuState, TextField, motion::ContextChrome};
use bd_viewer::{
    catalog,
    decode::{self, Loaded},
    geometry::Geometry,
};
use gpui::{
    AppContext, Context, Entity, FocusHandle, Focusable, PathPromptOptions, Pixels, Point, Window,
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

const CHROME_HOLD: Duration = Duration::from_millis(2400);
const STATUS_HOLD: Duration = Duration::from_secs(3);

pub struct Viewer {
    files: Vec<PathBuf>,
    index: usize,
    loaded: Option<Loaded>,
    busy: bool,
    status: String,
    status_error: bool,
    status_generation: u64,
    geometry: Geometry,
    info: bool,
    show_address: bool,
    menu: HeaderMenuState,
    chrome: ContextChrome,
    chrome_hold_generation: u64,
    controls_hovered: bool,
    pointer: Option<Point<Pixels>>,
    focus: FocusHandle,
    address: Entity<TextField>,
    drag: Option<Point<Pixels>>,
    generation: u64,
}
impl Viewer {
    pub fn new(path: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let address = cx.new(|cx| {
            TextField::new("Location", "Path to image, PDF or folder…", "", 16384, cx)
                .expect("valid empty field")
        });
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut v = Self {
            files: Vec::new(),
            index: 0,
            loaded: None,
            busy: false,
            status: String::new(),
            status_error: false,
            status_generation: 0,
            geometry: Geometry::default(),
            info: false,
            show_address: false,
            menu: HeaderMenuState::default(),
            chrome: ContextChrome::new(Instant::now()),
            chrome_hold_generation: 0,
            controls_hovered: false,
            pointer: None,
            focus,
            address,
            drag: None,
            generation: 0,
        };
        if let Some(path) = path {
            v.open(path, cx);
        }
        v
    }
    pub fn ready(&self) -> bool {
        self.loaded.is_some() && !self.busy
    }
    fn chrome_pinned(&self) -> bool {
        self.loaded.is_none()
            || self.busy
            || self.menu.is_expanded()
            || self.show_address
            || self.info
            || self.controls_hovered
            || self.status_error
    }
    fn schedule_chrome_fade(&mut self, cx: &mut Context<Self>) {
        self.chrome_hold_generation = self.chrome_hold_generation.wrapping_add(1);
        let generation = self.chrome_hold_generation;
        cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(CHROME_HOLD + Duration::from_millis(20))
                .await;
            let _ = weak.update(cx, |v, cx| {
                if v.chrome_hold_generation != generation {
                    return;
                }
                let now = Instant::now();
                if v.chrome
                    .update(now, CHROME_HOLD, v.chrome_pinned(), cx.reduce_motion())
                {
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn interact(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        self.chrome.interact(now);
        self.chrome
            .update(now, CHROME_HOLD, self.chrome_pinned(), cx.reduce_motion());
        self.schedule_chrome_fade(cx);
        cx.notify();
    }
    fn set_controls_hovered(&mut self, hovered: bool, cx: &mut Context<Self>) {
        if self.controls_hovered == hovered {
            return;
        }
        self.controls_hovered = hovered;
        let now = Instant::now();
        if hovered {
            self.chrome.interact(now);
        }
        self.chrome
            .update(now, CHROME_HOLD, self.chrome_pinned(), cx.reduce_motion());
        if !hovered {
            self.schedule_chrome_fade(cx);
        }
        cx.notify();
    }
    fn set_transient_status(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.status = message.into();
        self.status_error = false;
        self.status_generation = self.status_generation.wrapping_add(1);
        let generation = self.status_generation;
        cx.spawn(async move |weak, cx| {
            cx.background_executor().timer(STATUS_HOLD).await;
            let _ = weak.update(cx, |v, cx| {
                if v.status_generation == generation && !v.status_error && !v.busy {
                    v.status.clear();
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn set_error_status(&mut self, error: String) {
        self.status = error;
        self.status_error = true;
        self.status_generation = self.status_generation.wrapping_add(1);
    }
    fn clear_status(&mut self) {
        self.status.clear();
        self.status_error = false;
        self.status_generation = self.status_generation.wrapping_add(1);
    }
    fn apply_menu(&mut self, intent: HeaderMenuIntent, w: &mut Window, cx: &mut Context<Self>) {
        let collapsed = self.menu.apply(intent);
        if collapsed {
            w.focus(&self.focus, cx);
        }
        self.interact(cx);
    }
    fn dismiss_overlays(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let had_overlay = self.menu.is_expanded() || self.show_address || self.info;
        self.menu.dismiss();
        self.show_address = false;
        self.info = false;
        if had_overlay {
            w.focus(&self.focus, cx);
            self.interact(cx);
        }
    }
    fn open(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        // Catalog paths remain lexical (no symlink resolution); make relative argv absolute.
        let path = if path.is_absolute() {
            path
        } else {
            std::env::current_dir()
                .map(|cwd| cwd.join(&path))
                .unwrap_or(path)
        };
        self.busy = true;
        self.status = "Opening…".into();
        self.status_error = false;
        self.generation += 1;
        let generation = self.generation;
        let task = cx.background_executor().spawn(async move {
            let (files, index) = catalog::discover(&path)?;
            let loaded = decode::load(&files[index], 1);
            Ok::<_, String>((files, index, loaded))
        });
        cx.spawn(async move |weak, cx| {
            let result = task.await;
            let _ = weak.update(cx, |v, cx| {
                if v.generation != generation {
                    return;
                }
                v.busy = false;
                match result {
                    Ok((files, index, loaded)) => {
                        v.files = files;
                        v.index = index;
                        v.set_result(loaded, cx);
                        v.sync_address(cx);
                        v.show_address = false;
                        v.menu.dismiss();
                        v.geometry = Geometry::default();
                        v.interact(cx);
                    }
                    Err(e) => {
                        v.set_error_status(e);
                        v.interact(cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        self.interact(cx);
    }
    fn sync_address(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.files.get(self.index).and_then(|p| p.to_str()) {
            self.address.update(cx, |field, cx| {
                let _ = field.set_text(path.to_owned(), cx);
            });
        }
    }
    fn show_path(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.menu.dismiss();
        self.show_address = true;
        w.focus(&self.address.read(cx).focus_handle(cx), cx);
        self.interact(cx);
    }
    fn open_address(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let path = PathBuf::from(self.address.read(cx).text());
        if !path.as_os_str().is_empty() {
            w.focus(&self.focus, cx);
            self.open(path, cx);
        }
    }
    fn set_result(&mut self, result: Result<Loaded, String>, cx: &mut Context<Self>) {
        match result {
            Ok(loaded) => {
                self.replace_loaded(loaded, cx);
                self.clear_status();
            }
            Err(error) => {
                if let Some(old) = self.loaded.take() {
                    cx.drop_image(old.image, None);
                }
                self.set_error_status(error);
            }
        }
    }
    fn replace_loaded(&mut self, loaded: Loaded, cx: &mut Context<Self>) {
        if let Some(old) = self.loaded.replace(loaded) {
            cx.drop_image(old.image, None);
        }
    }
    fn select(&mut self, index: usize, page: u32, cx: &mut Context<Self>) {
        if self.busy || index >= self.files.len() {
            return;
        }
        let path = self.files[index].clone();
        self.busy = true;
        self.status = "Loading…".into();
        self.status_error = false;
        self.generation += 1;
        let generation = self.generation;
        let task = cx
            .background_executor()
            .spawn(async move { decode::load(&path, page) });
        cx.spawn(async move |weak, cx| {
            let result = task.await;
            let _ = weak.update(cx, |v, cx| {
                if v.generation != generation {
                    return;
                }
                v.busy = false;
                if index != v.index {
                    v.geometry = Geometry::default();
                }
                v.index = index;
                v.set_result(result, cx);
                v.sync_address(cx);
                v.interact(cx);
            });
        })
        .detach();
        self.interact(cx);
    }
    fn browse(&mut self, forward: bool, cx: &mut Context<Self>) {
        if let Some(i) = if forward {
            self.index.checked_add(1).filter(|&i| i < self.files.len())
        } else {
            self.index.checked_sub(1)
        } {
            self.select(i, 1, cx);
        }
    }
    fn page(&mut self, forward: bool, cx: &mut Context<Self>) {
        if let Some(l) = &self.loaded
            && let Some(page) = if forward {
                l.page.checked_add(1).filter(|&p| p <= l.pages)
            } else {
                l.page.checked_sub(1).filter(|&p| p >= 1)
            }
        {
            self.select(self.index, page, cx);
        }
    }
    fn rotate(&mut self, clockwise: bool, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(l) = self.loaded.clone() else { return };
        self.busy = true;
        self.generation += 1;
        let generation = self.generation;
        let task = cx
            .background_executor()
            .spawn(async move { decode::rotate(l, clockwise) });
        cx.spawn(async move |weak, cx| {
            let result = task.await;
            let _ = weak.update(cx, |v, cx| {
                if v.generation != generation {
                    return;
                }
                v.busy = false;
                match result {
                    Ok(loaded) => {
                        v.replace_loaded(loaded, cx);
                        v.set_transient_status("Display rotated losslessly · source unchanged", cx);
                        v.geometry = Geometry::default();
                        v.interact(cx);
                    }
                    Err(e) => {
                        v.set_error_status(e);
                        v.interact(cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        self.interact(cx);
    }
    fn picker(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.menu.dismiss();
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open image or PDF".into()),
        });
        cx.spawn(async move |weak, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = weak.update(cx, |v, cx| v.open(path, cx));
            }
        })
        .detach();
    }
    /// Full-bleed primary surface: contextual overlays never resize the document.
    fn area(&self, w: &Window) -> [f32; 2] {
        let s = w.viewport_size();
        [f32::from(s.width).max(1.), f32::from(s.height).max(1.)]
    }
    fn dims(&self) -> [f32; 2] {
        self.loaded
            .as_ref()
            .map(|l| [l.width as f32, l.height as f32])
            .unwrap_or([1., 1.])
    }
    fn zoom(&mut self, factor: f32, w: &Window, cx: &mut Context<Self>) {
        if self.loaded.is_some() {
            self.geometry.zoom_by(factor, self.dims(), self.area(w));
            self.interact(cx);
        }
    }
    fn fit(&mut self, cx: &mut Context<Self>) {
        self.geometry = Geometry::default();
        self.interact(cx);
    }
    fn actual(&mut self, w: &Window, cx: &mut Context<Self>) {
        self.geometry.zoom = Some(1.);
        self.geometry.clamp(self.dims(), self.area(w));
        self.interact(cx);
    }
    fn toggle_fit_or_actual(&mut self, w: &Window, cx: &mut Context<Self>) {
        if self.geometry.zoom.is_some() {
            self.fit(cx);
        } else {
            self.actual(w, cx);
        }
    }
    fn toggle_info(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.loaded.is_some() {
            self.info = !self.info;
            if !self.info {
                w.focus(&self.focus, cx);
            }
            self.interact(cx);
        }
    }
    fn key(&mut self, event: &gpui::KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if w.default_prevented() {
            return;
        }
        let key = &event.keystroke;
        let mods = &key.modifiers;
        if key.key == "escape" && (self.show_address || self.menu.is_expanded() || self.info) {
            self.dismiss_overlays(w, cx);
            w.prevent_default();
            cx.stop_propagation();
            return;
        }
        if mods.control && key.key == "o" {
            self.picker(cx);
            return;
        }
        if mods.control && key.key == "l" {
            self.show_path(w, cx);
            return;
        }
        if self.address.read(cx).focus_handle(cx).is_focused(w) {
            if key.key == "enter" && !event.is_held {
                self.open_address(w, cx);
                w.prevent_default();
                cx.stop_propagation();
            }
            return;
        }
        if mods.control || mods.alt || mods.platform || mods.function {
            return;
        }
        match key.key.as_str() {
            "left" => self.browse(false, cx),
            "right" => self.browse(true, cx),
            "pageup" => self.page(false, cx),
            "pagedown" => self.page(true, cx),
            "+" | "=" => self.zoom(1.2, w, cx),
            "-" => self.zoom(1. / 1.2, w, cx),
            "f" => self.fit(cx),
            "1" => self.actual(w, cx),
            "r" => self.rotate(!mods.shift, cx),
            "i" => self.toggle_info(w, cx),
            _ => return,
        }
        w.prevent_default();
        cx.stop_propagation();
    }
    fn chrome_opacity(&mut self, w: &mut Window, cx: &mut Context<Self>) -> f32 {
        let now = Instant::now();
        self.chrome
            .update(now, CHROME_HOLD, self.chrome_pinned(), cx.reduce_motion());
        if self.chrome.moving(now) {
            w.request_animation_frame();
        }
        self.chrome.opacity(now)
    }
}
