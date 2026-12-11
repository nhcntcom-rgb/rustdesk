// Client for the NtcomDesk automation protocol (see PROTOCOL.md).
// Spawns `NtcomDesk --automation` and exchanges one JSON object per line.
import { spawn, type ChildProcessWithoutNullStreams } from "node:child_process";
import { createInterface } from "node:readline";

export class CoreError extends Error {
  constructor(public code: string, message: string) {
    super(message);
  }
}

type Pending = { resolve: (v: any) => void; reject: (e: Error) => void; timer: NodeJS.Timeout };

export class AutomationCore {
  private proc?: ChildProcessWithoutNullStreams;
  private nextId = 1;
  private pending = new Map<number, Pending>();
  readonly events: Array<Record<string, unknown>> = [];

  constructor(private command: string, private args: string[] = ["--automation"], private timeoutMs = 30_000) {}

  start(): void {
    if (this.proc) return;
    const proc = spawn(this.command, this.args, { stdio: ["pipe", "pipe", "pipe"] });
    proc.stderr.on("data", (d) => process.stderr.write(`[ntcomdesk] ${d}`));
    createInterface({ input: proc.stdout }).on("line", (line) => this.onLine(line));
    proc.on("exit", (code) => {
      this.proc = undefined;
      for (const [, p] of this.pending) {
        clearTimeout(p.timer);
        p.reject(new CoreError("CORE_EXITED", `NtcomDesk core exited (code ${code})`));
      }
      this.pending.clear();
    });
    proc.on("error", (e) => process.stderr.write(`[ntcomdesk] spawn error: ${e.message}\n`));
    this.proc = proc;
  }

  private onLine(line: string): void {
    let msg: any;
    try {
      msg = JSON.parse(line);
    } catch {
      process.stderr.write(`[ntcomdesk] ignored non-JSON line\n`);
      return;
    }
    if (typeof msg.id !== "number") {
      if (msg.event) this.events.push(msg);
      if (this.events.length > 100) this.events.shift();
      return;
    }
    const p = this.pending.get(msg.id);
    if (!p) return;
    this.pending.delete(msg.id);
    clearTimeout(p.timer);
    if (msg.ok) p.resolve(msg.result ?? {});
    else p.reject(new CoreError(msg.error?.code ?? "CORE_ERROR", msg.error?.message ?? "unknown error"));
  }

  call<T = any>(cmd: string, params: Record<string, unknown> = {}): Promise<T> {
    this.start();
    const proc = this.proc;
    if (!proc) return Promise.reject(new CoreError("CORE_NOT_RUNNING", "NtcomDesk core is not running"));
    const id = this.nextId++;
    return new Promise<T>((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new CoreError("TIMEOUT", `${cmd} timed out after ${this.timeoutMs} ms`));
      }, this.timeoutMs);
      this.pending.set(id, { resolve, reject, timer });
      proc.stdin.write(JSON.stringify({ id, cmd, ...params }) + "\n");
    });
  }

  stop(): void {
    this.proc?.kill();
    this.proc = undefined;
  }
}
