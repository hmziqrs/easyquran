class StickyNav {
  collapsed = $state(false);
  hasSubHeader = $state(false);
  readonly height = 56;
  #suppressDepth = 0;
  #suppressUntil = 0;

  collapse(): void {
    this.collapsed = true;
  }
  expand(): void {
    this.collapsed = false;
  }

  get scrollSuppressed(): boolean {
    return this.#suppressDepth > 0 || Date.now() < this.#suppressUntil;
  }

  suppressProgrammaticScroll(): () => void {
    this.#suppressDepth += 1;
    this.#extendSuppression();
    let released = false;
    return () => {
      if (released) return;
      released = true;
      this.#suppressDepth -= 1;
      this.#extendSuppression();
    };
  }

  #extendSuppression(): void {
    this.#suppressUntil = Date.now() + 250;
  }
}

export const stickyNav = new StickyNav();
