const SW_URL = "/service-worker.js";

const SW_OPTIONS: RegistrationOptions = {
  scope: "/",
  // why: Kit 3 emits the service worker as an ES module, so classic registration fails in production.
  type: "module",
  updateViaCache: "none",
};

let registration: Promise<ServiceWorkerRegistration | null> | null = null;

export function registerServiceWorker(): Promise<ServiceWorkerRegistration | null> {
  if (!("serviceWorker" in navigator)) return Promise.resolve(null);
  registration ??= navigator.serviceWorker.register(SW_URL, SW_OPTIONS).catch(() => {
    registration = null;
    return null;
  });
  return registration;
}
