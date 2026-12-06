import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import type { Connect } from 'vite';
import { defineConfig } from 'vite';

const dailyDir = path.resolve(fileURLToPath(new URL('.', import.meta.url)), '../daily-out');
const dailyName = /^(?:\d{4}-\d{2}-\d{2}\.json|LICENSE|LICENSE-DATA\.md)$/;

function serveDaily(
  req: Connect.IncomingMessage,
  res: import('node:http').ServerResponse,
  next: Connect.NextFunction,
): void {
  const raw = (req.url ?? '').split('?')[0] ?? '';
  if (!raw.startsWith('/daily/')) {
    next();
    return;
  }
  let name = raw.slice('/daily/'.length);
  try {
    name = decodeURIComponent(name);
  } catch {
    next();
    return;
  }
  if (!dailyName.test(name)) {
    next();
    return;
  }
  const file = path.join(dailyDir, name);
  if (!fs.existsSync(file) || !fs.statSync(file).isFile()) {
    next();
    return;
  }
  res.setHeader(
    'Content-Type',
    name.endsWith('.json') ? 'application/json; charset=utf-8' : 'text/plain; charset=utf-8',
  );
  fs.createReadStream(file).pipe(res);
}

export default defineConfig({
  base: process.env.VITE_BASE ?? '/',
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  plugins: [
    {
      name: 'daily-out',
      configureServer(server) {
        server.middlewares.use(serveDaily);
      },
      configurePreviewServer(server) {
        server.middlewares.use(serveDaily);
      },
    },
  ],
  build: {
    outDir: 'dist',
  },
});
