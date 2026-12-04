import { defineConfig } from "vite";

// Tauri expects a fixed port; the dev server isn't exposed on the network.
export default defineConfig({
  clearScreen: false,
  server: { port: 1430, strictPort: true, host: false },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: { target: "es2021", sourcemap: false, chunkSizeWarningLimit: 800 },
});
