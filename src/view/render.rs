//! Shared window chrome and one retained GPU image; transforms do not re-read files.
use super::Viewer;
use bd_gui::{
    ActionAvailability, ButtonVariant, Icon, Role, action_button, col, color, divider_h, divider_v,
    drag_spacer, icon_button, icon_view, keyboard_group, resize_grips, row, titlebar_shell,
};
use gpui::{Context, Div, MouseButton, Window, div, img, prelude::*, px};
fn available(ok: bool) -> ActionAvailability {
    if ok {
        ActionAvailability::Ready
    } else {
        ActionAvailability::Disabled
    }
}
impl Viewer {
    fn chrome(&self, window: &Window) -> Div {
        let client = matches!(
            window.window_decorations(),
            gpui::Decorations::Client { .. }
        );
        let controls = window.window_controls();
        let maximized = window.is_maximized();
        let brand = row()
            .h_full()
            .px_2()
            .gap_2()
            .child(icon_view(Icon::Preview, 18., Role::Accent))
            .child(
                div()
                    .text_color(color(Role::Body))
                    .child("Baby Dragon Viewer"),
            )
            .when(client, |d| {
                d.on_mouse_down(gpui::MouseButton::Left, |event, window, _| {
                    if event.click_count == 2 {
                        window.zoom_window();
                    } else {
                        window.start_window_move();
                    }
                })
                .on_mouse_down(gpui::MouseButton::Right, |event, window, _| {
                    window.show_window_menu(event.position)
                })
            });
        titlebar_shell()
            .child(brand)
            .child(drag_spacer(client))
            .when(client, |d| {
                d.when(controls.minimize, |d| {
                    d.child(
                        icon_button("win-min", Icon::Minimize, "Minimize", false)
                            .on_click(|_, w, _| w.minimize_window()),
                    )
                })
                .when(controls.maximize, |d| {
                    d.child(
                        icon_button(
                            "win-max",
                            if maximized {
                                Icon::Restore
                            } else {
                                Icon::Maximize
                            },
                            if maximized { "Restore" } else { "Maximize" },
                            false,
                        )
                        .on_click(|_, w, _| w.zoom_window()),
                    )
                })
                .child(
                    icon_button("win-close", Icon::Close, "Close window", false)
                        .on_click(|_, w, _| w.remove_window()),
                )
            })
    }
    fn toolbar(&self, cx: &mut Context<Self>) -> Div {
        let ready = self.ready();
        let l = self.loaded.as_ref();
        let b = ButtonVariant::Secondary;
        row()
            .h(px(44.))
            .px_2()
            .gap_1()
            .overflow_hidden()
            .bg(color(Role::Panel))
            .child(action_button(
                "open",
                "Open…",
                ButtonVariant::Primary,
                available(!self.busy),
                cx.listener(|v, _, _, cx| v.picker(cx)),
            ))
            .child(action_button(
                "previous",
                "←",
                b,
                available(!self.busy && self.index > 0),
                cx.listener(|v, _, _, cx| v.browse(false, cx)),
            ))
            .child(action_button(
                "next",
                "→",
                b,
                available(!self.busy && self.index + 1 < self.files.len()),
                cx.listener(|v, _, _, cx| v.browse(true, cx)),
            ))
            .child(action_button(
                "minus",
                "−",
                b,
                available(ready),
                cx.listener(|v, _, w, cx| v.zoom(1. / 1.2, w, cx)),
            ))
            .child(action_button(
                "plus",
                "+",
                b,
                available(ready),
                cx.listener(|v, _, w, cx| v.zoom(1.2, w, cx)),
            ))
            .child(action_button(
                "fit",
                "Fit",
                b,
                available(ready),
                cx.listener(|v, _, _, cx| v.fit(cx)),
            ))
            .child(action_button(
                "actual",
                "1:1",
                b,
                available(ready),
                cx.listener(|v, _, w, cx| v.actual(w, cx)),
            ))
            .child(action_button(
                "rotate-left",
                "↶",
                b,
                available(ready),
                cx.listener(|v, _, _, cx| v.rotate(false, cx)),
            ))
            .child(action_button(
                "rotate-right",
                "↷",
                b,
                available(ready),
                cx.listener(|v, _, _, cx| v.rotate(true, cx)),
            ))
            .when(l.is_some_and(|l| l.format == "PDF"), |d| {
                d.child(action_button(
                    "previous-page",
                    "Pg ↑",
                    b,
                    available(ready && l.is_some_and(|l| l.page > 1)),
                    cx.listener(|v, _, _, cx| v.page(false, cx)),
                ))
                .child(action_button(
                    "next-page",
                    "Pg ↓",
                    b,
                    available(ready && l.is_some_and(|l| l.page < l.pages)),
                    cx.listener(|v, _, _, cx| v.page(true, cx)),
                ))
            })
            .child(div().flex_1())
            .child(action_button(
                "info",
                "Info",
                if self.info { ButtonVariant::Primary } else { b },
                available(l.is_some()),
                cx.listener(|v, _, _, cx| {
                    v.info = !v.info;
                    cx.notify()
                }),
            ))
    }
    fn viewport(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let [x, y, width, height] = self.geometry.rect(self.dims(), self.area(w));
        div()
            .relative()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .overflow_hidden()
            .bg(bd_gui::canvas_bg())
            .on_scroll(cx.listener(|v, e: &gpui::ScrollEvent, w, cx| {
                let dy = f32::from(e.delta.pixel_delta(px(24.)).y);
                if dy.is_finite() && dy != 0. {
                    v.zoom((dy * 0.003).clamp(-0.7, 0.7).exp(), w, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|v, e: &gpui::MouseDownEvent, _, _| {
                    v.drag = Some(e.position);
                }),
            )
            .on_mouse_up(MouseButton::Left, cx.listener(|v, _, _, _| v.drag = None))
            .on_mouse_move(cx.listener(|v, e: &gpui::MouseMoveEvent, w, cx| {
                if e.pressed_button != Some(MouseButton::Left) {
                    v.drag = None;
                    return;
                }
                if let Some(old) = v.drag.replace(e.position) {
                    v.geometry.pan[0] += f32::from(e.position.x - old.x);
                    v.geometry.pan[1] += f32::from(e.position.y - old.y);
                    v.geometry.clamp(v.dims(), v.area(w));
                    cx.notify();
                }
            }))
            .when_some(self.loaded.as_ref(), |d, l| {
                d.child(
                    img(l.image.clone())
                        .id("viewer-image")
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .w(px(width))
                        .h(px(height))
                        .object_fit(gpui::ObjectFit::Contain),
                )
            })
            .when(self.loaded.is_none(), |d| {
                d.flex().justify_center().items_center().child(
                    col()
                        .items_center()
                        .gap_3()
                        .child(icon_view(Icon::Preview, 48., Role::Accent))
                        .child(div().text_size(px(18.)).child("Open an image or PDF"))
                        .child(
                            div()
                                .text_color(color(Role::Muted))
                                .child("PNG · JPEG · WebP · GIF · PDF"),
                        )
                        .child(div().text_color(color(Role::Muted)).child(
                            if self.status.is_empty() {
                                "Choose Open or press Ctrl+O".into()
                            } else {
                                self.status.clone()
                            },
                        )),
                )
            })
    }
    fn info_panel(&self, w: &Window) -> Div {
        let Some(l) = self.loaded.as_ref() else {
            return div();
        };
        let mut panel = col()
            .w(px(260.))
            .h_full()
            .p_3()
            .gap_3()
            .overflow_hidden()
            .bg(color(Role::Panel))
            .child(div().text_size(px(16.)).child("Details"))
            .child(divider_h())
            .child(format!("Format   {}", l.format))
            .child(format!("Dimensions   {} × {}", l.width, l.height))
            .child(format!(
                "Scale   {:.0}%",
                100. * self.geometry.scale(self.dims(), self.area(w))
            ))
            .child(format!("Size   {:.2} MiB", l.bytes as f64 / 1_048_576.))
            .when(l.pages > 1, |d| {
                d.child(format!("PDF page   {} / {}", l.page, l.pages))
            })
            .when(l.image.frame_count() > 1, |d| {
                d.child(format!("Animation   {} frames", l.image.frame_count()))
            })
            .when(l.animation_limited, |d| {
                d.child(
                    div()
                        .text_color(color(Role::Muted))
                        .child("Animation preview capped"),
                )
            })
            .child(divider_h())
            .child("EXIF");
        if l.exif.0.is_empty() {
            panel = panel.child(
                div()
                    .text_color(color(Role::Muted))
                    .child("No supported metadata"),
            );
        }
        for (label, value) in &l.exif.0 {
            panel = panel.child(
                col()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(color(Role::Muted))
                            .child(*label),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .overflow_hidden()
                            .child(value.clone()),
                    ),
            );
        }
        panel
    }
}
impl gpui::Render for Viewer {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_info = self.info && w.viewport_size().width >= px(760.);
        let title = self
            .files
            .get(self.index)
            .and_then(|p| p.file_name())
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "No document open".into());
        let summary = self
            .loaded
            .as_ref()
            .map(|l| {
                format!(
                    "{} / {}  ·  {} × {}  ·  {:.0}%{}",
                    self.index + 1,
                    self.files.len(),
                    l.width,
                    l.height,
                    100. * self.geometry.scale(self.dims(), self.area(w)),
                    if l.format == "PDF" {
                        format!("  ·  Page {} / {}", l.page, l.pages)
                    } else {
                        String::new()
                    }
                )
            })
            .unwrap_or_default();
        keyboard_group(div().relative())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .size_full()
            .flex()
            .flex_col()
            .bg(bd_gui::canvas_bg())
            .text_color(color(Role::Body))
            .child(self.chrome(w))
            .child(self.toolbar(cx))
            .child(
                row()
                    .h(px(38.))
                    .px_2()
                    .gap_2()
                    .bg(color(Role::Panel))
                    .child(div().flex_1().min_w(px(90.)).child(self.address.clone()))
                    .child(action_button(
                        "go",
                        "Open path",
                        ButtonVariant::Secondary,
                        available(!self.busy),
                        cx.listener(|v, _, w, cx| v.open_address(w, cx)),
                    )),
            )
            .child(divider_h())
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .child(self.viewport(w, cx))
                    .when(has_info, |d| d.child(divider_v()).child(self.info_panel(w))),
            )
            .child(divider_h())
            .child(
                row()
                    .h(px(28.))
                    .px_2()
                    .gap_2()
                    .text_size(px(12.))
                    .text_color(color(Role::Muted))
                    .child(div().flex_1().overflow_hidden().child(title))
                    .child(div().flex_1().overflow_hidden().child(self.status.clone()))
                    .child(summary),
            )
            .children(resize_grips(w))
    }
}
