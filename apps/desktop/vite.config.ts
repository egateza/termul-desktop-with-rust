import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  // CSP melarang gambar dan font data:, jadi aset sekecil apa pun tetap menjadi file sendiri.
  build: { assetsInlineLimit: 0 },
  server: {
    // Harus sama dengan devUrl di tauri.conf.json.
    host: "127.0.0.1",
    port: 1420,
    strictPort: true,
    // Catatan rilis di docs/ ikut dibundel (releaseNotes.ts).
    fs: { allow: [".", "../../docs/release-notes"] },
    watch: { ignored: ["**/src-tauri/**"] },
  },
});
