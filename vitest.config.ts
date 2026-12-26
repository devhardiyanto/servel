import { defineConfig } from 'vitest/config'
import { resolve } from 'path'

// Unit test frontend (`npm run test:unit`). Fungsi murni Kova Editor juga punya
// tes Node di `src/editor/tests/*.test.mjs`, dijalankan terpisah.
export default defineConfig({
  resolve: {
    alias: {
      '@': resolve(import.meta.dirname, 'src'),
    },
  },
  test: {
    include: ['src/**/*.test.ts'],
    exclude: ['node_modules/**'],
    environment: 'node',
  },
})
