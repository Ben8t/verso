use crate::*;
use document::{LabMark, LabProposal};

const CHECKS: [(&str, &str); 6] = [
    ("fix", "Fix punctuation and typos"),
    ("weak", "Mark the weakest sentences"),
    ("long", "Mark sentences that run long"),
    ("convoluted", "Mark convoluted sentences"),
    ("tone", "Mark words that don’t fit the tone"),
    ("filler", "Mark hedges and filler"),
];
const TRIMS: [(u8, &str); 5] = [
    (0, "Original"),
    (10, "Slight trim"),
    (20, "Tighten more"),
    (30, "Even sharper"),
    (50, "Cut in half"),
];

impl Verso {
    pub(crate) fn toggle_lab(
        &mut self,
        _: &ToggleLab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.lab_open = !self.lab_open;
        self.context_open = false;
        self.drafts_open = false;
        window.focus(&self.focus_handle);
        cx.notify();
    }

    fn run_lab(&mut self, task: &str, reduction: Option<u8>, cx: &mut Context<Self>) {
        if task != "fix" && task != "trim" && self.library.draft().has_lab_check(task) {
            self.checkpoint();
            self.library.draft_mut().toggle_lab_check(task);
            self.lab_open = false;
            let visible = self.library.draft().lab_check_visible(task);
            self.persist();
            self.status = if visible {
                "Highlights shown in the draft."
            } else {
                "Highlights hidden. Click the same check to show them again."
            }
            .into();
            cx.notify();
            return;
        }
        if self.pending.is_some() {
            return;
        }
        if !self.signed_in {
            self.status = "Sign in with ChatGPT in the Lab to use these checks.".into();
            cx.notify();
            return;
        }
        if self.library.draft().text.trim().is_empty() {
            self.status = "Write a little first, then try the Lab.".into();
            cx.notify();
            return;
        }
        let expected = self.library.draft().text.clone();
        let text = if task == "trim" {
            self.library.draft_mut().lab_original()
        } else {
            expected.clone()
        };
        self.pending = Some(Pending {
            id: uuid::Uuid::new_v4().to_string(),
            draft: self.library.draft().id.clone(),
            range: 0..text.len(),
            text,
            instruction: String::new(),
            task: Some(task.into()),
            reduction,
            expected: Some(expected),
        });
        self.persist();
        if self.save_error || self.load_error {
            self.pending = None;
            return;
        }
        self.send(self.pending.as_ref().unwrap().request());
        if self.pending.is_some() {
            self.status = "The Lab is reading your draft…".into();
            if task != "fix" && task != "trim" {
                self.lab_open = false;
            }
        }
        cx.notify();
    }

    fn choose_trim(&mut self, reduction: u8, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        if self.library.draft().lab_active == reduction {
            return;
        }
        if self
            .library
            .draft()
            .lab_versions
            .iter()
            .any(|v| v.reduction == reduction)
        {
            self.checkpoint();
            self.library.draft_mut().choose_lab_version(reduction);
            self.sync_editor(window, cx);
            self.context_open = false;
            self.status = if reduction == 0 {
                "Original restored.".into()
            } else {
                format!("Showing the ~{reduction}% trim. Your original is kept.")
            };
            cx.notify();
        } else if reduction != 0 {
            self.run_lab("trim", Some(reduction), cx);
        }
    }

    pub(crate) fn finish_lab(
        &mut self,
        pending: &Pending,
        result: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self
            .library
            .drafts
            .iter()
            .position(|d| d.id == pending.draft)
        else {
            return;
        };
        let expected = pending.expected.as_ref().unwrap_or(&pending.text);
        if self.library.drafts[index].text != *expected {
            if let Some(text) = result["text"].as_str() {
                self.checkpoint();
                self.library.drafts[index].stash.push(text.into());
                self.status = "The draft changed. The Lab’s revision was saved in Overflow.".into();
            } else {
                self.status =
                    "The draft changed while the Lab was reading. Run the check again.".into();
            }
            return;
        }
        self.checkpoint();
        let draft = &mut self.library.drafts[index];
        let summary = result["summary"]
            .as_str()
            .unwrap_or("The Lab is ready.")
            .to_string();
        match pending.task.as_deref() {
            Some("fix") => {
                if let Some(text) = result["text"].as_str() {
                    if text != draft.text {
                        draft.lab_proposal = Some(LabProposal {
                            source: draft.text.clone(),
                            text: text.into(),
                            summary: summary.clone(),
                        });
                        self.status = "Corrections are ready to review in the Lab.".into();
                    } else {
                        self.status = "No punctuation or typo corrections needed.".into();
                    }
                }
            }
            Some("trim") => {
                if let (Some(reduction), Some(text)) = (pending.reduction, result["text"].as_str())
                {
                    draft.add_lab_trim(reduction, text.into());
                    if self.library.active == index {
                        self.sync_editor(window, cx);
                    }
                    self.status =
                        format!("Showing the ~{reduction}% trim. Choose Original to return.");
                }
            }
            Some(_) => {
                if let Ok(marks) = serde_json::from_value::<Vec<LabMark>>(result["marks"].clone()) {
                    if marks.iter().all(|m| {
                        !m.range.is_empty()
                            && draft.text.get(m.range.clone()) == Some(m.quote.as_str())
                    }) {
                        let kind = pending.task.as_deref().unwrap();
                        draft.remove_lab_check(kind);
                        draft.lab_checked.push(kind.into());
                        draft.lab_marks.extend(marks);
                        self.status = summary;
                    } else {
                        self.status = "The Lab’s marks did not match the draft. Try again.".into();
                    }
                }
            }
            None => {}
        }
    }

    fn apply_lab_correction(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(proposal) = self.library.draft().lab_proposal.clone() else {
            return;
        };
        if proposal.source != self.library.draft().text {
            self.status = "The draft changed. Check punctuation and typos again.".into();
            cx.notify();
            return;
        }
        self.checkpoint();
        self.library.draft_mut().edit(proposal.text);
        self.sync_editor(window, cx);
        self.status = "Corrections applied. ⌘⌥Z undoes this writing action.".into();
        cx.notify();
    }

    pub(crate) fn remove_highlight(
        &mut self,
        _: &RemoveHighlight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let selection = self.editor.update(cx, |input, cx| {
            input
                .selected_text_range(false, window, cx)
                .map(|s| s.range)
        });
        let Some(selection) = selection else {
            return;
        };
        let text = &self.library.draft().text;
        let range = byte_from_utf16(text, selection.start)..byte_from_utf16(text, selection.end);
        self.checkpoint();
        let removed = self.library.draft_mut().remove_lab_marks_at(range);
        self.persist();
        self.status = if removed == 0 {
            "No Lab highlight at this passage."
        } else {
            "Highlight removed."
        }
        .into();
        cx.notify();
    }

    fn remove_lab_check(&mut self, kind: &str, cx: &mut Context<Self>) {
        self.checkpoint();
        if self
            .pending
            .as_ref()
            .is_some_and(|p| p.task.as_deref() == Some(kind))
        {
            self.send(json!({"id":"cancel","method":"cancel"}));
            self.pending = None;
        }
        self.library.draft_mut().remove_lab_check(kind);
        self.persist();
        self.status = "Highlights removed. Click the check to run it again.".into();
        cx.notify();
    }

    fn clear_lab_highlights(&mut self, cx: &mut Context<Self>) {
        self.checkpoint();
        if self
            .pending
            .as_ref()
            .and_then(|p| p.task.as_deref())
            .is_some_and(|task| task != "fix" && task != "trim")
        {
            self.send(json!({"id":"cancel","method":"cancel"}));
            self.pending = None;
        }
        self.library.draft_mut().clear_lab_marks();
        self.persist();
        self.status = "All highlights removed.".into();
        cx.notify();
    }

    pub(crate) fn annotation_highlights(&self) -> Vec<(Range<usize>, HighlightStyle)> {
        let draft = self.library.draft();
        let mut bounds = vec![0, draft.text.len()];
        for r in draft
            .dimmed
            .iter()
            .chain(draft.lab_marks.iter().map(|m| &m.range))
        {
            if draft.text.get(r.clone()).is_some() {
                bounds.extend([r.start, r.end]);
            }
        }
        bounds.sort_unstable();
        bounds.dedup();
        bounds
            .windows(2)
            .filter_map(|pair| {
                let dim = draft
                    .dimmed
                    .iter()
                    .any(|r| r.start <= pair[0] && r.end >= pair[1]);
                let marked = draft.lab_marks.iter().any(|m| {
                    draft.lab_check_visible(&m.kind)
                        && m.range.start <= pair[0]
                        && m.range.end >= pair[1]
                });
                (dim || marked).then(|| {
                    (
                        pair[0]..pair[1],
                        HighlightStyle {
                            color: dim.then(|| rgb(0xbdb8af).into()),
                            background_color: marked.then(|| rgba(0xf2dd9580).into()),
                            underline: marked.then(|| UnderlineStyle {
                                thickness: px(1.),
                                color: Some(rgb(0xb09a6d).into()),
                                wavy: false,
                            }),
                            ..Default::default()
                        },
                    )
                })
            })
            .collect()
    }

    pub(crate) fn lab_menu(&self, cx: &Context<Self>) -> impl IntoElement {
        let draft = self.library.draft();
        let pending_task = self.pending.as_ref().and_then(|p| p.task.as_deref());
        div().id("lab-menu").absolute().bottom_4().left(relative(0.5)).ml(px(-340.)).w(px(680.)).max_h(px(600.))
            .occlude().bg(rgb(PAPER)).border_1().border_color(rgb(RULE)).rounded(px(RADIUS + 6.)).shadow_lg()
            .p_3().flex().flex_col().gap_2().text_size(px(13.))
            .child(div().id("lab-content").min_h_0().overflow_y_scroll().flex().flex_col().gap_1()
                .children(CHECKS.into_iter().enumerate().map(|(index, (task, label))| {
                    let cached = task != "fix" && draft.has_lab_check(task);
                    let active = cached && draft.lab_check_visible(task);
                    div().id(task).px_2().py_2().rounded_md().cursor_pointer().hover(|s| s.bg(rgb(TINT))).flex().items_center().gap_2()
                        .child(div().flex_1().child(if pending_task == Some(task) { format!("{label}  ◌") } else { label.into() }))
                        .when(cached, |this| this.child(div().text_color(rgb(if active { INK } else { MUTED })).text_size(px(12.)).child(if active { "✓" } else { "○" }))
                            .child(pill(("remove-check", index), "×").px_1().py_0().text_color(rgb(MUTED))
                                .on_click(cx.listener(move |s, _, _, cx| { cx.stop_propagation(); s.remove_lab_check(task, cx); }))))
                        .on_click(cx.listener(move |s, _, _, cx| s.run_lab(task, None, cx)))
                }))
                .when_some(draft.lab_proposal.clone(), |this, proposal| {
                    this.child(div().mt_2().border_t_1().border_color(rgb(LINE)).pt_3().px_2().flex().flex_col().gap_2()
                        .child(caption(proposal.summary))
                        .child(div().id("correction-preview").max_h(px(120.)).overflow_y_scroll().text_size(px(11.)).line_height(relative(1.65)).child(proposal.text))
                        .child(div().flex().gap_3()
                            .child(pill("apply-correction", "Apply corrections").px_0().text_color(rgb(INK)).on_click(cx.listener(|s, _, w, cx| s.apply_lab_correction(w, cx))))
                            .child(pill("discard-correction", "discard").text_color(rgb(MUTED)).on_click(cx.listener(|s, _, _, cx| { s.library.draft_mut().lab_proposal = None; s.persist(); cx.notify(); })))))
                })
                .when(!draft.lab_marks.is_empty() || !draft.lab_checked.is_empty(), |this| this.child(div().flex().justify_end().pt_2()
                    .child(pill("clear-marks", "Remove all highlights").py_0().text_size(px(10.)).text_color(rgb(MUTED))
                        .on_click(cx.listener(|s, _, _, cx| s.clear_lab_highlights(cx)))))))
            .child(div().border_t_1().border_color(rgb(LINE)).pt_2().flex().gap_1()
                .children(TRIMS.into_iter().map(|(reduction, label)| {
                    let ready = reduction == 0 || draft.lab_versions.iter().any(|v| v.reduction == reduction);
                    let active = draft.lab_active == reduction;
                    let loading = pending_task == Some("trim") && self.pending.as_ref().and_then(|p| p.reduction) == Some(reduction);
                    div().id(("trim", reduction as usize)).flex_1().py_2().border_1().rounded_md().text_center().cursor_pointer()
                        .border_color(rgb(if active { INK } else { LINE })).text_color(rgb(if active { INK } else { MUTED }))
                        .hover(|s| s.bg(rgb(TINT))).text_size(px(11.)).child(label)
                        .when(reduction > 0, |this| this.child(div().mt_1().text_size(px(10.)).text_color(rgb(MUTED)).child(
                            if loading { "◌".to_string() } else if ready { format!("~{reduction}% · saved") } else { format!("~{reduction}%") })))
                        .on_click(cx.listener(move |s, _, w, cx| s.choose_trim(reduction, w, cx)))
                })))
            .when(!self.signed_in, |this| this.child(pill("lab-signin", if self.signing_in { "finish signing in in your browser…" } else { "sign in with ChatGPT ↗" })
                .text_size(px(10.)).text_color(rgb(MUTED)).on_click(cx.listener(|s, _, _, cx| { if !s.signing_in { s.signing_in = true; s.send(json!({"id":"login","method":"login"})); cx.notify(); } }))))
            .when(self.auth_prompt.is_some(), |this| this.child(Input::new(&self.auth_reply).text_size(px(11.)))
                .child(pill("lab-auth-reply", "continue sign-in").text_size(px(10.)).on_click(cx.listener(|s, _, _, cx| {
                    if let Some(prompt) = s.auth_prompt.take() { s.send(json!({"id":"reply","method":"auth_reply","promptId":prompt,"value":s.auth_reply.read(cx).value().to_string()})); }
                    cx.notify();
                }))))
            .when(self.pending.is_some(), |this| this.child(pill("lab-cancel", "cancel request").py_0().text_size(px(10.)).text_color(rgb(MUTED))
                .on_click(cx.listener(|s, _, _, cx| { s.send(json!({"id":"cancel","method":"cancel"})); cx.notify(); }))))
    }
}
