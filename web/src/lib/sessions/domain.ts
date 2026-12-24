import type { AuthRequestResult, UnsafeRequestInit } from "#lib/auth/auth-client.js";
import { SyncPausedError, type RowRoundResult, type SyncDomain, type SyncRoundOptions } from "#lib/sync/index.js";
import { SYNC_CLIENT, throwForFailure } from "#lib/sync/round-status.js";

import { decodeSessionRound, type SessionRound, type SessionWireRow, type SyncPosition } from "./schema";

export interface SessionsAuthLike {
  unsafeRequest<T>(path: string, init: UnsafeRequestInit): Promise<AuthRequestResult<T>>;
}

export interface SessionsAuthStateLike {
  readonly authenticated: boolean;
  readonly user: { readonly id: number } | null;
}

export interface SessionsRoundPort {
  dirtyRows(): readonly SessionWireRow[];
  position(): SyncPosition;
  applyRound(round: SessionRound, sent: readonly SessionWireRow[], requested: SyncPosition): { readonly more: boolean };
  onUpgradeRequired?(): void;
}

export interface SessionsDomainOptions {
  isCurrent?: () => boolean;
  onAccountMismatch?: () => void;
}

const SYNC_PATH = "/reading-session/v1/sync";

export const SESSIONS_DOMAIN = "sessions";

export function sessionsDomainFor(userId: number): string {
  return `${SESSIONS_DOMAIN}.user:${userId}`;
}

export function createSessionsDomain(
  auth: SessionsAuthLike,
  state: SessionsAuthStateLike,
  ownerId: number,
  port: SessionsRoundPort,
  options?: SessionsDomainOptions,
): SyncDomain<never, never> {
  const isCurrent = options?.isCurrent ?? (() => true);
  const onAccountMismatch = options?.onAccountMismatch;
  const assertCurrent = (signal?: AbortSignal): void => {
    if (signal?.aborted || !isCurrent() || !state.authenticated || state.user?.id !== ownerId) {
      throw new SyncPausedError("reading-session sync paused: account changed");
    }
  };
  return {
    name: sessionsDomainFor(ownerId),
    sync(): Promise<never> {
      return Promise.reject(new Error("reading sessions sync through rounds, not the outbox"));
    },
    applyServer(): void {},
    async round(signal?: AbortSignal, roundOptions?: SyncRoundOptions): Promise<RowRoundResult> {
      assertCurrent(signal);
      const requested = port.position();
      // why: a pull-only round sends no rows so it never consumes a server daily-ceiling slot.
      const sent = roundOptions?.pullOnly === true ? [] : port.dirtyRows();
      const res = await auth.unsafeRequest<unknown>(SYNC_PATH, {
        method: "POST",
        body: {
          expectedUserId: ownerId,
          client: SYNC_CLIENT,
          since: requested.since,
          after: requested.after,
          history: true,
          mutations: sent,
        },
        signal,
      });
      assertCurrent(signal);
      if (!res.ok) {
        throwForFailure("reading-session sync", res, {
          mismatchMessage: "Reading session sync account changed",
          onAccountMismatch,
          onUpgradeRequired: () => port.onUpgradeRequired?.(),
        });
      }
      const round = decodeSessionRound(res.data);
      if (round === null) throw new Error("reading-session sync returned an unreadable round");
      return port.applyRound(round, sent, requested);
    },
  };
}
