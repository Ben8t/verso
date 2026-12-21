// A fake OAuth 2.1 authorization server and protected MCP endpoint, on one random local port.
import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import { createHash, randomBytes } from "node:crypto";
import { StreamableHTTPServerTransport } from "@modelcontextprotocol/sdk/server/streamableHttp.js";
import { libraryServer } from "./library-server.ts";

type Code = { clientId: string; challenge: string; redirectUri: string };

export async function fakeOAuthServer() {
  const clients = new Map<string, { redirect_uris: string[] }>();
  const codes = new Map<string, Code>();
  const access = new Set<string>();
  const refresh = new Set<string>();
  const stats = { registrations: 0, tokens: 0, refreshes: 0, mcpCalls: 0 };
  let base = "";
  const issue = () => {
    const accessToken = randomBytes(16).toString("hex"), refreshToken = randomBytes(16).toString("hex");
    access.add(accessToken); refresh.add(refreshToken);
    return { access_token: accessToken, refresh_token: refreshToken, token_type: "Bearer", expires_in: 3600 };
  };
  const body = async (req: IncomingMessage) => { let s = ""; for await (const c of req) s += c; return s; };
  const json = (res: ServerResponse, status: number, value: unknown) => res.writeHead(status, { "content-type": "application/json" }).end(JSON.stringify(value));

  const server = createServer(async (req, res) => {
    const url = new URL(req.url ?? "/", base);
    if (url.pathname.startsWith("/.well-known/oauth-protected-resource")) return json(res, 200, { resource: `${base}/mcp`, authorization_servers: [base] });
    if (url.pathname === "/.well-known/oauth-authorization-server") return json(res, 200, {
      issuer: base, authorization_endpoint: `${base}/authorize`, token_endpoint: `${base}/token`, registration_endpoint: `${base}/register`,
      response_types_supported: ["code"], grant_types_supported: ["authorization_code", "refresh_token"], code_challenge_methods_supported: ["S256"], token_endpoint_auth_methods_supported: ["none"],
    });
    if (url.pathname === "/register" && req.method === "POST") {
      stats.registrations++;
      const metadata = JSON.parse(await body(req));
      const clientId = `client-${stats.registrations}`;
      clients.set(clientId, { redirect_uris: metadata.redirect_uris });
      return json(res, 201, { ...metadata, client_id: clientId, client_id_issued_at: Math.floor(Date.now() / 1000) });
    }
    if (url.pathname === "/authorize") {
      const p = url.searchParams;
      const client = clients.get(p.get("client_id") ?? "");
      const redirect = p.get("redirect_uri") ?? "";
      if (!client || !client.redirect_uris.includes(redirect) || p.get("code_challenge_method") !== "S256" || !p.get("resource")) return json(res, 400, { error: "invalid_request" });
      const code = randomBytes(8).toString("hex");
      codes.set(code, { clientId: p.get("client_id")!, challenge: p.get("code_challenge")!, redirectUri: redirect });
      const back = new URL(redirect); back.searchParams.set("code", code); back.searchParams.set("state", p.get("state") ?? "");
      return res.writeHead(302, { location: back.toString() }).end();
    }
    if (url.pathname === "/token" && req.method === "POST") {
      const form = new URLSearchParams(await body(req));
      if (form.get("grant_type") === "authorization_code") {
        const code = codes.get(form.get("code") ?? "");
        codes.delete(form.get("code") ?? "");
        const verifier = form.get("code_verifier") ?? "";
        const challenge = createHash("sha256").update(verifier).digest("base64url");
        if (!code || code.challenge !== challenge || code.redirectUri !== form.get("redirect_uri")) return json(res, 400, { error: "invalid_grant" });
        stats.tokens++;
        return json(res, 200, issue());
      }
      if (form.get("grant_type") === "refresh_token") {
        const token = form.get("refresh_token") ?? "";
        if (!refresh.delete(token)) return json(res, 400, { error: "invalid_grant" });
        stats.refreshes++;
        return json(res, 200, issue());
      }
      return json(res, 400, { error: "unsupported_grant_type" });
    }
    if (url.pathname === "/mcp") {
      const token = (req.headers.authorization ?? "").replace(/^Bearer /, "");
      if (!access.has(token)) {
        return res.writeHead(401, { "www-authenticate": `Bearer resource_metadata="${base}/.well-known/oauth-protected-resource"`, "content-type": "application/json" }).end(JSON.stringify({ error: "invalid_token" }));
      }
      stats.mcpCalls++;
      const { server: mcp } = libraryServer();
      const transport = new StreamableHTTPServerTransport({ sessionIdGenerator: undefined, enableJsonResponse: true });
      res.on("close", () => { void transport.close(); void mcp.close(); });
      await mcp.connect(transport);
      const raw = req.method === "POST" ? await body(req) : "";
      return transport.handleRequest(req, res, raw ? JSON.parse(raw) : undefined);
    }
    res.writeHead(404).end();
  });
  await new Promise<void>(r => server.listen(0, "127.0.0.1", () => r()));
  const address = server.address() as { port: number };
  base = `http://127.0.0.1:${address.port}`;
  return {
    url: `${base}/mcp`, stats,
    /** Make every access token invalid, as when they expire. */
    expireAccess() { access.clear(); },
    revokeAll() { access.clear(); refresh.clear(); },
    close: () => new Promise<void>(r => { server.closeAllConnections(); server.close(() => r()); }),
  };
}

/** Play the browser: follow the authorization redirect to Verso's loopback callback. */
export async function browse(url: URL, tamperState = false) {
  const first = await fetch(url, { redirect: "manual" });
  const location = first.headers.get("location");
  if (!location) throw new Error(`No redirect from authorize: ${first.status} ${await first.text()}`);
  const callback = new URL(location);
  if (tamperState) callback.searchParams.set("state", "forged");
  return fetch(callback);
}
