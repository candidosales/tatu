import { defineConfig, loadEnv, lazyPlugins } from 'vite-plus'
import react from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'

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
    fmt: { singleQuote: true, semi: false, ignorePatterns: ['src/bindings/**'] },
    lint: {
      ignorePatterns: ['src/bindings/**', 'dist/**'],
      jsPlugins: [{ name: 'vite-plus', specifier: 'vite-plus/oxlint-plugin' }],
      rules: { 'vite-plus/prefer-vite-plus-imports': 'error' },
      options: { typeAware: true, typeCheck: true },
    },
    plugins: lazyPlugins(() => [react(), tailwindcss()]),
    build: { outDir: 'dist' },
    server: {
      port: 5173,
      proxy: { '/api': `http://localhost:${backendPort}` },
    },
  }
})
