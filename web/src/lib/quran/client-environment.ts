import { PUBLIC_ENV } from "$app/env/public";

import { QuranDataEnvironment, resolveQuranDataEnvironment } from "./environment.js";

export function clientQuranEnvironment(): QuranDataEnvironment {
  return resolveQuranDataEnvironment(
    PUBLIC_ENV,
    import.meta.env.DEV ? QuranDataEnvironment.Local : QuranDataEnvironment.Production,
  );
}
