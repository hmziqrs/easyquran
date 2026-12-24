declare global {
  const __RELEASE_VERSION__: string;
  namespace App {
    interface PageState {
      surahReader?: unknown;
    }
  }
}

export {};
