import { currentAppReturnPath, setReturnTarget } from "./return-target.js";

export type AuthMode = "login" | "register";

class AuthModal {
  open = $state(false);
  mode = $state<AuthMode>("login");

  show(mode: AuthMode = "login", returnTarget?: string | null): void {
    this.mode = mode;
    const target = returnTarget ?? currentAppReturnPath();
    if (target) setReturnTarget(target);
    this.open = true;
  }

  close(): void {
    this.open = false;
  }
}

export const authModal = new AuthModal();
