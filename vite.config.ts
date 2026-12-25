import { defineConfig } from "vite";

export default defineConfig({
  clearScreen: false,
  server: { port: 1430, strictPort: true, host: "localhost", watch: { ignored: ["**/src-tauri/**"] } },
  build: { target: "es2022" },
});
