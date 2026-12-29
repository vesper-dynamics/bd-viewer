//! Shared native controls and asynchronous decode, with generation-safe state.
mod render;
use bd_gui::TextField;
use bd_viewer::{
    catalog,
    decode::{self, Loaded},
    geometry::Geometry,
};
use gpui::{
    AppContext, Context, Entity, FocusHandle, Focusable, PathPromptOptions, Pixels, Point, Window,
    px,
};
use std::path::PathBuf;
pub struct Viewer {
    files: Vec<PathBuf>,
    index: usize,
    loaded: Option<Loaded>,
    busy: bool,
    status: String,
    geometry: Geometry,
    info: bool,
    show_address: bool,
    more_open: bool,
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
            geometry: Geometry::default(),
            info: false,
            show_address: false,
            more_open: false,
            focus,
            address,
            drag: None,
            generation: 0,
        };
        if let Some(path) = path {
            v.open(path, cx)
        }
        v
    }
    pub fn ready(&self) -> bool {
        self.loaded.is_some() && !self.busy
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
                        v.geometry = Geometry::default();
                    }
                    Err(e) => v.status = e,
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn sync_address(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.files.get(self.index).and_then(|p| p.to_str()) {
            self.address.update(cx, |field, cx| {
                let _ = field.set_text(path.to_owned(), cx);
            });
        }
    }
    fn show_path(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.more_open = false;
        self.show_address = true;
        w.focus(&self.address.read(cx).focus_handle(cx), cx);
        cx.notify();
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
                self.status.clear();
            }
            Err(error) => {
                if let Some(old) = self.loaded.take() {
                    cx.drop_image(old.image, None);
                }
                self.status = error;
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
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn browse(&mut self, forward: bool, cx: &mut Context<Self>) {
        if let Some(i) = if forward {
            self.index.checked_add(1).filter(|&i| i < self.files.len())
        } else {
            self.index.checked_sub(1)
        } {
            self.select(i, 1, cx)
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
            self.select(self.index, page, cx)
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
                        v.status = "Display rotated losslessly · source unchanged".into();
                        v.geometry = Geometry::default();
                    }
                    Err(e) => v.status = e,
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn picker(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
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
    fn area(&self, w: &Window) -> [f32; 2] {
        let s = w.viewport_size();
        [
            (f32::from(s.width)
                - if self.info && self.loaded.is_some() && s.width >= px(760.) {
                    261.
                } else if self.info && self.loaded.is_some() {
                    211.
                } else {
                    0.
                })
            .max(1.),
            (f32::from(s.height)
                - bd_gui::HEADER_HEIGHT
                - if self.show_address { 39. } else { 0. }
                - if self.loaded.is_some() || !self.status.is_empty() {
                    29.
                } else {
                    0.
                })
            .max(1.),
        ]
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
            cx.notify();
        }
    }
    fn fit(&mut self, cx: &mut Context<Self>) {
        self.geometry = Geometry::default();
        cx.notify();
    }
    fn actual(&mut self, w: &Window, cx: &mut Context<Self>) {
        self.geometry.zoom = Some(1.);
        self.geometry.clamp(self.dims(), self.area(w));
        cx.notify();
    }
    fn key(&mut self, event: &gpui::KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let mods = &key.modifiers;
        if key.key == "escape" && (self.show_address || self.more_open) {
            self.more_open = false;
            self.show_address = false;
            w.focus(&self.focus, cx);
            cx.notify();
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
            "i" => {
                self.info = !self.info;
                cx.notify();
            }
            _ => return,
        }
        w.prevent_default();
        cx.stop_propagation();
    }
}
