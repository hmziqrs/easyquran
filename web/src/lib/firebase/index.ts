import { browser } from "$app/env";
import { PUBLIC_FCM_VAPID_KEY } from "$app/env/public";
import type { FirebaseApp, FirebaseOptions } from "firebase/app";

export const firebaseConfig: FirebaseOptions = {
  apiKey: "AIzaSyBTlP0JPVdOxesSY1QtqFujW4OqmaUsoMg",
  authDomain: "easyquran-fyi.firebaseapp.com",
  projectId: "easyquran-fyi",
  storageBucket: "easyquran-fyi.firebasestorage.app",
  messagingSenderId: "679657424226",
  appId: "1:679657424226:web:3bdc96c4f984fb8294983b",
  measurementId: "G-ZYL6HY24W6",
};

export const isConfigured = Boolean(firebaseConfig.apiKey && firebaseConfig.appId);

export const FCM_VAPID_KEY = PUBLIC_FCM_VAPID_KEY || "";

export const isMessagingConfigured = isConfigured && Boolean(FCM_VAPID_KEY);

let appPromise: Promise<FirebaseApp | null> | null = null;

export function initApp(): Promise<FirebaseApp | null> {
  if (!browser || !isConfigured) return Promise.resolve(null);
  appPromise ??= (async () => {
    try {
      const { getApps, getApp, initializeApp } = await import("firebase/app");
      return getApps().length ? getApp() : initializeApp(firebaseConfig);
    } catch {
      return null;
    }
  })();
  return appPromise;
}
