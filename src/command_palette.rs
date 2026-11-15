use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    Alternative,
    Suggest,
    Dim,
    Overflow,
    RemoveHighlight,
    Open,
    Save,
    SaveAs,
    New,
    Reading,
    Lab,
    ShowOverflow,
    Drafts,
    Copy,
    Export,
    Undo,
    Keep,
    ZoomIn,
    ZoomOut,
    ResetZoom,
    Newsreader,
    GeistSans,
    GeistSerif,
    Menlo,
}

struct Entry {
    command: Command,
    label: &'static str,
    detail: &'static str,
    aliases: &'static str,
    shortcut: &'static str,
}

const ENTRIES: &[Entry] = &[
    Entry {
        command: Command::Alternative,
        label: "Add alternative",
        detail: "Try another version of this passage",
        aliases: "word sentence paragraph rewrite",
        shortcut: "",
    },
    Entry {
        command: Command::Suggest,
        label: "AI suggestion",
        detail: "Ask your writing partner for alternatives",
        aliases: "generate rewrite explore",
        shortcut: "⌘↵",
    },
    Entry {
        command: Command::Dim,
        label: "Dim / undim",
        detail: "Soften or restore the selected passage",
        aliases: "fade opacity",
        shortcut: "",
    },
    Entry {
        command: Command::Overflow,
        label: "Move to Overflow",
        detail: "Set the selected passage aside",
        aliases: "stash cut remove",
        shortcut: "",
    },
    Entry {
        command: Command::RemoveHighlight,
        label: "Remove highlight",
        detail: "Clear Lab marks from this passage",
        aliases: "annotation clear",
        shortcut: "",
    },
    Entry {
        command: Command::Open,
        label: "Open file…",
        detail: "Open a local text or Markdown file",
        aliases: "import folder document",
        shortcut: "⌘O",
    },
    Entry {
        command: Command::Save,
        label: "Save file",
        detail: "Save to the current file",
        aliases: "write local document",
        shortcut: "⌘S",
    },
    Entry {
        command: Command::SaveAs,
        label: "Save file as…",
        detail: "Choose a file name and folder",
        aliases: "write local document",
        shortcut: "⇧⌘S",
    },
    Entry {
        command: Command::New,
        label: "New draft",
        detail: "Start a fresh page",
        aliases: "create document",
        shortcut: "⌘N",
    },
    Entry {
        command: Command::Reading,
        label: "Toggle reading view",
        detail: "Switch between editing and reading",
        aliases: "markdown preview edit",
        shortcut: "⇧⌘R",
    },
    Entry {
        command: Command::Lab,
        label: "Open Lab",
        detail: "Check and tighten your writing",
        aliases: "mark weakest long convoluted tone filler trim",
        shortcut: "",
    },
    Entry {
        command: Command::ShowOverflow,
        label: "Toggle Overflow",
        detail: "Show or hide passages set aside",
        aliases: "stash panel",
        shortcut: "",
    },
    Entry {
        command: Command::Drafts,
        label: "Show drafts",
        detail: "Browse your writing",
        aliases: "library switch document",
        shortcut: "",
    },
    Entry {
        command: Command::Copy,
        label: "Copy as Markdown",
        detail: "Copy this draft to the clipboard",
        aliases: "export text",
        shortcut: "",
    },
    Entry {
        command: Command::Export,
        label: "Export copy…",
        detail: "Write a separate copy of this draft",
        aliases: "markdown file",
        shortcut: "",
    },
    Entry {
        command: Command::Undo,
        label: "Undo writing operation",
        detail: "Undo an alternative, dim, or Overflow change",
        aliases: "restore revert",
        shortcut: "⌥⌘Z",
    },
    Entry {
        command: Command::Keep,
        label: "Keep this wording",
        detail: "Apply the current take and remove the others",
        aliases: "accept apply commit settle resolve clear alternatives",
        shortcut: "",
    },
    Entry {
        command: Command::ZoomIn,
        label: "Zoom in",
        detail: "Make the writing text larger",
        aliases: "bigger larger text size font scale",
        shortcut: "⌘+",
    },
    Entry {
        command: Command::ZoomOut,
        label: "Zoom out",
        detail: "Make the writing text smaller",
        aliases: "smaller text size font scale",
        shortcut: "⌘−",
    },
    Entry {
        command: Command::ResetZoom,
        label: "Actual size",
        detail: "Reset the writing text to 100%",
        aliases: "zoom reset default text size",
        shortcut: "⌘0",
    },
    Entry {
        command: Command::Newsreader,
        label: "Font: Newsreader",
        detail: "Write with the house serif",
        aliases: "typeface typography serif book appearance default",
        shortcut: "",
    },
    Entry {
        command: Command::GeistSans,
        label: "Font: Geist Sans",
        detail: "Write with Geist Sans",
        aliases: "typeface typography sans serif appearance",
        shortcut: "",
    },
    Entry {
        command: Command::GeistSerif,
        label: "Font: Geist Serif",
        detail: "Write with Geist Serif",
        aliases: "typeface typography appearance",
        shortcut: "",
    },
    Entry {
        command: Command::Menlo,
        label: "Font: Menlo",
        detail: "Write with the original monospace font",
        aliases: "typeface typography mono appearance",
        shortcut: "",
    },
];

fn matching_entries(query: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    let mut matches: Vec<_> = ENTRIES
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            let label = entry.label.to_lowercase();
            let searchable = format!("{label} {} {}", entry.detail.to_lowercase(), entry.aliases);
            query
                .split_whitespace()
                .all(|word| searchable.contains(word))
                .then_some((
                    if query.is_empty() || label.starts_with(&query) {
                        0
                    } else if label.contains(&query) {
                        1
                    } else {
                        2
                    },
                    index,
                ))
        })
        .collect();
    matches.sort_by_key(|&(rank, index)| (rank, index));
    matches.into_iter().map(|(_, index)| index).collect()
}

fn next_index(index: usize, count: usize, forward: bool) -> usize {
    if count == 0 {
        0
    } else if forward {
        (index + 1) % count
    } else {
        (index + count - 1) % count
    }
}

impl Verso {
    pub(crate) fn writing_actions(
        &mut self,
        _: &WritingActions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette_open {
            self.close_palette(window, cx);
            return;
        }
        if self.editor.read(cx).focus_handle(cx).is_focused(window) && !self.reading {
            self.capture(window, cx);
        }
        self.palette_return_focus = window.focused(cx);
        self.palette_open = true;
        self.palette_index = 0;
        self.palette_scroll.scroll_to_top_of_item(0);
        self.command_query.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_open = false;
        let focus = self
            .palette_return_focus
            .take()
            .unwrap_or_else(|| self.focus_handle.clone());
        window.focus(&focus);
        cx.notify();
    }

    pub(crate) fn palette_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.palette_open {
            return false;
        }
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        if !modifiers.control && !modifiers.platform && !modifiers.alt {
            match key {
                "escape" => self.close_palette(window, cx),
                "up" | "down" | "tab" => {
                    let count = matching_entries(&self.command_query.read(cx).value()).len();
                    self.palette_index = next_index(
                        self.palette_index,
                        count,
                        key == "down" || (key == "tab" && !modifiers.shift),
                    );
                    self.palette_scroll.scroll_to_item(self.palette_index);
                    cx.notify();
                }
                "enter" => {
                    if let Some(&index) = matching_entries(&self.command_query.read(cx).value())
                        .get(self.palette_index)
                    {
                        self.run_command(ENTRIES[index].command, window, cx);
                    }
                }
                _ => return true,
            }
            window.prevent_default();
            cx.stop_propagation();
        }
        true
    }

    fn run_command(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        self.close_palette(window, cx);
        if matches!(
            command,
            Command::Alternative
                | Command::Keep
                | Command::Suggest
                | Command::Dim
                | Command::Overflow
                | Command::RemoveHighlight
        ) {
            self.reading = false;
            self.editor.update(cx, |input, cx| input.focus(window, cx));
        }
        match command {
            Command::Alternative => self.open_alternative(&OpenAlternative, window, cx),
            Command::Suggest => self.ai_suggestion(&AiSuggestion, window, cx),
            Command::Dim => self.dim_passage(&DimPassage, window, cx),
            Command::Overflow => self.move_to_overflow(&MoveToOverflow, window, cx),
            Command::RemoveHighlight => self.remove_highlight(&RemoveHighlight, window, cx),
            Command::Open => self.import_file(&ImportFile, window, cx),
            Command::Save => self.save(&Save, window, cx),
            Command::SaveAs => self.save_file_as(&SaveAs, window, cx),
            Command::New => self.new_draft(&NewDraft, window, cx),
            Command::Reading => self.toggle_reading(&ToggleReading, window, cx),
            Command::Lab => {
                self.lab_open = false;
                self.toggle_lab(&ToggleLab, window, cx);
            }
            Command::ShowOverflow => self.toggle_stash(&ToggleStash, window, cx),
            Command::Drafts => {
                self.drafts_open = false;
                self.toggle_drafts(&ToggleDrafts, window, cx);
            }
            Command::Keep => self.keep_alternative(&KeepAlternative, window, cx),
            Command::ZoomIn => self.zoom_in(&ZoomIn, window, cx),
            Command::ZoomOut => self.zoom_out(&ZoomOut, window, cx),
            Command::ResetZoom => self.reset_zoom(&ResetZoom, window, cx),
            Command::Newsreader => self.use_newsreader(&UseNewsreader, window, cx),
            Command::GeistSans => self.use_geist_sans(&UseGeistSans, window, cx),
            Command::GeistSerif => self.use_geist_serif(&UseGeistSerif, window, cx),
            Command::Menlo => self.use_menlo(&UseMenlo, window, cx),
            Command::Copy => self.export(cx),
            Command::Export => self.export_file(&ExportFile, window, cx),
            Command::Undo => self.undo_operation(&UndoOperation, window, cx),
        }
        cx.notify();
    }

    pub(crate) fn command_palette(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let matches = matching_entries(&self.command_query.read(cx).value());
        div()
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0xf5f3ef8c))
            .flex()
            .justify_center()
            .items_start()
            .pt(px(110.))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, _, w, cx| {
                    s.close_palette(w, cx);
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("command-palette")
                    .w(px(580.))
                    .flex_shrink_0()
                    .max_w(relative(0.9))
                    .bg(rgb(PAPER))
                    .border_1()
                    .border_color(rgb(RULE))
                    .rounded(px(RADIUS + 6.))
                    .shadow_lg()
                    .overflow_hidden()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .px(px(18.))
                            .py(px(16.))
                            .flex()
                            .items_center()
                            .gap_3()
                            .border_b_1()
                            .border_color(rgb(LINE))
                            .child(kbd("⌘K"))
                            .child(
                                div().flex_1().child(
                                    Input::new(&self.command_query)
                                        .appearance(false)
                                        .p_0()
                                        .font_family(typography::READING)
                                        .text_size(px(20.)),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .id("command-results")
                            .max_h(px(400.))
                            .overflow_y_scroll()
                            .track_scroll(&self.palette_scroll)
                            .p(px(6.))
                            .when(matches.is_empty(), |this| {
                                this.child(
                                    div()
                                        .p_4()
                                        .font_family(typography::READING)
                                        .italic()
                                        .text_size(px(15.))
                                        .text_color(rgb(MUTED))
                                        .child("No command matches. Try “font”, “drafts” or “overflow”."),
                                )
                            })
                            .children(matches.iter().enumerate().map(|(position, &index)| {
                                let entry = &ENTRIES[index];
                                let command = entry.command;
                                let font = match command {
                                    Command::Newsreader => Some(typography::WritingFont::Newsreader),
                                    Command::GeistSans => Some(typography::WritingFont::GeistSans),
                                    Command::GeistSerif => {
                                        Some(typography::WritingFont::GeistSerif)
                                    }
                                    Command::Menlo => Some(typography::WritingFont::Menlo),
                                    _ => None,
                                };
                                let on = position == self.palette_index;
                                let hint = if font == Some(self.library.writing_font) {
                                    "✓"
                                } else {
                                    entry.shortcut
                                };
                                div()
                                    .id(("command", index))
                                    .px_3()
                                    .py(px(7.))
                                    .rounded(px(RADIUS))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_4()
                                    .cursor_pointer()
                                    .when(on, |this| this.bg(rgb(INK)).text_color(rgb(PAPER)))
                                    .on_mouse_move(cx.listener(move |s, _, _, cx| {
                                        if s.palette_index != position {
                                            s.palette_index = position;
                                            cx.notify();
                                        }
                                    }))
                                    .on_click(
                                        cx.listener(move |s, _, w, cx| {
                                            s.run_command(command, w, cx)
                                        }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .text_size(px(13.))
                                                    .when_some(font, |this, font| {
                                                        this.font_family(font.family())
                                                            .text_size(px(15.))
                                                    })
                                                    .child(entry.label),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.))
                                                    .text_color(if on {
                                                        rgba(0xf5f3efa6)
                                                    } else {
                                                        rgb(MUTED)
                                                    })
                                                    .child(entry.detail),
                                            ),
                                    )
                                    .when(!hint.is_empty(), |this| {
                                        this.child(
                                            div()
                                                .font_family(typography::INTERFACE)
                                                .text_size(px(10.5))
                                                .px(px(6.))
                                                .border_1()
                                                .border_color(if on {
                                                    rgba(0xf5f3ef59)
                                                } else {
                                                    rgb(LINE)
                                                })
                                                .rounded(px(RADIUS * 0.6))
                                                .text_color(rgb(if on { PAPER } else { MUTED }))
                                                .child(hint),
                                        )
                                    })
                            })),
                    )
                    .child(
                        div()
                            .px(px(16.))
                            .py(px(9.))
                            .flex()
                            .gap_4()
                            .border_t_1()
                            .border_color(rgb(LINE))
                            .text_size(px(11.))
                            .text_color(rgb(MUTED))
                            .child("↑↓ choose")
                            .child("↩ run")
                            .child("esc close"),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Command, ENTRIES, matching_entries, next_index};

    #[test]
    fn search_ranks_labels_and_matches_aliases_and_multiple_words() {
        let commands = |query| {
            matching_entries(query)
                .into_iter()
                .map(|i| ENTRIES[i].command)
                .collect::<Vec<_>>()
        };
        assert_eq!(commands("  SAVE  ")[0], Command::Save);
        assert_eq!(commands("move overflow"), vec![Command::Overflow]);
        assert!(commands("stash").contains(&Command::ShowOverflow));
        assert!(commands("markdown preview").contains(&Command::Reading));
        assert!(commands("this-command-does-not-exist").is_empty());
        assert_eq!(commands("").len(), ENTRIES.len());
    }

    #[test]
    fn navigation_wraps_and_handles_empty_results() {
        assert_eq!(next_index(0, 0, false), 0);
        assert_eq!(next_index(0, 3, false), 2);
        assert_eq!(next_index(2, 3, true), 0);
        assert_eq!(next_index(0, 3, true), 1);
    }
}
