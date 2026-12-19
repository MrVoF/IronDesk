import { access } from 'node:fs/promises';
import { constants } from 'node:fs';
import { spawn } from 'node:child_process';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const binary = join(root, 'target', 'release', process.platform === 'win32' ? 'irondesk.exe' : 'irondesk');

try {
  await access(binary, constants.X_OK);
  console.log(`[irondesk] binary already exists: ${binary}`);
  process.exit(0);
} catch {}

if (process.platform !== 'win32') {
  console.warn('[irondesk] Windows binary is not built on a non-Windows host. Set IRONDESK_BIN on the target machine.');
  process.exit(0);
}

console.log('[irondesk] Rust binary not found; building with cargo build --release...');
const child = spawn('cargo', ['build', '--release'], { cwd: root, stdio: 'inherit', windowsHide: true });
child.once('error', error => {
  console.error(`[irondesk] automatic build failed: ${error.message}`);
  console.error('[irondesk] Install Rust/cargo or set IRONDESK_BIN to an existing irondesk.exe.');
  process.exitCode = 1;
});
child.once('exit', code => {
  if (code !== 0) {
    console.error(`[irondesk] cargo build exited with code ${code}.`);
    process.exitCode = code || 1;
  } else {
    console.log(`[irondesk] binary built: ${binary}`);
  }
});
