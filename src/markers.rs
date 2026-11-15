use std::{ops::Range, rc::Rc};

use gpui::{prelude::*, *};
use gpui_component::input::{InputState, InputTextFragment};

use crate::document::Alternative;

pub enum MarkerSource {
    Editor(Entity<InputState>),
    Reading(TextLayout),
}

/// Alternative dot diameter and spacing, in pixels.
const DOT: f32 = 3.6;
const DOT_STEP: f32 = 6.6;

pub type MarkerClick = Rc<dyn Fn(&str, usize, &mut Window, &mut App)>;

/// Tiny alternative controls, painted after the text so they share its actual layout.
pub fn alternative_markers(
    source: MarkerSource,
    groups: Vec<Alternative>,
    selected: Range<usize>,
    on_click: MarkerClick,
) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, cx| {
            let clip = bounds.intersect(&window.content_mask().bounds);
            let mut controls = Vec::new();
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                for group in &groups {
                    let fragments = match &source {
                        MarkerSource::Editor(input) => {
                            input.read(cx).visible_text_fragments(group.range.clone())
                        }
                        MarkerSource::Reading(layout) => {
                            reading_fragments(layout, group.range.clone())
                        }
                    };
                    let active = group.range == selected;
                    let underline_color = if active {
                        rgba(0x6f6f6fcc)
                    } else {
                        rgba(0x96969699)
                    };
                    for fragment in &fragments {
                        // Close to the baseline, leaving room below for the little dots.
                        let y = fragment.baseline + fragment.descent * 0.45 + px(1.);
                        window.paint_quad(fill(
                            Bounds::new(
                                point(fragment.bounds.left(), y),
                                size(fragment.bounds.size.width, px(0.65)),
                            ),
                            underline_color,
                        ));
                    }
                    // A range that continues offscreen gets its underline, never an orphaned dot.
                    let Some(last) = fragments.last().filter(|f| f.range.end == group.range.end)
                    else {
                        continue;
                    };
                    let diameter = px(DOT);
                    let step = px(DOT_STEP);
                    let count = group.choices.len() + 1;
                    let width = step * (count.saturating_sub(1) as f32) + diameter;
                    let y = last.baseline + last.descent * 0.45 + px(5.);
                    let x = last.bounds.center().x - width / 2.;
                    let row = Bounds::new(point(x, y), size(width, diameter));
                    if !clip.contains(&row.center()) {
                        continue;
                    }
                    for dot in 0..count {
                        let dot_bounds =
                            Bounds::new(point(x + step * dot as f32, y), size(diameter, diameter));
                        let color = if dot == group.active {
                            rgba(0x7a7a7ae6)
                        } else {
                            rgba(0x969696b3)
                        };
                        let paint = if dot == group.active {
                            fill(dot_bounds, color)
                        } else {
                            fill(dot_bounds, transparent_black())
                                .border_color(color)
                                .border_widths(px(0.8))
                        };
                        window.paint_quad(paint.corner_radii(diameter / 2.));
                    }
                    controls.push((group.id.clone(), row, count));
                }
            });

            let hovered = controls
                .iter()
                .any(|(_, row, _)| row.dilate(px(3.)).contains(&window.mouse_position()));
            if hovered {
                window.set_cursor_style(CursorStyle::PointingHand, &hitbox);
            }
            let hover_rows: Vec<_> = controls.iter().map(|(_, row, _)| *row).collect();
            window.on_mouse_event(move |event: &MouseMoveEvent, _, window, _| {
                let is_hovered = clip.contains(&event.position)
                    && hover_rows
                        .iter()
                        .any(|row| row.dilate(px(3.)).contains(&event.position));
                if is_hovered != hovered {
                    window.refresh();
                }
            });
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture
                    || event.button != MouseButton::Left
                    || !clip.contains(&event.position)
                {
                    return;
                }
                for (id, row, count) in &controls {
                    if row.dilate(px(3.)).contains(&event.position) {
                        let dot = ((event.position.x - row.left() - px(DOT / 2.)) / px(DOT_STEP))
                            .round()
                            .clamp(0., (count - 1) as f32)
                            as usize;
                        on_click(id, dot, window, cx);
                        cx.stop_propagation();
                        break;
                    }
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Reading uses GPUI's shaped lines; the editable input exposes the equivalent fragments.
fn reading_fragments(layout: &TextLayout, range: Range<usize>) -> Vec<InputTextFragment> {
    let mut result = Vec::new();
    let text = layout.text();
    let mut offset = 0;
    for line in text.split('\n') {
        if range.start < offset + line.len() && range.end > offset {
            if let (Some(shaped), Some(origin)) = (
                layout.line_layout_for_index(offset),
                layout.position_for_index(offset),
            ) {
                let glyphs = &shaped.unwrapped_layout;
                let mut start = 0;
                let ends = shaped
                    .wrap_boundaries
                    .iter()
                    .map(|wrap| glyphs.runs[wrap.run_ix].glyphs[wrap.glyph_ix].index)
                    .chain([line.len()]);
                for (row, end) in ends.enumerate() {
                    let a = range.start.max(offset + start);
                    let b = range.end.min(offset + end);
                    if a < b {
                        let x0 = glyphs.x_for_index(start);
                        let left = origin.x + glyphs.x_for_index(a - offset) - x0;
                        let right = origin.x + glyphs.x_for_index(b - offset) - x0;
                        let y = origin.y + layout.line_height() * row as f32;
                        result.push(InputTextFragment {
                            range: a..b,
                            bounds: Bounds::new(
                                point(left, y),
                                size(right - left, layout.line_height()),
                            ),
                            baseline: y
                                + (layout.line_height() - glyphs.ascent - glyphs.descent) / 2.
                                + glyphs.ascent,
                            descent: glyphs.descent,
                        });
                    }
                    start = end;
                }
            }
        }
        offset += line.len() + 1;
    }
    result
}
