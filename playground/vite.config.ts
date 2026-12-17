import { defineConfig } from "vite";

// base "./" so the build works from any path (GitHub Pages project sites live under /<repo>/)
export default defineConfig({ base: "./", build: { target: "es2022", assetsInlineLimit: 0 } });
