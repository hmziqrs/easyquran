export function idbError(reason: DOMException | null, context: string): Error {
  return reason ?? new Error(`[idb] ${context} failed without an error reason`);
}
