import { asObject, asString, type JsonValue } from "#lib/storage/decoders.js";
import { readJSON, tryWriteJSON } from "#lib/storage/safe-storage.js";

const DEVICE_VIEW_KEY = "easyquran.device-view";

export type DeviceView = ReadonlyMap<string, JsonValue>;

function viewKey(owner: string): string {
  return `${DEVICE_VIEW_KEY}.${owner}`;
}

export function readDeviceOwner(): string | null {
  return asString(asObject(readJSON(DEVICE_VIEW_KEY))?.owner) ?? null;
}

export function writeDeviceOwner(owner: string): void {
  tryWriteJSON(DEVICE_VIEW_KEY, { owner });
}

export function readDeviceView(owner: string): DeviceView | null {
  const values = asObject(asObject(readJSON(viewKey(owner)))?.values);
  return values === undefined ? null : new Map(Object.entries(values));
}

export function writeDeviceView(owner: string, view: DeviceView): void {
  tryWriteJSON(viewKey(owner), { values: Object.fromEntries(view) });
}
