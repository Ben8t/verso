# Verso

A native macOS writing app built with Rust and GPUI, inspired by [Jason Fried’s Write_On](https://x.com/jasonfried/status/2105403067793584590). Explore alternative words, sentences, and paragraphs without throwing away the almost-right version.

## Run

Building from source requires macOS 13.5+, Xcode command line tools, Rust 1.95+, and Node.js 24+. GPUI uses Metal with runtime shader compilation; the separate Xcode Metal compiler download is not required.

```sh
npm ci
cargo run --locked
```

Build an optimized, self-contained app with `zsh scripts/bundle.sh`; use `zsh scripts/bundle.sh debug` for a development build. The app icon is built from `assets/app-icon.png` into all macOS sizes by `scripts/icon.swift`; the artwork depicts two quotation marks in porcelain and glass on a dark tile. The app bundles a checksum-verified official Node 24 runtime and only production npm dependencies, so running it needs no Node, Homebrew, Rust, or checkout. `VERSO_NODE` can override its bundled runtime during development.

Run `zsh scripts/package-dmg.sh` to create a compressed disk image and SHA-256 checksum in `dist`. Drag **Verso** into **Applications** and launch it there. The build targets the current Mac architecture. Signing is ad-hoc by default, with `VERSO_SIGN_IDENTITY` available for a signing identity. Apple notarization is a separate distribution step and is not included. Replacing the app preserves drafts and Keychain sign-in.

## Writing

- The draft opens by itself on warm paper, set in Newsreader with a Geist Mono interface. Drafts open on the left; alternatives and Overflow open on the right; everything else lives in **⌘K**. Right-click a passage and choose **Add alternative** or **AI suggestion** to open the alternatives panel. Selecting text, clicking dots, and cycling with arrow keys never open the panel. **Esc** dismisses panels; clicking another passage closes the alternatives panel. The text column stays in place as panels open.
- The panel quotes the passage it will change: your selection, the passage with alternatives under the caret, or else the word at the caret (without surrounding punctuation). Select a sentence or paragraph to work on it. Add a phrasing with **↩** or Return.
- Write another phrasing and press Return. Click any saved alternative to swap it into the draft; the previous wording takes its place.
- **Keep** on a take applies it and removes the other takes, clearing the underline and dots. It sits next to **Current**; click another take first to keep that one. Right-click **Keep this wording** or search “keep” in **⌘K** does the same for the passage at the caret. **⌘⌥Z** brings the takes back.
- Passages with alternatives have a fine grey underline and small dots beneath them in both editing and reading views. The filled dot marks the current wording. Click a hollow dot to swap in an alternative. With the caret inside a passage, **← / →** cycle backward/forward through its alternatives, preserving the caret's character position. Modified arrows retain normal text navigation and selection.
- Right-click **Dim / undim** fades a selected passage, or the word at the caret, without opening a panel. Use it again to restore the text. The context panel also has **dim**. Dimming preserves the text while editing, reading, and exporting.
- Editing the current wording keeps its alternatives attached. If an edit removes or crosses the whole passage, its saved wording remains accessible in Overflow.
- Switching alternatives with arrows, dots, or panel choices keeps the editor viewport and caret in place.
- **Stash** moves a selected passage beside the draft. **Return to draft** appends it at the end.
- Right-click **Move to Overflow** moves the selection there directly. **⌘K** opens a searchable command palette for writing actions, files, views, and the Lab. Type to filter, use ↑/↓ (or Tab/Shift-Tab) to choose, and press Return to run. Escape or clicking outside closes it and restores focus. Your passage selection is preserved.
- Choose **Newsreader** (the default), **Geist Sans**, **Geist Serif**, or **Menlo** from **Writing → Font** or search “font” in **⌘K**. The choice applies to titles, editing, and reading, and is remembered across drafts and restarts. Libraries from before the Newsreader house style switch to it once; a later choice sticks. Newsreader titles use its 72pt display cut. Fonts are bundled for offline use; their SIL Open Font Licenses ([Geist](assets/fonts/LICENSE.txt), [Newsreader](assets/fonts/Newsreader-LICENSE.txt)) ship with the app.
- **Read** in the status bar switches to a preview. **Overflow** appears there only when something has been set aside. Click the file name at the top to open the draft list. **⌘K Commands** opens the palette.
- **Copy ↗** copies the title and draft as Markdown. You can paste existing text into any draft.
- **File → Open Text or Markdown** opens a local file and remembers its location. **⌘S** saves back to that file. **Save As…** (**⌘⇧S**) chooses a new location; an unsaved draft asks for a location on its first save. The filename appears above the draft, with **•** while file edits are unsaved. Text files stay plain text; existing Markdown headings, line endings, and UTF-8 BOMs are preserved. If another app changes the file, Save asks you to use Save As instead of overwriting it. **Export Markdown…** saves a separate copy.
- Drafts, alternatives, dimmed passages, and the stash autosave locally.

| Shortcut | Action |
| --- | --- |
| ⌘N | New draft |
| ⌘S | Save to the current file (choose a location on first save) |
| ⌘O | Import text or Markdown |
| ⌘K | Open the command palette |
| ⌘+ / ⌘− / ⌘0 | Zoom writing text in / out / back to 100% (remembered) |
| ⌘⇧S | Save As… |
| ⌘Return | Suggest alternatives |
| ⌘⇧R | Read/edit |
| ⌘⌥Z | Undo a writing action |
| ⌘Z / ⌘⇧Z | Native text undo/redo |

## Writing partner

Markdown drafts keep their source editable with bold, italic, code, heading, and link styling. **read** renders headings, clickable web/email links, bullet and numbered lists, nested lists, task lists, emphasis, strikethrough, code blocks, blockquotes, and dividers. Reference links work too. Images are shown as linked alt text. Alternative dots, dimmed passages, and Lab highlights map back to the Markdown source, including Unicode and escaped text. `.txt` files keep their plain text view; saved Markdown remains source text.

The **LAB** button opens a compact floating menu with six checks: punctuation and typos, weak sentences, long sentences, convoluted sentences, words that clash with the tone, and hedges/filler. Click a marking check to highlight passages directly in the draft; the menu closes to reveal the text. Click the same check again to hide or show its saved highlights without another AI request. Checks work independently, with a checkmark for visible results and a hollow circle for hidden results. Use **×** beside a check to remove its results, **Remove all highlights** to clear every check, or right-click a passage and choose **Remove highlight**. Editing a marked passage removes its obsolete mark. Highlight visibility persists across restarts and trim versions.

Punctuation and typo corrections are previewed in the Lab before **Apply corrections**. The five trim controls keep an **Original** and approximately **10%**, **20%**, **30%**, or **50%** shorter versions. Saved versions, including their independent edits and annotations, survive restarting. Switching to Original restores its alternative wording and dimmed passages. Lab checks use separate durable conversations and never open the alternatives panel. If the draft changes during a request, stale marks are rejected and returned revisions are saved in Overflow.

Choose **Sign in with ChatGPT**. Pi’s `openai-codex` provider performs browser OAuth using your ChatGPT subscription and automatically refreshes credentials. Verso stores its own credentials in macOS Keychain under `app.verso.providers`; it does not read another app’s auth files. API keys are not required. **Sign out** deletes Verso’s credential.

The provider’s model catalog supplies the default model; set `VERSO_MODEL` to select another catalog model. Provider availability and subscription limits still apply. A model catalog entry does not guarantee account access. The integration uses Pi’s existing Codex subscription provider, which Pi labels legacy; a distributed product should migrate to the newer [Sign in with ChatGPT integration](https://developers.openai.com/siwc/token-sharing-open-source/codex-app-server).

Pi Durable owns inference, transcripts, retries, cancellation, and recovery. Each draft gets a SQLite conversation. A request ID and its source selection are saved before submission, so reopening Verso can reattach to the same submission. If the draft changes while a suggestion is running, the returned suggestions go to the stash instead of replacing text. AI suggestions are always reviewed before use. No filesystem or shell tools are exposed to the writing agent.

Live OAuth and paid inference require your account and are not exercised by automated tests.

## Storage and architecture

`~/Library/Application Support/Verso/library.json` contains the writing library. Saves write and sync a temporary file, then rename it over the library. An unreadable or unsupported library is preserved and autosaving is disabled, with an error in the status bar. `agent-<draft-id>.sqlite` files contain Pi Durable transcripts. A file lock prevents two app instances writing simultaneously.

Set `VERSO_DATA_DIR` to use an isolated library (useful for development). Draft text supplied to the AI provider leaves the Mac only when you ask for suggestions.

- `src/document.rs`: writing model, UTF-16/UTF-8 selection conversion, anchor adjustment, swaps, storage.
- `src/main.rs`: native GPUI workspace and editing interactions.
- `src/workspace.rs`: quiet writing canvas and contextual panels.
- `src/markers.rs`: glyph-aligned underlines and interactive alternative dots.
- `src/lab.rs`: floating Lab menu, writing checks, revision previews, and trim controls.
- `src/files.rs`, `src/file_actions.rs`: local file bindings, native Open/Save/Save As, atomic writes, and external-change detection.
- `src/markdown_support.rs`, `src/markdown_view.rs`: Markdown parsing, source mapping, formatting, and reading view.
- `src/agent.rs`: child-process JSON-lines transport.
- `agent/main.ts`: subscription OAuth, Keychain credential store, request routing.
- `agent/runtime.ts`: Pi Durable harness and SQLite persistence.

```sh
cargo test --locked
npm ci
npm run check
npm test
```

Tests cover Markdown parsing and source mapping, Unicode anchors, editable alternative slots, alternative swaps, stale selections, dimmed passages, local file saving, provider-output validation, SQLite reopen/idempotent inference, and recovery after killing a process during inference using Pi’s faux provider. Apple notarization is not implemented.

Primary integration references: [GPUI](https://www.gpui.rs/), [Pi Durable](https://github.com/earendil-works/pi/tree/main/packages/durable), [Pi model/auth APIs](https://github.com/earendil-works/pi/tree/main/packages/ai), [OpenAI authentication](https://learn.chatgpt.com/docs/app-server#auth-endpoints).
