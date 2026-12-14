import nextVitals from "eslint-config-next/core-web-vitals";
import nextTs from "eslint-config-next/typescript";
import { defineConfig, globalIgnores } from "eslint/config";

const eslintConfig = defineConfig([
  ...nextVitals,
  ...nextTs,
  globalIgnores([
    ".next/**",
    "out/**",
    "build/**",
    "target/**",
    "src-tauri/target/**",
    "src-tauri/gen/**",
    "next-env.d.ts",
  ]),
]);

export default eslintConfig;
