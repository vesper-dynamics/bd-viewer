//! Shared window chrome and one retained GPU image; transforms do not re-read files.
use super::Viewer;
use bd_gui::{
    ActionAvailability, ButtonVariant, Icon, Role, action_button, col, color, divider_h, divider_v,
    drag_spacer, icon_button, icon_view, keyboard_group, resize_grips, row, titlebar_shell,
};
use gpui::{Context, Div, IntoElement, MouseButton, Window, div, img, prelude::*, px};
fn available(ok: bool) -> ActionAvailability {
    if ok {
        ActionAvailability::Ready
    } else {
        ActionAvailability::Disabled
    }
}
impl Viewer {
    fn chrome(&self, w: &Window, cx: &mut Context<Self>, title: String) -> Div {
        let client = matches!(w.window_decorations(), gpui::Decorations::Client { .. });
        let ready = self.ready();
        let pdf = self.loaded.as_ref().filter(|l| l.format == "PDF");
        let wide = w.viewport_size().width >= px(780.);
        titlebar_shell()
            .when(client && !w.is_maximized() && !w.is_fullscreen(), |d| {
                d.rounded_t_xl()
            })
            .child(
                row()
                    .h_full()
                    .px_1()
                    .gap_1()
                    .flex_none()
                    .child(icon_view(Icon::Preview, 18., Role::Accent))
                    .when(self.files.is_empty() && wide, |d| d.child("Viewer"))
                    .when(client, |d| {
                        d.on_mouse_down(MouseButton::Left, |e, w, _| {
                            if e.click_count == 2 {
                                w.zoom_window()
                            } else {
                                w.start_window_move()
                            }
                        })
                        .on_mouse_down(MouseButton::Right, |e, w, _| w.show_window_menu(e.position))
                    }),
            )
            .child(action_button(
                "open",
                "Open",
                ButtonVariant::Ghost,
                available(!self.busy),
                cx.listener(|v, _, _, cx| v.picker(cx)),
            ))
            .when(self.files.len() > 1, |d| {
                d.child(
                    action_button(
                        "previous",
                        "←",
                        ButtonVariant::Ghost,
                        available(!self.busy && self.index > 0),
                        cx.listener(|v, _, _, cx| v.browse(false, cx)),
                    )
                    .aria_label("Previous file"),
                )
                .child(
                    action_button(
                        "next",
                        "→",
                        ButtonVariant::Ghost,
                        available(!self.busy && self.index + 1 < self.files.len()),
                        cx.listener(|v, _, _, cx| v.browse(true, cx)),
                    )
                    .aria_label("Next file"),
                )
            })
            .when_some(pdf, |d, l| {
                d.child(
                    action_button(
                        "previous-page",
                        "‹",
                        ButtonVariant::Ghost,
                        available(ready && l.page > 1),
                        cx.listener(|v, _, _, cx| v.page(false, cx)),
                    )
                    .aria_label("Previous page"),
                )
                .when(wide, |d| d.child(format!("{} / {}", l.page, l.pages)))
                .child(
                    action_button(
                        "next-page",
                        "›",
                        ButtonVariant::Ghost,
                        available(ready && l.page < l.pages),
                        cx.listener(|v, _, _, cx| v.page(true, cx)),
                    )
                    .aria_label("Next page"),
                )
            })
            .when(!self.files.is_empty() && wide, |d| {
                d.child(
                    div()
                        .max_w(px(170.))
                        .min_w(px(0.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(title),
                )
            })
            .child(drag_spacer(client))
            .when(ready && wide, |d| {
                d.child(
                    action_button(
                        "minus",
                        "−",
                        ButtonVariant::Ghost,
                        available(ready),
                        cx.listener(|v, _, w, cx| v.zoom(1. / 1.2, w, cx)),
                    )
                    .aria_label("Zoom out"),
                )
                .child(
                    action_button(
                        "plus",
                        "+",
                        ButtonVariant::Ghost,
                        available(ready),
                        cx.listener(|v, _, w, cx| v.zoom(1.2, w, cx)),
                    )
                    .aria_label("Zoom in"),
                )
                .child(action_button(
                    "fit",
                    "Fit",
                    ButtonVariant::Ghost,
                    available(ready),
                    cx.listener(|v, _, _, cx| v.fit(cx)),
                ))
            })
            .child(
                icon_button("more", Icon::Menu, "More actions", self.more_open).on_click(
                    cx.listener(|v, _, _, cx| {
                        v.more_open = !v.more_open;
                        cx.notify();
                    }),
                ),
            )
            .child(bd_gui::header_window_buttons(w, |_, w, _| {
                w.remove_window()
            }))
    }
    fn more(&self, w: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ready = self.ready();
        let action = ButtonVariant::Ghost;
        bd_gui::card()
            .id("more-menu")
            .absolute()
            .right(bd_gui::header_menu_right(w))
            .top(px(bd_gui::HEADER_HEIGHT + 1.))
            .w(px(224.))
            .max_h((w.viewport_size().height - px(92.)).max(px(100.)))
            .overflow_y_scroll()
            .occlude()
            .shadow_lg()
            .flex()
            .flex_col()
            .p_2()
            .gap_1()
            .child(action_button(
                "path",
                "Open path…",
                action,
                available(!self.busy),
                cx.listener(|v, _, w, cx| v.show_path(w, cx)),
            ))
            .when(ready, |d| {
                d.child(action_button(
                    "menu-zoom-out",
                    "Zoom out",
                    action,
                    available(ready),
                    cx.listener(|v, _, w, cx| {
                        v.zoom(1. / 1.2, w, cx);
                    }),
                ))
                .child(action_button(
                    "menu-zoom-in",
                    "Zoom in",
                    action,
                    available(ready),
                    cx.listener(|v, _, w, cx| {
                        v.zoom(1.2, w, cx);
                    }),
                ))
                .child(action_button(
                    "menu-fit",
                    "Fit to window",
                    action,
                    available(ready),
                    cx.listener(|v, _, _, cx| {
                        v.more_open = false;
                        v.fit(cx);
                    }),
                ))
                .child(action_button(
                    "actual",
                    "Actual size (1:1)",
                    action,
                    available(ready),
                    cx.listener(|v, _, w, cx| {
                        v.more_open = false;
                        v.actual(w, cx);
                    }),
                ))
                .child(action_button(
                    "rotate-left",
                    "Rotate left",
                    action,
                    available(ready),
                    cx.listener(|v, _, _, cx| {
                        v.more_open = false;
                        v.rotate(false, cx);
                    }),
                ))
                .child(action_button(
                    "rotate-right",
                    "Rotate right",
                    action,
                    available(ready),
                    cx.listener(|v, _, _, cx| {
                        v.more_open = false;
                        v.rotate(true, cx);
                    }),
                ))
                .child(action_button(
                    "info",
                    if self.info {
                        "Hide details"
                    } else {
                        "Show details"
                    },
                    action,
                    available(ready),
                    cx.listener(|v, _, _, cx| {
                        v.more_open = false;
                        v.info = !v.info;
                        cx.notify();
                    }),
                ))
            })
    }
    fn path_bar(&self, cx: &mut Context<Self>) -> Div {
        row()
            .h(px(38.))
            .px_2()
            .gap_1()
            .bg(color(Role::Panel))
            .child(div().flex_1().min_w(px(90.)).child(self.address.clone()))
            .child(action_button(
                "go",
                "Open path",
                ButtonVariant::Ghost,
                available(!self.busy),
                cx.listener(|v, _, w, cx| v.open_address(w, cx)),
            ))
            .child(
                icon_button("cancel-path", Icon::Close, "Cancel", false).on_click(cx.listener(
                    |v, _, w, cx| {
                        v.show_address = false;
                        w.focus(&v.focus, cx);
                        cx.notify();
                    },
                )),
            )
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
            .w(px(if w.viewport_size().width >= px(760.) {
                260.
            } else {
                210.
            }))
            .flex_none()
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
        let has_info = self.info && self.loaded.is_some();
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
                    if l.format == "PDF" && w.viewport_size().width < px(780.) {
                        format!("  ·  Page {} / {}", l.page, l.pages)
                    } else {
                        String::new()
                    }
                )
            })
            .unwrap_or_default();
        keyboard_group(div().relative())
            .when(
                matches!(w.window_decorations(), gpui::Decorations::Client { .. })
                    && !w.is_maximized()
                    && !w.is_fullscreen(),
                |d| d.rounded_xl().overflow_hidden(),
            )
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .size_full()
            .flex()
            .flex_col()
            .bg(bd_gui::canvas_bg())
            .text_color(color(Role::Body))
            .child(self.chrome(w, cx, title.clone()))
            .when(self.more_open, |d| {
                d.child(gpui::deferred(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(bd_gui::HEADER_HEIGHT + 1.))
                        .bottom_0()
                        .occlude()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|v, _, w, cx| {
                                v.more_open = false;
                                w.focus(&v.focus, cx);
                                cx.notify();
                            }),
                        ),
                ))
                .child(gpui::deferred(self.more(w, cx)).with_priority(1))
            })
            .when(self.show_address, |d| {
                d.child(self.path_bar(cx)).child(divider_h())
            })
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .child(self.viewport(w, cx))
                    .when(has_info, |d| d.child(divider_v()).child(self.info_panel(w))),
            )
            .when(self.loaded.is_some() || !self.status.is_empty(), |d| {
                d.child(divider_h()).child(
                    row()
                        .h(px(28.))
                        .px_2()
                        .gap_2()
                        .text_size(px(12.))
                        .text_color(color(Role::Muted))
                        .child(div().flex_1().overflow_hidden().child(self.status.clone()))
                        .when(w.viewport_size().width < px(780.), |d| {
                            d.child(div().flex_1().overflow_hidden().child(title))
                        })
                        .child(summary),
                )
            })
            .children(resize_grips(w))
    }
}
