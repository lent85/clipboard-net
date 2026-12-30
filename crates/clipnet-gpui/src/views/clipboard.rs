use crate::{
    app::{Desktop, MainView},
    forms::{self, FormKind},
    history, icons,
    jobs::Job,
    theme::{format_bytes, format_relative_time, os_label, Palette},
    ui::{self, ButtonTone},
};
use clipnet_core::transfer::{TransferDirection, TransferInfo, TransferState};
use gpui::{div, img, prelude::*, px, uniform_list, AnyElement, Context};

pub fn render_clipboard_view(
    view: &MainView,
    p: Palette,
    cx: &mut Context<MainView>,
) -> AnyElement {
    let (
        items,
        query,
        filter,
        selected_id,
        full_text,
        thumbnail,
        transfers,
        clear_peers,
        copied_key,
        disabled,
    ) = {
        let d = view.desktop.read(cx);
        (
            d.history_items.clone(),
            d.query.clone(),
            d.filter,
            d.selected_history_id,
            d.selected_full_text.clone(),
            d.selected_thumbnail.clone(),
            d.transfers.clone(),
            d.clear_peers,
            d.copied_key.clone(),
            d.busy || d.demo,
        )
    };

    let now = ui::now_ms();
    let latest = items.first().cloned();
    let filtered_indices = history::filter_items(&items, &query, filter);
    let selected_item = selected_id.and_then(|id| items.iter().find(|item| item.id == id));
    let has_unpinned = items.iter().any(|item| !item.pinned);

    let desktop_pick = view.desktop.clone();
    let desktop_pick_hero = view.desktop.clone();
    let desktop_resync_latest = view.desktop.clone();
    let desktop_clear = view.desktop.clone();
    let desktop_toggle = view.desktop.clone();

    let filter_labels = ["All", "Text", "HTML", "Images", "Files", "Pinned"];

    let transfer_strip = (!transfers.is_empty()).then(|| {
        let has_finished = transfers.iter().any(|t| t.state.is_finished());
        let desktop_clear_transfers = view.desktop.clone();
        ui::card(p)
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .flex_shrink_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(p.muted)
                            .child(format!("FILE TRANSFERS ({})", transfers.len())),
                    )
                    .child(ui::button(
                        "clear-finished-transfers-btn",
                        "Clear finished",
                        ButtonTone::Secondary,
                        disabled || !has_finished,
                        p,
                        move |_, cx| {
                            Desktop::execute(
                                &desktop_clear_transfers,
                                Job::ClearFinishedTransfers,
                                false,
                                cx,
                            );
                        },
                    )),
            )
            .child(
                div()
                    .id("transfers-scroll")
                    .max_h(px(210.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(
                        transfers
                            .iter()
                            .map(|item| render_transfer_row(view, item, disabled, p)),
                    ),
            )
    });

    let hero_card = ui::card(p)
        .p_3p5()
        .flex()
        .flex_col()
        .gap_2p5()
        .flex_shrink_0()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(p.muted)
                                .child("LATEST CLIPBOARD"),
                        )
                        .when_some(latest.as_ref(), |this, item| {
                            let (badge_text, color, bg) = if item.is_local {
                                ("Local Capture".to_owned(), p.sky, p.sky_bg)
                            } else {
                                (
                                    format!(
                                        "From {} ({})",
                                        item.origin_device_name,
                                        os_label(&item.origin_os)
                                    ),
                                    p.success,
                                    p.success_bg,
                                )
                            };
                            this.child(ui::pill_badge(badge_text, color, bg))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .flex_shrink_0()
                        .child(ui::button_with_icon(
                            "hero-send-files-btn",
                            "upload-cloud",
                            "Send Files / Drop Anywhere",
                            ButtonTone::Secondary,
                            disabled,
                            p,
                            move |_, cx| {
                                Desktop::execute(&desktop_pick_hero, Job::PickFiles, false, cx);
                            },
                        ))
                        .when_some(latest.as_ref(), |this, item| {
                            let latest_id = item.id;
                            let d_resync = desktop_resync_latest.clone();
                            this.child(ui::button_with_icon(
                                "hero-resync-btn",
                                "refresh-cw",
                                "Re-sync",
                                ButtonTone::Secondary,
                                disabled,
                                p,
                                move |_, cx| {
                                    Desktop::execute(&d_resync, Job::Resend(latest_id), false, cx);
                                },
                            ))
                        }),
                ),
        )
        .child(match latest {
            Some(item) => {
                let dims = match (item.image_width, item.image_height) {
                    (Some(w), Some(h)) => format!(" · {w}×{h} px"),
                    _ => String::new(),
                };
                let preview = if item.summary.is_empty() {
                    "(empty)".to_owned()
                } else {
                    item.summary.clone()
                };
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text)
                            .truncate()
                            .child(preview),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.subtle)
                            .child(format!(
                                "{} · {}{}",
                                format_bytes(item.byte_len as u64),
                                format_relative_time(item.timestamp_ms, now),
                                dims
                            )),
                    )
                    .into_any_element()
            }
            None => div()
                .p_3()
                .rounded_xl()
                .border_1()
                .border_dashed()
                .border_color(p.border_strong)
                .text_xs()
                .text_color(p.muted)
                .child("Copy text, images, HTML, or files on any paired machine — or drag & drop files here to sync immediately.")
                .into_any_element(),
        });

    let toolbar = div()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .flex_shrink_0()
        .child(
            div().flex().items_center().gap_1().children(
                filter_labels.into_iter().enumerate().map(|(idx, label)| {
                    let active = filter == idx;
                    let desktop = view.desktop.clone();
                    let scroll = view.history_scroll.clone();
                    div()
                        .id(("filter", idx))
                        .px_2p5()
                        .py_1()
                        .rounded_lg()
                        .text_xs()
                        .font_weight(if active {
                            gpui::FontWeight::SEMIBOLD
                        } else {
                            gpui::FontWeight::MEDIUM
                        })
                        .bg(if active { p.accent_bg } else { p.raised })
                        .text_color(if active { p.accent_fg } else { p.muted })
                        .cursor_pointer()
                        .when(!active, |this| this.hover(|s| s.bg(p.hover)))
                        .on_click(move |_, _, cx| {
                            desktop.update(cx, |d, _| {
                                d.filter = idx;
                                d.reconcile_selection();
                            });
                            scroll.scroll_to_item(0, gpui::ScrollStrategy::Top);
                            Desktop::load_selected_preview(&desktop, cx);
                            Desktop::notify_window(&desktop, cx);
                        })
                        .child(label)
                }),
            ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .flex_1()
                .justify_end()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .w(px(230.))
                        .child(icons::icon("search", 14.0, p.subtle))
                        .child(div().flex_1().child(view.search_input.clone())),
                )
                .when(has_unpinned, |this| {
                    this.child(ui::checkbox(
                        "clear-peers-chk",
                        "Also clear peers",
                        clear_peers,
                        disabled,
                        p,
                        move |_, cx| {
                            desktop_toggle.update(cx, |d, _| d.clear_peers = !d.clear_peers);
                            Desktop::notify_window(&desktop_toggle, cx);
                        },
                    ))
                    .child(ui::button(
                        "clear-history-btn",
                        "Clear Unpinned",
                        ButtonTone::Secondary,
                        disabled,
                        p,
                        move |_, cx| {
                            desktop_clear.update(cx, |d, _| {
                                let job = Job::Clear(d.clear_peers);
                                d.confirmation = Some(job);
                                d.form = Some(forms::confirm(
                                    FormKind::Confirm,
                                    "Clear unpinned history?",
                                    if d.clear_peers {
                                        "This clears unpinned history locally and on connected peers."
                                    } else {
                                        "Pinned items will be preserved."
                                    },
                                    "Clear",
                                ));
                            });
                            Desktop::notify_window(&desktop_clear, cx);
                        },
                    ))
                })
                .when(!has_unpinned, |this| {
                    this.child(ui::button_with_icon(
                        "send-files-toolbar-btn",
                        "upload-cloud",
                        "Send Files",
                        ButtonTone::Primary,
                        disabled,
                        p,
                        move |_, cx| {
                            Desktop::execute(&desktop_pick, Job::PickFiles, false, cx);
                        },
                    ))
                }),
        );

    let list_items = items.clone();
    let list_indices = filtered_indices.clone();
    let desktop_list = view.desktop.clone();
    let list_panel = ui::panel(p)
        .flex_1()
        .min_w(px(340.))
        .h_full()
        .overflow_hidden()
        .p_1p5()
        .child(if list_indices.is_empty() {
            ui::empty_state("No matching clipboard entries.", p)
        } else {
            uniform_list("history-list", list_indices.len(), move |range, _, _| {
                let mut rows = Vec::with_capacity(range.len());
                for vis_idx in range {
                    let item = &list_items[list_indices[vis_idx]];
                    let is_selected = selected_id == Some(item.id);
                    let item_id = item.id;
                    let (kind_label, kind_icon, kind_fg, kind_bg) = p.kind_style(item.kind);
                    let is_copied = copied_key
                        .as_deref()
                        .is_some_and(|k| k == format!("clip-{item_id}"));
                    let desktop_row = desktop_list.clone();
                    let d_copy = desktop_list.clone();
                    let d_send = desktop_list.clone();
                    let d_folder = desktop_list.clone();
                    let d_pin = desktop_list.clone();
                    let d_del = desktop_list.clone();

                    let origin_label = if item.is_local {
                        "This device".to_owned()
                    } else {
                        item.origin_device_name.clone()
                    };

                    rows.push(
                        div()
                            .id(("hist-row", vis_idx))
                            .w_full()
                            .h(px(78.))
                            .px_1()
                            .pb_1p5()
                            .child(
                                div()
                                    .id(("hist-btn", vis_idx))
                                    .w_full()
                                    .h_full()
                                    .px_3()
                                    .rounded_xl()
                                    .border_1()
                                    .border_color(if is_selected {
                                        p.accent.opacity(0.6)
                                    } else {
                                        p.border
                                    })
                                    .bg(if is_selected {
                                        p.selected
                                    } else {
                                        p.card_subtle
                                    })
                                    .hover(|s| {
                                        s.border_color(p.accent.opacity(0.45)).bg(if is_selected {
                                            p.selected
                                        } else {
                                            p.hover
                                        })
                                    })
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .overflow_hidden()
                                    .on_click(move |_, _, cx| {
                                        desktop_row.update(cx, |d, _| {
                                            d.selected_history_id = Some(item_id);
                                            d.selected_thumbnail = None;
                                            d.selected_full_text = None;
                                        });
                                        Desktop::load_selected_preview(&desktop_row, cx);
                                        Desktop::notify_window(&desktop_row, cx);
                                    })
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2p5()
                                            .flex_1()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .size_8()
                                                    .flex_shrink_0()
                                                    .rounded_lg()
                                                    .bg(kind_bg)
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .child(icons::icon(kind_icon, 16.0, kind_fg)),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_0p5()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_1p5()
                                                            .overflow_hidden()
                                                            .child(
                                                                div()
                                                                    .px_1p5()
                                                                    .py_0p5()
                                                                    .rounded_sm()
                                                                    .bg(kind_bg)
                                                                    .text_xs()
                                                                    .font_weight(
                                                                        gpui::FontWeight::SEMIBOLD,
                                                                    )
                                                                    .text_color(kind_fg)
                                                                    .child(kind_label),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_weight(
                                                                        gpui::FontWeight::MEDIUM,
                                                                    )
                                                                    .text_color(p.text)
                                                                    .truncate()
                                                                    .child(origin_label),
                                                            )
                                                            .child(
                                                                div()
                                                                    .px_1p5()
                                                                    .rounded_sm()
                                                                    .bg(p.raised)
                                                                    .text_xs()
                                                                    .text_color(p.muted)
                                                                    .child(
                                                                        os_label(&item.origin_os)
                                                                            .to_owned(),
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .text_color(p.subtle)
                                                                    .whitespace_nowrap()
                                                                    .child(format!(
                                                                        "· {} · {}",
                                                                        format_bytes(
                                                                            item.byte_len as u64
                                                                        ),
                                                                        format_relative_time(
                                                                            item.timestamp_ms,
                                                                            now
                                                                        )
                                                                    )),
                                                            )
                                                            .when(item.pinned, |this| {
                                                                this.child(
                                                                    div()
                                                                        .flex()
                                                                        .items_center()
                                                                        .gap_0p5()
                                                                        .px_1p5()
                                                                        .rounded_sm()
                                                                        .bg(p.warning_bg)
                                                                        .text_xs()
                                                                        .font_weight(
                                                                            gpui::FontWeight::SEMIBOLD,
                                                                        )
                                                                        .text_color(p.warning)
                                                                        .child(icons::icon(
                                                                            "pin", 10.0, p.warning,
                                                                        ))
                                                                        .child("Pinned"),
                                                                )
                                                            }),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(p.text)
                                                            .truncate()
                                                            .child(item.summary.clone()),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_0p5()
                                            .flex_shrink_0()
                                            .child(ui::icon_button(
                                                ("row-copy", vis_idx),
                                                if is_copied { "check" } else { "copy" },
                                                if is_copied { p.success } else { p.muted },
                                                None,
                                                disabled,
                                                p,
                                                move |_, cx| {
                                                    Desktop::flash_copied(
                                                        &d_copy,
                                                        format!("clip-{item_id}"),
                                                        cx,
                                                    );
                                                    Desktop::execute(
                                                        &d_copy,
                                                        Job::Copy(item_id),
                                                        false,
                                                        cx,
                                                    );
                                                },
                                            ))
                                            .child(ui::icon_button(
                                                ("row-send", vis_idx),
                                                "send",
                                                p.muted,
                                                None,
                                                disabled,
                                                p,
                                                move |_, cx| {
                                                    Desktop::execute(
                                                        &d_send,
                                                        Job::Resend(item_id),
                                                        false,
                                                        cx,
                                                    );
                                                },
                                            ))
                                            .when(item.has_files, |this| {
                                                this.child(ui::icon_button(
                                                    ("row-folder", vis_idx),
                                                    "folder-open",
                                                    p.success,
                                                    None,
                                                    disabled,
                                                    p,
                                                    move |_, cx| {
                                                        Desktop::execute(
                                                            &d_folder,
                                                            Job::HistoryFolder(item_id),
                                                            false,
                                                            cx,
                                                        );
                                                    },
                                                ))
                                            })
                                            .child(ui::icon_button(
                                                ("row-pin", vis_idx),
                                                "pin",
                                                if item.pinned { p.warning } else { p.subtle },
                                                item.pinned.then_some(p.warning_bg),
                                                disabled,
                                                p,
                                                move |_, cx| {
                                                    Desktop::execute(
                                                        &d_pin,
                                                        Job::Pin(item_id),
                                                        false,
                                                        cx,
                                                    );
                                                },
                                            ))
                                            .child(ui::icon_button(
                                                ("row-del", vis_idx),
                                                "trash",
                                                p.subtle,
                                                None,
                                                disabled,
                                                p,
                                                move |_, cx| {
                                                    Desktop::execute(
                                                        &d_del,
                                                        Job::Delete(item_id),
                                                        false,
                                                        cx,
                                                    );
                                                },
                                            )),
                                    ),
                            ),
                    );
                }
                rows
            })
            .size_full()
            .track_scroll(&view.history_scroll)
            .into_any_element()
        });

    let preview_panel = ui::panel(p)
        .w(px(320.))
        .flex_shrink_0()
        .h_full()
        .p_3()
        .flex()
        .flex_col()
        .gap_2p5()
        .overflow_hidden()
        .child(match selected_item {
            None => ui::empty_state("Select a clipboard item to preview details.", p),
            Some(item) => {
                let item_id = item.id;
                let (kind_label, _, kind_fg, kind_bg) = p.kind_style(item.kind);
                let display_text = full_text
                    .filter(|(fid, _)| *fid == item_id)
                    .map(|(_, text)| text)
                    .unwrap_or_else(|| item.preview.clone());
                let display_img = thumbnail
                    .filter(|(tid, _)| *tid == item_id)
                    .map(|(_, image)| image);
                let desktop_copy = view.desktop.clone();
                let desktop_resend = view.desktop.clone();
                let desktop_pin = view.desktop.clone();
                let desktop_folder = view.desktop.clone();
                let desktop_del = view.desktop.clone();
                div()
                    .flex()
                    .flex_col()
                    .size_full()
                    .gap_2p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(ui::pill_badge(kind_label, kind_fg, kind_bg))
                            .when(item.pinned, |this| {
                                this.child(ui::pill_badge("Pinned", p.warning, p.warning_bg))
                            }),
                    )
                    .child(div().text_xs().text_color(p.muted).child(format!(
                        "{} · {} · {}",
                        if item.is_local {
                            "This device"
                        } else {
                            &item.origin_device_name
                        },
                        format_bytes(item.byte_len as u64),
                        format_relative_time(item.timestamp_ms, now)
                    )))
                    .when(!item.file_names.is_empty(), |this| {
                        this.child(div().flex().flex_wrap().gap_1().children(
                            item.file_names.iter().take(6).map(|name| {
                                div()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded_sm()
                                    .bg(p.raised)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_xs()
                                    .text_color(p.muted)
                                    .child(name.clone())
                            }),
                        ))
                    })
                    .child(
                        div()
                            .id("preview-body")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&view.preview_scroll)
                            .p_2p5()
                            .rounded_xl()
                            .bg(p.input_bg)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .gap_2()
                            .when_some(display_img, |this, image| {
                                this.child(
                                    div()
                                        .w_full()
                                        .h(px(160.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded_lg()
                                        .overflow_hidden()
                                        .child(img(image).max_w_full().max_h(px(160.))),
                                )
                            })
                            .child(div().text_xs().text_color(p.text).child(display_text)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1p5()
                            .child(ui::button_with_icon(
                                "copy-item-btn",
                                "copy",
                                "Copy",
                                ButtonTone::Primary,
                                disabled,
                                p,
                                move |_, cx| {
                                    Desktop::execute(&desktop_copy, Job::Copy(item_id), false, cx);
                                },
                            ))
                            .child(ui::button_with_icon(
                                "resend-item-btn",
                                "send",
                                "Resend",
                                ButtonTone::Secondary,
                                disabled,
                                p,
                                move |_, cx| {
                                    Desktop::execute(
                                        &desktop_resend,
                                        Job::Resend(item_id),
                                        false,
                                        cx,
                                    );
                                },
                            ))
                            .child(ui::button_with_icon(
                                "pin-item-btn",
                                "pin",
                                if item.pinned { "Unpin" } else { "Pin" },
                                ButtonTone::Secondary,
                                disabled,
                                p,
                                move |_, cx| {
                                    Desktop::execute(&desktop_pin, Job::Pin(item_id), false, cx);
                                },
                            ))
                            .when(item.has_files, |this| {
                                this.child(ui::button_with_icon(
                                    "open-folder-btn",
                                    "folder-open",
                                    "Folder",
                                    ButtonTone::Secondary,
                                    disabled,
                                    p,
                                    move |_, cx| {
                                        Desktop::execute(
                                            &desktop_folder,
                                            Job::HistoryFolder(item_id),
                                            false,
                                            cx,
                                        );
                                    },
                                ))
                            })
                            .child(ui::button_with_icon(
                                "del-item-btn",
                                "trash",
                                "Delete",
                                ButtonTone::Danger,
                                disabled,
                                p,
                                move |_, cx| {
                                    Desktop::execute(&desktop_del, Job::Delete(item_id), false, cx);
                                },
                            )),
                    )
                    .into_any_element()
            }
        });

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .gap_3()
        .when_some(transfer_strip, |this, strip| this.child(strip))
        .child(hero_card)
        .child(toolbar)
        .child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .gap_3()
                .child(list_panel)
                .child(preview_panel),
        )
        .into_any_element()
}

fn render_transfer_row(
    view: &MainView,
    item: &TransferInfo,
    disabled: bool,
    p: Palette,
) -> AnyElement {
    let id = item.transfer_id;
    let is_incoming = item.direction == TransferDirection::Incoming;
    let pct = if item.total_bytes == 0 {
        100
    } else {
        ((item.bytes_transferred * 100) / item.total_bytes).min(100)
    };
    let progress = if item.total_bytes == 0 {
        1.0
    } else {
        item.bytes_transferred as f32 / item.total_bytes as f32
    };
    let file_summary = if item.file_names.len() == 1 {
        item.file_names[0].clone()
    } else {
        let head = item
            .file_names
            .iter()
            .take(2)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        let more = if item.file_count > 2 { ", ..." } else { "" };
        format!("{} files ({head}{more})", item.file_count)
    };
    let title = if is_incoming {
        format!("Receiving from {}: {file_summary}", item.peer_name)
    } else {
        format!("Sending to {}: {file_summary}", item.peer_name)
    };
    let state_note = match item.state {
        TransferState::PendingApproval => {
            if is_incoming {
                " · Waiting for your approval".to_owned()
            } else {
                " · Waiting for peer".to_owned()
            }
        }
        TransferState::Transferring => format!(
            " · {}/s{}",
            format_bytes(item.speed_bps),
            item.eta_secs
                .map_or(String::new(), |sec| format!(" · ~{sec}s left"))
        ),
        TransferState::Completed => " · Completed & verified (SHA-256)".to_owned(),
        TransferState::Failed => format!(
            " · Failed: {}",
            item.error.as_deref().unwrap_or("Transfer error")
        ),
        TransferState::Cancelled => " · Cancelled".to_owned(),
        TransferState::Rejected => " · Declined".to_owned(),
    };
    let color = match item.state {
        TransferState::Completed => p.success,
        TransferState::Failed | TransferState::Rejected => p.danger,
        TransferState::PendingApproval => p.warning,
        _ => p.accent,
    };
    let can_cancel = item.state == TransferState::Transferring
        || (item.state == TransferState::PendingApproval && !is_incoming);
    let is_finished = item.state.is_finished();

    let d_approve = view.desktop.clone();
    let d_reject = view.desktop.clone();
    let d_cancel = view.desktop.clone();
    let d_open = view.desktop.clone();
    let d_dismiss = view.desktop.clone();

    div()
        .p_2p5()
        .rounded_xl()
        .bg(p.input_bg)
        .border_1()
        .border_color(p.accent.opacity(0.3))
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .min_w_0()
                        .flex_1()
                        .child(
                            div()
                                .size_8()
                                .flex_shrink_0()
                                .rounded_lg()
                                .bg(p.selected)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icons::icon(
                                    if is_incoming { "file-down" } else { "file-up" },
                                    16.0,
                                    p.accent,
                                )),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .truncate()
                                        .child(title),
                                )
                                .child(div().text_xs().text_color(color).truncate().child(
                                    format!(
                                        "{} / {} ({pct}%){state_note}",
                                        format_bytes(item.bytes_transferred),
                                        format_bytes(item.total_bytes),
                                    ),
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .flex_shrink_0()
                        .when(
                            item.state == TransferState::PendingApproval && is_incoming,
                            |this| {
                                this.child(ui::button_with_icon(
                                    ("tr-approve", id.as_u128() as usize),
                                    "check",
                                    "Accept",
                                    ButtonTone::Primary,
                                    disabled,
                                    p,
                                    move |_, cx| {
                                        Desktop::execute(&d_approve, Job::Approve(id), false, cx);
                                    },
                                ))
                                .child(ui::button_with_icon(
                                    ("tr-reject", id.as_u128() as usize),
                                    "x",
                                    "Decline",
                                    ButtonTone::Danger,
                                    disabled,
                                    p,
                                    move |_, cx| {
                                        Desktop::execute(
                                            &d_reject,
                                            Job::RejectTransfer(id),
                                            false,
                                            cx,
                                        );
                                    },
                                ))
                            },
                        )
                        .when(can_cancel, |this| {
                            this.child(ui::button_with_icon(
                                ("tr-cancel", id.as_u128() as usize),
                                "x",
                                "Cancel",
                                ButtonTone::Danger,
                                disabled,
                                p,
                                move |_, cx| {
                                    Desktop::execute(&d_cancel, Job::CancelTransfer(id), false, cx);
                                },
                            ))
                        })
                        .when(
                            item.state == TransferState::Completed && !item.dest_paths.is_empty(),
                            |this| {
                                this.child(ui::button_with_icon(
                                    ("tr-open", id.as_u128() as usize),
                                    "folder-open",
                                    "Open Folder",
                                    ButtonTone::Secondary,
                                    disabled,
                                    p,
                                    move |_, cx| {
                                        Desktop::execute(
                                            &d_open,
                                            Job::TransferFolder(id),
                                            false,
                                            cx,
                                        );
                                    },
                                ))
                            },
                        )
                        .when(is_finished, |this| {
                            this.child(ui::button(
                                ("tr-dismiss", id.as_u128() as usize),
                                "Clear",
                                ButtonTone::Ghost,
                                disabled,
                                p,
                                move |_, cx| {
                                    Desktop::execute(
                                        &d_dismiss,
                                        Job::DismissTransfer(id),
                                        false,
                                        cx,
                                    );
                                },
                            ))
                        }),
                ),
        )
        .when(
            matches!(
                item.state,
                TransferState::Transferring | TransferState::Completed
            ),
            |this| this.child(ui::progress_bar(progress, color, p.raised)),
        )
        .into_any_element()
}
