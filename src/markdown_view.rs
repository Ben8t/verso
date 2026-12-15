use crate::*;
use markdown_support::{Block, Format, Kind};

/// Draft title size: a large display cut for Newsreader, quieter for the other faces.
pub(crate) fn title_size(font: typography::WritingFont) -> f32 {
    match font {
        typography::WritingFont::Newsreader => 40.,
        typography::WritingFont::Menlo => 22.,
        _ => 32.,
    }
}

fn style(format: Format) -> HighlightStyle {
    HighlightStyle {
        font_weight: format.bold.then_some(FontWeight::BOLD),
        font_style: format.italic.then_some(FontStyle::Italic),
        strikethrough: format.strike.then_some(StrikethroughStyle {
            thickness: px(1.),
            color: None,
        }),
        background_color: format.code.then(|| rgb(TINT).into()),
        color: if format.muted {
            Some(rgb(MUTED).into())
        } else if format.link {
            Some(rgb(INK).into())
        } else {
            None
        },
        underline: format.link.then(|| UnderlineStyle {
            thickness: px(1.),
            color: Some(rgb(SIGNAL).into()),
            wavy: false,
        }),
        ..Default::default()
    }
}
fn merge(into: &mut HighlightStyle, other: HighlightStyle) {
    if other.color.is_some() {
        into.color = other.color;
    }
    if other.font_weight.is_some() {
        into.font_weight = other.font_weight;
    }
    if other.font_style.is_some() {
        into.font_style = other.font_style;
    }
    if other.background_color.is_some() {
        into.background_color = other.background_color;
    }
    if other.underline.is_some() {
        into.underline = other.underline;
    }
    if other.strikethrough.is_some() {
        into.strikethrough = other.strikethrough;
    }
    if other.fade_out.is_some() {
        into.fade_out = other.fade_out;
    }
}
fn combine(
    len: usize,
    spans: Vec<(Range<usize>, HighlightStyle)>,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut bounds = vec![0, len];
    for (range, _) in &spans {
        if range.start < range.end && range.end <= len {
            bounds.extend([range.start, range.end]);
        }
    }
    bounds.sort_unstable();
    bounds.dedup();
    bounds
        .windows(2)
        .filter_map(|pair| {
            let mut result = HighlightStyle::default();
            for (range, style) in &spans {
                if range.start <= pair[0] && range.end >= pair[1] {
                    merge(&mut result, *style);
                }
            }
            (result != HighlightStyle::default()).then_some((pair[0]..pair[1], result))
        })
        .collect()
}

impl Verso {
    pub(crate) fn markdown_title(&self) -> impl IntoElement {
        let parsed = markdown_support::MarkdownDocument::parse(&self.library.draft().title);
        let block = parsed.blocks.first();
        let text = block
            .map(|b| b.text.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Untitled".into());
        let formats = block
            .map(|b| {
                b.formats
                    .iter()
                    .map(|(r, f)| (r.clone(), style(*f)))
                    .collect()
            })
            .unwrap_or_default();
        let links: Vec<_> = block
            .map(|b| {
                b.links
                    .iter()
                    .filter(|(_, url)| markdown_support::safe_url(url))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let ranges = links.iter().map(|(r, _)| r.clone()).collect();
        let font = self.library.writing_font;
        div()
            .mb(px(34.))
            .font_family(font.display())
            .text_size(px(title_size(font) * self.library.text_scale))
            .line_height(relative(1.05))
            .font_weight(FontWeight::MEDIUM)
            .child(
                InteractiveText::new(
                    "markdown-title",
                    StyledText::new(text.clone()).with_highlights(combine(text.len(), formats)),
                )
                .on_click(ranges, move |index, _, cx| {
                    if let Some((_, url)) = links.get(index) {
                        cx.open_url(url);
                    }
                }),
            )
    }
    pub(crate) fn markdown_enabled(&self) -> bool {
        self.library
            .draft()
            .source_file
            .as_ref()
            .is_none_or(|file| file.is_markdown())
    }
    pub(crate) fn text_highlights(&self) -> Vec<(Range<usize>, HighlightStyle)> {
        if !self.markdown_enabled() {
            return self.annotation_highlights();
        }
        let mut spans: Vec<_> = self
            .markdown
            .editor_formats
            .iter()
            .map(|(r, f)| (r.clone(), style(*f)))
            .collect();
        spans.extend(self.annotation_highlights());
        combine(self.library.draft().text.len(), spans)
    }
    fn markdown_markers(
        &self,
        index: usize,
        block: &Block,
        layout: TextLayout,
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
            .filter_map(|a| {
                let mut range = block.project(a.range.clone())?;
                let last = self
                    .markdown
                    .blocks
                    .iter()
                    .rposition(|b| b.project(a.range.clone()).is_some());
                if last != Some(index) {
                    range.end = block.text.len() + 1;
                }
                let mut group = a.clone();
                group.range = range;
                Some(group)
            })
            .collect();
        let selected = block.project(self.selected.clone()).unwrap_or(0..0);
        let view = cx.entity().downgrade();
        markers::alternative_markers(
            markers::MarkerSource::Reading(layout),
            groups,
            selected,
            std::rc::Rc::new(move |id, dot, window, cx| {
                let _ = view.update(cx, |this, cx| this.choose_slot(id, dot, window, cx));
            }),
        )
    }
    pub(crate) fn markdown_reading_view(&self, cx: &Context<Self>) -> impl IntoElement {
        let annotations = self.annotation_highlights();
        div()
            .id("markdown-reading-scroll")
            .size_full()
            .overflow_x_hidden()
            .overflow_y_scroll()
            .font_family(self.library.writing_font.family())
            .text_size(px(self.text_size()))
            .line_height(relative(self.library.writing_font.leading()))
            .child(
                div().w_full().min_w_0().flex().flex_col().children(
                    self.markdown
                        .blocks
                        .iter()
                        .enumerate()
                        .map(|(index, block)| {
                            if block.kind == Kind::Rule {
                                return div()
                                    .my_4()
                                    .w(px(48.))
                                    .border_t_1()
                                    .border_color(rgb(RULE))
                                    .into_any_element();
                            }
                            let mut highlights: Vec<_> = block
                                .formats
                                .iter()
                                .map(|(r, f)| (r.clone(), style(*f)))
                                .collect();
                            highlights.extend(annotations.iter().filter_map(|(range, style)| {
                                block.project(range.clone()).map(|r| (r, *style))
                            }));
                            let text = StyledText::new(block.text.clone())
                                .with_highlights(combine(block.text.len(), highlights));
                            let layout = text.layout().clone();
                            let links: Vec<_> = block
                                .links
                                .iter()
                                .filter(|(_, url)| markdown_support::safe_url(url))
                                .cloned()
                                .collect();
                            let ranges = links.iter().map(|(r, _)| r.clone()).collect();
                            let text = InteractiveText::new(("markdown-text", index), text)
                                .on_click(ranges, move |link, _, cx| {
                                    if let Some((_, url)) = links.get(link) {
                                        cx.open_url(url);
                                    }
                                });
                            let body = self.text_size();
                            let size = match block.kind {
                                Kind::Heading(1) => body * 1.6,
                                Kind::Heading(2) => body * 1.35,
                                Kind::Heading(3) => body * 1.18,
                                Kind::Heading(_) => body * 1.05,
                                Kind::Code | Kind::TableRow => 14. * self.library.text_scale,
                                _ => body,
                            };
                            div()
                                .id(("markdown-block", index))
                                .w_full()
                                .min_w_0()
                                .flex()
                                .gap_2()
                                .ml(px(block.depth.saturating_sub(1) as f32 * 22.))
                                .mb(px(if block.depth > 0 || block.kind == Kind::TableRow {
                                    4.
                                } else {
                                    20.
                                }))
                                .text_size(px(size))
                                .when(block.quote, |this| {
                                    this.border_l_2().border_color(rgb(RULE)).pl_3().italic()
                                })
                                .when(block.depth > 0, |this| {
                                    this.child(
                                        div()
                                            .w(px(26.))
                                            .flex_shrink_0()
                                            .text_color(rgb(MUTED))
                                            .child(block.marker.clone().unwrap_or_default()),
                                    )
                                })
                                .child(
                                    div()
                                        .min_w_0()
                                        .flex_1()
                                        .relative()
                                        .when(matches!(block.kind, Kind::Heading(_)), |this| {
                                            this.font_weight(FontWeight::MEDIUM)
                                                .line_height(relative(1.25))
                                        })
                                        .when(block.kind == Kind::Code, |this| {
                                            this.font_family(typography::INTERFACE)
                                                .bg(rgb(PANEL))
                                                .border_1()
                                                .border_color(rgb(LINE))
                                                .rounded_md()
                                                .px_3()
                                                .py_2()
                                        })
                                        .when(block.kind == Kind::TableRow, |this| {
                                            this.border_b_1().border_color(rgb(LINE)).py_1()
                                        })
                                        .child(text)
                                        .child(self.markdown_markers(index, block, layout, cx)),
                                )
                                .into_any_element()
                        }),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{combine, style};
    use crate::markdown_support::Format;
    use gpui::{FontStyle, FontWeight, HighlightStyle, rgb};
    #[test]
    fn nested_formatting_and_lab_annotations_combine_without_losing_styles() {
        let spans = vec![
            (
                0..10,
                style(Format {
                    bold: true,
                    ..Default::default()
                }),
            ),
            (
                2..8,
                style(Format {
                    italic: true,
                    link: true,
                    ..Default::default()
                }),
            ),
            (
                4..6,
                HighlightStyle {
                    background_color: Some(rgb(0xe2e2e2).into()),
                    ..Default::default()
                },
            ),
        ];
        let styles = combine(10, spans);
        let middle = styles.iter().find(|(r, _)| r == &(4..6)).unwrap().1;
        assert_eq!(middle.font_weight, Some(FontWeight::BOLD));
        assert_eq!(middle.font_style, Some(FontStyle::Italic));
        assert!(middle.underline.is_some() && middle.background_color.is_some());
    }
}
