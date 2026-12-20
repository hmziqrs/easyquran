import { fileURLToPath } from "node:url";

import { defineConfig } from "oxlint";

export default defineConfig({
  jsPlugins: [
    {
      name: "anti-slop",
      specifier: fileURLToPath(new URL("./.cache/anti-slop/index.ts", import.meta.url)),
    },
  ],
  rules: {
    "no-nested-ternary": "error",
    "unicorn/no-nested-ternary": "error",
    "no-shadow": "error",
    // why: IndexedDB's `tx.error` is nullable, so a raw reject drops the reason.
    "prefer-promise-reject-errors": "error",
    "unicorn/no-array-callback-reference": "error",
    "unicorn/prefer-number-properties": "error",
    "no-floating-promises": "error",
    "no-misused-promises": "error",
    "no-misleading-character-class": "off",
    "typescript/no-meaningless-void-operator": "off",
    "anti-slop/no-chained-type-assertions": "error",
    "anti-slop/no-conditional-empty-object-spread": "error",
    "anti-slop/no-known-value-widening": "error",
    "anti-slop/no-module-mocking": "error",
    "anti-slop/no-object-parameters": "error",
    "anti-slop/no-reflect-apply": "error",
    "anti-slop/no-reflect-get": "error",
    "anti-slop/no-runtime-typeof": "error",
    "anti-slop/no-shape-in-symbol-names": "error",
    "anti-slop/no-unknown-parameters": "error",
    "anti-slop/no-unknown-returns": "error",
    "anti-slop/no-unknown-type-aliases": "error",
    "anti-slop/no-unsafe-dictionary-type": "error",
    "anti-slop/no-widen-then-assert": "error",
    "anti-slop/require-safety-comment-for-type-assertion": "error",
  },
  overrides: [
    {
      files: ["**/*.test.ts", "**/*.spec.ts"],
      rules: {
        // why: SvelteKit virtual modules ($app/env, $app/state, $app/navigation) require vi.mock in happy-dom unit tests.
        "anti-slop/no-module-mocking": "off",
      },
    },
  ],
  options: { typeAware: true, typeCheck: true },
});
