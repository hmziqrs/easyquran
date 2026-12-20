import base from "@hmziqrs/brand-check/oxlint";
import typeAware from "@hmziqrs/brand-check/oxlint/type-aware";
import { defineConfig } from "oxlint";

export default defineConfig({
  extends: [base, typeAware],
  ignorePatterns: [".svelte-kit/**", "build/**", "src/lib/paraglide/**", "src/lib/i18n/m/**"],
  rules: {
    "no-nested-ternary": "error",
    "unicorn/no-nested-ternary": "error",
    // why: IndexedDB's `tx.error` is nullable, so a raw reject drops the reason.
    "prefer-promise-reject-errors": "error",
    "unicorn/no-array-callback-reference": "error",
    "unicorn/prefer-number-properties": "error",
    "no-misleading-character-class": "off",
    "typescript/no-meaningless-void-operator": "off",
  },
  options: { typeAware: true, typeCheck: true },
});
