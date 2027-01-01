//! Content-first viewer surface with Dragon palette, receding header menu, and floating islands.
use super::Viewer;
use bd_gui::{
    ActionAvailability, ButtonVariant, HEADER_HEIGHT, HeaderMenuIntent, Icon, Role, Shape,
    TypeScale, action_button, card, col, color, divider_h, divider_v, header_identity,
    header_menu_dropdown, header_menu_left, header_menu_region, header_window_buttons, icon_button,
    icon_view, keyboard_group, media_controls::media_island, resize_grips, row, titlebar_shell,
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
    fn header(
        &self,
        w: &Window,
        cx: &mut Context<Self>,
        title: String,
        opacity: f32,
    ) -> impl IntoElement {
        let client = matches!(w.window_decorations(), gpui::Decorations::Client { .. });
        let slot_width = px(if w.viewport_size().width >= px(640.) {
            124.
        } else {
            96.
        });
        let collapsed = row()
            .h_full()
            .gap_1()
            .items_center()
            .child(icon_view(Icon::Preview, 18., Role::Accent))
            .child(action_button(
                "open",
                "Open",
                ButtonVariant::Ghost,
                available(!self.busy),
                cx.listener(|v, _, _, cx| v.picker(cx)),
            ));

        let menu_region = header_menu_region(
            "viewer-menu",
            slot_width,
            &self.menu,
            &["File", "View"],
            collapsed,
            cx.listener(|v, intent: &HeaderMenuIntent, w, cx| v.apply_menu(*intent, w, cx)),
        );

        let identity = if self.loaded.is_none() {
            "Viewer".to_string()
        } else if let Some(l) = self.loaded.as_ref().filter(|l| l.pages > 1) {
            format!("{title}  ·  Page {} / {}", l.page, l.pages)
        } else if self.files.len() > 1 {
            format!("{title}  ·  {} / {}", self.index + 1, self.files.len())
        } else {
            title
        };

        div()
            .id("viewer-header")
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .opacity(opacity)
            .occlude()
            .on_hover(cx.listener(|v, over, _, cx| v.set_controls_hovered(*over, cx)))
            .child(
                titlebar_shell()
                    .when(client && !w.is_maximized() && !w.is_fullscreen(), |d| {
                        d.rounded_t_xl()
                    })
                    .child(menu_region)
                    .child(header_identity(identity, client))
                    .child(header_window_buttons(w, |_, w, _| w.remove_window())),
            )
    }

    fn menu_dropdown(&self, group: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let ready = self.ready();
        let action = ButtonVariant::Ghost;
        let left = match group {
            0 => header_menu_left(1),
            _ => header_menu_left(1) + px(48.),
        };
        let mut dropdown = header_menu_dropdown()
            .id("viewer-menu-dropdown")
            .absolute()
            .left(left)
            .top(px(HEADER_HEIGHT + 4.))
            .occlude()
            .on_hover(cx.listener(|v, over, _, cx| v.set_controls_hovered(*over, cx)));

        match group {
            0 => {
                dropdown = dropdown
                    .child(action_button(
                        "menu-open",
                        "Open…",
                        action,
                        available(!self.busy),
                        cx.listener(|v, _, _, cx| v.picker(cx)),
                    ))
                    .child(action_button(
                        "menu-path",
                        "Open path…",
                        action,
                        available(!self.busy),
                        cx.listener(|v, _, w, cx| v.show_path(w, cx)),
                    ));
            }
            _ => {
                dropdown = dropdown
                    .child(action_button(
                        "menu-zoom-in",
                        "Zoom in",
                        action,
                        available(ready),
                        cx.listener(|v, _, w, cx| {
                            v.apply_menu(HeaderMenuIntent::Dismiss, w, cx);
                            v.zoom(1.2, w, cx);
                        }),
                    ))
                    .child(action_button(
                        "menu-zoom-out",
                        "Zoom out",
                        action,
                        available(ready),
                        cx.listener(|v, _, w, cx| {
                            v.apply_menu(HeaderMenuIntent::Dismiss, w, cx);
                            v.zoom(1. / 1.2, w, cx);
                        }),
                    ))
                    .child(action_button(
                        "menu-fit",
                        "Fit to window",
                        action,
                        available(ready),
                        cx.listener(|v, _, w, cx| {
                            v.apply_menu(HeaderMenuIntent::Dismiss, w, cx);
                            v.fit(cx);
                        }),
                    ))
                    .child(action_button(
                        "menu-actual",
                        "Actual size (1:1)",
                        action,
                        available(ready),
                        cx.listener(|v, _, w, cx| {
                            v.apply_menu(HeaderMenuIntent::Dismiss, w, cx);
                            v.actual(w, cx);
                        }),
                    ))
                    .child(divider_h())
                    .child(action_button(
                        "menu-rotate-left",
                        "Rotate left",
                        action,
                        available(ready),
                        cx.listener(|v, _, w, cx| {
                            v.apply_menu(HeaderMenuIntent::Dismiss, w, cx);
                            v.rotate(false, cx);
                        }),
                    ))
                    .child(action_button(
                        "menu-rotate-right",
                        "Rotate right",
                        action,
                        available(ready),
                        cx.listener(|v, _, w, cx| {
                            v.apply_menu(HeaderMenuIntent::Dismiss, w, cx);
                            v.rotate(true, cx);
                        }),
                    ))
                    .child(divider_h())
                    .child(action_button(
                        "menu-info",
                        if self.info {
                            "Hide details"
                        } else {
                            "Show details"
                        },
                        action,
                        available(ready),
                        cx.listener(|v, _, w, cx| {
                            v.apply_menu(HeaderMenuIntent::Dismiss, w, cx);
                            v.toggle_info(w, cx);
                        }),
                    ));
            }
        }
        dropdown
    }

    fn path_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("path-overlay")
            .absolute()
            .top(px(HEADER_HEIGHT + 12.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .px_4()
            .child(
                card()
                    .id("path-overlay-card")
                    .w_full()
                    .max_w(px(540.))
                    .px_2()
                    .py_1()
                    .rounded(Shape::lg())
                    .shadow_lg()
                    .occlude()
                    .on_hover(cx.listener(|v, over, _, cx| v.set_controls_hovered(*over, cx)))
                    .child(
                        row()
                            .w_full()
                            .gap_1()
                            .items_center()
                            .child(div().flex_1().min_w(px(120.)).child(self.address.clone()))
                            .child(
                                icon_button("cancel-path", Icon::Close, "Close", false).on_click(
                                    cx.listener(|v, _, w, cx| {
                                        v.show_address = false;
                                        w.focus(&v.focus, cx);
                                        v.interact(cx);
                                    }),
                                ),
                            ),
                    ),
            )
    }

    fn controls_island(&self, w: &Window, cx: &mut Context<Self>, opacity: f32) -> Div {
        let Some(loaded) = self.loaded.as_ref() else {
            return div();
        };
        let ready = self.ready();
        let scale_pct = (100. * self.geometry.scale(self.dims(), self.area(w))).round() as i32;
        let has_siblings = self.files.len() > 1;
        let has_pages = loaded.pages > 1;

        let mut island = media_island()
            .id("viewer-controls-island")
            .shadow_lg()
            .on_hover(cx.listener(|v, over, _, cx| v.set_controls_hovered(*over, cx)));

        if has_siblings {
            island = island
                .child(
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
                    div()
                        .px_1()
                        .text_size(TypeScale::sm())
                        .text_color(color(Role::Muted))
                        .child(format!("{} / {}", self.index + 1, self.files.len())),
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
                .child(div().h(px(18.)).child(divider_v()));
        }

        if has_pages {
            island = island
                .child(
                    action_button(
                        "previous-page",
                        "‹",
                        ButtonVariant::Ghost,
                        available(ready && loaded.page > 1),
                        cx.listener(|v, _, _, cx| v.page(false, cx)),
                    )
                    .aria_label("Previous page"),
                )
                .child(
                    div()
                        .px_1()
                        .text_size(TypeScale::sm())
                        .text_color(color(Role::Muted))
                        .child(format!("{} / {}", loaded.page, loaded.pages)),
                )
                .child(
                    action_button(
                        "next-page",
                        "›",
                        ButtonVariant::Ghost,
                        available(ready && loaded.page < loaded.pages),
                        cx.listener(|v, _, _, cx| v.page(true, cx)),
                    )
                    .aria_label("Next page"),
                )
                .child(div().h(px(18.)).child(divider_v()));
        }

        island = island
            .child(
                icon_button("zoom-out", Icon::Minus, "Zoom out", false).on_click(cx.listener(
                    |v, _, w, cx| {
                        v.zoom(1. / 1.2, w, cx);
                    },
                )),
            )
            .child(
                action_button(
                    "scale-toggle",
                    format!("{scale_pct}%"),
                    ButtonVariant::Ghost,
                    available(ready),
                    cx.listener(|v, _, w, cx| v.toggle_fit_or_actual(w, cx)),
                )
                .aria_label("Toggle fit or actual size"),
            )
            .child(
                icon_button("zoom-in", Icon::Plus, "Zoom in", false).on_click(cx.listener(
                    |v, _, w, cx| {
                        v.zoom(1.2, w, cx);
                    },
                )),
            )
            .child(div().h(px(18.)).child(divider_v()))
            .child(
                icon_button("rotate", Icon::Refresh, "Rotate right", false).on_click(cx.listener(
                    |v, _, _, cx| {
                        v.rotate(true, cx);
                    },
                )),
            )
            .child(
                icon_button("details", Icon::PanelRight, "Details", self.info)
                    .on_click(cx.listener(|v, _, w, cx| v.toggle_info(w, cx))),
            );

        div()
            .absolute()
            .bottom(px(18.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .opacity(opacity)
            .child(island)
    }

    fn status_pill(&self) -> Div {
        if self.status.is_empty() || self.loaded.is_none() {
            return div();
        }
        let accent = if self.status_error {
            Role::Error
        } else {
            Role::Muted
        };
        div()
            .absolute()
            .bottom(px(70.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .px_3()
                    .py_1()
                    .rounded_full()
                    .bg(color(Role::Panel))
                    .border_1()
                    .border_color(color(if self.status_error {
                        Role::Error
                    } else {
                        Role::Border
                    }))
                    .shadow_md()
                    .text_size(TypeScale::sm())
                    .text_color(color(accent))
                    .child(self.status.clone()),
            )
    }

    fn viewport(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let [x, y, width, height] = self.geometry.rect(self.dims(), self.area(w));
        div()
            .relative()
            .size_full()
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
                cx.listener(|v, e: &gpui::MouseDownEvent, w, cx| {
                    if e.click_count == 2 && v.loaded.is_some() {
                        v.drag = None;
                        v.toggle_fit_or_actual(w, cx);
                    } else {
                        v.drag = Some(e.position);
                        v.interact(cx);
                    }
                }),
            )
            .on_mouse_up(MouseButton::Left, cx.listener(|v, _, _, _| v.drag = None))
            .on_mouse_move(cx.listener(|v, e: &gpui::MouseMoveEvent, w, cx| {
                if v.pointer != Some(e.position) {
                    v.pointer = Some(e.position);
                    v.interact(cx);
                }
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
                        .child(
                            div()
                                .text_size(TypeScale::lg())
                                .text_color(color(Role::Body))
                                .child("Open an image or PDF"),
                        )
                        .child(
                            div()
                                .text_size(TypeScale::base())
                                .text_color(color(if self.status_error {
                                    Role::Error
                                } else {
                                    Role::Muted
                                }))
                                .child(if self.status.is_empty() {
                                    "Choose a file or press Ctrl+O".into()
                                } else {
                                    self.status.clone()
                                }),
                        )
                        .child(
                            row()
                                .gap_2()
                                .pt_1()
                                .child(action_button(
                                    "empty-open",
                                    "Open file",
                                    ButtonVariant::Primary,
                                    available(!self.busy),
                                    cx.listener(|v, _, _, cx| v.picker(cx)),
                                ))
                                .child(action_button(
                                    "empty-path",
                                    "Open path…",
                                    ButtonVariant::Ghost,
                                    available(!self.busy),
                                    cx.listener(|v, _, w, cx| v.show_path(w, cx)),
                                )),
                        ),
                )
            })
    }

    fn info_overlay(&self, w: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(l) = self.loaded.as_ref() else {
            return div().id("details-empty");
        };
        let panel_w = px(if w.viewport_size().width >= px(760.) {
            268.
        } else {
            220.
        });
        let max_h = (w.viewport_size().height - px(HEADER_HEIGHT + 92.)).max(px(160.));
        let mut panel = card()
            .id("details-overlay")
            .absolute()
            .right(px(14.))
            .top(px(HEADER_HEIGHT + 12.))
            .w(panel_w)
            .max_h(max_h)
            .overflow_y_scroll()
            .rounded(Shape::lg())
            .shadow_lg()
            .occlude()
            .on_hover(cx.listener(|v, over, _, cx| v.set_controls_hovered(*over, cx)))
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(TypeScale::base())
                            .text_color(color(Role::Body))
                            .child("Details"),
                    )
                    .child(
                        icon_button("close-details", Icon::Close, "Close details", false).on_click(
                            cx.listener(|v, _, w, cx| {
                                v.info = false;
                                w.focus(&v.focus, cx);
                                v.interact(cx);
                            }),
                        ),
                    ),
            )
            .child(divider_h())
            .child(detail_row("Format", l.format.to_string()))
            .child(detail_row(
                "Dimensions",
                format!("{} × {}", l.width, l.height),
            ))
            .child(detail_row(
                "Scale",
                format!(
                    "{:.0}%",
                    100. * self.geometry.scale(self.dims(), self.area(w))
                ),
            ))
            .child(detail_row(
                "Size",
                format!("{:.2} MiB", l.bytes as f64 / 1_048_576.),
            ))
            .when(l.pages > 1, |d| {
                d.child(detail_row("PDF page", format!("{} / {}", l.page, l.pages)))
            })
            .when(l.image.frame_count() > 1, |d| {
                d.child(detail_row(
                    "Animation",
                    format!("{} frames", l.image.frame_count()),
                ))
            })
            .when(l.animation_limited, |d| {
                d.child(
                    div()
                        .text_size(TypeScale::sm())
                        .text_color(color(Role::Muted))
                        .child("Animation preview capped"),
                )
            })
            .child(divider_h())
            .child(
                div()
                    .text_size(TypeScale::sm())
                    .text_color(color(Role::Muted))
                    .child("EXIF"),
            );
        if l.exif.0.is_empty() {
            panel = panel.child(
                div()
                    .text_size(TypeScale::sm())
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
                            .text_size(TypeScale::sm())
                            .text_color(color(Role::Muted))
                            .child(*label),
                    )
                    .child(
                        div()
                            .text_size(TypeScale::base())
                            .text_color(color(Role::Body))
                            .overflow_hidden()
                            .child(value.clone()),
                    ),
            );
        }
        panel
    }
}

fn detail_row(label: &'static str, value: String) -> Div {
    row()
        .justify_between()
        .gap_2()
        .text_size(TypeScale::sm())
        .child(div().text_color(color(Role::Muted)).child(label))
        .child(div().text_color(color(Role::Body)).child(value))
}

impl gpui::Render for Viewer {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let opacity = self.chrome_opacity(w, cx);
        let chrome_visible = opacity > 0.01;
        let has_info = self.info && self.loaded.is_some();
        let title = self
            .files
            .get(self.index)
            .and_then(|p| p.file_name())
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Viewer".into());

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
            .bg(bd_gui::canvas_bg())
            .text_color(color(Role::Body))
            .child(self.viewport(w, cx))
            .when(chrome_visible, |d| {
                d.child(self.header(w, cx, title, opacity))
            })
            .when(chrome_visible && self.loaded.is_some(), |d| {
                d.child(self.controls_island(w, cx, opacity))
            })
            .child(self.status_pill())
            .when(has_info, |d| d.child(self.info_overlay(w, cx)))
            .when(self.menu.is_expanded(), |d| {
                d.child(gpui::deferred(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(HEADER_HEIGHT + 1.))
                        .bottom_0()
                        .occlude()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|v, _, w, cx| {
                                v.apply_menu(HeaderMenuIntent::Dismiss, w, cx);
                            }),
                        ),
                ))
                .when_some(self.menu.active_group, |d, group| {
                    d.child(gpui::deferred(self.menu_dropdown(group, cx)).with_priority(1))
                })
            })
            .when(self.show_address, |d| {
                d.child(gpui::deferred(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(HEADER_HEIGHT + 1.))
                        .bottom_0()
                        .occlude()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|v, _, w, cx| {
                                v.show_address = false;
                                w.focus(&v.focus, cx);
                                v.interact(cx);
                            }),
                        ),
                ))
                .child(gpui::deferred(self.path_overlay(cx)).with_priority(1))
            })
            .children(resize_grips(w))
    }
}
