//! Margin: editorial notes and related items from the writer's MCP sources, beside the page.
use crate::*;
use serde::Deserialize;
use std::time::Instant;

/// Below this many words in the whole draft, Margin waits.
const MIN_WORDS: usize = 8;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct MarginNote {
    #[serde(default)]
    pub paragraph: usize,
    #[serde(default)]
    pub kind: String,
    pub text: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct MarginItem {
    pub title: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub snippet: String,
    #[serde(default)]
    pub why: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub meta: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct MarginResult {
    #[serde(default)]
    pub gist: String,
    #[serde(default)]
    pub notes: Vec<MarginNote>,
    #[serde(default)]
    pub items: Vec<MarginItem>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct SourceView {
    pub id: String,
    pub name: String,
    #[serde(rename = "where")]
    pub place: String,
    pub enabled: bool,
    pub status: String,
    #[serde(default)]
    pub detail: Option<String>,
    #[serde(default)]
    pub oauth: bool,
    #[serde(default)]
    pub tools: Vec<String>,
    #[serde(rename = "readTools", default)]
    pub read_tools: usize,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ImportCandidate {
    pub key: String,
    pub name: String,
    pub origin: String,
    pub detail: String,
}

#[derive(Default)]
pub struct MarginState {
    pub result: Option<MarginResult>,
    /// The draft the result and the last request belong to.
    pub draft: Option<String>,
    pub error: Option<String>,
    /// In-flight request id; replies to older ids are ignored.
    pub request: Option<String>,
    pub sent_text: Option<String>,
    pub changed_at: Option<Instant>,
    pub sources: Vec<SourceView>,
    pub models: Vec<String>,
    pub default_model: String,
    pub env_model: Option<String>,
    pub config_error: Option<String>,
    pub config_file: Option<PathBuf>,
    pub candidates: Option<Vec<ImportCandidate>>,
    pub message: Option<String>,
    pub signing_in: Option<String>,
    pub confirm_remove: Option<String>,
}

/// Paragraphs as Margin numbers them (§1, §2…): runs of non-blank lines, trimmed. Byte ranges.
pub fn paragraphs(text: &str) -> Vec<Range<usize>> {
    let mut found = vec![];
    let mut start: Option<usize> = None;
    let mut end = 0;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let content = line.trim_end_matches(['\n', '\r']);
        if content.trim().is_empty() {
            if let Some(s) = start.take() {
                found.push(s..end);
            }
        } else {
            let lead = content.len() - content.trim_start().len();
            start.get_or_insert(offset + lead);
            end = offset + content.trim_end().len();
        }
        offset += line.len();
    }
    if let Some(s) = start {
        found.push(s..end);
    }
    found
}

/// The § number of the paragraph holding `offset`; between paragraphs, the one before.
pub fn paragraph_at(text: &str, offset: usize) -> usize {
    let all = paragraphs(text);
    all.iter()
        .rposition(|p| p.start <= offset)
        .map(|i| i + 1)
        .unwrap_or(1)
        .min(all.len().max(1))
}

/// Whether Margin should read the draft now.
pub fn should_run(
    delay: Duration,
    open: bool,
    signed_in: bool,
    changed_at: Option<Instant>,
    now: Instant,
    text: &str,
    sent: Option<&str>,
) -> bool {
    open && signed_in
        && changed_at.is_some_and(|at| now.duration_since(at) >= delay)
        && sent != Some(text)
        && text.split_whitespace().count() >= MIN_WORDS
}

/// A chip with exactly one hover style (GPUI panics on a second): ink when `on`, else outlined.
fn solid_chip(id: ElementId, text: String, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .px_2()
        .py(px(3.))
        .rounded(px(RADIUS * 0.6))
        .cursor_pointer()
        .when(on, |this| this.bg(rgb(INK)).text_color(rgb(PAPER)).hover(|s| s.opacity(0.85)))
        .when(!on, |this| this.bg(rgb(TINT)).hover(|s| s.bg(rgb(LINE))))
        .child(text)
}

/// About four lines of an item's "why" in the panel.
const WHY_CHARS: usize = 220;

/// Cut `text` to at most `max` characters at a word boundary, with an ellipsis.
pub fn shorten(text: &str, max: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= max {
        return text.to_string();
    }
    let cut: String = text.chars().take(max).collect();
    let cut = match cut.rfind(char::is_whitespace) {
        Some(space) if space > max / 2 => &cut[..space],
        _ => cut.as_str(),
    };
    format!("{}…", cut.trim_end_matches(|c: char| c.is_whitespace() || ",;:.-—".contains(c)))
}

fn status_color(status: &str) -> u32 {
    match status {
        "connected" => 0x5b8a5b,
        "connecting" => SIGNAL,
        "needs_sign_in" => 0xc08a2d,
        "error" => ERROR,
        _ => RULE,
    }
}

fn status_label(source: &SourceView) -> String {
    match source.status.as_str() {
        "connected" => format!(
            "{} · {} read tool{}",
            source.place,
            source.read_tools,
            if source.read_tools == 1 { "" } else { "s" }
        ),
        "connecting" => format!("{} · connecting…", source.place),
        "needs_sign_in" => format!("{} · needs sign-in", source.place),
        "error" => format!("{} · not connected", source.place),
        _ => format!("{} · off", source.place),
    }
}

impl Verso {
    pub(crate) fn toggle_margin(&mut self, _: &ToggleMargin, _: &mut Window, cx: &mut Context<Self>) {
        self.library.margin_open = !self.library.margin_open;
        if self.library.margin_open {
            self.refresh_margin();
        } else if self.margin.request.take().is_some() {
            self.send(json!({"id":"margin-cancel","method":"margin.cancel"}));
        }
        let status = self.status.clone();
        self.persist();
        if !self.save_error {
            self.status = status;
        }
        cx.notify();
    }

    /// Read again now, even if the text did not change.
    pub(crate) fn refresh_margin(&mut self) {
        self.margin.sent_text = None;
        self.margin.error = None;
        // Long enough ago for any pause setting.
        self.margin.changed_at = Instant::now().checked_sub(Duration::from_secs(60));
    }

    pub(crate) fn margin_edited(&mut self) {
        self.margin.changed_at = Some(Instant::now());
    }

    /// Called from the poll loop: start a Margin run once the writer pauses.
    pub(crate) fn margin_tick(&mut self, cx: &mut Context<Self>) {
        if !self.library.margin_open || self.agent.is_none() {
            return;
        }
        let draft = self.library.draft();
        if self.margin.draft.as_deref() != Some(draft.id.as_str()) {
            // Another draft: its notes don't apply here.
            self.margin.draft = Some(draft.id.clone());
            self.margin.result = None;
            self.margin.error = None;
            self.refresh_margin();
            cx.notify();
        }
        let draft = self.library.draft();
        if !should_run(
            Duration::from_millis(self.library.margin_pause_ms.into()),
            true,
            self.signed_in,
            self.margin.changed_at,
            Instant::now(),
            &draft.text,
            self.margin.sent_text.as_deref(),
        ) {
            return;
        }
        let text = draft.text.clone();
        let cursor = self.editor.read(cx).cursor().min(text.len());
        let paragraph = paragraph_at(&text, cursor);
        let id = format!("margin:{}", uuid::Uuid::new_v4());
        self.margin.changed_at = None;
        self.margin.sent_text = Some(text.clone());
        self.margin.request = Some(id.clone());
        self.send(json!({"id":id,"method":"margin","text":text,"paragraph":paragraph,"model":self.library.margin_model}));
        cx.notify();
    }

    /// Replies and events for Margin and its sources. Returns true when handled.
    pub(crate) fn margin_event(&mut self, event: &Value, cx: &mut Context<Self>) -> bool {
        if event["event"] == "sources" {
            if let Ok(sources) = serde_json::from_value(event["servers"].clone()) {
                self.margin.sources = sources;
            }
            return true;
        }
        let Some(id) = event["id"].as_str() else {
            return false;
        };
        if id.starts_with("margin:") {
            if self.margin.request.as_deref() == Some(id) {
                self.margin.request = None;
                if let Some(error) = event["error"].as_str() {
                    if error != "cancelled" {
                        self.margin.error = Some(error.to_string());
                    }
                } else if let Ok(result) = serde_json::from_value(event["result"]["margin"].clone()) {
                    self.margin.result = Some(result);
                    self.margin.error = None;
                }
            }
            return true;
        }
        if id == "margin-cancel" {
            return true;
        }
        let Some(kind) = id.strip_prefix("sources:") else {
            return false;
        };
        if let Some(error) = event["error"].as_str() {
            self.margin.message = Some(error.to_string());
            if kind.starts_with("sign_in") {
                self.margin.signing_in = None;
            }
            return true;
        }
        let result = &event["result"];
        match kind.split(':').next().unwrap_or("") {
            "list" => {
                if let Ok(sources) = serde_json::from_value(result["servers"].clone()) {
                    self.margin.sources = sources;
                }
                self.margin.models = serde_json::from_value(result["models"].clone()).unwrap_or_default();
                self.margin.default_model = result["defaultModel"].as_str().unwrap_or("").into();
                self.margin.env_model = result["envModel"].as_str().map(str::to_string);
                self.margin.config_error = result["configError"].as_str().map(str::to_string);
                self.margin.config_file = result["configFile"].as_str().map(PathBuf::from);
            }
            "add" => {
                self.margin.message = Some(format!(
                    "Added {}.",
                    result["server"]["name"].as_str().unwrap_or("the source")
                ));
                self.clear_source_input = true;
            }
            "import" => {
                self.margin.message = Some(format!(
                    "Imported {}. Turn on “Use in Margin” when you want it.",
                    result["server"]["name"].as_str().unwrap_or("the source")
                ));
                self.send(json!({"id":"sources:candidates","method":"sources.import_candidates"}));
            }
            "candidates" => {
                self.margin.candidates = serde_json::from_value(result["candidates"].clone()).ok();
                if self.margin.candidates.as_ref().is_some_and(Vec::is_empty) {
                    self.margin.message = Some("Nothing new to import from Claude.".into());
                }
            }
            "sign_in" => {
                self.margin.signing_in = None;
                self.margin.message = Some("Signed in.".into());
                if self.library.margin_open {
                    self.refresh_margin();
                }
            }
            "reload" => {
                self.margin.message = Some("Sources reloaded from mcp.json.".into());
                self.send(json!({"id":"sources:list","method":"sources.list"}));
            }
            _ => {}
        }
        cx.notify();
        true
    }

    pub(crate) fn add_source(&mut self, cx: &mut Context<Self>) {
        let input = self.source_input.read(cx).value().to_string();
        if input.trim().is_empty() {
            self.margin.message = Some("Paste a server URL (https://…) or the command that starts it.".into());
        } else {
            self.margin.message = Some("Connecting…".into());
            self.send(json!({"id":"sources:add","method":"sources.add","input":input}));
        }
        cx.notify();
    }

    fn open_mcp_json(&mut self) {
        let Some(file) = self.margin.config_file.clone() else {
            return;
        };
        if !file.exists() {
            let _ = std::fs::write(&file, "{\n  \"mcpServers\": {}\n}\n");
        }
        let _ = std::process::Command::new("/usr/bin/open").arg("-t").arg(&file).spawn();
        self.margin.message = Some("Edit mcp.json, save it, then choose Reload.".into());
    }

    pub(crate) fn margin_panel(&self, cx: &Context<Self>) -> impl IntoElement {
        let reading = self.library.writing_font.family();
        let state = &self.margin;
        let busy = state.request.is_some();
        let words = self.library.draft().text.split_whitespace().count();
        let connected = state.sources.iter().any(|s| s.enabled && s.status == "connected");
        let header = div()
            .px(px(18.))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(label("Margin"))
                    .when(busy, |this| this.child(caption("reading…"))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        pill("margin-settings", "Settings")
                            .px_2()
                            .py_0()
                            .text_size(px(10.5))
                            .text_color(rgb(MUTED))
                            .on_click(cx.listener(|s, _, _, cx| s.open_settings(crate::settings::SettingsTab::Margin, cx))),
                    )
                    .child(
                        div()
                            .id("close-margin")
                            .cursor_pointer()
                            .child(kbd("⇧⌘M"))
                            .on_click(cx.listener(|s, _, w, cx| s.toggle_margin(&ToggleMargin, w, cx))),
                    ),
            );
        let quiet = |text: &str| {
            div()
                .font_family(reading)
                .italic()
                .text_size(px(15.))
                .line_height(relative(1.45))
                .text_color(rgb(MUTED))
                .child(text.to_string())
        };
        let mut body = div()
            .id("margin-scroll")
            .px(px(18.))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4();
        if !self.signed_in {
            body = body.child(quiet("Margin reads along as you write. Sign in with ChatGPT to start.")).child(
                pill("margin-signin", "Sign in with ChatGPT")
                    .px_0()
                    .text_size(px(11.))
                    .text_color(rgb(MUTED))
                    .on_click(cx.listener(|s, _, _, cx| {
                        if !s.signing_in {
                            s.signing_in = true;
                            s.send(json!({"id":"login","method":"login"}));
                            cx.notify();
                        }
                    })),
            );
        } else if state.result.is_none() && words < MIN_WORDS {
            body = body.child(quiet("Keep writing… Margin reads along once there are a few sentences."));
        } else if state.result.is_none() && state.error.is_none() {
            body = body.child(quiet("Reading your draft…"));
        }
        if let Some(error) = &state.error {
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(px(11.))
                    .text_color(rgb(MUTED))
                    .child(div().flex_1().child(error.clone()))
                    .child(
                        pill("margin-retry", "Retry")
                            .px_2()
                            .py_0()
                            .text_size(px(11.))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.refresh_margin();
                                cx.notify();
                            })),
                    ),
            );
        }
        if let Some(result) = &state.result {
            let stale = busy;
            let mut content = div().flex().flex_col().gap_4().when(stale, |this| this.opacity(0.55));
            if !result.gist.is_empty() {
                content = content.child(
                    div()
                        .font_family(reading)
                        .italic()
                        .text_size(px(15.5))
                        .line_height(relative(1.45))
                        .child(result.gist.clone()),
                );
            }
            if !result.notes.is_empty() {
                content = content.child(div().flex().flex_col().gap_3().children(
                    result.notes.iter().map(|note| {
                        div()
                            .flex()
                            .gap(px(10.))
                            .text_size(px(12.5))
                            .line_height(relative(1.5))
                            .child(
                                div()
                                    .w(px(12.))
                                    .flex_shrink_0()
                                    .text_color(rgb(MUTED))
                                    .child(if note.kind == "question" { "?" } else { "→" }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(note.text.clone())
                                    .when(note.paragraph > 0, |this| {
                                        this.child(
                                            div()
                                                .text_size(px(10.5))
                                                .text_color(rgb(MUTED))
                                                .child(format!("§{}", note.paragraph)),
                                        )
                                    }),
                            )
                    }),
                ));
            }
            content = content.child(
                div()
                    .pt_1()
                    .pt(px(14.))
                    .child(label("From your sources")),
            );
            if result.items.is_empty() {
                content = content.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(rgb(MUTED))
                        .child(if connected {
                            "Nothing related in your sources for this part yet."
                        } else {
                            "No source connected. Add one in Settings to see related reading here."
                        }),
                );
            }
            content = content.children(result.items.iter().enumerate().map(|(index, item)| {
                let url = item.url.clone().filter(|u| u.starts_with("https://") || u.starts_with("http://"));
                let meta = [Some(item.source.clone()), item.meta.clone()]
                    .into_iter()
                    .flatten()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ");
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .id(("margin-item", index))
                            .font_family(reading)
                            .text_size(px(15.))
                            .line_height(relative(1.3))
                            // A link reads as a link: underlined, darker underline on hover.
                            .when_some(url, |this, url| {
                                this.cursor_pointer()
                                    .underline()
                                    .text_decoration_color(rgb(RULE))
                                    .hover(|s| s.text_decoration_color(rgb(INK)))
                                    .on_click(move |_, _, cx| cx.open_url(&url))
                            })
                            .child(item.title.clone()),
                    )
                    .when(!meta.is_empty(), |this| {
                        this.child(div().text_size(px(10.5)).text_color(rgb(MUTED)).child(meta))
                    })
                    // Only what the piece brings to this draft; no summary of the piece itself.
                    .when(!item.why.is_empty(), |this| {
                        this.child(
                            div()
                                .text_size(px(11.5))
                                .italic()
                                .line_height(relative(1.45))
                                .text_color(rgb(MUTED))
                                .child(shorten(&item.why, WHY_CHARS)),
                        )
                    })
            }));
            body = body.child(content);
        }
        div()
            .id("margin-panel")
            .occlude()
            .absolute()
            .top_0()
            .bottom_0()
            .right_0()
            .w(px(crate::workspace::SIDE_PANEL))
            .bg(rgb(PANEL))
            // A soft shadow toward the page instead of a hairline.
            .shadow(panel_shadow(-1.))
            .pt(px(18.))
            .pb(px(18.))
            .flex()
            .flex_col()
            .gap_4()
            .child(header)
            .child(body)
    }

    /// Margin's model choice, for the Margin tab of Settings.
    pub(crate) fn margin_model_section(&self, cx: &Context<Self>) -> Div {
        let state = &self.margin;
        let current = self
            .library
            .margin_model
            .clone()
            .filter(|m| state.models.contains(m))
            .unwrap_or_else(|| state.default_model.clone());
        let models = div().flex().flex_wrap().gap_1().children(state.models.iter().map(|model| {
            let on = state.env_model.is_none() && *model == current;
            let chosen = model.clone();
            crate::settings::choice(
                SharedString::from(format!("model-{model}")),
                format!("{}{}", model, if *model == state.default_model { " · default" } else { "" }),
                on,
            )
            .on_click(cx.listener(move |s, _, _, cx| {
                s.library.margin_model = Some(chosen.clone());
                s.save_preference();
                s.refresh_margin();
                cx.notify();
            }))
        }));
        crate::settings::stacked(
            "Model",
            match &state.env_model {
                Some(model) => format!("VERSO_MARGIN_MODEL is set, so Margin uses {model}."),
                None => "Margin uses its own model, separate from suggestions. A faster one keeps notes fresh.".into(),
            },
            if state.models.is_empty() { div().child(caption("Loading models…")) } else { models },
        )
    }

    /// The sources list, add, import and reload: the Sources tab of Settings.
    pub(crate) fn sources_section(&self, cx: &Context<Self>) -> Div {
        let state = &self.margin;
        let small = |id: ElementId, text: String| solid_chip(id, text, false).text_size(px(11.));
        let rows = state.sources.iter().map(|source| {
            let id = source.id.clone();
            let (toggle_id, signin_id, remove_id) = (id.clone(), id.clone(), id.clone());
            let enabled = source.enabled;
            let confirming = state.confirm_remove.as_deref() == Some(id.as_str());
            let signing = state.signing_in.as_deref() == Some(id.as_str());
            div()
                .py(px(10.))
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().size(px(7.)).flex_shrink_0().rounded_full().bg(rgb(status_color(&source.status))))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_baseline()
                                .gap_2()
                                .child(div().text_size(px(13.)).child(source.name.clone()))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(rgb(MUTED))
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .child(status_label(source)),
                                ),
                        )
                        .when(source.oauth && (source.status == "needs_sign_in" || signing), |this| {
                            this.child(
                                small(SharedString::from(format!("signin-{id}")).into(), if signing { "Finish in browser… · cancel".into() } else { "Sign in".into() })
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        if s.margin.signing_in.as_deref() == Some(signin_id.as_str()) {
                                            s.send(json!({"id":"sources:cancel","method":"sources.sign_in_cancel","serverId":signin_id}));
                                            s.margin.signing_in = None;
                                        } else {
                                            s.margin.signing_in = Some(signin_id.clone());
                                            s.margin.message = None;
                                            s.send(json!({"id":format!("sources:sign_in:{signin_id}"),"method":"sources.sign_in","serverId":signin_id}));
                                        }
                                        cx.notify();
                                    })),
                            )
                        })
                        .when(source.oauth && source.status == "connected", |this| {
                            let out_id = id.clone();
                            this.child(
                                small(SharedString::from(format!("signout-{id}")).into(), "Sign out".into())
                                    .text_color(rgb(MUTED))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.send(json!({"id":"sources:sign_out","method":"sources.sign_out","serverId":out_id}));
                                        cx.notify();
                                    })),
                            )
                        })
                        .child(
                            crate::settings::switch(SharedString::from(format!("toggle-{id}")), enabled)
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.send(json!({"id":"sources:update","method":"sources.update","serverId":toggle_id,"enabled":!enabled}));
                                    s.refresh_margin();
                                    cx.notify();
                                })),
                        )
                        .child(
                            small(SharedString::from(format!("remove-{id}")).into(), if confirming { "Remove?".into() } else { "Remove".into() })
                                .text_color(rgb(if confirming { ERROR } else { MUTED }))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    if s.margin.confirm_remove.as_deref() == Some(remove_id.as_str()) {
                                        s.margin.confirm_remove = None;
                                        s.send(json!({"id":"sources:remove","method":"sources.remove","serverId":remove_id}));
                                    } else {
                                        s.margin.confirm_remove = Some(remove_id.clone());
                                    }
                                    cx.notify();
                                })),
                        ),
                )
                .when_some(source.detail.clone(), |this, detail| {
                    this.child(div().pl(px(15.)).text_size(px(11.)).text_color(rgb(if source.status == "error" { ERROR } else { MUTED })).child(detail))
                })
        });
        let candidates = state.candidates.clone().unwrap_or_default();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .pt_3()
                    .text_size(px(11.5))
                    .line_height(relative(1.5))
                    .text_color(rgb(MUTED))
                    .child("Any MCP server can be a source: your reading library, notes, tickets, docs. Margin uses only the ones switched on, and only their read tools."),
            )
            .when_some(state.config_error.clone(), |this, error| {
                this.child(div().text_size(px(11.5)).text_color(rgb(ERROR)).child(error))
            })
            .when(state.sources.is_empty(), |this| this.child(caption("No source yet.")))
            .children(rows)
            .child(
                div()
                    .mt_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        field()
                            .flex_1()
                            .child(Input::new(&self.source_input).appearance(false).p_0().text_size(px(13.))),
                    )
                    .child(
                        solid_chip("add-source".into(), "Add".into(), true)
                            .text_size(px(11.))
                            .on_click(cx.listener(|s, _, _, cx| s.add_source(cx))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_1()
                    .text_color(rgb(MUTED))
                    .child(
                        small("import-claude".into(), "Import from Claude…".into()).on_click(cx.listener(|s, _, _, cx| {
                            s.margin.message = None;
                            s.send(json!({"id":"sources:candidates","method":"sources.import_candidates"}));
                            cx.notify();
                        })),
                    )
                    .child(small("open-config".into(), "Open mcp.json".into()).on_click(cx.listener(|s, _, _, cx| {
                        s.open_mcp_json();
                        cx.notify();
                    })))
                    .child(small("reload-sources".into(), "Reload".into()).on_click(cx.listener(|s, _, _, cx| {
                        s.send(json!({"id":"sources:reload","method":"sources.reload"}));
                        cx.notify();
                    }))),
            )
            .when(!candidates.is_empty(), |this| {
                this.child(div().flex().flex_col().gap_1().children(candidates.into_iter().map(|c| {
                    let key = c.key.clone();
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_size(px(12.))
                        .child(div().flex_1().min_w_0().child(format!("{} · {} · {}", c.name, c.detail, c.origin)))
                        .child(small(SharedString::from(format!("import-{}", c.key)).into(), "Import".into()).on_click(cx.listener(move |s, _, _, cx| {
                            s.send(json!({"id":"sources:import","method":"sources.import","key":key}));
                            cx.notify();
                        })))
                })))
            })
            .when_some(state.message.clone(), |this, message| {
                this.child(div().text_size(px(11.5)).text_color(rgb(INK)).child(message))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        MarginResult, SourceView, paragraph_at, paragraphs, should_run, shorten,
        status_label,
    };
    use std::time::{Duration, Instant};

    const MARGIN_DELAY: Duration = Duration::from_millis(1800);

    #[test]
    fn paragraphs_match_the_helper_numbering() {
        let text = "Title line\n\n  Second para\nstill second  \n\n\n \nThird";
        let found: Vec<&str> = paragraphs(text).into_iter().map(|r| &text[r]).collect();
        assert_eq!(found, vec!["Title line", "Second para\nstill second", "Third"]);
        assert_eq!(paragraph_at(text, 0), 1);
        assert_eq!(paragraph_at(text, text.find("still").unwrap()), 2);
        // On the blank lines after §2, the caret belongs to §2.
        assert_eq!(paragraph_at(text, text.find("\n\n\n").unwrap() + 1), 2);
        assert_eq!(paragraph_at(text, text.len()), 3);
        assert_eq!(paragraph_at("", 0), 1);
        assert_eq!(paragraphs("Café 🪴 ok\n\nb").len(), 2);
    }

    #[test]
    fn snippets_are_cut_at_a_word() {
        assert_eq!(shorten("short", 150), "short");
        assert_eq!(shorten("Like civilization itself, the data stack fragments.", 30), "Like civilization itself, the…");
        assert_eq!(shorten("Like civilization itself, the data", 26), "Like civilization itself…");
        assert_eq!(shorten("ééééééééééééééééééééé", 5), "ééééé…");
    }

    #[test]
    fn margin_waits_for_a_pause_and_a_change() {
        let text = "one two three four five six seven eight";
        let now = Instant::now();
        let long_ago = now - MARGIN_DELAY;
        assert!(should_run(MARGIN_DELAY, true, true, Some(long_ago), now, text, None));
        assert!(!should_run(MARGIN_DELAY, false, true, Some(long_ago), now, text, None), "closed");
        assert!(!should_run(MARGIN_DELAY, true, false, Some(long_ago), now, text, None), "signed out");
        assert!(!should_run(MARGIN_DELAY, true, true, Some(now), now, text, None), "still typing");
        assert!(!should_run(MARGIN_DELAY, true, true, None, now, text, None), "nothing changed");
        assert!(!should_run(MARGIN_DELAY, true, true, Some(long_ago), now, text, Some(text)), "same text");
        assert!(!should_run(MARGIN_DELAY, true, true, Some(long_ago), now, "too short", None));
    }

    #[test]
    fn results_and_sources_parse_from_the_helper() {
        let result: MarginResult = serde_json::from_str(r#"{
            "gist":"g","notes":[{"paragraph":2,"kind":"question","text":"Why?"}],
            "items":[{"title":"T","url":"https://x.dev","snippet":"s","why":"w","source":"lib"}]
        }"#)
        .unwrap();
        assert_eq!(result.notes[0].paragraph, 2);
        assert_eq!(result.items[0].url.as_deref(), Some("https://x.dev"));
        let sources: Vec<SourceView> = serde_json::from_str(r#"[{
            "id":"a","name":"reading","transport":"http","where":"reading.dev","enabled":true,
            "status":"needs_sign_in","oauth":true,"tools":[],"readTools":0
        }]"#)
        .unwrap();
        assert_eq!(sources[0].place, "reading.dev");
        assert_eq!(status_label(&sources[0]), "reading.dev · needs sign-in");
    }
}
