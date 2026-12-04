# Deployment

Production: https://rod.migos.club/tui/docs

The application is mounted under `/tui`. Keep the router basepath, Vite asset base, Fumadocs URLs and WASM URLs aligned. Cloudflare must route only `/tui` and `/tui/*` to this application, preserving other applications on the shared hostname. Do not replace the hostname-wide Worker or DNS record without inspecting existing routing.

Build the WASM bindings before building the site. Validate direct navigation to `/tui/docs`, nested documentation, `/tui/playground`, and the WASM asset before promoting a preview.
