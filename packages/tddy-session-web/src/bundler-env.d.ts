/**
 * The env the bundler inlines at build time (`import.meta.env`), as this package reads it.
 * Deliberately not Vite's own `vite/client` types, which belong to the packages that bundle.
 */

interface ImportMetaEnv {
  [key: string]: string | undefined;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
