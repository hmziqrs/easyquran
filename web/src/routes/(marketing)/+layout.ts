import { version } from "$app/env";

export const prerender = true;

// why: kit's default version name is the build time in ms, and the client gets it from the same HTML it hydrates.
export const load = () => ({ year: new Date(Number(version)).getUTCFullYear() || new Date().getUTCFullYear() });
