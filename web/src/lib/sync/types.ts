export type SyncMutationId = string;

export interface SyncMutation<P = unknown> {
  readonly id: SyncMutationId;
  readonly domain: string;
  readonly seq: number;
  readonly payload: P;
  readonly queuedAt: number;
}

export interface SyncRoundResult<S> {
  readonly applied: number;
  readonly skipped?: number;
  readonly state: S;
}

export interface SyncDomain<P = unknown, S = unknown> {
  readonly name: string;
  sync(mutations: SyncMutation<P>[], signal?: AbortSignal): Promise<SyncRoundResult<S>>;
  applyServer(state: S, drained?: SyncMutation<P>[]): void;
  round?(signal?: AbortSignal, options?: SyncRoundOptions): Promise<RowRoundResult>;
}

export interface SyncRoundOptions {
  readonly pullOnly?: boolean;
}

export interface RowRoundResult {
  readonly more: boolean;
}

export class SyncRetryAfterError extends Error {
  readonly seconds: number;
  constructor(seconds: number) {
    super("sync rate limited");
    this.name = "SyncRetryAfterError";
    this.seconds = seconds;
  }
}

export class SyncSnapshotTooLargeError extends Error {
  constructor(label: string) {
    super(`${label} failed (507): the library is larger than a full sync can send`);
    this.name = "SyncSnapshotTooLargeError";
  }
}

export class SyncPausedError extends Error {
  constructor(message = "sync paused") {
    super(message);
    this.name = "SyncPausedError";
  }
}

export class SyncRejectedError extends Error {
  constructor(message = "sync rejected by server") {
    super(message);
    this.name = "SyncRejectedError";
  }
}

export type SyncPhase = "idle" | "syncing" | "error";

export interface SyncStatus {
  readonly phase: SyncPhase;
  readonly pending: number;
  readonly lastSyncAt: number | null;
  readonly lastError: string | null;
  readonly degraded?: boolean;
  readonly deadLettered?: number;
}
