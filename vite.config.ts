import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
export default defineConfig({
  plugins: [vue()],
  build: {
    target: 'es2022',
    assetsInlineLimit: 1000000,
    cssCodeSplit: false,
    modulePreload: false,
    sourcemap: false,
  },
})
