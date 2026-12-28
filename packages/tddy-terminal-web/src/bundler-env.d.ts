/**
 * The env the bundler inlines at build time (`import.meta.env`) and the styles it serves, as this
 * package reads them. Deliberately not Vite's own `vite/client` types, which belong to the packages
 * that bundle.
 */

interface ImportMetaEnv {
  [key: string]: string | undefined;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}

declare module "*.css" {
  const css: string;
  export default css;
}
