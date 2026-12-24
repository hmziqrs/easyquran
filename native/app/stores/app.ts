import { computed, locale, signal, UrlScheme } from "nsh";
import {
  EqAudio,
  EqAuth,
  EqI18n,
  EqPlatform,
  EqQuran,
  EqRoutes,
  EqSync,
  type LocaleInfo,
} from "eq-native";
import {
  addEventListener as onNetworkChange,
  fetch as fetchNetwork,
  type NetworkState,
  UNKNOWN_STATE,
} from "nsh-connectivity";
import { DeepLinks, RouteTable } from "nsh-deep-links";
import { toast } from "shadcn-nsh/toast";

import { offerSavedSettings } from "../features/settings/prefs";
import { followDeviceTimeZone } from "../features/settings/reminder";
import { applyPulledSettings } from "./pulledSettings";
import { clearUndo } from "./undo";

export type BootPhase = "idle" | "booting" | "ready" | "failed";

let authInstance: EqAuth | null = null;
let syncInstance: EqSync | null = null;

const bootPhase = signal<BootPhase>("idle");
const authPhase = signal<unknown>(null);
const authUser = signal<unknown>(null);
const sessionLost = signal(false);
const syncReady = signal(false);
const accountVersion = signal(0);
const dataVersion = signal(0);
const installedSources = signal<readonly string[]>([]);
const network = signal<NetworkState>(UNKNOWN_STATE);
const localeOverride = signal<string | null>(null);

function followSync(change: unknown): void {
  const record = change as { kind?: string; settings?: unknown };
  if (record.kind === "settings") {
    void applyPulledSettings(record.settings);
    return;
  }
  if (record.kind === "account") {
    clearUndo();
    accountVersion.update((n) => n + 1);
  }
  dataVersion.update((n) => n + 1);
}

let warnedUnsaved = false;

function warnIfSessionUnsaved(auth: EqAuth): void {
  if (auth.user() === null) {
    warnedUnsaved = false;
    return;
  }
  if (warnedUnsaved || auth.sessionSaved()) return;
  warnedUnsaved = true;
  toast.error(
    tr("native_session_not_saved", "Your sign-in couldn't be saved on this device. You'll need to sign in again after closing the app."),
    { duration: 20000 },
  );
}

function ensureClients(): { auth: EqAuth; sync: EqSync } {
  if (authInstance === null || syncInstance === null) {
    // why: EqAuth touches NSH reactive storage, so it must construct inside the mounted runtime rather than module eval.
    const nextAuth = new EqAuth();
    const nextSync = new EqSync();
    nextSync.onChange(followSync);
    nextSync.attach(nextAuth);
    authPhase.set(nextAuth.phase());
    authUser.set(nextAuth.user());
    nextAuth.subscribe((phase) => {
      authPhase.set(phase);
      authUser.set(nextAuth.user());
      warnIfSessionUnsaved(nextAuth);
    });
    nextAuth.onSessionLost(() => sessionLost.set(true));
    nextAuth.onSessionUnsaved(() => warnIfSessionUnsaved(nextAuth));
    authInstance = nextAuth;
    syncInstance = nextSync;
  }
  return { auth: authInstance, sync: syncInstance };
}

export function getAuth(): EqAuth {
  return ensureClients().auth;
}

export function getSync(): EqSync {
  return ensureClients().sync;
}

export function startedSync(): EqSync | null {
  return syncInstance;
}

export const AuthStore = {
  phase: (): unknown => authPhase(),
  user: (): unknown => authUser(),
  signedIn: (): boolean => {
    authPhase();
    return authInstance !== null && authInstance.hasSession();
  },
  sessionLost: (): boolean => sessionLost(),
  clearSessionLost(): void {
    sessionLost.set(false);
    getSync().clearSessionLost();
  },
  async refresh(): Promise<void> {
    const client = getAuth();
    await client.refreshUser();
    authUser.set(client.user());
  },
};

export const SyncStore = {
  ready: (): boolean => syncReady(),
  account: (): number => accountVersion(),
  version: (): number => dataVersion(),
  async flush(domain?: string): Promise<void> {
    if (!syncReady()) return;
    await getSync().flush(domain ?? null);
  },
};

export const QuranStore = {
  installed: (): readonly string[] => installedSources(),
  defaultSource: (): string => EqQuran.defaultSource(),
  bundled: (): string => EqQuran.BUNDLED_TRANSLATION,
  async reloadInstalled(): Promise<readonly string[]> {
    const ids = await EqQuran.installed();
    installedSources.set(ids);
    return ids;
  },
};

export const AudioStore = {
  enabled: (): boolean => EqAudio.enabled(),
  defaultRecordingId: (): string | null => EqAudio.defaultRecordingId(),
};

function resolveLocale(): string {
  const chosen = localeOverride();
  if (chosen !== null) return chosen;
  return EqI18n.fromLanguages([locale()]) ?? EqI18n.defaultLocale();
}

const activeLocale = computed(resolveLocale);

export const I18nStore = {
  locale: (): string => activeLocale(),
  rtl: (): boolean => EqI18n.isRtl(activeLocale()),
  locales: (): LocaleInfo[] => EqI18n.locales(),
  setLocale(code: string | null): void {
    if (code === null) {
      localeOverride.set(null);
      return;
    }
    localeOverride.set(EqI18n.resolve(code));
  },
};

export function tr(key: string, fallback?: string): string {
  if (!EqI18n.has(key)) return fallback ?? key;
  return EqI18n.t(activeLocale(), key);
}

export const ConnectivityStore = {
  state: (): NetworkState => network(),
  online: (): boolean => network().isConnected && network().isInternetReachable !== "unreachable",
};

export const PlatformStore = {
  analyticsAllowed: (): boolean => EqPlatform.analyticsAllowed(),
  track(event: string, properties?: Record<string, unknown>): void {
    if (!EqPlatform.analyticsAllowed()) return;
    void EqPlatform.track(event, properties === undefined ? null : JSON.stringify(properties));
  },
  report(error: unknown, fatal = false): void {
    void EqPlatform.exception(describe(error), fatal);
  },
  breadcrumb: (message: string): void => EqPlatform.breadcrumb(message),
};

export const BootStore = {
  phase: (): BootPhase => bootPhase(),
  ready: (): boolean => bootPhase() === "ready",
};

function describe(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}

function applyNetwork(state: NetworkState): void {
  network.set(state);
  void getSync().setOnline(state.isConnected && state.isInternetReachable !== "unreachable");
}

function watchNetwork(): void {
  onNetworkChange(applyNetwork);
  fetchNetwork().then(applyNetwork, (error: unknown) => PlatformStore.report(error));
}

type LinkListener = (path: string) => void;
let linkListener: LinkListener | null = null;
const heldLinks: string[] = [];

export function onDeepLink(listener: LinkListener): () => void {
  linkListener = listener;
  for (const path of heldLinks.splice(0)) listener(path);
  return () => {
    if (linkListener === listener) linkListener = null;
  };
}

export function pathFromUrl(url: string): string | null {
  const parsed = EqRoutes.parseUrl(url);
  if (parsed === null) return null;
  return EqRoutes.format(parsed);
}

function deliverLink(url: string): void {
  const path = pathFromUrl(url);
  if (path === null) return;
  if (linkListener === null) {
    heldLinks.push(path);
    return;
  }
  linkListener(path);
}

function linkTable(): RouteTable {
  const host = EqRoutes.HOST;
  return RouteTable.fromConfig({
    prefixes: [`${EqRoutes.SCHEME}://`, "fyi.easyquran.app://", `https://${host}`, `https://www.${host}`],
    screens: { Any: "*" },
  });
}

async function watchLinks(): Promise<void> {
  let links: DeepLinks;
  try {
    links = DeepLinks.platform(linkTable());
    const first = await links.initial();
    if (first !== null) deliverLink(first.url);
  } catch (error) {
    PlatformStore.breadcrumb(`deep links unavailable: ${describe(error)}`);
    return;
  }
  for (;;) {
    try {
      const link = await links.next();
      deliverLink(link.url);
    } catch (error) {
      PlatformStore.breadcrumb(`deep link dropped: ${describe(error)}`);
      // why: a cancelled or unsupported backend rejects forever; stop instead of spinning.
      if (!isRecoverable(error)) return;
    }
  }
}

function isRecoverable(error: unknown): boolean {
  if (typeof error !== "object" || error === null) return false;
  const code = (error as { code?: unknown }).code;
  return code === "ERR_DEEP_LINKS_INVALID_URL" || code === "ERR_DEEP_LINKS_HOST_NOT_ALLOWED" || code === "ERR_DEEP_LINKS_URL_TOO_LARGE";
}

let lastReported: string | null = null;

export function reportRoute(path: string): void {
  if (path === lastReported) return;
  lastReported = path;
  if (EqRoutes.parsePath(path) !== null) {
    try {
      UrlScheme.setUrl(EqRoutes.shareLink(path));
    } catch (error) {
      PlatformStore.breadcrumb(`handoff url refused: ${describe(error)}`);
    }
  }
  if (EqPlatform.analyticsAllowed()) void EqPlatform.screenView(path);
}

async function step(name: string, run: () => Promise<void>): Promise<boolean> {
  try {
    await run();
    return true;
  } catch (error) {
    PlatformStore.breadcrumb(`boot step ${name} failed`);
    PlatformStore.report(error);
    return false;
  }
}

let booting: Promise<void> | null = null;

export function bootstrap(): Promise<void> {
  if (booting !== null) return booting;
  const { auth, sync } = ensureClients();
  bootPhase.set("booting");
  watchNetwork();
  void watchLinks();
  booting = (async () => {
    const opened = await step("sync.open", async () => {
      await sync.open();
      syncReady.set(true);
    });
    await step("auth.hydrate", async () => {
      await auth.hydrate();
      authPhase.set(auth.phase());
      authUser.set(auth.user());
    });
    void step("settings.offer", offerSavedSettings);
    void followDeviceTimeZone();
    await step("quran.seed", async () => {
      await EqQuran.seedBundled();
      await QuranStore.reloadInstalled();
    });
    bootPhase.set(opened ? "ready" : "failed");
  })();
  return booting;
}
