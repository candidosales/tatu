import { defineConfig, loadEnv, lazyPlugins } from 'vite-plus'
import react from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'
import { tanstackStart } from '@tanstack/react-start/plugin/vite'

// The backend reads its port from `PORT` (see `config/development.yaml`:
// `get_env(name="PORT", default="5150")`), so this proxy has to read the same
// variable. Hardcoding the default silently sends every `/api` call to 5150 the
// moment anyone overrides it.
//
// `loadEnv` is Vite's own reader; the empty prefix takes shell variables too.
// It is used here for the dev server only — nothing is exposed to the client.
export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, '..', '')
  const backendPort = env.PORT || '5150'

  return {
    fmt: {
      singleQuote: true,
      semi: false,
      ignorePatterns: ['src/bindings/**', 'src/routeTree.gen.ts', 'src/fonts/**'],
    },
    lint: {
      ignorePatterns: ['src/bindings/**', 'src/routeTree.gen.ts', 'dist/**', '.server/**'],
      jsPlugins: [
        { name: 'vite-plus', specifier: 'vite-plus/oxlint-plugin' },
        'oxlint-tailwindcss',
      ],
      settings: { tailwindcss: { entryPoint: 'src/index.css' } },
      // Start/end classes instead of left/right, so Arabic mirrors with `dir="rtl"`.
      rules: {
        'vite-plus/prefer-vite-plus-imports': 'error',
        'tailwindcss/enforce-logical': ['error', { direction: 'inline' }],
      },
      options: { typeAware: true, typeCheck: true },
    },
    // SPA mode: the build prerenders one `index.html` shell; Loco serves it
    // for every client route. No Node server runs in production.
    plugins: lazyPlugins(() => [
      tanstackStart({ spa: { enabled: true, prerender: { outputPath: '/index' } } }),
      react(),
      tailwindcss(),
    ]),
    // Loco serves `dist`; the server bundle only exists to render the shell.
    environments: {
      client: { build: { outDir: 'dist' } },
      ssr: { build: { outDir: '.server' } },
    },
    server: {
      port: 5173,
      proxy: { '/api': `http://localhost:${backendPort}` },
    },
  }
})
