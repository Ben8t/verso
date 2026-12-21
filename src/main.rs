mod agent;
mod command_palette;
mod document;
mod file_actions;
mod files;
mod lab;
mod margin;
mod markdown_support;
mod markdown_view;
mod markers;
mod settings;
mod typography;
mod updater;
mod workspace;

use document::{Draft, Library, Pending, byte_from_utf16, passage_range};
use gpui::prelude::*;
use gpui::*;
use gpui_component::{
    Root, Theme, ThemeMode,
    input::{Input, InputEvent, InputState, RopeExt},
};
use serde_json::{Value, json};
use std::{ops::Range, path::PathBuf, time::Duration};

// House palette, from the brand engine (design/brand-engine).
// Neutral greys only: no warm paper or brown ink.
const PAPER: u32 = 0xf5f5f5;
const PANEL: u32 = 0xf0f0f0;
const INK: u32 = 0x222222;
const MUTED: u32 = 0x808080;
/// Hairlines: ink at 13% over paper.
const LINE: u32 = 0xdadada;
/// Stronger rules and control outlines: ink at 28% over paper.
const RULE: u32 = 0xb8b8b8;
/// Hover wash: ink at 5% over paper.
const TINT: u32 = 0xe9e9e9;
/// Alternatives: underline, dots and the current-choice marker.
const SIGNAL: u32 = 0x969696;
const ERROR: u32 = 0xb4553f;
const RADIUS: f32 = 9.;

actions!(
    verso,
    [
        Quit,
        Save,
        SaveAs,
        Explore,
        NewDraft,
        ToggleReading,
        UndoOperation,
        ImportFile,
        ExportFile,
        ToggleStash,
        ToggleDrafts,
        OpenAlternative,
        AiSuggestion,
        DimPassage,
        RemoveHighlight,
        MoveToOverflow,
        WritingActions,
        UseGeistSans,
        UseGeistSerif,
        UseMenlo,
        UseNewsreader,
        KeepAlternative,
        ZoomIn,
        ZoomOut,
        ResetZoom,
        PageNarrow,
        PageMedium,
        PageWide,
        PageFull,
        ClearRecent,
        ShowRelease,
        ToggleMargin,
        OpenSettings
    ]
);

/// Open the file at this position of File → Open Recent.
#[derive(Clone, PartialEq, Eq, serde::Deserialize, Action)]
#[action(namespace = verso, no_json)]
struct OpenRecent {
    index: usize,
}

fn pill(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .px_3()
        .py_2()
        .rounded(px(RADIUS * 0.6))
        .text_size(px(12.))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(TINT)))
        .child(label.into())
}
fn caption(label: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(11.))
        .text_color(rgb(MUTED))
        .child(label.into())
}
/// Small-caps section label in the interface face, e.g. DRAFTS or ALTERNATIVES.
fn label(text: &str) -> Div {
    div()
        .font_family(typography::INTERFACE)
        .text_size(px(10.5))
        .text_color(rgb(MUTED))
        .child(text.to_uppercase())
}
/// Verso draws no borders: panels lift off the page with a soft shadow.
/// `toward` is -1. for a panel on the right (shadow falls left), 1. for one on the left.
fn panel_shadow(toward: f32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: hsla(0., 0., 0., 0.07),
        offset: point(px(4. * toward), px(0.)),
        blur_radius: px(18.),
        spread_radius: px(0.),
    }]
}
/// A text field: a soft fill instead of an outline or underline.
fn field() -> Div {
    div().px(px(8.)).py(px(5.)).rounded(px(RADIUS * 0.6)).bg(rgb(TINT))
}
/// A keyboard hint chip, e.g. ⌘K.
fn kbd(keys: impl Into<SharedString>) -> Div {
    div()
        .font_family(typography::INTERFACE)
        .text_size(px(10.5))
        .line_height(relative(1.4))
        .px(px(6.))
        .bg(rgb(TINT))
        .rounded(px(RADIUS * 0.6))
        .text_color(rgb(MUTED))
        .child(keys.into())
}

struct Verso {
    focus_handle: FocusHandle,
    library: Library,
    path: PathBuf,
    editor: Entity<InputState>,
    title: Entity<InputState>,
    alternative: Entity<InputState>,
    instruction: Entity<InputState>,
    auth_reply: Entity<InputState>,
    command_query: Entity<InputState>,
    palette_open: bool,
    palette_index: usize,
    palette_scroll: ScrollHandle,
    palette_return_focus: Option<FocusHandle>,
    selected: Range<usize>,
    reading: bool,
    context_open: bool,
    stash_open: bool,
    drafts_open: bool,
    saving_file: bool,
    markdown: markdown_support::MarkdownDocument,
    status: String,
    save_error: bool,
    load_error: bool,
    signed_in: bool,
    signing_in: bool,
    auth_prompt: Option<String>,
    agent: Option<agent::Agent>,
    /// A newer release, once the background check finds one.
    update: Option<updater::Release>,
    updating: bool,
    pending: Option<Pending>,
    margin: margin::MarginState,
    source_input: Entity<InputState>,
    clear_source_input: bool,
    /// The open Settings tab, if Settings is open.
    settings_tab: Option<settings::SettingsTab>,
    /// The writing model the helper reports, for Settings.
    writing_model: Option<String>,
    /// Right offset of Alternatives and Overflow: beside Margin when there is room.
    panel_right: f32,
    history: Vec<Library>,
    _subscriptions: Vec<Subscription>,
    _lock: std::fs::File,
}

impl Verso {
    /// Writing text size after zoom.
    fn text_size(&self) -> f32 {
        self.library.writing_font.size() * self.library.text_scale
    }
    fn zoom(&mut self, steps: i32, cx: &mut Context<Self>) {
        let scale = if steps == 0 {
            1.
        } else {
            document::step_scale(self.library.text_scale, steps)
        };
        if scale != self.library.text_scale {
            self.library.text_scale = scale;
            self.persist();
        }
        self.status = format!("Text size {}%", (scale * 100.).round());
        cx.notify();
    }
    fn zoom_in(&mut self, _: &ZoomIn, _: &mut Window, cx: &mut Context<Self>) {
        self.zoom(1, cx);
    }
    fn zoom_out(&mut self, _: &ZoomOut, _: &mut Window, cx: &mut Context<Self>) {
        self.zoom(-1, cx);
    }
    fn reset_zoom(&mut self, _: &ResetZoom, _: &mut Window, cx: &mut Context<Self>) {
        self.zoom(0, cx);
    }
    fn clear_overflow(&mut self, cx: &mut Context<Self>) {
        let mut cleared = self.library.draft().clone();
        if !cleared.clear_overflow() {
            self.status = "Overflow is already empty.".into();
        } else {
            self.checkpoint();
            *self.library.draft_mut() = cleared;
            self.persist();
            self.status = "Overflow cleared. ⌥⌘Z brings it back.".into();
        }
        cx.notify();
    }
    /// Download and install the newer release, then relaunch into it.
    fn install_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(release) = self.update.clone() else {
            return;
        };
        if self.updating {
            return;
        }
        self.persist();
        self.updating = true;
        self.status = format!("Downloading Verso {}…", release.version);
        cx.notify();
        cx.spawn_in(window, async move |view, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { updater::install(&release) })
                .await;
            let _ = view.update(cx, |this, cx| match result {
                Ok(bundle) => {
                    this.persist();
                    // Reopen once this process has exited and released the library lock.
                    let _ = std::process::Command::new("/bin/sh")
                        .arg("-c")
                        .arg("sleep 1; /usr/bin/open \"$0\"")
                        .arg(bundle)
                        .spawn();
                    cx.quit();
                }
                Err(error) => {
                    this.updating = false;
                    this.status = format!("Update failed: {error}");
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn toggle_stash(&mut self, _: &ToggleStash, _: &mut Window, cx: &mut Context<Self>) {
        self.stash_open = !self.stash_open;
        cx.notify();
    }
    fn toggle_drafts(&mut self, _: &ToggleDrafts, _: &mut Window, cx: &mut Context<Self>) {
        self.drafts_open = !self.drafts_open;
        self.context_open = false;
        cx.notify();
    }
    fn open_alternative(
        &mut self,
        _: &OpenAlternative,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.capture(window, cx);
        self.context_open = true;
        self.stash_open = false;
        self.drafts_open = false;
        cx.defer_in(window, |this, window, cx| {
            this.alternative
                .update(cx, |input, cx| input.focus(window, cx));
        });
        cx.notify();
    }
    fn ai_suggestion(&mut self, _: &AiSuggestion, window: &mut Window, cx: &mut Context<Self>) {
        self.capture(window, cx);
        self.context_open = true;
        self.stash_open = false;
        self.drafts_open = false;
        if self.signed_in {
            self.explore(&Explore, window, cx);
        } else {
            self.status = "Sign in with ChatGPT to suggest alternatives.".into();
        }
        cx.notify();
    }
    fn choose_slot(&mut self, id: &str, slot: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(group) = self
            .library
            .draft()
            .alternatives
            .iter()
            .find(|a| a.id == id && !a.detached)
            .cloned()
        else {
            return;
        };
        let group_range = group.range.clone();
        let active = group.active.min(group.choices.len());
        if slot != active {
            let old_cursor = self.editor.read(cx).cursor();
            let character = self
                .library
                .draft()
                .text
                .get(group.range.start..old_cursor)
                .filter(|_| group.range.contains(&old_cursor))
                .map(|s| s.chars().count())
                .unwrap_or(0);
            let index = if slot < active { slot } else { slot - 1 };
            self.checkpoint();
            if !self.library.draft_mut().choose(id, index) {
                return;
            }
            if let Some(group) = self
                .library
                .draft()
                .alternatives
                .iter()
                .find(|a| a.id == id)
            {
                let caret = group.range.start
                    + group
                        .current
                        .char_indices()
                        .nth(character.min(group.current.chars().count().saturating_sub(1)))
                        .map(|(i, _)| i)
                        .unwrap_or(0);
                let replacement = group.current.clone();
                self.editor.update(cx, |input, cx| {
                    input.replace_range_preserving_view(
                        group_range,
                        &replacement,
                        caret,
                        window,
                        cx,
                    );
                });
            }
            self.persist();
        }
        if let Some(group) = self
            .library
            .draft()
            .alternatives
            .iter()
            .find(|a| a.id == id)
        {
            self.selected = group.range.clone();
        }
        if !self.selected.contains(&self.editor.read(cx).cursor()) {
            let caret = self.selected.start;
            self.editor.update(cx, |input, cx| {
                let position = input.text().offset_to_position(caret);
                input.set_cursor_position(position, window, cx);
            });
        }
        if self.reading {
            window.focus(&self.focus_handle);
        } else if !self.editor.read(cx).focus_handle(cx).is_focused(window) {
            self.editor.update(cx, |input, cx| input.focus(window, cx));
        }
        cx.notify();
    }
    /// Apply one take and remove the others, in a single undo step.
    fn keep_slot(&mut self, id: &str, slot: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(group) = self
            .library
            .draft()
            .alternatives
            .iter()
            .find(|a| a.id == id && !a.detached)
            .cloned()
        else {
            return;
        };
        if slot != group.active.min(group.choices.len()) {
            // choose_slot records the undo step; settling below joins it.
            self.choose_slot(id, slot, window, cx);
        } else {
            self.checkpoint();
        }
        let draft = self.library.draft_mut();
        if !draft.settle(id) {
            return;
        }
        let kept = draft
            .text
            .get(self.selected.clone())
            .unwrap_or_default()
            .to_string();
        self.context_open = false;
        self.persist();
        self.status = format!("Kept “{kept}”. Other takes removed · ⌥⌘Z to undo");
        cx.notify();
    }
    fn keep_alternative(
        &mut self,
        _: &KeepAlternative,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.reading && self.editor.read(cx).focus_handle(cx).is_focused(window) {
            self.capture(window, cx);
        }
        let draft = self.library.draft();
        let Some(group) = draft
            .alternatives
            .iter()
            .find(|a| !a.detached && a.range == self.selected)
            .or_else(|| draft.alternative_at(self.selected.start))
            .cloned()
        else {
            self.status = "This passage has no other takes to remove.".into();
            cx.notify();
            return;
        };
        self.selected = group.range.clone();
        self.keep_slot(&group.id, group.active.min(group.choices.len()), window, cx);
    }
    fn handle_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette_key(event, window, cx) {
            return;
        }
        if self.editor.read(cx).context_menu_is_open(cx) {
            return;
        }
        if event.keystroke.key == "escape"
            && !event.keystroke.modifiers.modified()
            && self.settings_tab.is_some()
        {
            self.settings_tab = None;
            window.prevent_default();
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // Margin stays: Esc closes only the panels that open for a moment.
        if event.keystroke.key == "escape"
            && !event.keystroke.modifiers.modified()
            && (self.context_open || self.stash_open || self.drafts_open)
        {
            self.context_open = false;
            self.stash_open = false;
            self.drafts_open = false;
                window.prevent_default();
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if event.keystroke.modifiers.modified()
            || !matches!(event.keystroke.key.as_str(), "left" | "right")
            || self.reading
            || !self.editor.read(cx).focus_handle(cx).is_focused(window)
        {
            return;
        }
        let selection = self
            .editor
            .update(cx, |i, cx| i.selected_text_range(false, window, cx));
        if selection.is_some_and(|s| !s.range.is_empty()) {
            return;
        }
        let cursor = self.editor.read(cx).cursor();
        let Some(group) = self.library.draft().alternative_at(cursor).cloned() else {
            return;
        };
        self.checkpoint();
        if let Some(caret) = self
            .library
            .draft_mut()
            .cycle_at(cursor, event.keystroke.key == "right")
        {
            let updated = self.library.draft().alternative_at(caret).unwrap();
            let replacement = updated.current.clone();
            self.editor.update(cx, |input, cx| {
                input.replace_range_preserving_view(group.range, &replacement, caret, window, cx);
            });
            self.selected = self
                .library
                .draft()
                .alternative_at(caret)
                .map(|a| a.range.clone())
                .unwrap_or(caret..caret);
            self.persist();
            window.prevent_default();
            cx.stop_propagation();
            cx.notify();
        }
    }
    fn editor_mouse_up(&mut self, _: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.reading || !self.editor.read(cx).focus_handle(cx).is_focused(window) {
            return;
        }
        let previous = self.selected.clone();
        self.capture(window, cx);
        if self.selected != previous {
            self.context_open = false;
        }
        self.drafts_open = false;
        cx.notify();
    }
    fn new(
        path: PathBuf,
        lock: std::fs::File,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle);
        let loaded = Library::load(&path);
        let load_error = loaded.is_err();
        let status = loaded
            .as_ref()
            .err()
            .map(|e| format!("Could not load library: {e}. The original file will be preserved."))
            .unwrap_or("All changes saved on this Mac".into());
        let library = loaded.unwrap_or_default();
        let editor = cx.new(|cx| {
            InputState::new(window, cx)
                .multi_line(true)
                .soft_wrap(true)
                .context_menu_action("Add alternative", Box::new(OpenAlternative))
                .context_menu_action("AI suggestion", Box::new(AiSuggestion))
                .context_menu_action("Keep this wording", Box::new(KeepAlternative))
                .context_menu_action("Dim / undim", Box::new(DimPassage))
                .context_menu_action("Move to Overflow", Box::new(MoveToOverflow))
                .context_menu_action("Remove highlight", Box::new(RemoveHighlight))
                .default_value(library.draft().text.clone())
                .placeholder("Start with a thought…")
        });
        let title = cx.new(|cx| {
            InputState::new(window, cx)
                // Long titles wrap instead of scrolling out of view; Return still ends the title.
                .auto_grow(1, 4)
                .default_value(library.draft().title.clone())
                .placeholder("Untitled")
        });
        let alternative = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value("")
                .placeholder("Write another phrasing…")
        });
        let instruction =
            cx.new(|cx| InputState::new(window, cx).placeholder("A little warmer, more concise…"));
        let auth_reply =
            cx.new(|cx| InputState::new(window, cx).placeholder("Paste callback URL if needed"));
        let command_query =
            cx.new(|cx| InputState::new(window, cx));
        let source_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Paste a server URL or the command that starts it")
        });
        let mut subscriptions = vec![
            cx.subscribe_in(&command_query, window, |this, _, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.palette_index = 0;
                    this.palette_scroll.scroll_to_top_of_item(0);
                    cx.notify();
                }
            }),
            cx.subscribe_in(&editor, window, |this, input, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.checkpoint();
                    this.library
                        .draft_mut()
                        .edit(input.read(cx).value().to_string());
                    this.margin_edited();
                    this.persist();
                    cx.notify();
                }
            }),
            cx.subscribe_in(&title, window, |this, input, event, window, cx| {
                match event {
                    InputEvent::PressEnter { .. } => {
                        this.editor.update(cx, |editor, cx| editor.focus(window, cx));
                    }
                    InputEvent::Change => {
                        let value = input.read(cx).value().to_string();
                        if value.contains(['\n', '\r']) {
                            // A title is one line: Return or a pasted line break never splits it.
                            let single = value.replace(['\n', '\r'], " ").trim_end().to_string();
                            input.update(cx, |input, cx| input.set_value(single, window, cx));
                            return;
                        }
                        this.checkpoint();
                        this.library.draft_mut().title = value;
                        this.persist();
                        cx.notify();
                    }
                    _ => {}
                }
            }),
            cx.subscribe_in(&source_input, window, |this, _, event, _, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.add_source(cx);
                }
            }),
            cx.subscribe_in(&alternative, window, |this, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.add_alternative(window, cx);
                }
            }),
        ];
        // GPUI resolves key bindings before ordinary key listeners. Intercept here
        // so native Left/Right cannot consume an alternative cycle first.
        let view = cx.entity().downgrade();
        subscriptions.push(cx.intercept_keystrokes(move |event, window, cx| {
            let _ = view.update(cx, |this, cx| {
                this.handle_key(
                    &KeyDownEvent {
                        keystroke: event.keystroke.clone(),
                        is_held: false,
                    },
                    window,
                    cx,
                )
            });
        }));
        let started = agent::Agent::start();
        let agent = match started {
            Ok(a) => Some(a),
            Err(e) => {
                eprintln!("{e}");
                None
            }
        };
        cx.spawn_in(window, async move |view, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                if view
                    .update_in(cx, |this, window, cx| this.poll(window, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        // Look for a newer release shortly after launch, then every six hours.
        cx.spawn_in(window, async move |view, cx| {
            let mut delay = Duration::from_secs(5);
            loop {
                cx.background_executor().timer(delay).await;
                delay = Duration::from_secs(6 * 60 * 60);
                let found = cx.background_executor().spawn(async { updater::check() }).await;
                if view
                    .update(cx, |this, cx| {
                        if let Ok(release) = found {
                            if !this.updating && this.update != release {
                                this.update = release;
                                cx.notify();
                            }
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        let pending = library.pending.clone();
        let markdown = markdown_support::MarkdownDocument::parse(&library.draft().text);
        cx.set_menus(app_menus(&library.recent_files));
        Self {
            focus_handle,
            library,
            path,
            editor,
            title,
            alternative,
            instruction,
            auth_reply,
            command_query,
            palette_open: false,
            palette_index: 0,
            palette_scroll: ScrollHandle::new(),
            palette_return_focus: None,
            selected: 0..0,
            reading: false,
            context_open: false,
            stash_open: false,
            drafts_open: false,
            saving_file: false,
            markdown,
            status,
            save_error: false,
            load_error,
            signed_in: false,
            signing_in: false,
            auth_prompt: None,
            agent,
            update: None,
            updating: false,
            pending,
            margin: Default::default(),
            source_input,
            clear_source_input: false,
            panel_right: 0.,
            settings_tab: None,
            writing_model: None,
            history: vec![],
            _subscriptions: subscriptions,
            _lock: lock,
        }
    }
    fn persist(&mut self) {
        self.library.pending = self.pending.clone();
        if self.load_error {
            return;
        }
        match self.library.save(&self.path) {
            Ok(()) => {
                self.save_error = false;
                self.status = "All changes saved on this Mac".into();
            }
            Err(e) => {
                self.save_error = true;
                self.status = format!("Could not save: {e}");
            }
        }
    }
    fn checkpoint(&mut self) {
        self.history.push(self.library.clone());
        if self.history.len() > 60 {
            self.history.remove(0);
        }
    }
    fn sync_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.library.draft();
        let text = draft.text.clone();
        let title = draft.title.clone();
        self.editor
            .update(cx, |input, cx| input.set_value(text, window, cx));
        self.title
            .update(cx, |input, cx| input.set_value(title, window, cx));
        self.selected = 0..0;
        self.persist();
        cx.notify();
    }
    /// The passage to work on: the selection, else the passage with alternatives at the
    /// caret, else the word at the caret.
    fn capture(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let range = self.editor.update(cx, |input, cx| {
            input
                .selected_text_range(false, window, cx)
                .map(|s| s.range)
                .unwrap_or(0..0)
        });
        let text = &self.library.draft().text;
        let bytes = byte_from_utf16(text, range.start)..byte_from_utf16(text, range.end);
        self.selected = if bytes.is_empty() {
            self.library
                .draft()
                .alternative_at(bytes.start)
                .map(|a| a.range.clone())
        } else {
            None
        }
        .unwrap_or_else(|| passage_range(text, bytes));
    }
    fn send(&mut self, value: Value) {
        match self.agent.as_mut().ok_or("The writing partner is unavailable. Restart Verso after installing Node.js 24+ and running npm install.".to_string()).and_then(|a| a.send(value)) {
            Ok(()) => {}, Err(e) => { self.status=e; self.pending=None; self.signing_in=false; }
        }
    }
    fn poll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let events: Vec<Value> = self
            .agent
            .as_ref()
            .map(|a| a.events.try_iter().collect())
            .unwrap_or_default();
        for event in events {
            if self.margin_event(&event, cx) {
                cx.notify();
                continue;
            }
            match event["event"].as_str() {
                Some("ready") => {
                    self.send(json!({"id":"status","method":"status"}));
                    self.send(json!({"id":"sources:list","method":"sources.list"}));
                    if let Some(pending) = &self.pending {
                        self.send(pending.request());
                    }
                }
                Some("disconnected") => {
                    self.agent = None;
                    self.margin.request = None;
                    self.pending = None;
                    self.signing_in = false;
                    self.status="The writing partner stopped. Your draft is saved; restart Verso to reconnect.".into();
                }
                Some("auth_url") => {
                    if let Some(url) = event["url"].as_str() {
                        if url.starts_with("https://") {
                            cx.open_url(url);
                            self.status = "Finish signing in in your browser".into();
                        }
                    }
                }
                Some("notice") => self.status = event["message"].as_str().unwrap_or("").into(),
                Some("auth_prompt") => {
                    self.auth_prompt = event["promptId"].as_str().map(str::to_string)
                }
                _ => {
                    if let Some(error) = event["error"].as_str() {
                        self.status = error.into();
                        if event["id"] == "login" {
                            self.signing_in = false;
                            self.auth_prompt = None;
                        }
                    }
                    if let Some(model) = event["result"]["model"].as_str() {
                        self.writing_model = Some(model.to_string());
                    }
                    if let Some(signed) = event["result"]["signedIn"].as_bool() {
                        self.signed_in = signed;
                        self.signing_in = false;
                        self.auth_prompt = None;
                    }
                    if self
                        .pending
                        .as_ref()
                        .is_some_and(|p| event["id"].as_str() == Some(&p.id))
                    {
                        let pending = self.pending.take().unwrap();
                        if pending.task.is_some() && event["result"].is_object() {
                            self.finish_lab(&pending, &event["result"], window, cx);
                        }
                        if let Some(choices) = event["result"]["alternatives"].as_array() {
                            self.checkpoint();
                            if let Some(draft) = self
                                .library
                                .drafts
                                .iter_mut()
                                .find(|d| d.id == pending.draft)
                            {
                                for choice in choices.iter().filter_map(Value::as_str) {
                                    if draft.text == pending.text {
                                        draft.add_alternative(pending.range.clone(), choice.into());
                                    } else {
                                        draft.stash.push(choice.into());
                                    }
                                }
                            }
                            self.persist();
                            self.status =
                                "Alternatives are ready. Choose one when it feels right.".into();
                        }
                        let message = self.status.clone();
                        self.persist();
                        if !self.save_error {
                            self.status = message;
                        }
                    }
                }
            }
            cx.notify();
        }
        if std::mem::take(&mut self.clear_source_input) {
            self.source_input
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.margin_tick(cx);
        if self.editor.read(cx).focus_handle(cx).is_focused(window) && !self.reading {
            let old = self.selected.clone();
            self.capture(window, cx);
            if old != self.selected {
                cx.notify();
            }
        }
    }
    fn new_draft(&mut self, _: &NewDraft, window: &mut Window, cx: &mut Context<Self>) {
        self.checkpoint();
        self.library.drafts.push(Draft::new("Untitled"));
        self.library.active = self.library.drafts.len() - 1;
        self.reading = false;
        self.context_open = false;
        self.drafts_open = false;
        self.sync_editor(window, cx);
        self.editor.update(cx, |input, cx| input.focus(window, cx));
    }
    fn explore(&mut self, _: &Explore, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        if !self.reading && self.editor.read(cx).focus_handle(cx).is_focused(window) {
            self.capture(window, cx);
        }
        let draft = self.library.draft();
        let Some(selected) = draft
            .text
            .get(self.selected.clone())
            .filter(|s| !s.trim().is_empty())
        else {
            self.status =
                "Select a passage, or place the cursor in a word, sentence, or paragraph.".into();
            cx.notify();
            return;
        };
        let id = uuid::Uuid::new_v4().to_string();
        let _ = selected;
        self.pending = Some(Pending {
            id,
            draft: draft.id.clone(),
            text: draft.text.clone(),
            range: self.selected.clone(),
            instruction: self.instruction.read(cx).value().to_string(),
            task: None,
            reduction: None,
            expected: None,
        });
        self.persist();
        if self.save_error || self.load_error {
            self.pending = None;
            return;
        }
        self.send(self.pending.as_ref().unwrap().request());
        self.status = "Exploring a few possibilities…".into();
        cx.notify();
    }
    fn toggle_reading(&mut self, _: &ToggleReading, window: &mut Window, cx: &mut Context<Self>) {
        self.reading = !self.reading;
        window.focus(&self.focus_handle);
        cx.notify();
    }
    fn undo_operation(&mut self, _: &UndoOperation, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(mut previous) = self.history.pop() {
            // Undo writing changes while retaining the current file binding and
            // last saved fingerprint, so our own save is not an external edit.
            for draft in &mut previous.drafts {
                if let Some(current) = self.library.drafts.iter().find(|d| d.id == draft.id) {
                    draft.source_file = current.source_file.clone();
                }
            }
            previous.writing_font = self.library.writing_font;
            previous.margin_open = self.library.margin_open;
            previous.margin_model = self.library.margin_model.clone();
            previous.margin_pause_ms = self.library.margin_pause_ms;
            previous.page_width = self.library.page_width;
            previous.text_scale = self.library.text_scale;
            self.library = previous;
            self.sync_editor(window, cx);
        }
    }
    fn add_alternative(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.reading && self.editor.read(cx).focus_handle(cx).is_focused(window) {
            self.capture(window, cx);
        }
        let choice = self.alternative.read(cx).value().to_string();
        if choice.trim().is_empty() || self.selected.is_empty() {
            self.status = "Select a passage and write an alternative first.".into();
            cx.notify();
            return;
        }
        self.checkpoint();
        self.library
            .draft_mut()
            .add_alternative(self.selected.clone(), choice);
        self.persist();
        self.alternative
            .update(cx, |i, cx| i.set_value("", window, cx));
        cx.notify();
    }
    fn move_to_overflow(
        &mut self,
        _: &MoveToOverflow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.capture(window, cx);
        self.stash_selection(window, cx);
    }
    fn stash_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.reading && self.editor.read(cx).focus_handle(cx).is_focused(window) {
            self.capture(window, cx);
        }
        let Some(text) = self
            .library
            .draft()
            .text
            .get(self.selected.clone())
            .filter(|s| !s.is_empty())
            .map(str::to_string)
        else {
            return;
        };
        self.checkpoint();
        self.library.draft_mut().stash.push(text);
        self.library.draft_mut().replace(self.selected.clone(), "");
        self.stash_open = true;
        self.context_open = false;
        self.sync_editor(window, cx);
    }
    fn dim_passage(&mut self, _: &DimPassage, window: &mut Window, cx: &mut Context<Self>) {
        self.capture(window, cx);
        self.dim_selection(window, cx);
    }
    fn dim_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            return;
        }
        self.checkpoint();
        let draft = self.library.draft_mut();
        if let Some(index) = draft.dimmed.iter().position(|r| r == &self.selected) {
            draft.dimmed.remove(index);
        } else {
            draft.dimmed.push(self.selected.clone());
        }
        window.focus(&self.focus_handle);
        self.persist();
        cx.notify();
    }
    fn export(&mut self, cx: &mut Context<Self>) {
        let draft = self.library.draft();
        let contents = format!("# {}\n\n{}\n", draft.title, draft.text);
        cx.write_to_clipboard(ClipboardItem::new_string(contents));
        self.status = "Draft copied as Markdown".into();
        cx.notify();
    }
    fn marker_overlay(
        &self,
        source: markers::MarkerSource,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let draft = self.library.draft();
        let groups = draft
            .alternatives
            .iter()
            .filter(|a| {
                !a.detached
                    && !a.choices.is_empty()
                    && draft.text.get(a.range.clone()) == Some(a.current.as_str())
            })
            .cloned()
            .collect();
        let view = cx.entity().downgrade();
        markers::alternative_markers(
            source,
            groups,
            self.selected.clone(),
            std::rc::Rc::new(move |id, dot, window, cx| {
                let _ = view.update(cx, |this, cx| {
                    this.choose_slot(id, dot, window, cx);
                });
            }),
        )
    }
    fn reading_view(&self, cx: &Context<Self>) -> AnyElement {
        if self.markdown_enabled() {
            return self.markdown_reading_view(cx).into_any_element();
        }
        let draft = self.library.draft();
        let highlights = self.text_highlights();
        let text = StyledText::new(draft.text.clone()).with_highlights(highlights);
        let layout = text.layout().clone();
        div()
            .id("reading-scroll")
            .size_full()
            .overflow_x_hidden()
            .overflow_y_scroll()
            .font_family(self.library.writing_font.family())
            .text_size(px(self.text_size()))
            .line_height(relative(self.library.writing_font.leading()))
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .relative()
                    .child(text)
                    .child(self.marker_overlay(markers::MarkerSource::Reading(layout), cx)),
            )
            .into_any_element()
    }
}

fn main() {
    let directory = std::env::var_os("VERSO_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap())
                .join("Library/Application Support/Verso")
        });
    if let Err(e) = std::fs::create_dir_all(&directory) {
        eprintln!("Could not open Verso data directory: {e}");
        return;
    }
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(directory.join("app.lock"))
        .expect("Could not open app lock");
    if lock.try_lock().is_err() {
        eprintln!("Verso is already running");
        return;
    }
    Application::new().run(move |cx| {
        typography::register_fonts(cx);
        gpui_component::init(cx);
        Theme::change(ThemeMode::Light, None, cx);
        let theme = Theme::global_mut(cx);
        theme.colors.background = rgb(PAPER).into();
        theme.colors.foreground = rgb(INK).into();
        theme.colors.muted_foreground = rgb(MUTED).into();
        theme.colors.caret = rgb(INK).into();
        theme.colors.selection = rgba(0x22222224).into();
        // No borders anywhere, component library included.
        theme.colors.border = transparent_black();
        theme.colors.input = transparent_black();
        theme.colors.ring = rgb(SIGNAL).into();
        theme.font_family = typography::INTERFACE.into();
        cx.bind_keys([
            KeyBinding::new("cmd-q", Quit, None),
            KeyBinding::new("cmd-s", Save, None),
            KeyBinding::new("cmd-enter", Explore, None),
            KeyBinding::new("cmd-n", NewDraft, None),
            KeyBinding::new("cmd-shift-r", ToggleReading, None),
            KeyBinding::new("cmd-alt-z", UndoOperation, None),
            KeyBinding::new("cmd-o", ImportFile, None),
            KeyBinding::new("cmd-k", WritingActions, None),
            KeyBinding::new("cmd-shift-s", SaveAs, None),
            KeyBinding::new("cmd-=", ZoomIn, None),
            KeyBinding::new("cmd-+", ZoomIn, None),
            KeyBinding::new("cmd--", ZoomOut, None),
            KeyBinding::new("cmd-0", ResetZoom, None),
            KeyBinding::new("cmd-shift-m", ToggleMargin, None),
            KeyBinding::new("cmd-,", OpenSettings, None),
        ]);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.on_action(|_: &ShowRelease, cx| {
            cx.open_url(&format!(
                "https://github.com/Ben8t/verso/releases/tag/v{}",
                updater::CURRENT
            ))
        });
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.set_menus(app_menus(&[]));
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1280.), px(860.)),
                    cx,
                ))),
                window_min_size: Some(size(px(1100.), px(640.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Verso".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(16.), px(14.))),
                }),
                ..Default::default()
            },
            |window, cx| {
                let view =
                    cx.new(|cx| Verso::new(directory.join("library.json"), lock, window, cx));
                cx.new(|cx| Root::new(view, window, cx))
            },
        )
        .expect("Could not open Verso window");
        cx.activate(true);
    });
}

/// The app menu bar; File → Open Recent lists `recent`.
fn app_menus(recent: &[PathBuf]) -> Vec<Menu> {
    vec![
        Menu {
            name: "Verso".into(),
            items: vec![
                // The running version; opens its release notes.
                MenuItem::action(format!("Verso {}", updater::CURRENT), ShowRelease),
                MenuItem::separator(),
                MenuItem::action("Settings…", OpenSettings),
                MenuItem::separator(),
                MenuItem::action("Quit Verso", Quit),
            ],
        },
        Menu {
            name: "File".into(),
            items: vec![
                MenuItem::action("New Draft", NewDraft),
                MenuItem::action("Open Text or Markdown…", ImportFile),
                MenuItem::Submenu(Menu {
                    name: "Open Recent".into(),
                    items: recent_items(recent),
                }),
                MenuItem::separator(),
                MenuItem::action("Save", Save),
                MenuItem::action("Save As…", SaveAs),
                MenuItem::action("Export Markdown…", ExportFile),
            ],
        },
        Menu {
            name: "Edit".into(),
            items: vec![
                MenuItem::action("Undo", gpui_component::input::Undo),
                MenuItem::action("Redo", gpui_component::input::Redo),
                MenuItem::separator(),
                MenuItem::action("Cut", gpui_component::input::Cut),
                MenuItem::action("Copy", gpui_component::input::Copy),
                MenuItem::action("Paste", gpui_component::input::Paste),
                MenuItem::action("Select All", gpui_component::input::SelectAll),
                MenuItem::separator(),
                MenuItem::action("Undo Writing Action", UndoOperation),
            ],
        },
        Menu {
            name: "Writing".into(),
            items: vec![
                MenuItem::action("Suggest Alternatives", Explore),
                MenuItem::action("Command Palette…", WritingActions),
                MenuItem::action("Read / Edit", ToggleReading),
                MenuItem::Submenu(Menu {
                    name: "Font".into(),
                    items: vec![
                        MenuItem::action("Newsreader", UseNewsreader),
                        MenuItem::action("Geist Sans", UseGeistSans),
                        MenuItem::action("Geist Serif", UseGeistSerif),
                        MenuItem::action("Menlo", UseMenlo),
                    ],
                }),
            ],
        },
        Menu {
            name: "View".into(),
            items: vec![
                MenuItem::Submenu(Menu {
                    name: "Page Width".into(),
                    items: vec![
                        MenuItem::action("Narrow", PageNarrow),
                        MenuItem::action("Medium", PageMedium),
                        MenuItem::action("Wide", PageWide),
                        MenuItem::action("Full Width", PageFull),
                    ],
                }),
                MenuItem::separator(),
                MenuItem::action("Zoom In", ZoomIn),
                MenuItem::action("Zoom Out", ZoomOut),
                MenuItem::action("Actual Size", ResetZoom),
                MenuItem::separator(),
                MenuItem::action("Open / Close Overflow", ToggleStash),
                MenuItem::action("Open / Close Drafts", ToggleDrafts),
                MenuItem::action("Show / Hide Margin", ToggleMargin),
            ],
        },
    ]
}

fn recent_items(recent: &[PathBuf]) -> Vec<MenuItem> {
    let name = |p: &PathBuf| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut items: Vec<MenuItem> = recent
        .iter()
        .enumerate()
        .map(|(index, path)| {
            let file = name(path);
            // Same file name twice: add the folder so the entries can be told apart.
            let label = if recent.iter().filter(|p| name(p) == file).count() > 1 {
                let folder = path.parent().map(|p| name(&p.to_path_buf())).unwrap_or_default();
                format!("{file} — {folder}")
            } else {
                file
            };
            MenuItem::action(label, OpenRecent { index })
        })
        .collect();
    if !items.is_empty() {
        items.push(MenuItem::separator());
    }
    items.push(MenuItem::action("Clear Menu", ClearRecent));
    items
}
