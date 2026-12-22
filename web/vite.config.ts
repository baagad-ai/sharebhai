import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

// The Rust server serves dist/phone.html at "/", dist/island.html at "/island" and
// dist/assets under "/assets/". Its CSP is default-src 'self', so nothing may
// be inlined as a data: URI (assetsInlineLimit 0) and the build emits no inline
// scripts or styles.
export default defineConfig(({ mode }) => {
  const layoutBuild = mode === "layout";
  const inputs: Record<string, string> = { phone: "phone.html", island: "island.html" };
  if (layoutBuild) {
    inputs.phonePreview = "phone-preview.html";
    inputs.tourPreview = "tour-preview.html";
    inputs.islandPreview = "island-preview.html";
    inputs.uiPreview = "ui-preview.html";
    inputs.setupPreview = "setup-preview.html";
  }
  return {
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
      outDir: layoutBuild ? "dist-layout" : "dist",
      cssCodeSplit: true,
      modulePreload: { polyfill: false },
      // Entry paths are relative to the web/ folder (the Vite root).
      rollupOptions: {
        input: inputs,
        output: layoutBuild
          ? undefined
          : {
              advancedChunks: {
                groups: [{ name: "common", minShareCount: 2, includeDependenciesRecursively: false }],
              },
            },
      },
    },
    test: { environment: "node", css: true },
  };
});
