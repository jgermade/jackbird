import { fileURLToPath } from "node:url";
import { jq79 } from "jq79/vite";
import { defineConfig } from "vite";

export default defineConfig({
  // Relative URLs, so one build serves from any path: GitHub Pages serves it under /jackbird/
  // (see .github/workflows/deploy.yml). The dev server still serves from /.
  base: "./",
  // jq79 components (.html) import as modules; safeEval precompiles their
  // scripts so the page runs without 'unsafe-eval'. Since jq79 0.7.8 the
  // precompiled functions are one script per build, which the plugin also
  // preloads from each page that needs it.
  plugins: [jq79({ safeEval: true })],
  server: {
    port: 8666
  },
  // SQLite's own build finds its .wasm beside its module, so the dev server serves it as it is;
  // bundled again, it would also reload the page the first time it is asked for: in a send.
  optimizeDeps: { exclude: ["@sqlite.org/sqlite-wasm"] },
  build: {
    // safeEval waits with a top-level await, which Vite 5 only targets from es2022.
    target: "es2022",
    rollupOptions: {
      input: {
        main: fileURLToPath(new URL("./index.html", import.meta.url)),
        // The default theme's demo, served at /theme/default/.
        theme: fileURLToPath(new URL("./theme/default/index.html", import.meta.url)),
        // Colibrí's demo, served at /theme/colibri/.
        colibri: fileURLToPath(new URL("./theme/colibri/index.html", import.meta.url))
      }
    }
  }
});
