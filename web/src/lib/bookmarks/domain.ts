import type { AuthRequestResult, UnsafeRequestInit } from "#lib/auth/auth-client.js";
import { SyncPausedError, type RowRoundResult, type SyncDomain, type SyncRoundOptions } from "#lib/sync/index.js";
import { SYNC_CLIENT, throwForFailure } from "#lib/sync/round-status.js";

import { decodeBookmarksRound, type BookmarksRequest, type BookmarksRound, type BookmarksWireRow } from "./schema";

export interface BookmarkAuthLike {
  unsafeRequest<T>(path: string, init: UnsafeRequestInit): Promise<AuthRequestResult<T>>;
}

export interface BookmarkAuthStateLike {
  readonly authenticated: boolean;
  readonly user: { readonly id: number } | null;
}

export interface BookmarksRoundPort {
  dirtyRows(): readonly BookmarksWireRow[];
  request(sent: readonly BookmarksWireRow[]): BookmarksRequest;
  applyRound(
    round: BookmarksRound,
    sent: readonly BookmarksWireRow[],
    request: BookmarksRequest,
  ): { readonly more: boolean };
  onUpgradeRequired?(): void;
}

export interface BookmarksDomainOptions {
  isCurrent?: () => boolean;
  onAccountMismatch?: () => void;
}

const SYNC_PATH = "/bookmark/v1/sync";

export const BOOKMARKS_DOMAIN = "bookmarks";

export function bookmarksDomainFor(userId: number): string {
  return `${BOOKMARKS_DOMAIN}.user:${userId}`;
}

export function createBookmarksDomain(
  auth: BookmarkAuthLike,
  state: BookmarkAuthStateLike,
  ownerId: number,
  port: BookmarksRoundPort,
  options?: BookmarksDomainOptions,
): SyncDomain<never, never> {
  const isCurrent = options?.isCurrent ?? (() => true);
  const onAccountMismatch = options?.onAccountMismatch;
  const assertCurrent = (signal?: AbortSignal): void => {
    if (signal?.aborted || !isCurrent() || !state.authenticated || state.user?.id !== ownerId) {
      throw new SyncPausedError("bookmarks sync paused: account changed");
    }
  };
  return {
    name: bookmarksDomainFor(ownerId),
    sync(): Promise<never> {
      return Promise.reject(new Error("bookmarks sync through rounds, not the outbox"));
    },
    applyServer(): void {},
    async round(signal?: AbortSignal, roundOptions?: SyncRoundOptions): Promise<RowRoundResult> {
      assertCurrent(signal);
      // why: a pull-only round sends no rows so it never consumes a server daily-ceiling slot.
      const sent = roundOptions?.pullOnly === true ? [] : port.dirtyRows();
      const request = port.request(sent);
      const res = await auth.unsafeRequest<unknown>(SYNC_PATH, {
        method: "POST",
        body: {
          expectedUserId: ownerId,
          client: SYNC_CLIENT,
          since: request.since,
          after: request.after,
          mutations: sent,
        },
        signal,
      });
      assertCurrent(signal);
      if (!res.ok) {
        throwForFailure("bookmarks sync", res, {
          mismatchMessage: "Bookmark sync account changed",
          onAccountMismatch,
          onUpgradeRequired: () => port.onUpgradeRequired?.(),
        });
      }
      const round = decodeBookmarksRound(res.data);
      if (round === null) throw new Error("bookmarks sync returned an unreadable round");
      return port.applyRound(round, sent, request);
    },
  };
}
