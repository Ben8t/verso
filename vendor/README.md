`gpui-component/` is the source of gpui-component 0.5.1 from crates.io (Apache-2.0).
Verso carries additive extensions in `src/input/state.rs` and `src/input/element.rs`:

- `InputTextFragment` and `InputState::visible_text_fragments` expose the painted
  glyph geometry for a UTF-8 text range, including soft wrapping and scrolling.
- `InputState::set_text_highlights` styles plain text ranges without changing
  the input's text, selection, IME composition, or undo history. Verso uses it
  to dim passages while writing.
- `InputState::context_menu_action` adds application commands before the standard
  editing commands, retaining native right-click selection and action dispatch.
- `show_context_menu` opens that menu at the caret with keyboard focus, retaining
  selected text. `context_menu_is_open` lets application key interceptors defer to it.
- Plain editor text paints GPUI decoration backgrounds before selection and
  glyphs, so Lab highlights fill the actual wrapped passages while typing.

The editor, IME handling, text selection, and undo implementation remain upstream.
Verso paints its own alternative markers using this geometry in `src/markers.rs`.
