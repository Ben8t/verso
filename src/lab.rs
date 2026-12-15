use crate::*;
use document::LabMark;

impl Verso {
    /// Run a Lab task on the draft as it is now. `fix` and `trim` rewrite the whole draft
    /// in place (one undoable writing operation); the other tasks mark passages.
    pub(crate) fn run_lab(&mut self, task: &str, reduction: Option<u8>, cx: &mut Context<Self>) {
        if task != "fix" && task != "trim" && self.library.draft().has_lab_check(task) {
            self.checkpoint();
            self.library.draft_mut().toggle_lab_check(task);
            let visible = self.library.draft().lab_check_visible(task);
            self.persist();
            self.status = if visible {
                "Highlights shown in the draft."
            } else {
                "Highlights hidden. Run the same check to show them again."
            }
            .into();
            cx.notify();
            return;
        }
        if self.pending.is_some() {
            self.status = "Your writing partner is still busy. Wait, or cancel the request.".into();
            cx.notify();
            return;
        }
        if !self.signed_in {
            self.status = "Sign in with ChatGPT (⌘K) to use the Lab.".into();
            cx.notify();
            return;
        }
        if self.library.draft().text.trim().is_empty() {
            self.status = "Write a little first, then try the Lab.".into();
            cx.notify();
            return;
        }
        let text = self.library.draft().text.clone();
        self.pending = Some(Pending {
            id: uuid::Uuid::new_v4().to_string(),
            draft: self.library.draft().id.clone(),
            range: 0..text.len(),
            expected: Some(text.clone()),
            text,
            instruction: String::new(),
            task: Some(task.into()),
            reduction,
        });
        self.persist();
        if self.save_error || self.load_error {
            self.pending = None;
            return;
        }
        self.send(self.pending.as_ref().unwrap().request());
        if self.pending.is_some() {
            self.status = match reduction {
                Some(r) => format!("Trimming the draft by ~{r}%…"),
                None => "The Lab is reading your draft…".into(),
            };
        }
        cx.notify();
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
        let summary = result["summary"]
            .as_str()
            .unwrap_or("The Lab is ready.")
            .to_string();
        match pending.task.as_deref() {
            Some(task @ ("fix" | "trim")) => {
                let Some(text) = result["text"].as_str() else {
                    return;
                };
                if text == self.library.drafts[index].text {
                    self.status = if task == "fix" {
                        "No punctuation or typo corrections needed."
                    } else {
                        "The Lab found nothing to trim."
                    }
                    .into();
                    return;
                }
                self.checkpoint();
                self.library.drafts[index].edit(text.into());
                if self.library.active == index {
                    self.sync_editor(window, cx);
                }
                self.status = match pending.reduction.filter(|_| task == "trim") {
                    Some(r) => format!("Trimmed ~{r}%. ⌘⌥Z restores the previous text."),
                    None => "Corrections applied. ⌘⌥Z restores the previous text.".into(),
                };
            }
            Some(kind) => {
                let Ok(marks) = serde_json::from_value::<Vec<LabMark>>(result["marks"].clone())
                else {
                    return;
                };
                let text = &self.library.drafts[index].text;
                if !marks.iter().all(|m| {
                    !m.range.is_empty() && text.get(m.range.clone()) == Some(m.quote.as_str())
                }) {
                    self.status = "The Lab’s marks did not match the draft. Try again.".into();
                    return;
                }
                self.checkpoint();
                let draft = &mut self.library.drafts[index];
                draft.remove_lab_check(kind);
                draft.lab_checked.push(kind.into());
                draft.lab_marks.extend(marks);
                self.status = summary;
            }
            None => {}
        }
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

    pub(crate) fn clear_lab_highlights(&mut self, cx: &mut Context<Self>) {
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
                            color: dim.then(|| rgb(0xbcbcbc).into()),
                            background_color: marked.then(|| rgba(0x8080802e).into()),
                            underline: marked.then(|| UnderlineStyle {
                                thickness: px(1.),
                                color: Some(rgb(0x8a8a8a).into()),
                                wavy: false,
                            }),
                            ..Default::default()
                        },
                    )
                })
            })
            .collect()
    }
}
