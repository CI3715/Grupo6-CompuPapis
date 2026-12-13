import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  output: "export",
  trailingSlash: true,

  turbopack: {
    rules: {
      "**/globals.css": {
        loaders: ["@tailwindcss/turbopack"],
        as: "*.css",
      },
    },
  },

  experimental: {
    agentFeedback: true,
    // TypeScript 5: comprobar tipos mediante su API sin depender de stdout de un subproceso.
    useTypeScriptCli: false,
  },
};

export default nextConfig;
