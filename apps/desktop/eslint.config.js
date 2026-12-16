import tseslint from "typescript-eslint";
export default [
  ...tseslint.configs.recommended,
  { ignores: ["src/generated.ts"] },
];
