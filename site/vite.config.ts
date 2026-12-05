import { defineConfig } from 'vite'
import { tanstackStart } from '@tanstack/react-start/plugin/vite'
import react from '@vitejs/plugin-react'
import tailwind from '@tailwindcss/vite'
import mdx from 'fumadocs-mdx/vite'
import { cloudflare } from '@cloudflare/vite-plugin'

export default defineConfig({
  base: '/',
  plugins: [
    cloudflare({ viteEnvironment: { name: 'ssr' } }),
    mdx(),
    tailwind(),
    tanstackStart(),
    react(),
  ],
})
