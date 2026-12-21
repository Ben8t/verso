import { createServer, type Server } from "node:http";
import { randomBytes, timingSafeEqual } from "node:crypto";
import { auth, type OAuthClientProvider } from "@modelcontextprotocol/sdk/client/auth.js";
import type { OAuthClientInformationMixed, OAuthClientMetadata, OAuthTokens } from "@modelcontextprotocol/sdk/shared/auth.js";
import type { SecretStore } from "./keychain.ts";

type FetchLike = (input: string | URL, init?: RequestInit) => Promise<Response>;

/**
 * OAuth for one remote source. Tokens and the client registration live in the secret store; the PKCE verifier and
 * state only in memory. Outside of `signIn`, it never sends the writer to a browser: it only records that sign-in is
 * needed.
 */
export class SourceAuth implements OAuthClientProvider {
  /** Set when the server asked for authorization outside of a sign-in. */
  needsSignIn = false;
  private port: number | undefined;
  private stateValue: string | undefined;
  private verifier: string | undefined;
  private discovery: unknown;
  private openUrl: ((url: URL) => void) | undefined;

  readonly serverId: string;
  private readonly secrets: SecretStore;
  constructor(serverId: string, secrets: SecretStore) { this.serverId = serverId; this.secrets = secrets; }

  get redirectUrl() { return `http://127.0.0.1${this.port ? `:${this.port}` : ""}/callback`; }
  get clientMetadata(): OAuthClientMetadata {
    return { client_name: "Verso", redirect_uris: [this.redirectUrl], grant_types: ["authorization_code", "refresh_token"], response_types: ["code"], token_endpoint_auth_method: "none" };
  }
  state() { return this.stateValue ??= randomBytes(32).toString("base64url"); }
  async clientInformation() { return await this.secrets.read(`${this.serverId}:client`) as OAuthClientInformationMixed | undefined; }
  async saveClientInformation(info: OAuthClientInformationMixed) { await this.secrets.write(`${this.serverId}:client`, info); }
  async tokens() { return await this.secrets.read(`${this.serverId}:tokens`) as OAuthTokens | undefined; }
  async saveTokens(tokens: OAuthTokens) { this.needsSignIn = false; await this.secrets.write(`${this.serverId}:tokens`, tokens); }
  redirectToAuthorization(url: URL) {
    if (this.openUrl) this.openUrl(url); else this.needsSignIn = true;
  }
  saveCodeVerifier(verifier: string) { this.verifier = verifier; }
  codeVerifier() {
    if (!this.verifier) throw new Error("No sign-in is in progress");
    return this.verifier;
  }
  saveDiscoveryState(state: unknown) { this.discovery = state; }
  discoveryState() { return this.discovery as never; }
  async invalidateCredentials(scope: "all" | "client" | "tokens" | "verifier" | "discovery") {
    if (scope === "all" || scope === "client") await this.secrets.delete(`${this.serverId}:client`);
    if (scope === "all" || scope === "tokens") { await this.secrets.delete(`${this.serverId}:tokens`); this.needsSignIn = true; }
    if (scope === "all" || scope === "verifier") this.verifier = undefined;
    if (scope === "all" || scope === "discovery") this.discovery = undefined;
  }
  async hasTokens() { return !!(await this.tokens()); }
  async signOut() { await this.secrets.delete(`${this.serverId}:tokens`); this.needsSignIn = true; }
  async forget() { await this.secrets.delete(`${this.serverId}:tokens`); await this.secrets.delete(`${this.serverId}:client`); }

  /** Run one sign-in: loopback callback, browser, code exchange. Resolves once tokens are saved. */
  async signIn(serverUrl: string, options: { openUrl: (url: URL) => void; signal?: AbortSignal; timeoutMs?: number; fetchFn?: FetchLike; serverName?: string }) {
    const { server, port, callback } = await loopback(() => this.stateValue, options.serverName ?? "the source");
    const timer = setTimeout(() => callback.cancel(new Error("Sign-in timed out. Try again.")), options.timeoutMs ?? 5 * 60_000);
    const abort = () => callback.cancel(new Error("Sign-in cancelled"));
    options.signal?.addEventListener("abort", abort, { once: true });
    this.port = port; this.stateValue = undefined; this.verifier = undefined; this.openUrl = options.openUrl;
    try {
      if (options.signal?.aborted) throw new Error("Sign-in cancelled");
      // A registration made for another loopback port is dropped, so the server sees this exact redirect URL.
      const stored = await this.clientInformation();
      if (stored && "redirect_uris" in stored && Array.isArray(stored.redirect_uris) && !stored.redirect_uris.includes(this.redirectUrl)) {
        await this.secrets.delete(`${this.serverId}:client`);
      }
      const first = await auth(this, { serverUrl, fetchFn: options.fetchFn });
      if (first === "AUTHORIZED") return;
      const code = await callback.code;
      const second = await auth(this, { serverUrl, authorizationCode: code, fetchFn: options.fetchFn });
      if (second !== "AUTHORIZED") throw new Error("The server did not accept the sign-in");
      this.needsSignIn = false;
    } finally {
      clearTimeout(timer);
      options.signal?.removeEventListener("abort", abort);
      callback.cancel(new Error("Sign-in finished"));
      server.close();
      this.openUrl = undefined; this.verifier = undefined; this.stateValue = undefined; this.port = undefined;
    }
  }
}

function sameSecret(a: string, b: string) {
  const x = Buffer.from(a), y = Buffer.from(b);
  return x.length === y.length && timingSafeEqual(x, y);
}

const page = (title: string, body: string) =>
  `<!doctype html><meta charset="utf-8"><title>${title}</title><body style="font:16px -apple-system,system-ui;margin:20vh auto;max-width:28em;color:#222;background:#f5f5f5"><h1 style="font-weight:500;font-size:20px">${title}</h1><p>${body}</p>`;
const escape = (s: string) => s.replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);

/** A one-shot callback server on 127.0.0.1 that accepts only `GET /callback` with the expected state. */
async function loopback(expectedState: () => string | undefined, name: string) {
  let resolve!: (code: string) => void, reject!: (error: Error) => void, settled = false;
  const code = new Promise<string>((res, rej) => { resolve = res; reject = rej; });
  code.catch(() => {});
  const cancel = (error: Error) => { if (!settled) { settled = true; reject(error); } };
  const server: Server = createServer((req, res) => {
    const url = new URL(req.url ?? "/", "http://127.0.0.1");
    if (req.method !== "GET" || url.pathname !== "/callback" || settled) { res.writeHead(404).end(); return; }
    const expected = expectedState();
    const state = url.searchParams.get("state") ?? "";
    if (!expected || !sameSecret(state, expected)) { res.writeHead(400, { "content-type": "text/html" }).end(page("Sign-in failed", "This sign-in link doesn’t match the one Verso started. Start again from Verso.")); return; }
    const error = url.searchParams.get("error");
    if (error) {
      const description = url.searchParams.get("error_description") ?? error;
      res.writeHead(400, { "content-type": "text/html" }).end(page("Sign-in failed", escape(description)));
      settled = true; reject(new Error(`Sign-in failed: ${description}`)); return;
    }
    const value = url.searchParams.get("code");
    if (!value) { res.writeHead(400).end(); return; }
    res.writeHead(200, { "content-type": "text/html" }).end(page(`Signed in to ${escape(name)}`, "You can close this tab and return to Verso."));
    settled = true; resolve(value);
  });
  await new Promise<void>((res, rej) => { server.once("error", rej); server.listen(0, "127.0.0.1", () => res()); });
  const address = server.address();
  if (!address || typeof address === "string") throw new Error("Could not start the sign-in listener");
  return { server, port: address.port, callback: { code, cancel } };
}
