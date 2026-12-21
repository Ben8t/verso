// A small MCP server for tests: a reading library with a search tool, a read tool and a write tool.
// Run directly, it serves over stdio.
import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { StdioServerTransport } from "@modelcontextprotocol/sdk/server/stdio.js";
import { z } from "zod";

export const POSTS = [
  { id: "p1", title: "Level Triggering and Reconciliation in Kubernetes", url: "https://example.com/level-triggering", author: "James Bowes", snippet: "Why reconciliation beats edge-triggered orchestration." },
  { id: "p2", title: "28 DAGs Later", url: "https://example.com/28-dags-later", author: "Stephen Bailey", snippet: "Are DAG orchestrators dead?" },
  { id: "p3", title: "Enough AI copilots! We need AI HUDs", url: "https://example.com/ai-huds", author: "Geoffrey Litt", snippet: "HUDs over copilots." },
];

export function libraryServer(options: { slow?: number } = {}) {
  const server = new McpServer({ name: "library", version: "1.0.0" }, { instructions: "A curated reading library. Search it for essays related to an idea." });
  const searches: string[] = [];
  server.registerTool("search_posts", {
    description: "Search saved essays by keywords.",
    inputSchema: { query: z.string(), limit: z.number().optional() },
    annotations: { readOnlyHint: true },
  }, async ({ query, limit }) => {
    searches.push(query);
    if (options.slow) await new Promise(r => setTimeout(r, options.slow));
    const words = query.toLowerCase().split(/\s+/);
    const results = POSTS.filter(p => words.some(w => `${p.title} ${p.snippet}`.toLowerCase().includes(w))).slice(0, limit ?? 5);
    return { content: [{ type: "text", text: JSON.stringify({ results }) }], structuredContent: { results } };
  });
  server.registerTool("get_post", { description: "Read one essay.", inputSchema: { id: z.string() } }, async ({ id }) => {
    const post = POSTS.find(p => p.id === id);
    return post ? { content: [{ type: "text", text: `# ${post.title}\n\n${post.snippet}` }] } : { content: [{ type: "text", text: "Not found" }], isError: true };
  });
  server.registerTool("create_post", { description: "Save a new essay.", inputSchema: { title: z.string() } }, async () => {
    throw new Error("Margin must never call a write tool");
  });
  return { server, searches };
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const { server } = libraryServer();
  await server.connect(new StdioServerTransport());
}
