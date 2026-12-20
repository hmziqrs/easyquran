import { defineEnvVars } from "@sveltejs/kit/env";

const optionalString = (value: string | undefined): string => value ?? "";

export const variables = defineEnvVars({
  INTERNAL_QURAN_API_BASE: { schema: optionalString },
  INTERNAL_QURAN_API_TOKEN: { schema: optionalString },
  OWNER_SOURCE_URL: { schema: optionalString },
  PUBLIC_API_BASE_URL: { public: true, schema: optionalString },
  PUBLIC_QURAN_API_BASE: { public: true, schema: optionalString },
  PUBLIC_ENV: { public: true, schema: optionalString },
  PUBLIC_FCM_VAPID_KEY: { public: true, schema: optionalString },
  PUBLIC_TURNSTILE_SITE_KEY: { public: true, schema: optionalString },
});
