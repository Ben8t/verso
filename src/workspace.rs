use crate::*;

/// Width of the alternatives and Overflow panels, and of each paper margin.
pub(crate) const SIDE_PANEL: f32 = 300.;
const DRAFTS_PANEL: f32 = 248.;
/// Text column: about 58 characters of Newsreader at 19px.
/// Space between the window (or an open panel) and the page.
const PAGE_MARGIN: f32 = 72.;

impl Verso {
    fn context_panel(&self, cx: &Context<Self>) -> impl IntoElement {
        let draft = self.library.draft();
        let group = draft
            .alternatives
            .iter()
            .find(|a| !a.detached && a.range == self.selected)
            .cloned();
        let mut options = group
            .as_ref()
            .map(|g| g.choices.clone())
            .unwrap_or_default();
        if let Some(g) = &group {
            options.insert(g.active.min(options.len()), g.current.clone());
        }
        let active = group.as_ref().map(|g| g.active).unwrap_or(0);
        let group_id = group.as_ref().map(|g| g.id.clone());
        let selected = draft
            .text
            .get(self.selected.clone())
            .unwrap_or("")
            .to_string();
        let reading = self.library.writing_font.family();
        div()
            .id("alternatives-panel")
            .occlude()
            .absolute()
            .top_0()
            .bottom_0()
            .right(px(self.panel_right))
            .w(px(SIDE_PANEL))
            .bg(rgb(PANEL))
            .shadow(panel_shadow(-1.))
            .pt(px(18.))
            .pb(px(18.))
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .px(px(18.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(label("Alternatives"))
                    .child(
                        div()
                            .id("close-context")
                            .cursor_pointer()
                            .child(kbd("esc"))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.context_open = false;
                                cx.notify();
                            })),
                    ),
            )
            // The passage the alternatives replace, so the target is never a guess. Once
            // alternatives exist, the "Current" one already shows it: no repetition.
            .when(group.is_none(), |this| this.child(
                div()
                    .mx(px(18.))
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(RADIUS))
                    .bg(rgb(TINT))
                    .max_h(px(160.))
                    .overflow_hidden()
                    .font_family(reading)
                    .text_size(px(15.))
                    .line_height(relative(1.42))
                    .text_color(rgb(INK))
                    .child(if selected.trim().is_empty() {
                        "Place the caret in a word or select a passage.".to_string()
                    } else {
                        selected
                    }),
            ))
            .child(
                div()
                    .id("context-scroll")
                    .px(px(10.))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(options.into_iter().enumerate().map(|(slot, text)| {
                        let id = group_id.clone().unwrap_or_default();
                        let on = slot == active;
                        let keep_id = id.clone();
                        div()
                            .id(("context-choice", slot))
                            .flex()
                            .gap(px(10.))
                            .p(px(10.))
                            .rounded(px(RADIUS))
                            .cursor_pointer()
                            .when(on, |this| this.bg(rgb(PAPER)).shadow_sm())
                            .when(!on, |this| this.hover(|s| s.bg(rgb(TINT))))
                            .child(
                                div()
                                    .mt(px(8.))
                                    .size(px(7.))
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .bg(rgb(if on { SIGNAL } else { LINE })),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .font_family(reading)
                                            .text_size(px(15.))
                                            .line_height(relative(1.42))
                                            .child(text),
                                    )
                                    .when(on, |this| {
                                        // The current take: its label and the button that settles it.
                                        this.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(label("Current"))
                                                .child(
                                                    div()
                                                        .id(("keep-choice", slot))
                                                        .px(px(7.))
                                                        .rounded(px(RADIUS * 0.6))
                                                        .bg(rgb(TINT))
                                                        .text_size(px(10.5))
                                                        .line_height(relative(1.6))
                                                        .cursor_pointer()
                                                        .hover(|s| {
                                                            s.bg(rgb(INK)).text_color(rgb(PAPER))
                                                        })
                                                        .child("Keep")
                                                        .on_click(cx.listener(move |s, _, w, cx| {
                                                            cx.stop_propagation();
                                                            s.keep_slot(&keep_id, slot, w, cx);
                                                        })),
                                                ),
                                        )
                                    }),
                            )
                            .on_click(cx.listener(move |s, _, w, cx| s.choose_slot(&id, slot, w, cx)))
                    }))
                    .child(
                        field()
                            .mx(px(8.))
                            .mt_3()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div().flex_1().child(
                                    Input::new(&self.alternative)
                                        .appearance(false)
                                        .p_0()
                                        .font_family(reading)
                                        .italic()
                                        .text_size(px(15.)),
                                ),
                            )
                            .child(
                                div()
                                    .id("keep")
                                    .cursor_pointer()
                                    .child(kbd("↩"))
                                    .on_click(cx.listener(|s, _, w, cx| s.add_alternative(w, cx))),
                            ),
                    )
                    .child(
                        div()
                            .mt_1()
                            .flex()
                            .text_color(rgb(MUTED))
                            .child(pill("dim", "Dim").on_click(cx.listener(|s, _, w, cx| s.dim_selection(w, cx))))
                            .child(
                                pill("stash", "Stash")
                                    .on_click(cx.listener(|s, _, w, cx| s.stash_selection(w, cx))),
                            ),
                    ),
            )
            .child(
                div()
                    .px(px(18.))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        field()
                            .child(
                                Input::new(&self.instruction)
                                    .appearance(false)
                                    .p_0()
                                    .text_size(px(11.)),
                            ),
                    )
                    .child(
                        div()
                            .id("suggest")
                            .px(px(12.))
                            .py(px(9.))
                            .rounded(px(RADIUS))
                            .bg(rgb(INK))
                            .text_color(rgb(PAPER))
                            .text_size(px(12.))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(if self.pending.is_some() {
                                "◌ Thinking…"
                            } else {
                                "✦ Suggest phrasings"
                            })
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .px(px(6.))
                                    .bg(rgba(0xf5f5f526))
                                    .rounded(px(RADIUS * 0.6))
                                    .child("⌘↩"),
                            )
                            .on_click(cx.listener(|s, _, w, cx| s.explore(&Explore, w, cx))),
                    )
                    .when(!self.signed_in, |this| {
                        this.child(
                            pill(
                                "signin",
                                if self.signing_in {
                                    "Finish in browser…"
                                } else {
                                    "Sign in with ChatGPT"
                                },
                            )
                            .px_0()
                            .py_1()
                            .text_size(px(10.5))
                            .text_color(rgb(MUTED))
                            .on_click(cx.listener(|s, _, _, cx| {
                                if !s.signing_in {
                                    s.signing_in = true;
                                    s.send(json!({"id":"login","method":"login"}));
                                    cx.notify();
                                }
                            })),
                        )
                    })
                    .when(self.signed_in, |this| {
                        this.child(
                            pill("signout", "ChatGPT connected · sign out")
                                .px_0()
                                .py_1()
                                .text_size(px(10.))
                                .text_color(rgb(MUTED))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.send(json!({"id":"logout","method":"logout"}));
                                    cx.notify();
                                })),
                        )
                    })
                    .when(self.pending.is_some() || self.signing_in, |this| {
                        this.child(
                            pill("cancel", "Cancel")
                                .px_0()
                                .py_1()
                                .text_size(px(10.5))
                                .text_color(rgb(MUTED))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.send(json!({"id":"cancel","method":"cancel"}));
                                    cx.notify();
                                })),
                        )
                    })
                    .when(self.auth_prompt.is_some(), |this| {
                        this.child(Input::new(&self.auth_reply).text_size(px(11.))).child(
                            pill("auth-reply", "Continue sign-in")
                                .text_size(px(10.5))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    if let Some(prompt) = s.auth_prompt.take() {
                                        s.send(json!({"id":"reply","method":"auth_reply","promptId":prompt,"value":s.auth_reply.read(cx).value().to_string()}));
                                    }
                                    cx.notify();
                                })),
                        )
                    }),
            )
    }

    fn drafts_panel(&self, cx: &Context<Self>) -> impl IntoElement {
        let reading = self.library.writing_font.family();
        div()
            .id("drafts-panel")
            .occlude()
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .w(px(DRAFTS_PANEL))
            .bg(rgb(PANEL))
            .shadow(panel_shadow(1.))
            .pt(px(18.))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .px(px(18.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(label("Drafts"))
                    .child(
                        div()
                            .id("close-drafts")
                            .cursor_pointer()
                            .child(kbd("esc"))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.drafts_open = false;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .id("drafts-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(10.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children(
                        self.library
                            .drafts
                            .iter()
                            .enumerate()
                            .map(|(index, draft)| {
                                let on = index == self.library.active;
                                let words = draft.text.split_whitespace().count();
                                let meta = match &draft.source_file {
                                    Some(file) => format!("{} · {words} words", file.name()),
                                    None => format!("{words} words"),
                                };
                                div()
                                    .id(("draft", index))
                                    .relative()
                                    .px(px(12.))
                                    .py(px(9.))
                                    .rounded(px(RADIUS))
                                    .cursor_pointer()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .when(on, |this| {
                                        this.bg(rgb(PAPER)).child(
                                            div()
                                                .absolute()
                                                .left_0()
                                                .top(px(10.))
                                                .bottom(px(10.))
                                                .w(px(2.))
                                                .rounded(px(2.))
                                                .bg(rgb(INK)),
                                        )
                                    })
                                    .when(!on, |this| this.hover(|s| s.bg(rgb(TINT))))
                                    .child(
                                        div()
                                            .font_family(reading)
                                            .text_size(px(15.))
                                            .line_height(relative(1.3))
                                            .child(if draft.title.trim().is_empty() {
                                                "Untitled".to_string()
                                            } else {
                                                draft.title.clone()
                                            }),
                                    )
                                    .child(
                                        caption(meta)
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis(),
                                    )
                                    .on_click(cx.listener(move |s, _, w, cx| {
                                        s.library.active = index;
                                        s.drafts_open = false;
                                        s.context_open = false;
                                        s.sync_editor(w, cx);
                                    }))
                            }),
                    ),
            )
            .child(
                div()
                    .px(px(10.))
                    .py(px(10.))
                    .flex()
                    .flex_col()
                    .child(
                        pill("new", "New draft")
                            .px(px(8.))
                            .flex()
                            .justify_between()
                            .child(kbd("⌘N"))
                            .on_click(cx.listener(|s, _, w, cx| s.new_draft(&NewDraft, w, cx))),
                    )
                    .child(
                        pill("open", "Open file…")
                            .px(px(8.))
                            .flex()
                            .justify_between()
                            .text_color(rgb(MUTED))
                            .child(kbd("⌘O"))
                            .on_click(cx.listener(|s, _, w, cx| s.import_file(&ImportFile, w, cx))),
                    ),
            )
    }

    fn stash_panel(&self, cx: &Context<Self>) -> impl IntoElement {
        let reading = self.library.writing_font.family();
        let draft = self.library.draft();
        let detached = draft.alternatives.iter().any(|a| a.detached);
        div()
            .id("overflow-panel")
            .occlude()
            .absolute()
            .top_0()
            .bottom_0()
            .right(px(self.panel_right))
            .w(px(SIDE_PANEL))
            .bg(rgb(PANEL))
            .shadow(panel_shadow(-1.))
            .pt(px(18.))
            .pb(px(18.))
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .px(px(18.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(label("Overflow"))
                    .child(
                        div()
                            .id("close-stash")
                            .cursor_pointer()
                            .child(kbd("esc"))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.stash_open = false;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .id("overflow-scroll")
                    .px(px(18.))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_5()
                    .font_family(reading)
                    .when(draft.stash.is_empty() && !detached, |this| {
                        this.child(
                            div()
                                .italic()
                                .text_size(px(15.))
                                .text_color(rgb(MUTED))
                                .child("A place for the bits you may need later."),
                        )
                    })
                    .children(
                        draft
                            .stash
                            .iter()
                            .cloned()
                            .enumerate()
                            .map(|(index, text)| {
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .text_size(px(15.))
                                    .line_height(relative(1.5))
                                    .child(text.clone())
                                    .child(
                                        pill(("restore", index), "↑ Return to draft")
                                            .px_0()
                                            .py_0()
                                            .font_family(typography::INTERFACE)
                                            .text_size(px(10.5))
                                            .text_color(rgb(MUTED))
                                            .on_click(cx.listener(move |s, _, w, cx| {
                                                s.checkpoint();
                                                let draft = s.library.draft_mut();
                                                let suffix = if draft.text.is_empty() {
                                                    text.clone()
                                                } else {
                                                    format!("\n\n{text}")
                                                };
                                                draft.replace(
                                                    draft.text.len()..draft.text.len(),
                                                    &suffix,
                                                );
                                                draft.stash.remove(index);
                                                s.sync_editor(w, cx);
                                            })),
                                    )
                            }),
                    )
                    .when(detached, |this| {
                        this.child(label("Saved alternatives · passage removed"))
                    })
                    .children(
                        draft
                            .alternatives
                            .iter()
                            .filter(|a| a.detached)
                            .enumerate()
                            .flat_map(|(group_index, group)| {
                                std::iter::once(group.current.clone())
                                    .chain(group.choices.clone())
                                    .enumerate()
                                    .map(move |(index, text)| {
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .text_size(px(15.))
                                            .line_height(relative(1.5))
                                            .child(text.clone())
                                            .child(
                                                pill(
                                                    ("copy-saved", group_index * 1000 + index),
                                                    "Copy",
                                                )
                                                .px_0()
                                                .py_0()
                                                .font_family(typography::INTERFACE)
                                                .text_size(px(10.5))
                                                .text_color(rgb(MUTED))
                                                .on_click(cx.listener(move |s, _, _, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(text.clone()),
                                                    );
                                                    s.status =
                                                        "Saved wording copied for reuse".into();
                                                    cx.notify();
                                                })),
                                            )
                                    })
                            }),
                    ),
            )
    }

    fn top_bar(&self, cx: &Context<Self>) -> impl IntoElement {
        let draft = self.library.draft();
        let words = draft.text.split_whitespace().count();
        let (name, extension, state) = match &draft.source_file {
            Some(source) => {
                let name = source.name();
                let (stem, ext) = match name.rfind('.') {
                    Some(dot) if dot > 0 => (name[..dot].to_string(), name[dot..].to_string()),
                    _ => (name.clone(), String::new()),
                };
                (
                    stem,
                    ext,
                    if source.is_dirty(draft) {
                        "unsaved"
                    } else {
                        "saved"
                    },
                )
            }
            None => (
                if draft.title.trim().is_empty() {
                    "Untitled".to_string()
                } else {
                    draft.title.clone()
                },
                String::new(),
                "on this Mac",
            ),
        };
        div()
            .h(px(40.))
            .flex_shrink_0()
            .relative()
            .flex()
            .items_center()
            .justify_end()
            .px(px(16.))
            .child(
                div()
                    .absolute()
                    .left(px(120.))
                    .right(px(120.))
                    .top_0()
                    .bottom_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .id("drafts")
                            .px_2()
                            .py_1()
                            .rounded(px(RADIUS * 0.6))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(TINT)))
                            .flex()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_size(px(12.))
                            .child(name)
                            .child(div().text_color(rgb(MUTED)).child(extension))
                            .on_click(
                                cx.listener(|s, _, w, cx| s.toggle_drafts(&ToggleDrafts, w, cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(rgb(MUTED))
                    .child(format!("{} words · {state}", group_thousands(words))),
            )
            .child(
                div()
                    .id("commands")
                    .ml_4()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_1()
                    .py_1()
                    .rounded(px(RADIUS * 0.6))
                    .cursor_pointer()
                    .text_size(px(11.5))
                    .text_color(rgb(MUTED))
                    .hover(|s| s.text_color(rgb(INK)))
                    .child(kbd("⌘K"))
                    .child("Commands")
                    .on_click(cx.listener(|s, _, w, cx| s.writing_actions(&WritingActions, w, cx))),
            )
    }

    fn status_bar(&self, cx: &Context<Self>) -> impl IntoElement {
        let draft = self.library.draft();
        let has_overflow = !draft.stash.is_empty() || draft.alternatives.iter().any(|a| a.detached);
        let message = if self.status == "All changes saved on this Mac" {
            String::new()
        } else {
            self.status.clone()
        };
        div()
            .h(px(34.))
            .relative()
            .flex_shrink_0()
            .px(px(12.))
            .flex()
            .items_center()
            .justify_end()
            .text_size(px(11.5))
            .text_color(rgb(MUTED))
            .when_some(self.update.as_ref(), |this, release| {
                this.child(
                    div()
                        .id("update")
                        .absolute()
                        .left(px(12.))
                        .px(px(10.))
                        .py(px(3.))
                        .rounded_full()
                        .bg(rgb(INK))
                        .text_color(rgb(PAPER))
                        .text_size(px(11.))
                        .when(!self.updating, |this| {
                            this.cursor_pointer().hover(|s| s.opacity(0.85))
                        })
                        .child(if self.updating {
                            "Updating…".to_string()
                        } else {
                            format!("Update to {}", release.version)
                        })
                        .on_click(cx.listener(|s, _, w, cx| s.install_update(w, cx))),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .max_w(px(360.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .mr_2()
                            .text_color(rgb(if self.save_error || self.load_error {
                                ERROR
                            } else {
                                INK
                            }))
                            .child(message),
                    )
                    .when(has_overflow || self.stash_open, |this| {
                        this.child(
                            pill("overflow", "Overflow")
                                .py_1()
                                .px_2()
                                .text_size(px(11.5))
                                .text_color(rgb(if self.stash_open { INK } else { MUTED }))
                                .on_click(
                                    cx.listener(|s, _, w, cx| s.toggle_stash(&ToggleStash, w, cx)),
                                ),
                        )
                    })
                    .child(
                        pill("margin", "Margin")
                            .py_1()
                            .px_2()
                            .text_size(px(11.5))
                            .text_color(rgb(if self.library.margin_open { INK } else { MUTED }))
                            .on_click(
                                cx.listener(|s, _, w, cx| s.toggle_margin(&ToggleMargin, w, cx)),
                            ),
                    )
                    .child(
                        pill("read", if self.reading { "Edit" } else { "Read" })
                            .py_1()
                            .px_2()
                            .text_size(px(11.5))
                            .on_click(
                                cx.listener(|s, _, w, cx| s.toggle_reading(&ToggleReading, w, cx)),
                            ),
                    )
                    .child(
                        pill("copy", "Copy")
                            .py_1()
                            .px_2()
                            .text_size(px(11.5))
                            .on_click(cx.listener(|s, _, _, cx| s.export(cx))),
                    ),
            )
    }
}

/// Below this window width, Alternatives and Overflow cover Margin instead of pushing the page further in.
const ROOM_FOR_TWO_PANELS: f32 = 1240.;

/// Right offset of Alternatives/Overflow, and the width the open right panels take from the page.
pub(crate) fn panel_layout(window_width: f32, margin_open: bool, transient_open: bool) -> (f32, f32) {
    match (margin_open, transient_open) {
        (false, false) => (0., 0.),
        (false, true) => (0., SIDE_PANEL),
        (true, false) => (0., SIDE_PANEL),
        (true, true) if window_width >= ROOM_FOR_TWO_PANELS => (SIDE_PANEL, 2. * SIDE_PANEL),
        (true, true) => (0., SIDE_PANEL),
    }
}

/// 1149 → "1,149".
fn group_thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

impl Render for Verso {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (panel_right, page_right) = panel_layout(
            f32::from(window.viewport_size().width),
            self.library.margin_open,
            self.stash_open || self.context_open,
        );
        self.panel_right = panel_right;
        if self.markdown.source != self.library.draft().text {
            self.markdown = markdown_support::MarkdownDocument::parse(&self.library.draft().text);
        }
        let highlights = self.text_highlights();
        self.editor
            .update(cx, |input, cx| input.set_text_highlights(highlights, cx));
        let font = self.library.writing_font;
        div()
            .relative()
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(PAPER))
            .text_color(rgb(INK))
            .font_family(typography::INTERFACE)
            .on_action(cx.listener(Self::save))
            .on_action(cx.listener(Self::save_file_as))
            .on_action(cx.listener(Self::new_draft))
            .on_action(cx.listener(Self::explore))
            .on_action(cx.listener(Self::toggle_reading))
            .on_action(cx.listener(Self::undo_operation))
            .on_action(cx.listener(Self::import_file))
            .on_action(cx.listener(Self::export_file))
            .on_action(cx.listener(Self::toggle_stash))
            .on_action(cx.listener(Self::toggle_drafts))
            .on_action(cx.listener(Self::open_alternative))
            .on_action(cx.listener(Self::ai_suggestion))
            .on_action(cx.listener(Self::dim_passage))
            .on_action(cx.listener(Self::remove_highlight))
            .on_action(cx.listener(Self::move_to_overflow))
            .on_action(cx.listener(Self::writing_actions))
            .on_action(cx.listener(Self::use_newsreader))
            .on_action(cx.listener(Self::use_geist_sans))
            .on_action(cx.listener(Self::use_geist_serif))
            .on_action(cx.listener(Self::use_menlo))
            .on_action(cx.listener(Self::page_narrow))
            .on_action(cx.listener(Self::page_medium))
            .on_action(cx.listener(Self::page_wide))
            .on_action(cx.listener(Self::page_full))
            .on_action(cx.listener(Self::open_recent))
            .on_action(cx.listener(Self::clear_recent))
            .on_action(cx.listener(Self::keep_alternative))
            .on_action(cx.listener(Self::zoom_in))
            .on_action(cx.listener(Self::zoom_out))
            .on_action(cx.listener(Self::reset_zoom))
            .on_action(cx.listener(Self::toggle_margin))
            .on_action(cx.listener(Self::open_settings_action))
            .child(self.top_bar(cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        // A centered column; an open panel pushes its edge of the page in.
                        div()
                            .size_full()
                            .pl(px(if self.drafts_open { DRAFTS_PANEL + PAGE_MARGIN } else { PAGE_MARGIN }))
                            .pr(px(page_right + PAGE_MARGIN))
                            .pt(px(64.))
                            .pb_4()
                            .child(
                                div()
                                    .w_full()
                                    .when_some(self.library.page_width.measure(), |this, measure| {
                                        this.max_w(px(measure * self.library.text_scale))
                                    })
                                    .mx_auto()
                                    .font_family(font.family())
                                    .h_full()
                                    .flex()
                                    .flex_col()
                                    .child(if self.reading && self.markdown_enabled() {
                                        self.markdown_title().into_any_element()
                                    } else {
                                        Input::new(&self.title)
                                            .appearance(false)
                                            .p_0()
                                            .mb(px(30.))
                                            .font_family(font.display())
                                            .text_size(px(markdown_view::title_size(font)
                                                * self.library.text_scale))
                                            .font_weight(FontWeight::MEDIUM)
                                            .into_any_element()
                                    })
                                    .child(
                                        div()
                                            .relative()
                                            .flex_1()
                                            .min_h_0()
                                            .on_mouse_up(
                                                MouseButton::Left,
                                                cx.listener(Self::editor_mouse_up),
                                            )
                                            .when(self.reading, |this| {
                                                this.child(self.reading_view(cx))
                                            })
                                            .when(!self.reading, |this| {
                                                this.child(
                                                    Input::new(&self.editor)
                                                        .appearance(false)
                                                        .h_full()
                                                        .p_0()
                                                        .font_family(font.family())
                                                        .text_size(px(self.text_size()))
                                                        .line_height(relative(font.leading())),
                                                )
                                                .child(self.marker_overlay(
                                                    markers::MarkerSource::Editor(
                                                        self.editor.clone(),
                                                    ),
                                                    cx,
                                                ))
                                            }),
                                    ),
                            ),
                    )
                    .when(self.drafts_open, |this| this.child(self.drafts_panel(cx)))
                    .when(self.library.margin_open, |this| this.child(self.margin_panel(cx)))
                    .when(self.stash_open, |this| this.child(self.stash_panel(cx)))
                    .when(self.context_open && !self.stash_open, |this| {
                        this.child(self.context_panel(cx))
                    }),
            )
            .child(self.status_bar(cx))
            .when_some(self.settings_tab, |this, tab| this.child(self.settings_sheet(tab, cx)))
            .when(self.palette_open, |this| {
                this.child(self.command_palette(cx))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{SIDE_PANEL, panel_layout};

    #[test]
    fn margin_keeps_the_right_edge_and_other_panels_open_beside_it() {
        assert_eq!(panel_layout(1400., false, false), (0., 0.));
        assert_eq!(panel_layout(1400., false, true), (0., SIDE_PANEL));
        assert_eq!(panel_layout(1400., true, false), (0., SIDE_PANEL));
        assert_eq!(panel_layout(1400., true, true), (SIDE_PANEL, 2. * SIDE_PANEL));
        // Narrow window: Alternatives covers Margin rather than squeezing the page.
        assert_eq!(panel_layout(1100., true, true), (0., SIDE_PANEL));
    }
}
