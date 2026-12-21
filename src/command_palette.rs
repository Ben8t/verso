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
    Fix,
    Check(&'static str),
    Trim(u8),
    ClearHighlights,
    CancelRequest,
    SignIn,
    ShowOverflow,
    ClearOverflow,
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
    Width(typography::PageWidth),
    Margin,
    RefreshMargin,
    MarginSettings,
    Settings,
    Sources,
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
        command: Command::Margin,
        label: "Margin: show / hide",
        detail: "Editorial notes and related reading beside the page",
        aliases: "margin ambient notes sources related reading panel",
        shortcut: "⇧⌘M",
    },
    Entry {
        command: Command::RefreshMargin,
        label: "Margin: refresh",
        detail: "Read the draft again now",
        aliases: "margin reload rerun notes sources",
        shortcut: "",
    },
    Entry {
        command: Command::MarginSettings,
        label: "Margin settings…",
        detail: "Model and pause before Margin reads",
        aliases: "margin model preferences delay pause",
        shortcut: "",
    },
    Entry {
        command: Command::Sources,
        label: "Sources…",
        detail: "Connect any MCP server for Margin",
        aliases: "margin mcp sources servers connect import claude sign in",
        shortcut: "",
    },
    Entry {
        command: Command::Settings,
        label: "Settings…",
        detail: "Writing, Margin, sources, account and updates",
        aliases: "preferences options configure",
        shortcut: "⌘,",
    },
    Entry {
        command: Command::Fix,
        label: "Fix punctuation and typos",
        detail: "Lab · correct the draft in place",
        aliases: "lab spelling grammar typo proofread",
        shortcut: "",
    },
    Entry {
        command: Command::Check("weak"),
        label: "Mark the weakest sentences",
        detail: "Lab · highlight in the draft, run again to hide",
        aliases: "lab check highlight",
        shortcut: "",
    },
    Entry {
        command: Command::Check("long"),
        label: "Mark sentences that run long",
        detail: "Lab · highlight in the draft, run again to hide",
        aliases: "lab check highlight length",
        shortcut: "",
    },
    Entry {
        command: Command::Check("convoluted"),
        label: "Mark convoluted sentences",
        detail: "Lab · highlight in the draft, run again to hide",
        aliases: "lab check highlight complex clarity",
        shortcut: "",
    },
    Entry {
        command: Command::Check("tone"),
        label: "Mark words that don’t fit the tone",
        detail: "Lab · highlight in the draft, run again to hide",
        aliases: "lab check highlight voice",
        shortcut: "",
    },
    Entry {
        command: Command::Check("filler"),
        label: "Mark hedges and filler",
        detail: "Lab · highlight in the draft, run again to hide",
        aliases: "lab check highlight wordy",
        shortcut: "",
    },
    Entry {
        command: Command::Trim(10),
        label: "Slight trim (~10%)",
        detail: "Lab · shorten the current draft",
        aliases: "lab trim tighten shorten cut",
        shortcut: "",
    },
    Entry {
        command: Command::Trim(20),
        label: "Tighten more (~20%)",
        detail: "Lab · shorten the current draft",
        aliases: "lab trim tighten shorten cut",
        shortcut: "",
    },
    Entry {
        command: Command::Trim(30),
        label: "Even sharper (~30%)",
        detail: "Lab · shorten the current draft",
        aliases: "lab trim tighten shorten cut",
        shortcut: "",
    },
    Entry {
        command: Command::Trim(50),
        label: "Cut in half (~50%)",
        detail: "Lab · shorten the current draft",
        aliases: "lab trim tighten shorten cut",
        shortcut: "",
    },
    Entry {
        command: Command::ClearHighlights,
        label: "Remove all highlights",
        detail: "Clear every Lab mark from this draft",
        aliases: "lab annotation clear marks",
        shortcut: "",
    },
    Entry {
        command: Command::CancelRequest,
        label: "Cancel AI request",
        detail: "Stop the suggestion or Lab task in progress",
        aliases: "stop abort lab",
        shortcut: "",
    },
    Entry {
        command: Command::SignIn,
        label: "Sign in with ChatGPT",
        detail: "Connect your writing partner for suggestions and the Lab",
        aliases: "login account auth",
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
        command: Command::ShowOverflow,
        label: "Toggle Overflow",
        detail: "Show or hide passages set aside",
        aliases: "stash panel",
        shortcut: "",
    },
    Entry {
        command: Command::ClearOverflow,
        label: "Clear Overflow",
        detail: "Empty this draft’s Overflow, ⌥⌘Z restores it",
        aliases: "stash empty delete erase saved alternatives",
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
    Entry {
        command: Command::Width(typography::PageWidth::Narrow),
        label: "Page width: Narrow",
        detail: "View · about 60 characters",
        aliases: "measure column line length layout view",
        shortcut: "",
    },
    Entry {
        command: Command::Width(typography::PageWidth::Medium),
        label: "Page width: Medium",
        detail: "View · about 75 characters, the default",
        aliases: "measure column line length layout view",
        shortcut: "",
    },
    Entry {
        command: Command::Width(typography::PageWidth::Wide),
        label: "Page width: Wide",
        detail: "View · about 90 characters",
        aliases: "measure column line length layout view",
        shortcut: "",
    },
    Entry {
        command: Command::Width(typography::PageWidth::Full),
        label: "Page width: Full width",
        detail: "View · fill the window",
        aliases: "measure column line length layout view",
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
            Command::Fix => self.run_lab("fix", None, cx),
            Command::Check(task) => self.run_lab(task, None, cx),
            Command::Trim(reduction) => self.run_lab("trim", Some(reduction), cx),
            Command::ClearHighlights => self.clear_lab_highlights(cx),
            Command::CancelRequest => {
                if self.pending.is_some() || self.signing_in {
                    self.send(json!({"id":"cancel","method":"cancel"}));
                } else {
                    self.status = "Nothing to cancel.".into();
                }
            }
            Command::SignIn => {
                if self.signed_in {
                    self.status = "ChatGPT is already connected.".into();
                } else if !self.signing_in {
                    self.signing_in = true;
                    // The suggestions panel holds the sign-in reply field, if one is needed.
                    self.context_open = true;
                    self.send(json!({"id":"login","method":"login"}));
                }
            }
            Command::ShowOverflow => self.toggle_stash(&ToggleStash, window, cx),
            Command::ClearOverflow => self.clear_overflow(cx),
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
            Command::Width(width) => self.set_page_width(width, cx),
            Command::Copy => self.export(cx),
            Command::Export => self.export_file(&ExportFile, window, cx),
            Command::Undo => self.undo_operation(&UndoOperation, window, cx),
            Command::Margin => self.toggle_margin(&ToggleMargin, window, cx),
            Command::RefreshMargin => {
                if !self.library.margin_open {
                    self.toggle_margin(&ToggleMargin, window, cx);
                }
                self.refresh_margin();
            }
            Command::MarginSettings => self.open_settings(settings::SettingsTab::Margin, cx),
            Command::Sources => self.open_settings(settings::SettingsTab::Sources, cx),
            Command::Settings => self.open_settings_action(&OpenSettings, window, cx),
        }
        cx.notify();
    }

    pub(crate) fn command_palette(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let matches = matching_entries(&self.command_query.read(cx).value());
        div()
            .absolute()
            .inset_0()
            .occlude()
            // GPUI has no backdrop blur; a dense paper wash gives a frosted look instead.
            .bg(rgba(0xf5f5f5d9))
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
                                let draft = self.library.draft();
                                let busy = |task: &str, reduction: Option<u8>| {
                                    self.pending.as_ref().is_some_and(|p| {
                                        p.task.as_deref() == Some(task) && p.reduction == reduction
                                    })
                                };
                                let hint = match command {
                                    _ if font == Some(self.library.writing_font) => "✓",
                    Command::Width(width) if width == self.library.page_width => "✓",
                                    Command::Margin if self.library.margin_open => "✓ ⇧⌘M",
                                    Command::Fix if busy("fix", None) => "◌",
                                    Command::Check(task) if busy(task, None) => "◌",
                                    Command::Check(task) if draft.lab_check_visible(task) => "✓ shown",
                                    Command::Check(task) if draft.has_lab_check(task) => "○ hidden",
                                    Command::Trim(r) if busy("trim", Some(r)) => "◌",
                                    _ => entry.shortcut,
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
                                                        rgba(0xf5f5f5a6)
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
                                                .bg(if on { rgba(0xf5f5f526) } else { rgb(TINT).into() })
                                                .rounded(px(RADIUS * 0.6))
                                                .text_color(rgb(if on { PAPER } else { MUTED }))
                                                .child(hint),
                                        )
                                    })
                            })),
                    )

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
        assert!(commands("trim").contains(&Command::Trim(50)));
        assert!(commands("lab").contains(&Command::Check("filler")));
        assert!(commands("mcp").contains(&Command::Sources));
        assert!(commands("preferences").contains(&Command::Settings));
        assert_eq!(commands("margin")[0], Command::Margin);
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
