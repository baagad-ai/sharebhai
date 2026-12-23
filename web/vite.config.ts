import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

// The Rust server serves dist/phone.html at "/", dist/island.html at "/island" and
// dist/assets under "/assets/". Its CSP is default-src 'self', so nothing may
// be inlined as a data: URI (assetsInlineLimit 0) and the build emits no inline
// scripts or styles.
export default defineConfig({
  base: "/",
  plugins: [react()],
  resolve: {
    alias: [
      { find: /^react$/, replacement: "preact/compat" },
      { find: /^react-dom$/, replacement: "preact/compat" },
      { find: /^react-dom\/client$/, replacement: "preact/compat/client" },
      { find: /^react-dom\/server$/, replacement: "preact/compat/server" },
      { find: /^react\/jsx-runtime$/, replacement: "preact/jsx-runtime" },
      { find: /^react\/jsx-dev-runtime$/, replacement: "preact/jsx-dev-runtime" },
    ],
  },
  build: {
    assetsInlineLimit: 0,
    outDir: "dist",
    cssCodeSplit: true,
    modulePreload: { polyfill: false },
    // Entry paths are relative to the web/ folder (the Vite root).
    rollupOptions: {
      input: { phone: "phone.html", island: "island.html" },
      output: {
        advancedChunks: {
          groups: [{ name: "common", minShareCount: 2, includeDependenciesRecursively: false }],
        },
      },
    },
  },
  test: { environment: "node", css: true },
});
