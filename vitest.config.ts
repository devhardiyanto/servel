import { defineConfig } from 'vitest/config'
import { resolve } from 'path'

// Unit test fungsi murni frontend (`npm run test:unit`). Kova Editor
// (`src/editor`) tidak diuji di sini.
export default defineConfig({
  resolve: {
    alias: {
      '@': resolve(import.meta.dirname, 'src'),
    },
  },
  test: {
    include: ['src/**/*.test.ts'],
    exclude: ['src/editor/**', 'node_modules/**'],
    environment: 'node',
  },
})
