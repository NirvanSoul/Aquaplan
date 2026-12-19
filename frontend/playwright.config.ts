import { defineConfig } from '@playwright/test';

/**
 * E2E contra el servidor Axum real (que sirve la SPA compilada) con el seed sintético de 900 personas.
 * Usa scripts/e2e.sh, que levanta BD + servidor y resiembra al terminar.
 *
 * - AQUAPLAN_BASE_URL: por defecto http://127.0.0.1:8080
 * - AQUAPLAN_CHROMIUM: ruta a un Chromium/headless shell ya instalado (no se descargan navegadores). Ejemplo:
 *   ~/Library/Caches/ms-playwright/chromium_headless_shell-1259/chrome-headless-shell-mac-arm64/chrome-headless-shell
 */
const executablePath = process.env.AQUAPLAN_CHROMIUM || undefined;

export default defineConfig({
  testDir: './e2e',
  // Las pruebas mutan la misma base y comparten estado: ejecución serie.
  workers: 1,
  fullyParallel: false,
  retries: 0,
  reporter: [['list']],
  use: {
    baseURL: process.env.AQUAPLAN_BASE_URL ?? 'http://127.0.0.1:8080',
    viewport: { width: 1366, height: 768 },
    locale: 'es-ES',
    launchOptions: executablePath ? { executablePath } : {},
  },
});
