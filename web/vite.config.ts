import { defineConfig } from "vite";

export default defineConfig({
  server: {
    // The wasm package is built into ../crates/wasm/pkg.
    fs: { allow: [".."] },
  },
});
