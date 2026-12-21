import { execFile } from "node:child_process";
import { promisify } from "node:util";

const exec = promisify(execFile);

/** Secrets for MCP servers, as JSON per account. Never logged, never sent to Rust. */
export interface SecretStore {
  read(account: string): Promise<unknown | undefined>;
  write(account: string, value: unknown): Promise<void>;
  delete(account: string): Promise<void>;
}

/** macOS Keychain through `/usr/bin/security`, the same approach as the ChatGPT credentials. */
export class KeychainSecrets implements SecretStore {
  private queue: Promise<unknown> = Promise.resolve();
  private readonly service: string;
  constructor(service = "app.verso.mcp") { this.service = service; }
  private locked<T>(fn: () => Promise<T>): Promise<T> {
    const result = this.queue.then(fn); this.queue = result.catch(() => {}); return result;
  }
  async read(account: string) {
    try {
      const { stdout } = await exec("/usr/bin/security", ["find-generic-password", "-s", this.service, "-a", account, "-w"]);
      return JSON.parse(stdout);
    } catch (error) {
      if ((error as { code?: number }).code === 44) return undefined;
      throw new Error("Could not read a source credential from Keychain");
    }
  }
  write(account: string, value: unknown) {
    return this.locked(async () => {
      await exec("/usr/bin/security", ["add-generic-password", "-U", "-s", this.service, "-a", account, "-w", JSON.stringify(value)]);
    });
  }
  delete(account: string) {
    return this.locked(async () => {
      try { await exec("/usr/bin/security", ["delete-generic-password", "-s", this.service, "-a", account]); }
      catch (error) { if ((error as { code?: number }).code !== 44) throw error; }
    });
  }
}

/** For tests and `VERSO_MCP_SECRETS=memory`. */
export class MemorySecrets implements SecretStore {
  readonly values = new Map<string, string>();
  async read(account: string) { const v = this.values.get(account); return v === undefined ? undefined : JSON.parse(v); }
  async write(account: string, value: unknown) { this.values.set(account, JSON.stringify(value)); }
  async delete(account: string) { this.values.delete(account); }
}
