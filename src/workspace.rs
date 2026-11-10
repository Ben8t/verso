use crate::*;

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
        div().absolute().top_0().bottom_0().left_0().w(px(222.)).bg(rgb(PANEL)).border_r_1().border_color(rgb(LINE)).px_4().pt_12().pb_4().flex().flex_col().gap_4()
            .child(div().flex().items_center().justify_between()
                .child(div().flex().gap_2().children(["Word","Sentence","Paragraph"].into_iter().map(|scope|{
                    let style=if self.scope == scope {GREEN} else {MUTED};
                    div().id(scope).cursor_pointer().text_size(px(12.)).font_family("Georgia").italic().text_color(rgb(style)).child(scope).on_click(cx.listener(move|s,_,w,cx|s.choose_scope(scope,w,cx)))
                })))
                .child(pill("close-context","×").px_1().text_color(rgb(MUTED)).on_click(cx.listener(|s,_,_,cx|{s.context_open=false;cx.notify();}))))
            .child(div().id("context-scroll").font_family(self.library.writing_font.family()).flex_1().min_h_0().overflow_y_scroll().flex().flex_col().gap_2()
                .when(group.is_none(),|this|this.child(div().max_h(px(150.)).overflow_hidden().text_color(rgb(MUTED)).text_size(px(12.)).line_height(relative(1.6)).child(selected)))
                .children(options.into_iter().enumerate().map(|(slot,text)|{
                    let id=group_id.clone().unwrap_or_default();
                    div().id(("context-choice",slot)).flex().gap_2().py_1().cursor_pointer().text_size(px(12.)).line_height(relative(1.65)).text_color(rgb(if slot == active {INK} else {MUTED})).hover(|s|s.text_color(rgb(INK)))
                        .child(div().text_color(rgb(if slot == active {GREEN} else {MUTED})).child(if slot == active {"•"} else {"◦"}))
                        .child(div().flex_1().child(text))
                        .on_click(cx.listener(move|s,_,w,cx|s.choose_slot(&id,slot,w,cx)))
                }))
                .child(div().mt_3().border_b_1().border_color(rgb(LINE)).child(Input::new(&self.alternative).appearance(false).p_0().text_size(px(12.))))
                .child(div().flex().gap_2().child(pill("keep","+ add").px_0().text_color(rgb(MUTED)).on_click(cx.listener(|s,_,w,cx|s.add_alternative(w,cx))))
                    .child(pill("dim","dim").text_color(rgb(MUTED)).on_click(cx.listener(|s,_,w,cx|s.dim_selection(w,cx))))
                    .child(pill("stash","stash").text_color(rgb(MUTED)).on_click(cx.listener(|s,_,w,cx|s.stash_selection(w,cx))))))
            .child(div().border_t_1().border_color(rgb(LINE)).pt_3().flex().flex_col().gap_2()
                .child(Input::new(&self.instruction).appearance(false).p_0().text_size(px(10.)))
                .child(pill("suggest",if self.pending.is_some(){"◌ thinking…"}else{"✦ suggest alternatives"}).px_0().text_size(px(11.)).text_color(rgb(GREEN)).on_click(cx.listener(|s,_,w,cx|s.explore(&Explore,w,cx))))
                .when(!self.signed_in,|this|this.child(pill("signin",if self.signing_in{"finish in browser…"}else{"sign in with ChatGPT ↗"}).px_0().text_size(px(10.)).text_color(rgb(MUTED)).on_click(cx.listener(|s,_,_,cx|{if !s.signing_in{s.signing_in=true;s.send(json!({"id":"login","method":"login"}));cx.notify();}}))))
                .when(self.signed_in,|this|this.child(pill("signout","ChatGPT connected · sign out").px_0().text_size(px(9.)).text_color(rgb(MUTED)).on_click(cx.listener(|s,_,_,cx|{s.send(json!({"id":"logout","method":"logout"}));cx.notify();}))))
                .when(self.pending.is_some()||self.signing_in,|this|this.child(pill("cancel","cancel").px_0().text_size(px(10.)).text_color(rgb(MUTED)).on_click(cx.listener(|s,_,_,cx|{s.send(json!({"id":"cancel","method":"cancel"}));cx.notify();}))))
                .when(self.auth_prompt.is_some(),|this|this.child(Input::new(&self.auth_reply).text_size(px(11.))).child(pill("auth-reply","continue sign-in").text_size(px(10.)).on_click(cx.listener(|s,_,_,cx|{if let Some(prompt)=s.auth_prompt.take(){s.send(json!({"id":"reply","method":"auth_reply","promptId":prompt,"value":s.auth_reply.read(cx).value().to_string()}));}cx.notify();})))))
            .child(caption("← → cycle · ⌥ arrows move"))
            .child(caption("return adds · esc closes"))
    }

    fn drafts_panel(&self, cx: &Context<Self>) -> impl IntoElement {
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .w(px(222.))
            .bg(rgb(PANEL))
            .border_r_1()
            .border_color(rgb(LINE))
            .px_4()
            .pt_10()
            .pb_4()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(caption("Drafts"))
                    .child(
                        pill("close-drafts", "×").on_click(cx.listener(|s, _, _, cx| {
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
                    .children(self.library.drafts.iter().cloned().enumerate().map(
                        |(index, draft)| {
                            div()
                                .id(("draft", index))
                                .py_3()
                                .cursor_pointer()
                                .text_size(px(12.))
                                .text_color(rgb(if index == self.library.active {
                                    INK
                                } else {
                                    MUTED
                                }))
                                .hover(|s| s.text_color(rgb(INK)))
                                .child(draft.title)
                                .on_click(cx.listener(move |s, _, w, cx| {
                                    s.library.active = index;
                                    s.drafts_open = false;
                                    s.context_open = false;
                                    s.sync_editor(w, cx);
                                }))
                        },
                    )),
            )
            .child(
                pill("new", "+ new draft")
                    .px_0()
                    .text_color(rgb(GREEN))
                    .on_click(cx.listener(|s, _, w, cx| s.new_draft(&NewDraft, w, cx))),
            )
            .child(
                pill("open", "open text or Markdown…")
                    .px_0()
                    .text_size(px(10.))
                    .text_color(rgb(MUTED))
                    .on_click(cx.listener(|s, _, w, cx| s.import_file(&ImportFile, w, cx))),
            )
    }

    fn stash_panel(&self, cx: &Context<Self>) -> impl IntoElement {
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .right_0()
            .w(px(222.))
            .bg(rgb(PANEL))
            .border_l_1()
            .border_color(rgb(LINE))
            .px_4()
            .pt_12()
            .pb_4()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font_family("Georgia")
                            .italic()
                            .text_color(rgb(GREEN))
                            .text_size(px(16.))
                            .child("Overflow"),
                    )
                    .child(
                        pill("close-stash", "×")
                            .text_color(rgb(MUTED))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.stash_open = false;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .id("overflow-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_6()
                    .when(
                        self.library.draft().stash.is_empty()
                            && !self.library.draft().alternatives.iter().any(|a| a.detached),
                        |this| this.child(caption("A place for the bits you may need later.")),
                    )
                    .children(self.library.draft().stash.iter().cloned().enumerate().map(
                        |(index, text)| {
                            div()
                                .text_size(px(12.))
                                .line_height(relative(1.75))
                                .child(text.clone())
                                .child(
                                    pill(("restore", index), "↑ return to draft")
                                        .px_0()
                                        .mt_2()
                                        .text_size(px(9.))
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
                        },
                    ))
                    .when(
                        self.library.draft().alternatives.iter().any(|a| a.detached),
                        |this| this.child(caption("Saved alternatives · passage removed")),
                    )
                    .children(
                        self.library
                            .draft()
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
                                            .text_size(px(12.))
                                            .line_height(relative(1.7))
                                            .child(text.clone())
                                            .child(
                                                pill(
                                                    ("copy-saved", group_index * 1000 + index),
                                                    "copy",
                                                )
                                                .px_0()
                                                .mt_1()
                                                .text_size(px(9.))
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
}

impl Render for Verso {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.markdown.source != self.library.draft().text {
            self.markdown = markdown_support::MarkdownDocument::parse(&self.library.draft().text);
        }
        let draft = self.library.draft();
        let highlights = self.text_highlights();
        self.editor
            .update(cx, |input, cx| input.set_text_highlights(highlights, cx));
        let words = draft.text.split_whitespace().count();
        let characters = draft.text.chars().count();
        div()
            .relative()
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(PAPER))
            .text_color(rgb(INK))
            .font_family("Menlo")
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
            .on_action(cx.listener(Self::toggle_lab))
            .on_action(cx.listener(Self::use_geist_sans))
            .on_action(cx.listener(Self::use_geist_serif))
            .on_action(cx.listener(Self::use_menlo))
            .child(
                div()
                    .h(px(42.))
                    .flex_shrink_0()
                    .px_5()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().w(px(430.)).overflow_hidden().child(caption(
                        if let Some(source) = &draft.source_file {
                            format!(
                                "{}{} · {words} words",
                                source.name(),
                                if source.is_dirty(draft) { " •" } else { "" }
                            )
                        } else {
                            format!("{words} words  {characters} chars")
                        },
                    )))
                    .child(
                        pill("drafts", "···")
                            .py_0()
                            .text_size(px(22.))
                            .text_color(rgb(MUTED))
                            .on_click(
                                cx.listener(|s, _, w, cx| s.toggle_drafts(&ToggleDrafts, w, cx)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                pill("read", if self.reading { "edit" } else { "read" })
                                    .text_size(px(10.))
                                    .text_color(rgb(MUTED))
                                    .on_click(cx.listener(|s, _, w, cx| {
                                        s.toggle_reading(&ToggleReading, w, cx)
                                    })),
                            )
                            .child(
                                pill("overflow", "overflow")
                                    .text_size(px(10.))
                                    .text_color(rgb(if self.stash_open { GREEN } else { MUTED }))
                                    .on_click(cx.listener(|s, _, w, cx| {
                                        s.toggle_stash(&ToggleStash, w, cx)
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div().size_full().px(px(252.)).pt(px(62.)).pb_4().child(
                            div()
                                .w_full()
                                .max_w(px(740.))
                                .font_family(self.library.writing_font.family())
                                .mx_auto()
                                .h_full()
                                .flex()
                                .flex_col()
                                .child(if self.reading && self.markdown_enabled() {
                                    self.markdown_title().into_any_element()
                                } else {
                                    Input::new(&self.title)
                                        .appearance(false)
                                        .p_0()
                                        .mb_8()
                                        .font_family(self.library.writing_font.family())
                                        .text_size(px(if self.reading { 26. } else { 16. }))
                                        .font_weight(FontWeight::BOLD)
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
                                                    .font_family(self.library.writing_font.family())
                                                    .text_size(px(16.))
                                                    .line_height(relative(1.85)),
                                            )
                                            .child(
                                                self.marker_overlay(
                                                    markers::MarkerSource::Editor(
                                                        self.editor.clone(),
                                                    ),
                                                    cx,
                                                ),
                                            )
                                        }),
                                ),
                        ),
                    )
                    .when(self.context_open && !self.drafts_open, |this| {
                        this.child(self.context_panel(cx))
                    })
                    .when(self.drafts_open, |this| this.child(self.drafts_panel(cx)))
                    .when(self.stash_open, |this| this.child(self.stash_panel(cx)))
                    .when(self.lab_open, |this| this.child(self.lab_menu(cx))),
            )
            .child(
                div()
                    .h(px(28.))
                    .relative()
                    .flex_shrink_0()
                    .px_5()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .w(px(430.))
                            .overflow_hidden()
                            .text_size(px(9.))
                            .text_color(rgb(if self.save_error || self.load_error {
                                0xcd8d81
                            } else {
                                MUTED
                            }))
                            .child(if self.status == "All changes saved on this Mac" {
                                String::new()
                            } else {
                                self.status.clone()
                            }),
                    )
                    .child(
                        pill("lab", "LAB")
                            .absolute()
                            .left(relative(0.5))
                            .ml(px(-16.))
                            .py_0()
                            .px_2()
                            .border_1()
                            .border_color(rgb(LINE))
                            .text_size(px(9.))
                            .text_color(rgb(MUTED))
                            .on_click(cx.listener(|s, _, w, cx| s.toggle_lab(&ToggleLab, w, cx))),
                    )
                    .child(
                        pill("copy", "copy ↗")
                            .py_0()
                            .text_size(px(9.))
                            .text_color(rgb(MUTED))
                            .on_click(cx.listener(|s, _, _, cx| s.export(cx))),
                    ),
            )
            .when(self.palette_open, |this| {
                this.child(self.command_palette(cx))
            })
    }
}
