# Handoff: Margin, and MCP sources in Verso

Status: in progress on branch `margin`. Replaces the earlier "Related panel" design, which searched sources without a model.

## 1. Goal

While the writer types, a **Margin** panel on the right shows, without being asked:

- **Editorial notes**: a one-line gist of the argument, and 2–4 short notes tied to paragraphs (§1, §2…): questions, challenges, concrete suggestions.
- **From your sources**: up to 5 items (blog posts, tickets, pages…) found in the MCP servers the writer connected, each with a link when there is one, a short snippet and why it relates.

The writer connects **any** MCP server: local (a command) or remote (a URL, with OAuth sign-in). Margin is powered by the Pi harness already in Verso, with its own faster model.

The first real source is the writer's reading library: a remote MCP server behind OAuth.

### Out of scope for v1
- Writing to sources. Only read tools are ever exposed.
- MCP prompts, sampling, elicitation, resources.
- Editing a per-source "Use for" hint in the UI (it is read from `mcp.json`; see §6).
- Margin on several paragraphs at once, or history of past notes.

## 2. Verso today (facts the design builds on)

- **Rust/GPUI app** (`src/`). Right-hand panels are 300 px (`SIDE_PANEL` in `src/workspace.rs`): Alternatives (`context_panel`) and Overflow (`stash_panel`) share one slot today. Drafts sit on the left.
- **Node helper** (`agent/main.ts`), started by `src/agent.rs`. One JSON object per line: requests `{id, method, ...}`, replies `{id, result}` / `{id, error}`, events `{event, ...}`. Rust polls events every 120 ms in `Verso::poll`.
- **One writing request at a time**: a `generating` flag guards `suggest`/`lab`. Margin must not take that lock.
- **ChatGPT sign-in** through Pi (`@earendil-works/pi-ai`, provider `openai-codex`), credentials in Keychain (`app.verso.providers`) via `/usr/bin/security`.
- **Preferences** (font, page width) live in `library.json` and are changed from ⌘K. There is no settings window.
- **Model catalog** (`openai-codex`): `gpt-5.6-luna`, `gpt-6-luna`, `gpt-5.6-sol`, `gpt-5.6-terra`, `gpt-6-astra`, `gpt-6-sol`, `gpt-6.1-sol`, `gpt-6.1-terra`. Note: `main.ts` prefers `gpt-5.4`, which is no longer listed, so writing requests fall back to the first entry.
- **Packaging**: `scripts/bundle.sh` copies helper files by name and installs production deps.

## 3. Principles

1. **Quiet.** Margin never takes focus and never moves the text column while it updates. Old notes stay, dimmed, until new ones arrive.
2. **Off until turned on.** Margin is closed by default. While it is closed, nothing is sent anywhere. Once open, the draft goes to the Margin model, and the model may query the sources marked *Use in Margin*.
3. **Any MCP server, no per-server code.** Verso never interprets a server. The model reads each server's own tool descriptions and decides which, if any, to call. Output is one generic shape.
4. **The writing never waits.** Runs are debounced, cancellable and time-boxed. A broken source shows its state in settings, never a modal.
5. **Secrets only in Keychain.** OAuth tokens and client registrations never go to `mcp.json`, logs or Rust.
6. **No invented sources.** An item is shown only if its URL or title appeared in a tool result during that run.

## 4. User experience

### Three right-hand panels
- **Margin** is pinned to the window's right edge. Toggle with ⌘⇧M, ⌘K "Toggle Margin", or the status-bar "Margin" pill. Its open state is remembered.
- **Alternatives** and **Overflow** open to the left of Margin when Margin is open (to the right edge otherwise), one at a time as today.
- The page's right padding is the total width of open panels. When the window is too narrow for both (under 1,240 px), Alternatives/Overflow float over Margin instead of squeezing the page.
- Esc closes Alternatives, Overflow and Drafts, not Margin.

### Margin panel
- Header: `MARGIN`, a quiet "reading…" while a run is in flight, and a ⚙ button for Margin settings.
- Gist: one italic line.
- Notes: each with its paragraph label (§2) and a mark: `?` question, `→` suggestion.
- **From your sources**: title (a link when there is a URL), source name and meta, a 2–3 line snippet, and the "why" in muted text.
- Empty states:
  - not signed in to ChatGPT → "Sign in with ChatGPT to use Margin" with the sign-in action
  - draft too short → "Keep writing…"
  - no sources → the notes still work; the sources section says "Connect a source" (opens settings)
- Error from the last run: one muted line with "Retry".

### When Margin runs
- 1.8 s after the last edit, if the text changed since the last run and the paragraph at the caret has at least 6 words.
- A newer run cancels the one in flight.
- ⌘K "Refresh Margin" runs it now.

### Margin settings (sheet, ⌘K "Margin settings…" or ⚙)
- **Model**: the catalog as a list, current one checked. Default `gpt-6-luna`. If `VERSO_MARGIN_MODEL` is set, it wins and the sheet says so.
- **Sources**, one row each:
  - name, status dot (connected / connecting / needs sign-in / error / off), "Local" or the URL's host, tool count
  - **Use in Margin** toggle
  - **Sign in** / **Sign out** for OAuth servers
  - error detail on a second line
  - **Remove** (also deletes its Keychain items)
- **Add source**: one field, "Paste a server URL or a command". `http(s)://…` → remote; anything else → local command (split on spaces, quotes respected).
- **Import from Claude**: lists servers from Claude Desktop (`~/Library/Application Support/Claude/claude_desktop_config.json`) and Claude Code (`~/.claude.json`, top-level and per-project) that aren't already present; one click imports each, off by default.
- **Open mcp.json** for advanced edits (headers, env, hint).

### ⌘K
Toggle Margin (⌘⇧M) · Refresh Margin · Margin settings…

## 5. Why any MCP server works

- Every connected, enabled server's **read** tools are given to the Pi model as tools named `mcp__<server>__<tool>`, with the server's own description and input schema. The server's `instructions` (from the MCP handshake) and the optional `hint` go into the prompt, labelled with the server name.
- The model decides what to call, with at most **3 tool calls per run**. A server unrelated to the paragraph is simply not called.
- Output is generic: `item = { title, url?, why, source }`. A blog post, a ticket and a page all fit.
- **Write tools are never exposed**: a tool is dropped if `annotations.destructiveHint` is true, or if it is not marked `readOnlyHint: true` and its name contains a write verb (`create update delete remove write save upsert send post put patch insert add set move archive`). A server left with no read tools shows "Margin can't use this server: no read tools".

## 6. Configuration: `<data dir>/mcp.json`

Owned by the helper, written atomically. Claude Desktop shape plus a `verso` block, so entries can be copied between apps:

```json
{
  "mcpServers": {
    "reading": {
      "type": "http",
      "url": "https://example.com/mcp",
      "verso": { "id": "8f3c…", "enabled": true, "hint": "my reading notes; search when I make a claim" }
    },
    "notes": {
      "command": "npx",
      "args": ["-y", "some-mcp"],
      "env": { "NOTES_DIR": "/Users/me/notes" },
      "verso": { "id": "2b91…", "enabled": false }
    }
  }
}
```

- `verso.id` is a UUID, stable across renames: the Keychain account key.
- `headers` is supported for servers that use a fixed token instead of OAuth.
- Unknown fields are kept when rewriting. A file that cannot be parsed is left untouched; settings show the error and refuse to save.

The Margin model is a writing preference: `margin_model` in `library.json`, with `margin_open`.

## 7. Helper (`agent/`)

| File | Responsibility |
|---|---|
| `agent/mcp/keychain.ts` | Keychain store over `/usr/bin/security` (service `app.verso.mcp`), plus an in-memory store for tests |
| `agent/mcp/config.ts` | Load, validate, atomically save `mcp.json`; import candidates from Claude configs; parse "Add source" input |
| `agent/mcp/oauth.ts` | `OAuthClientProvider` per server; loopback sign-in |
| `agent/mcp/manager.ts` | One SDK `Client` per enabled server; connect, list and filter tools, call, reconnect with backoff, status |
| `agent/margin.ts` | The Margin run: Pi harness, MCP tools as Pi tools, prompt, output parsing and source checking |

### Protocol additions

Requests (all replied `{id, result}` / `{id, error}`):

| method | params | result |
|---|---|---|
| `sources.list` | — | `{servers, models, defaultModel, envModel?, configError?}` |
| `sources.add` | `{input}` (URL or command) | `{server}` |
| `sources.update` | `{serverId, enabled?}` | `{server}` |
| `sources.remove` | `{serverId}` | `{}` |
| `sources.sign_in` | `{serverId}` | `{}` once signed in (cancellable, 5 min timeout) |
| `sources.sign_out` | `{serverId}` | `{}` |
| `sources.reload` | — | `{}` (re-reads `mcp.json`, reconnects) |
| `sources.import_candidates` | — | `{candidates: [{key, name, origin, transport, detail}]}` |
| `sources.import` | `{key}` | `{server}` |
| `margin` | `{requestId, text, paragraph, model?}` | `{gist, notes, items}` |
| `margin.cancel` | — | `{}` |

Event: `sources` `{servers: ServerView[]}` on every status change.

```ts
type ServerView = {
  id: string; name: string; transport: "stdio" | "http"; where: string; // host, or "Local"
  enabled: boolean; status: "off" | "connecting" | "connected" | "needs_sign_in" | "error";
  detail?: string; oauth: boolean; tools: string[]; readTools: number;
}
type MarginResult = {
  gist: string;
  notes: { paragraph: number; kind: "question" | "suggestion"; text: string }[];
  items: { title: string; url?: string; why: string; source: string; meta?: string }[];
}
```

### The Margin run
- One in-memory Pi harness per run (`MemoryStorage`), so history never grows and nothing is written to disk. The conversation has the MCP tools installed as one extension, `maxTurns: 4`, and a tool-call budget of 3 enforced in the tools themselves (a 4th call returns "budget used, answer now").
- Each tool call: 8 s timeout, the run's abort signal, result text capped at 12,000 characters (text content plus `structuredContent` as JSON).
- Input: the draft (capped at 40,000 characters, paragraphs numbered), the caret paragraph number, and the servers available with their instructions/hints.
- Output is parsed as JSON and validated: at most 4 notes, 5 items; paragraph numbers in range; each item's URL or title must appear in the collected tool output, else it is dropped; URLs must be http(s).
- Margin does not touch `generating`. A new `margin` request aborts the previous run, which replies with an error `"cancelled"` that Rust ignores.
- Model: `VERSO_MARGIN_MODEL` > request `model` (the library setting) > `gpt-6-luna` > first `luna` in the catalog > the writing model.

### Connections
- **Local**: `StdioClientTransport` with `env` = login-shell PATH (resolved once via `$SHELL -ilc`, 2 s timeout) + HOME + the server's env. Children close with the helper.
- **Remote**: `StreamableHTTPClientTransport(url, {authProvider, requestInit: {headers}})`. No SSE fallback in v1.
- Connect at startup and after changes; timeouts: connect 10 s. Reconnect after errors: 5 s, 30 s, then every 5 min.
- Re-list tools on `notifications/tools/list_changed`.

### OAuth
- The SDK's `auth()` does discovery (protected-resource and authorization-server metadata), dynamic client registration, PKCE S256 and the `resource` parameter.
- Provider: `redirectUrl` = `http://127.0.0.1:<port>/callback` of the loopback server of the current sign-in; public client (`token_endpoint_auth_method: "none"`). Client info and tokens in Keychain (`<id>:client`, `<id>:tokens`); PKCE verifier and state in memory.
- **Outside of a sign-in, `redirectToAuthorization` never opens a browser**: it marks the server `needs_sign_in`.
- Sign-in: start the loopback server on `127.0.0.1:0`; if the stored client registration doesn't list this redirect URL, drop it and register again; `auth()` emits `auth_url` (Rust opens it); the callback checks `state`, answers with a small page, and the code is exchanged with `auth(..., {authorizationCode})`. The loopback server closes after one valid callback, on cancel, or after 5 minutes.
- A 401 after refresh → `needs_sign_in`. Sign out deletes tokens and keeps the client registration; Remove deletes both.

## 8. Rust side
- `Library`: `margin_open: bool`, `margin_model: Option<String>`.
- `Verso`: Margin result state, `margin_inflight`, `margin_dirty_at`, `margin_last_text`, `sources`, `models`, `settings_open`, and an input for "Add source".
- Debounce runs in the existing 120 ms poll loop.
- Rendering: `margin_panel` and the panel layout in `src/workspace.rs`; `margin_settings` sheet in `src/margin.rs`, following the command palette's overlay.
- Paragraph at caret: paragraphs split on blank lines; number = index among non-empty ones, 1-based.

## 9. Privacy and README
- README: "While Margin is open, your draft is sent to the Margin model, and the model may search the sources you marked *Use in Margin*. Close Margin and nothing is sent."
- Remote sources only receive what the model puts in a tool call (usually a few keywords), never the whole draft by default.

## 10. Tests
- **Helper** (`npm test`): config round trip keeping unknown fields; broken file untouched; add-source parsing; Claude import; write-tool filter; manager against an in-memory MCP server (connect, list, call, timeout); a stdio fixture server (spawn and close); OAuth against a fake authorization server and protected MCP endpoint (sign-in, token used, refresh, state mismatch rejected, no browser outside sign-in); Margin with Pi's faux provider (tool call reaches the server, invented items dropped, budget enforced, cancel).
- **Rust** (`cargo test`): paragraph at caret; debounce decision; parsing of `margin` results and `sources` events; panel offsets.

## 11. Milestones
1. MCP client + OAuth in the helper, tested from the terminal.
2. Margin run in Pi, tested with the faux provider.
3. Margin panel and the three-panel layout.
4. Margin settings sheet, ⌘K, model setting.
5. Bundling, README, a bundled-app check.

## 12. Follow-ups
- Move Keychain writes off the command line (`security -w <json>` is briefly visible to other processes; same as ChatGPT credentials today).
- Deferred tools / tool search when many servers are connected (Pi supports it).
- Editable "Use for" hint in settings.
- Fix the writing model default (`gpt-5.4` is gone from the catalog).
