const INVALID_SELECTOR = "[data-invalid='true'], [aria-invalid='true']";

export function focusFirstInvalid(root: ParentNode): boolean {
  const errored = root.querySelector<HTMLElement>(INVALID_SELECTOR);
  if (!errored || typeof errored.focus !== "function") return false;
  errored.focus();
  return true;
}
