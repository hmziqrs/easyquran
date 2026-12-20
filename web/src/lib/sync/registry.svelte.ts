import { createSyncEngine, type RegisteredSyncDomain, type SyncEngine } from "./engine.svelte";

export const syncEngine: SyncEngine = createSyncEngine();

export function registerDomain(domain: RegisteredSyncDomain): void {
  syncEngine.register(domain);
  void syncEngine.hydrate();
}

export function unregisterDomain(name: string): void {
  syncEngine.unregister(name);
}
