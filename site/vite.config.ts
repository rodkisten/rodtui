import { defineConfig } from 'vite'
import { tanstackStart } from '@tanstack/react-start/plugin/vite'
import react from '@vitejs/plugin-react'
import tailwind from '@tailwindcss/vite'
import mdx from 'fumadocs-mdx/vite'

export default defineConfig({
  base: '/tui/',
  plugins: [mdx(), tailwind(), tanstackStart(), react()],
})
