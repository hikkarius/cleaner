import js from "@eslint/js";
import svelte from "eslint-plugin-svelte";
import { defineConfig, globalIgnores } from "eslint/config";
import globals from "globals";
import ts from "typescript-eslint";

/** Mistakes that the type check does not see: a forgotten `await`, a key missing in a list. */
export default defineConfig(
  globalIgnores(["build", ".svelte-kit", "target", "src-tauri", "crates", "test-results"]),
  js.configs.recommended,
  ts.configs.recommended,
  {
    files: ["src/**/*.ts", "src/**/*.svelte"],
    languageOptions: {
      parserOptions: { projectService: true, extraFileExtensions: [".svelte"], parser: ts.parser },
    },
    plugins: { "@typescript-eslint": ts.plugin },
    rules: {
      "@typescript-eslint/no-floating-promises": "error",
      "@typescript-eslint/no-misused-promises": ["error", { checksVoidReturn: false }],
      "@typescript-eslint/await-thenable": "error",
    },
  },
  svelte.configs.recommended,
  {
    languageOptions: { globals: { ...globals.browser, ...globals.node } },
    rules: {
      // TypeScript itself finds unknown names, and knows more of them.
      "no-undef": "off",
      // Sets here are never changed in place: a new one is made and put into the state.
      "svelte/prefer-svelte-reactivity": "off",
    },
  },
);
