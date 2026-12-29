import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { authClient, type AuthRequestResult, type UserProfile } from "#lib/auth/auth-client.js";
import { authState } from "#lib/auth/auth-state.svelte.js";
import { reader_export_account_cached } from "#lib/i18n/m/reader.js";

import { downloadExportFile, parseExportBundle } from "#lib/storage/data-export.js";

vi.mock("$app/env", () => ({ browser: true, dev: false }));
vi.mock("$app/env/public", () => ({
  PUBLIC_API_BASE_URL: "https://eq.test/api",
  PUBLIC_QURAN_API_BASE: undefined,
  PUBLIC_ENV: undefined,
  PUBLIC_FCM_VAPID_KEY: undefined,
}));
vi.mock("#lib/stores/reader-presentation.js", () => ({ applyReaderPresentation: vi.fn() }));
const toasts = vi.hoisted(() => ({ loading: vi.fn(() => 1), dismiss: vi.fn(), error: vi.fn() }));
vi.mock("svelte-sonner", () => ({ toast: toasts }));

const FIRST = "11111111-1111-4111-8111-111111111111";
const SECOND = "22222222-2222-4222-8222-222222222222";

function user(id: number): UserProfile {
  return {
    id,
    name: "Reader",
    email: "reader@eq.test",
    avatar_id: null,
    is_verified: true,
    role: "user",
    two_fa_enabled: false,
    oauth_provider: null,
  };
}

function serverThread(id: string) {
  const at = "2025-01-01T00:00:00.000Z";
  return { id, scope: "surah:2", surah: 2, ayah: 5, startedAt: at, updatedAt: at, endedAt: at, state: "ended" };
}

function reply(status: number, data: unknown, retryAfter?: number): AuthRequestResult<unknown> {
  return { ok: status === 200, status, data, error: null, rotated: false, retryAfter };
}

let saved: Blob[] = [];

async function exportedIds(): Promise<string[]> {
  const outcome = parseExportBundle(JSON.parse((await saved.at(-1)?.text()) ?? "null"));
  if (!outcome.ok) throw new Error(outcome.reason);
  return outcome.value.threads.map((thread) => thread.id);
}

describe("export of history held on the server", () => {
  beforeEach(() => {
    saved = [];
    window.localStorage.clear();
    vi.clearAllMocks();
    vi.spyOn(URL, "createObjectURL").mockImplementation((blob) => {
      saved.push(blob as Blob);
      return "blob:export";
    });
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
    authState.setUser(user(7));
  });

  afterEach(() => {
    authState.setUser(null);
    vi.restoreAllMocks();
  });

  it("unable to confirm the sign-in, exports the hinted account's cached data and nobody else's", async () => {
    for (const [owner, id] of [
      [7, FIRST],
      [8, SECOND],
    ] as const) {
      const bookmark = { id, folderId: id, surah: 2, ayah: 255, updatedAt: "2025-01-01T00:00:00.000Z" };
      window.localStorage.setItem(`easyquran.sessions.${owner}`, JSON.stringify({ threads: [serverThread(id)] }));
      window.localStorage.setItem(
        `easyquran.bookmarks.user.${owner}`,
        JSON.stringify({ folders: [], bookmarks: [bookmark] }),
      );
    }
    vi.spyOn(authClient, "getUser").mockResolvedValue({ kind: "unknown" });
    authState.setUnknown();
    await downloadExportFile();
    const outcome = parseExportBundle(JSON.parse((await saved.at(-1)?.text()) ?? "null"));
    if (!outcome.ok) throw new Error(outcome.reason);
    expect(outcome.value.threads.map((thread) => thread.id)).toEqual([FIRST]);
    expect(outcome.value.bookmarks.map((mark) => mark.id)).toEqual([FIRST]);
    expect(toasts.error).toHaveBeenCalledWith(reader_export_account_cached(), expect.anything());
  });

  it("follows the archive cursor to the end, waiting out a rate limit", async () => {
    const get = vi
      .spyOn(authClient, "get")
      .mockResolvedValueOnce(reply(200, { sessions: [serverThread(FIRST)], next: "c|1" }))
      .mockResolvedValueOnce(reply(429, null, 0))
      .mockResolvedValueOnce(reply(200, { sessions: [serverThread(SECOND)], next: null }));
    await downloadExportFile();
    expect(await exportedIds()).toEqual([FIRST, SECOND]);
    expect(get.mock.calls.at(-1)?.[0]).toContain("before=c%7C1");
    expect(toasts.error).not.toHaveBeenCalled();
  });

  it("still saves the file and says so when a page cannot be fetched", async () => {
    vi.spyOn(authClient, "get")
      .mockResolvedValueOnce(reply(200, { sessions: [serverThread(FIRST)], next: "c|1" }))
      .mockRejectedValueOnce(new Error("offline"));
    await downloadExportFile();
    expect(await exportedIds()).toEqual([FIRST]);
    expect(toasts.error).toHaveBeenCalledOnce();
  });

  it("says the account is missing when the sign-in cannot be confirmed", async () => {
    vi.spyOn(authClient, "getUser").mockResolvedValue({ kind: "unknown" });
    const get = vi.spyOn(authClient, "get");
    authState.setUnknown();
    await downloadExportFile();
    expect(get).not.toHaveBeenCalled();
    expect(toasts.error).toHaveBeenCalledOnce();
  });

  it("drops the pages when another account signs in part way through", async () => {
    vi.spyOn(authClient, "get").mockImplementation(() => {
      window.localStorage.setItem("eq.auth.session-owner", "8");
      return Promise.resolve(reply(200, { sessions: [serverThread(FIRST)], next: null }));
    });
    await downloadExportFile();
    expect(await exportedIds()).toEqual([]);
    expect(toasts.error).toHaveBeenCalledOnce();
  });
});
