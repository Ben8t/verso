mod agent;
mod document;
mod markers;
mod workspace;

use document::{Draft, Library, Pending, byte_from_utf16, scoped_range};
use gpui::prelude::*;
use gpui::*;
use gpui_component::{
    Root, Theme, ThemeMode,
    input::{Input, InputEvent, InputState, RopeExt},
};
use serde_json::{Value, json};
use std::{ops::Range, path::PathBuf, time::Duration};

const PAPER: u32 = 0xffffff;
const PANEL: u32 = 0xfafafa;
const INK: u32 = 0x000000;
const MUTED: u32 = 0x86828c;
const LINE: u32 = 0xecebee;
const GREEN: u32 = 0x8a7ba8;

actions!(
    verso,
    [
        Quit,
        Save,
        Explore,
        NewDraft,
        ToggleReading,
        UndoOperation,
        ImportFile,
        ExportFile,
        ToggleStash,
        ToggleDrafts,
        ToggleContext
    ]
);

fn pill(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .px_3()
        .py_2()
        .rounded_md()
        .text_size(px(12.))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(LINE)))
        .child(label.into())
}
fn caption(label: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(10.))
        .text_color(rgb(MUTED))
        .child(label.into())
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
    selected: Range<usize>,
    scope: String,
    reading: bool,
    context_open: bool,
    stash_open: bool,
    drafts_open: bool,
    status: String,
    save_error: bool,
    load_error: bool,
    signed_in: bool,
    signing_in: bool,
    auth_prompt: Option<String>,
    agent: Option<agent::Agent>,
    pending: Option<Pending>,
    history: Vec<Library>,
    _subscriptions: Vec<Subscription>,
    _lock: std::fs::File,
}

impl Verso {
    fn toggle_stash(&mut self, _: &ToggleStash, _: &mut Window, cx: &mut Context<Self>) {
        self.stash_open = !self.stash_open;
        cx.notify();
    }
    fn toggle_drafts(&mut self, _: &ToggleDrafts, _: &mut Window, cx: &mut Context<Self>) {
        self.drafts_open = !self.drafts_open;
        self.context_open = false;
        cx.notify();
    }
    fn toggle_context(&mut self, _: &ToggleContext, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.capture(window, cx);
        }
        self.context_open = !self.context_open;
        self.drafts_open = false;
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
            self.sync_editor(window, cx);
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
                self.editor.update(cx, |input, cx| {
                    let position = input.text().offset_to_position(caret);
                    input.set_cursor_position(position, window, cx);
                });
            }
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
        self.context_open = true;
        self.drafts_open = false;
        window.focus(&self.focus_handle);
        cx.notify();
    }
    fn handle_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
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
        if self.library.draft().alternative_at(cursor).is_none() {
            return;
        }
        self.checkpoint();
        if let Some(caret) = self
            .library
            .draft_mut()
            .cycle_at(cursor, event.keystroke.key == "right")
        {
            let text = self.library.draft().text.clone();
            self.editor.update(cx, |i, cx| {
                i.set_value(text, window, cx);
                let position = i.text().offset_to_position(caret);
                i.set_cursor_position(position, window, cx);
            });
            self.selected = self
                .library
                .draft()
                .alternative_at(caret)
                .map(|a| a.range.clone())
                .unwrap_or(caret..caret);
            self.context_open = true;
            self.drafts_open = false;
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
        self.capture(window, cx);
        let explicit = self.editor.update(cx, |i, cx| {
            i.selected_text_range(false, window, cx)
                .is_some_and(|s| !s.range.is_empty())
        });
        self.context_open = explicit
            || self
                .library
                .draft()
                .alternatives
                .iter()
                .any(|a| !a.detached && a.range == self.selected);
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
                .default_value(library.draft().text.clone())
                .placeholder("Start with a thought…")
        });
        let title = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(library.draft().title.clone())
                .placeholder("Untitled")
        });
        let alternative = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value("")
                .placeholder("Another way to say it…")
        });
        let instruction =
            cx.new(|cx| InputState::new(window, cx).placeholder("A little warmer, more concise…"));
        let auth_reply =
            cx.new(|cx| InputState::new(window, cx).placeholder("Paste callback URL if needed"));
        let mut subscriptions = vec![
            cx.subscribe_in(&editor, window, |this, input, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.checkpoint();
                    this.library
                        .draft_mut()
                        .edit(input.read(cx).value().to_string());
                    this.persist();
                    cx.notify();
                }
            }),
            cx.subscribe_in(&title, window, |this, input, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.checkpoint();
                    this.library.draft_mut().title = input.read(cx).value().to_string();
                    this.persist();
                    cx.notify();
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
        let pending = library.pending.clone();
        Self {
            focus_handle,
            library,
            path,
            editor,
            title,
            alternative,
            instruction,
            auth_reply,
            selected: 0..0,
            scope: "Word".into(),
            reading: false,
            context_open: false,
            stash_open: false,
            drafts_open: false,
            status,
            save_error: false,
            load_error,
            signed_in: false,
            signing_in: false,
            auth_prompt: None,
            agent,
            pending,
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
    fn capture(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.capture_range(true, window, cx);
    }
    fn choose_scope(&mut self, scope: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.scope = scope.into();
        self.capture_range(false, window, cx);
        self.context_open = true;
        window.focus(&self.focus_handle);
        cx.notify();
    }
    fn capture_range(
        &mut self,
        prefer_existing: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.editor.update(cx, |input, cx| {
            input
                .selected_text_range(false, window, cx)
                .map(|s| s.range)
                .unwrap_or(0..0)
        });
        let text = &self.library.draft().text;
        let bytes = byte_from_utf16(text, range.start)..byte_from_utf16(text, range.end);
        self.selected = if prefer_existing && bytes.is_empty() {
            self.library
                .draft()
                .alternative_at(bytes.start)
                .map(|a| a.range.clone())
        } else {
            None
        }
        .unwrap_or_else(|| scoped_range(text, bytes, &self.scope));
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
            match event["event"].as_str() {
                Some("ready") => {
                    self.send(json!({"id":"status","method":"status"}));
                    if let Some(pending) = &self.pending {
                        self.send(pending.request());
                    }
                }
                Some("disconnected") => {
                    self.agent = None;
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
        if self.editor.read(cx).focus_handle(cx).is_focused(window) && !self.reading {
            let old = self.selected.clone();
            self.capture(window, cx);
            if old != self.selected {
                let explicit = self.editor.update(cx, |input, cx| {
                    input
                        .selected_text_range(false, window, cx)
                        .is_some_and(|s| !s.range.is_empty())
                });
                self.context_open = explicit
                    || self
                        .library
                        .draft()
                        .alternatives
                        .iter()
                        .any(|a| !a.detached && a.range == self.selected);
                self.drafts_open = false;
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
        self.context_open = true;
        self.pending = Some(Pending {
            id,
            draft: draft.id.clone(),
            text: draft.text.clone(),
            range: self.selected.clone(),
            instruction: self.instruction.read(cx).value().to_string(),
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
    fn save(&mut self, _: &Save, _: &mut Window, cx: &mut Context<Self>) {
        self.persist();
        cx.notify();
    }
    fn toggle_reading(&mut self, _: &ToggleReading, window: &mut Window, cx: &mut Context<Self>) {
        self.reading = !self.reading;
        window.focus(&self.focus_handle);
        cx.notify();
    }
    fn undo_operation(&mut self, _: &UndoOperation, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(previous) = self.history.pop() {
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
    fn import_file(&mut self, _: &ImportFile, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open a text or Markdown file".into()),
        });
        cx.spawn_in(window, async move |view, cx| {
            let path = match paths.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                _ => None,
            };
            let Some(path) = path else {
                return;
            };
            let title = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Imported draft")
                .to_string();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
                    if size > 2_000_000 {
                        return Err("Please choose a text file smaller than 2 MB".into());
                    }
                    std::fs::read_to_string(path).map_err(|e| e.to_string())
                })
                .await;
            let _ = view.update_in(cx, |this, window, cx| match result {
                Ok(text) => {
                    this.checkpoint();
                    let mut draft = Draft::new(&title);
                    if let Some(heading) = text.strip_prefix("# ").and_then(|s| s.split_once('\n'))
                    {
                        draft.title = heading.0.trim().into();
                        draft.text = heading.1.trim_start_matches('\n').into();
                    } else {
                        draft.text = text;
                    }
                    this.library.drafts.push(draft);
                    this.library.active = this.library.drafts.len() - 1;
                    this.reading = false;
                    this.sync_editor(window, cx);
                }
                Err(error) => {
                    this.status = format!("Could not open file: {error}");
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn export_file(&mut self, _: &ExportFile, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.library.draft();
        let name: String = draft
            .title
            .chars()
            .map(|c| if "/:\\".contains(c) { '-' } else { c })
            .collect();
        let contents = format!("# {}\n\n{}\n", draft.title, draft.text);
        let export_directory = PathBuf::from(std::env::var_os("HOME").unwrap()).join("Documents");
        let paths = cx.prompt_for_new_path(&export_directory, Some(&format!("{name}.md")));
        cx.spawn_in(window, async move |view, cx| {
            let path = match paths.await {
                Ok(Ok(Some(path))) => path,
                _ => return,
            };
            let result = cx
                .background_executor()
                .spawn(async move {
                    let temporary =
                        path.with_file_name(format!(".verso-{}.tmp", uuid::Uuid::new_v4()));
                    let result = std::fs::write(&temporary, contents)
                        .and_then(|_| std::fs::rename(&temporary, path));
                    if result.is_err() {
                        let _ = std::fs::remove_file(temporary);
                    }
                    result
                })
                .await;
            let _ = view.update_in(cx, |this, _, cx| {
                this.status = match result {
                    Ok(()) => "Markdown file exported".into(),
                    Err(e) => format!("Could not export: {e}"),
                };
                cx.notify();
            });
        })
        .detach();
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
    fn reading_view(&self, cx: &Context<Self>) -> impl IntoElement {
        let draft = self.library.draft();
        let mut boundaries = vec![0, draft.text.len()];
        for r in &draft.dimmed {
            if draft.text.get(r.clone()).is_some() {
                boundaries.extend([r.start, r.end]);
            }
        }
        boundaries.sort_unstable();
        boundaries.dedup();
        let mut highlights = vec![];
        for pair in boundaries.windows(2) {
            if draft
                .dimmed
                .iter()
                .any(|r| r.start <= pair[0] && r.end >= pair[1])
            {
                highlights.push((
                    pair[0]..pair[1],
                    HighlightStyle {
                        color: Some(rgb(0xb8b6bd).into()),
                        ..Default::default()
                    },
                ));
            }
        }
        let text = StyledText::new(draft.text.clone()).with_highlights(highlights);
        let layout = text.layout().clone();
        div()
            .id("reading-scroll")
            .size_full()
            .overflow_x_hidden()
            .overflow_y_scroll()
            .font_family("Menlo")
            .text_size(px(16.))
            .line_height(relative(1.85))
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .relative()
                    .child(text)
                    .child(self.marker_overlay(markers::MarkerSource::Reading(layout), cx)),
            )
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
        gpui_component::init(cx);
        Theme::change(ThemeMode::Light, None, cx);
        let theme = Theme::global_mut(cx);
        theme.colors.background = rgb(PAPER).into();
        theme.colors.foreground = rgb(INK).into();
        theme.colors.muted_foreground = rgb(MUTED).into();
        theme.colors.caret = rgb(GREEN).into();
        theme.colors.selection = rgba(0x8b7cba45).into();
        cx.bind_keys([
            KeyBinding::new("cmd-q", Quit, None),
            KeyBinding::new("cmd-s", Save, None),
            KeyBinding::new("cmd-enter", Explore, None),
            KeyBinding::new("cmd-n", NewDraft, None),
            KeyBinding::new("cmd-shift-r", ToggleReading, None),
            KeyBinding::new("cmd-alt-z", UndoOperation, None),
            KeyBinding::new("cmd-o", ImportFile, None),
            KeyBinding::new("cmd-shift-s", ExportFile, None),
        ]);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.set_menus(vec![
            Menu {
                name: "Verso".into(),
                items: vec![MenuItem::action("Quit Verso", Quit)],
            },
            Menu {
                name: "File".into(),
                items: vec![
                    MenuItem::action("New Draft", NewDraft),
                    MenuItem::action("Open Text or Markdown…", ImportFile),
                    MenuItem::separator(),
                    MenuItem::action("Save Library", Save),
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
                    MenuItem::action("Read / Edit", ToggleReading),
                    MenuItem::action("Open / Close Alternatives", ToggleContext),
                    MenuItem::action("Open / Close Overflow", ToggleStash),
                    MenuItem::action("Open / Close Drafts", ToggleDrafts),
                ],
            },
        ]);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1280.), px(860.)),
                    cx,
                ))),
                window_min_size: Some(size(px(1040.), px(640.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Verso".into()),
                    ..Default::default()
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
