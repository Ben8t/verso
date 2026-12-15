<p align="center">
  <img src="assets/app-icon.png" width="160" alt="Verso app icon">
</p>

# Verso

A native macOS writing app built with Rust and GPUI, inspired by [Jason Fried’s Write_On](https://x.com/jasonfried/status/2105403067793584590). Explore alternative words, sentences, and paragraphs without throwing away the almost-right version.

## Install

Download the latest `.dmg` from [Releases](https://github.com/Ben8t/verso/releases), drag **Verso** into **Applications**, and launch it. When a newer release is out, an **Update to x.y.z** button appears at the bottom left. It downloads the release, checks its SHA-256 and code signature, replaces the app, and relaunches. Drafts and sign-in are kept.

## Build

Requires macOS 13.5+, Xcode command line tools, Rust 1.95+, and Node.js 24+.

```sh
npm ci
cargo run --locked            # development
zsh scripts/bundle.sh         # self-contained dist/Verso.app (bundles Node 24)
zsh scripts/package-dmg.sh    # dist/Verso-<version>-<arch>.dmg + .sha256
```

Signing is ad-hoc unless `VERSO_SIGN_IDENTITY` is set. Notarization is not included. To publish an update, attach the `.dmg` and its `.sha256` to a GitHub release tagged `v<version>`.

## Writing

- Right-click a passage for **Add alternative**, **AI suggestion**, **Keep this wording**, **Dim / undim**, **Move to Overflow**, or **Remove highlight**. Everything else is in **⌘K**.
- Passages with alternatives get a grey underline and dots. Click a dot, or use **← / →** with the caret inside, to swap wordings. **Keep** applies one take and drops the rest. **⌥⌘Z** undoes any writing action.
- **Overflow** holds passages set aside and alternatives whose passage was removed. **Clear Overflow** in ⌘K empties it.
- **View → Page Width** sets the column (Narrow, Medium, Wide, Full width). **Writing → Font** switches between Newsreader, Geist Sans, Geist Serif, and Menlo. Both are remembered.
- **File → Open Recent** lists the last ten files. **⌘S** saves back to the opened file, preserving Markdown headings, line endings, and BOMs. If another app changed the file, Save asks you to use Save As instead.
- **Read** shows a Markdown preview. Alternatives, dimmed passages, and Lab highlights map back to the source.

| Shortcut | Action |
| --- | --- |
| ⌘K | Command palette |
| ⌘N / ⌘O / ⌘S / ⌘⇧S | New draft / Open / Save / Save As |
| ⌘Return | Suggest alternatives |
| ⌘⇧R | Read / edit |
| ⌘+ / ⌘− / ⌘0 | Zoom |
| ⌘⌥Z | Undo a writing action |

## Writing partner and Lab

Choose **Sign in with ChatGPT** (⌘K). Pi’s `openai-codex` provider signs in through the browser with your ChatGPT subscription; credentials live in the macOS Keychain under `app.verso.providers`. No API key is needed. Set `VERSO_MODEL` to pick another catalog model.

The Lab is in ⌘K:

- Five marking checks (weakest, long, convoluted sentences; off-tone words; hedges and filler) highlight passages. Run a check again to hide or show its highlights.
- **Fix punctuation and typos** and four trims (~10%, ~20%, ~30%, ~50%) rewrite the draft as it is now. **⌥⌘Z** restores the previous text.

Pi Durable handles inference, retries, and recovery, with one SQLite conversation per draft. If the draft changes during a request, results go to Overflow instead of replacing text. The agent has no filesystem or shell tools. Draft text leaves the Mac only when you ask for AI help.

## Storage and code

The library is `~/Library/Application Support/Verso/library.json`, written atomically and locked against a second instance. Set `VERSO_DATA_DIR` for an isolated library.

- `src/document.rs`: writing model, anchors, storage
- `src/main.rs`, `src/workspace.rs`: GPUI app, menus, canvas, panels
- `src/command_palette.rs`, `src/lab.rs`: ⌘K and Lab requests
- `src/files.rs`, `src/file_actions.rs`: Open, Save, recent files
- `src/markdown_support.rs`, `src/markdown_view.rs`: Markdown mapping and reading view
- `src/updater.rs`: release check and in-place update
- `agent/`: OAuth, Keychain, and the Pi Durable runtime

```sh
cargo test --locked && npm run check && npm test
```

Fonts are bundled under the SIL Open Font License ([Geist](assets/fonts/LICENSE.txt), [Newsreader](assets/fonts/Newsreader-LICENSE.txt)).
