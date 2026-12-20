import { browser } from "$app/env";
import type { Messaging, MessagePayload, Unsubscribe } from "firebase/messaging";

import { authClient } from "#lib/auth/auth-client.js";
import { registerServiceWorker } from "#lib/boot/service-worker.js";
import { ensureDeviceRegistered, forgetRegisteredToken } from "#lib/device/register.js";
import { publicPushPayload } from "#lib/firebase/push-privacy.js";

import { isConfigured, FCM_VAPID_KEY, initApp } from "./index";

export type PermissionState = "granted" | "denied" | "default" | "unsupported";

let messaging: Messaging | null = null;
let messagingPromise: Promise<Messaging | null> | null = null;

const foregroundCallbacks = new Set<(payload: MessagePayload) => void>();

export function getPermissionState(): PermissionState {
  if (!browser || !("Notification" in window)) return "unsupported";
  return Notification.permission;
}

export async function isMessagingSupported(): Promise<boolean> {
  if (!browser) return false;
  if (!isConfigured || !FCM_VAPID_KEY) return false;
  if (!("serviceWorker" in navigator) || !("PushManager" in window) || !("Notification" in window)) {
    return false;
  }
  try {
    const { isSupported } = await import("firebase/messaging");
    return await isSupported();
  } catch {
    return false;
  }
}

export function initMessaging(): Promise<Messaging | null> {
  if (!browser || !isConfigured || !FCM_VAPID_KEY) return Promise.resolve(null);
  messagingPromise ??= (async () => {
    try {
      const core = await initApp();
      if (!core) return null;
      const { getMessaging, onMessage } = await import("firebase/messaging");
      const m = getMessaging(core);
      onMessage(m, (payload) => {
        const publicPayload = publicPushPayload(payload);
        window.dispatchEvent(new CustomEvent("easyquran:fcm", { detail: publicPayload }));
        for (const cb of foregroundCallbacks) {
          try {
            cb(publicPayload);
          } catch {
            continue;
          }
        }
      });
      messaging = m;
    } catch {
      return messaging;
    }
    return messaging;
  })();
  return messagingPromise;
}

export async function ensureServiceWorker(): Promise<ServiceWorkerRegistration | null> {
  if (!browser || !("serviceWorker" in navigator)) return null;
  try {
    const reg = await registerServiceWorker();
    if (!reg) return null;
    await navigator.serviceWorker.ready;
    return reg;
  } catch {
    return null;
  }
}

export async function requestPermission(): Promise<PermissionState> {
  if (!browser || !("Notification" in window)) return "unsupported";
  try {
    const result = await Notification.requestPermission();
    return result;
  } catch {
    return getPermissionState();
  }
}

export async function getFcmToken(): Promise<string | null> {
  if (!isConfigured || !FCM_VAPID_KEY) return null;
  if (getPermissionState() !== "granted") return null;
  const m = await initMessaging();
  if (!m) return null;
  const reg = await ensureServiceWorker();
  if (!reg) return null;
  try {
    const { getToken } = await import("firebase/messaging");
    return await getToken(m, {
      vapidKey: FCM_VAPID_KEY,
      serviceWorkerRegistration: reg,
    });
  } catch {
    return null;
  }
}

export async function deleteFcmToken(): Promise<void> {
  const m = messaging ?? (await initMessaging());
  if (!m) return;
  try {
    const { deleteToken } = await import("firebase/messaging");
    await deleteToken(m);
  } catch {
    void 0;
  }
}

export async function onForegroundMessage(cb: (payload: MessagePayload) => void): Promise<Unsubscribe> {
  foregroundCallbacks.add(cb);
  await initMessaging();
  return () => {
    foregroundCallbacks.delete(cb);
  };
}

async function postTokenDelete(token: string, ownerId: number): Promise<boolean> {
  try {
    const res = await authClient.unsafeRequest("/device/v1/token/delete", {
      method: "POST",
      body: { token, expected_user_id: ownerId },
    });
    if (res.ok) forgetRegisteredToken(ownerId);
    return res.ok;
  } catch {
    return false;
  }
}

export function registerTokenWithServer(token: string, ownerId: number, signal?: AbortSignal): Promise<boolean> {
  return ensureDeviceRegistered(ownerId, token, signal);
}

export function unregisterTokenFromServer(token: string, ownerId: number): Promise<boolean> {
  return postTokenDelete(token, ownerId);
}
