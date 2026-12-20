import type { DeviceKind, ReadingThread } from "./schema";

export interface HereDevice {
  readonly deviceId: string | null;
  readonly kind: DeviceKind;
}

export type HandoffPlace =
  | { readonly kind: "here" }
  | { readonly kind: "named"; readonly name: string }
  | { readonly kind: "device"; readonly device: DeviceKind };

export function isThreadHere(thread: ReadingThread, here: HereDevice): boolean {
  if (thread.deviceId !== null && here.deviceId !== null) return thread.deviceId === here.deviceId;
  return thread.device === here.kind;
}

export function handoffPlace(thread: ReadingThread, here: HereDevice): HandoffPlace {
  if (isThreadHere(thread, here)) return { kind: "here" };
  if (thread.deviceName !== null) return { kind: "named", name: thread.deviceName };
  return { kind: "device", device: thread.device };
}
