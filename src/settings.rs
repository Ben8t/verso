//! Settings: one sheet for the whole app, a tab per area. No borders: fills, spacing and switches.
use crate::typography::{PageWidth, WritingFont};
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    Writing,
    Margin,
    Sources,
    Account,
    About,
}

impl SettingsTab {
    pub const ALL: [SettingsTab; 5] = [
        SettingsTab::Writing,
        SettingsTab::Margin,
        SettingsTab::Sources,
        SettingsTab::Account,
        SettingsTab::About,
    ];
    pub fn name(self) -> &'static str {
        match self {
            SettingsTab::Writing => "Writing",
            SettingsTab::Margin => "Margin",
            SettingsTab::Sources => "Sources",
            SettingsTab::Account => "Account",
            SettingsTab::About => "About",
        }
    }
}

/// How long Margin waits after the last edit: (milliseconds, label).
pub const MARGIN_PAUSES: [(u32, &str); 3] = [(1000, "1 s"), (1800, "2 s"), (4000, "4 s")];

/// An on/off switch: ink track when on, light track when off, a paper knob.
pub fn switch(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(30.))
        .h(px(18.))
        .flex_shrink_0()
        .p(px(2.))
        .rounded_full()
        .cursor_pointer()
        .flex()
        .items_center()
        .when(on, |this| this.justify_end().bg(rgb(INK)))
        .when(!on, |this| this.justify_start().bg(rgb(LINE)))
        .hover(|s| s.opacity(0.85))
        .child(
            div()
                .size(px(14.))
                .rounded_full()
                .bg(rgb(PAPER))
                .shadow(vec![BoxShadow {
                    color: hsla(0., 0., 0., 0.18),
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(2.),
                    spread_radius: px(0.),
                }]),
        )
}

/// A choice among a few: the chosen one in ink.
pub fn choice(id: impl Into<ElementId>, text: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(10.))
        .py(px(4.))
        .rounded(px(RADIUS * 0.6))
        .text_size(px(12.))
        .cursor_pointer()
        .when(on, |this| this.bg(rgb(INK)).text_color(rgb(PAPER)).hover(|s| s.opacity(0.85)))
        .when(!on, |this| this.bg(rgb(TINT)).hover(|s| s.bg(rgb(LINE))))
        .child(text.into())
}

/// A plain action button.
pub fn action(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    choice(id, text, false)
}

/// One setting: title and explanation on the left, its control on the right or below.
pub fn row(title: &str, detail: impl Into<SharedString>, control: impl IntoElement) -> Div {
    let detail = detail.into();
    div()
        .py(px(12.))
        .flex()
        .items_center()
        .justify_between()
        .gap_6()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(div().text_size(px(13.)).text_color(rgb(INK)).child(title.to_string()))
                .when(!detail.is_empty(), |this| {
                    this.child(
                        div()
                            .text_size(px(11.5))
                            .line_height(relative(1.45))
                            .text_color(rgb(MUTED))
                            .child(detail),
                    )
                }),
        )
        .child(div().flex_shrink_0().child(control))
}

/// A setting whose control is wide (a row of choices): title above, control below.
pub fn stacked(title: &str, detail: impl Into<SharedString>, control: impl IntoElement) -> Div {
    let detail = detail.into();
    div()
        .py(px(12.))
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_size(px(13.)).child(title.to_string()))
        .when(!detail.is_empty(), |this| {
            this.child(
                div()
                    .text_size(px(11.5))
                    .line_height(relative(1.45))
                    .text_color(rgb(MUTED))
                    .child(detail),
            )
        })
        .child(control)
}

impl Verso {
    pub(crate) fn open_settings(&mut self, tab: SettingsTab, cx: &mut Context<Self>) {
        self.settings_tab = Some(tab);
        self.margin.message = None;
        self.margin.confirm_remove = None;
        self.send(json!({"id":"sources:list","method":"sources.list"}));
        cx.notify();
    }

    pub(crate) fn open_settings_action(&mut self, _: &OpenSettings, _: &mut Window, cx: &mut Context<Self>) {
        let tab = self.settings_tab.unwrap_or(SettingsTab::Writing);
        self.open_settings(tab, cx);
    }

    pub(crate) fn close_settings(&mut self, cx: &mut Context<Self>) {
        self.settings_tab = None;
        cx.notify();
    }

    /// Save a preference without replacing the status line with "All changes saved".
    pub(crate) fn save_preference(&mut self) {
        let status = self.status.clone();
        self.persist();
        if !self.save_error {
            self.status = status;
        }
    }

    fn writing_tab(&self, cx: &Context<Self>) -> Div {
        let fonts = [
            (WritingFont::Newsreader, "Newsreader"),
            (WritingFont::GeistSans, "Geist Sans"),
            (WritingFont::GeistSerif, "Geist Serif"),
            (WritingFont::Menlo, "Menlo"),
        ];
        let widths = [
            (PageWidth::Narrow, "Narrow"),
            (PageWidth::Medium, "Medium"),
            (PageWidth::Wide, "Wide"),
            (PageWidth::Full, "Full width"),
        ];
        let scale = (self.library.text_scale * 100.).round();
        div()
            .flex()
            .flex_col()
            .child(stacked(
                "Font",
                "The typeface of your drafts and of Margin’s notes.",
                div().flex().flex_wrap().gap_1().children(fonts.into_iter().map(|(font, name)| {
                    choice(SharedString::from(format!("font-{name}")), name, self.library.writing_font == font)
                        .font_family(font.family())
                        .text_size(px(13.))
                        .on_click(cx.listener(move |s, _, _, cx| s.set_writing_font(font, cx)))
                })),
            ))
            .child(stacked(
                "Page width",
                "How wide the column of text runs.",
                div().flex().flex_wrap().gap_1().children(widths.into_iter().map(|(width, name)| {
                    choice(SharedString::from(format!("width-{name}")), name, self.library.page_width == width)
                        .on_click(cx.listener(move |s, _, _, cx| s.set_page_width(width, cx)))
                })),
            ))
            .child(row(
                "Text size",
                "Zoom the writing only; the interface stays the same. ⌘+ and ⌘− work anywhere.",
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(action("zoom-out", "−").on_click(cx.listener(|s, _, _, cx| s.zoom(-1, cx))))
                    .child(
                        action("zoom-reset", format!("{scale}%"))
                            .min_w(px(54.))
                            .flex()
                            .justify_center()
                            .on_click(cx.listener(|s, _, _, cx| s.zoom(0, cx))),
                    )
                    .child(action("zoom-in", "+").on_click(cx.listener(|s, _, _, cx| s.zoom(1, cx)))),
            ))
    }

    fn margin_tab(&self, cx: &Context<Self>) -> Div {
        let open = self.library.margin_open;
        let pause = self.library.margin_pause_ms;
        div()
            .flex()
            .flex_col()
            .child(row(
                "Show Margin",
                "Editorial notes and related reading beside the page while you write. ⇧⌘M",
                switch("margin-switch", open)
                    .on_click(cx.listener(|s, _, w, cx| s.toggle_margin(&ToggleMargin, w, cx))),
            ))
            .child(row(
                "Read after a pause of",
                "How long Margin waits after you stop typing.",
                div().flex().gap_1().children(MARGIN_PAUSES.into_iter().map(|(ms, name)| {
                    choice(SharedString::from(format!("pause-{ms}")), name, pause == ms).on_click(cx.listener(
                        move |s, _, _, cx| {
                            s.library.margin_pause_ms = ms;
                            s.save_preference();
                            cx.notify();
                        },
                    ))
                })),
            ))
            .child(self.margin_model_section(cx))
            .child(
                div()
                    .pt_3()
                    .text_size(px(11.5))
                    .line_height(relative(1.5))
                    .text_color(rgb(MUTED))
                    .child("While Margin is open, your draft goes to the Margin model, which may search the sources you use in Margin. Sources only receive the short queries the model writes. Close Margin and nothing is sent."),
            )
    }

    fn account_tab(&self, cx: &Context<Self>) -> Div {
        let control = if self.signed_in {
            action("account-signout", "Sign out")
                .on_click(cx.listener(|s, _, _, cx| {
                    s.send(json!({"id":"logout","method":"logout"}));
                    cx.notify();
                }))
                .into_any_element()
        } else if self.signing_in {
            action("account-cancel", "Finish in browser… · cancel")
                .on_click(cx.listener(|s, _, _, cx| {
                    s.send(json!({"id":"cancel","method":"cancel"}));
                    cx.notify();
                }))
                .into_any_element()
        } else {
            choice("account-signin", "Sign in with ChatGPT", true)
                .on_click(cx.listener(|s, _, _, cx| {
                    s.signing_in = true;
                    s.send(json!({"id":"login","method":"login"}));
                    cx.notify();
                }))
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .child(row(
                "ChatGPT",
                if self.signed_in {
                    "Connected. Suggestions, the Lab and Margin use your ChatGPT subscription."
                } else {
                    "Sign in to use suggestions, the Lab and Margin. No API key needed."
                },
                control,
            ))
            .when_some(self.writing_model.clone(), |this, model| {
                this.child(row(
                    "Writing model",
                    "Used for suggestions and the Lab. Set VERSO_MODEL to change it.",
                    div().text_size(px(12.)).text_color(rgb(MUTED)).child(model),
                ))
            })
            .child(row(
                "Credentials",
                "Kept in the macOS Keychain, under app.verso.providers (ChatGPT) and app.verso.mcp (sources).",
                div(),
            ))
    }

    fn about_tab(&self, cx: &Context<Self>) -> Div {
        let folder = self.path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let shown = folder.display().to_string();
        let update = self.update.clone();
        div()
            .flex()
            .flex_col()
            .child(row(
                "Version",
                format!("Verso {}", updater::CURRENT),
                action("release-notes", "Release notes").on_click(|_, _, cx| {
                    cx.open_url(&format!("https://github.com/Ben8t/verso/releases/tag/v{}", updater::CURRENT))
                }),
            ))
            .child(row(
                "Updates",
                match &update {
                    Some(release) => format!("Verso {} is available.", release.version),
                    None => "Verso checks for a newer release every few hours.".into(),
                },
                match update {
                    Some(release) => choice(
                        "install-update",
                        if self.updating { "Updating…".to_string() } else { format!("Update to {}", release.version) },
                        true,
                    )
                    .on_click(cx.listener(|s, _, w, cx| s.install_update(w, cx)))
                    .into_any_element(),
                    None => div().into_any_element(),
                },
            ))
            .child(row(
                "Library",
                shown,
                action("show-library", "Show in Finder").on_click(move |_, _, _| {
                    let _ = std::process::Command::new("/usr/bin/open").arg(&folder).spawn();
                }),
            ))
            .child(row(
                "Recent files",
                format!(
                    "{} file{} in File → Open Recent.",
                    self.library.recent_files.len(),
                    if self.library.recent_files.len() == 1 { "" } else { "s" }
                ),
                action("clear-recent", "Clear").on_click(cx.listener(|s, _, w, cx| s.clear_recent(&ClearRecent, w, cx))),
            ))
            .child(
                div()
                    .pt(px(28.))
                    .flex()
                    .justify_center()
                    .text_size(px(12.))
                    .text_color(rgb(MUTED))
                    .child("Made with love by\u{00a0}")
                    .child(
                        div()
                            .id("made-by")
                            .cursor_pointer()
                            .underline()
                            .text_decoration_color(rgb(RULE))
                            .hover(|s| s.text_color(rgb(INK)).text_decoration_color(rgb(INK)))
                            .child("Ben")
                            .on_click(|_, _, cx| cx.open_url("https://x.com/Ben8t")),
                    ),
            )
    }

    pub(crate) fn settings_sheet(&self, tab: SettingsTab, cx: &Context<Self>) -> impl IntoElement {
        let content = match tab {
            SettingsTab::Writing => self.writing_tab(cx),
            SettingsTab::Margin => self.margin_tab(cx),
            SettingsTab::Sources => self.sources_section(cx),
            SettingsTab::Account => self.account_tab(cx),
            SettingsTab::About => self.about_tab(cx),
        };
        let tabs = div()
            .w(px(168.))
            .flex_shrink_0()
            .bg(rgb(PANEL))
            .p(px(12.))
            .pt(px(22.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(div().px(px(10.)).pb(px(14.)).font_family(typography::READING).text_size(px(20.)).child("Settings"))
            .children(SettingsTab::ALL.into_iter().map(|t| {
                let on = t == tab;
                div()
                    .id(SharedString::from(format!("tab-{}", t.name())))
                    .px(px(10.))
                    .py(px(7.))
                    .rounded(px(RADIUS))
                    .text_size(px(13.))
                    .cursor_pointer()
                    .when(on, |this| this.bg(rgb(PAPER)).text_color(rgb(INK)).shadow_sm())
                    .when(!on, |this| this.text_color(rgb(MUTED)).hover(|s| s.bg(rgb(TINT))))
                    .child(t.name())
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.settings_tab = Some(t);
                        s.margin.message = None;
                        cx.notify();
                    }))
            }));
        div()
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0xf5f5f5d9))
            .flex()
            .justify_center()
            .items_start()
            .pt(px(70.))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    s.close_settings(cx);
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("settings")
                    .w(px(760.))
                    .max_w(relative(0.94))
                    .h(px(560.))
                    .max_h(relative(0.86))
                    .bg(rgb(PAPER))
                    .rounded(px(RADIUS + 6.))
                    .shadow_lg()
                    .overflow_hidden()
                    .flex()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(tabs)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .px(px(28.))
                                    .pt(px(24.))
                                    .pb(px(4.))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(label(tab.name()))
                                    .child(
                                        div()
                                            .id("close-settings")
                                            .cursor_pointer()
                                            .child(kbd("esc"))
                                            .on_click(cx.listener(|s, _, _, cx| s.close_settings(cx))),
                                    ),
                            )
                            .child(
                                div()
                                    .id("settings-scroll")
                                    .flex_1()
                                    .min_h_0()
                                    .overflow_y_scroll()
                                    .px(px(28.))
                                    .pb(px(24.))
                                    .child(content),
                            ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{MARGIN_PAUSES, SettingsTab};

    #[test]
    fn every_tab_has_a_name_and_the_default_pause_is_offered() {
        assert_eq!(SettingsTab::ALL.len(), 5);
        assert!(SettingsTab::ALL.iter().all(|t| !t.name().is_empty()));
        assert!(MARGIN_PAUSES.iter().any(|(ms, _)| *ms == crate::document::DEFAULT_MARGIN_PAUSE_MS));
    }
}
