import { defineConfig } from "vitest/config";
import { transformSync } from "oxc-transform";

/** Minimal Vite plugin that strips TypeScript types using oxc-transform. */
function oxcTransform() {
  return {
    name: "oxc-transform",
    enforce: "pre",
    transform(code, id) {
      if (!id.endsWith(".ts")) {
        return null;
      }

      const result = transformSync(id, code, { typescript: true });

      if (result.errors && result.errors.length > 0) {
        throw new Error(
          `oxc-transform errors in ${id}:\n${result.errors.join("\n")}`,
        );
      }

      return { code: result.code, map: result.map };
    },
  };
}

export default defineConfig({
  plugins: [oxcTransform()],
  test: {
    environment: "node",
    globals: true,
    include: ["tests/**/*_test.ts"],
  },
});
