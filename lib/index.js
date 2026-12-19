import { spawn } from 'node:child_process';
import { access } from 'node:fs/promises';
import { constants } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const PACKAGE_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
// ctx.tools is a required Cordis service used by the plugin registration below.
export const inject = ['tools'];

const COMMANDS = [
  'capabilities', 'system_info', 'list_windows', 'foreground_window',
  'launch', 'kill_process', 'send_keys', 'mouse_move', 'mouse_click',
  'clipboard_get', 'clipboard_set', 'registry_get', 'registry_set',
  'screenshot', 'set_foreground_window',
];

const OUTPUT = {
  schema: {
    type: 'object',
    additionalProperties: true,
    properties: {
      ok: { type: 'boolean' },
      result: {},
      error: { type: 'string' },
    },
  },
  render: (_args, value) => [{ type: 'text', text: JSON.stringify(value, null, 2) }],
};

async function executablePath(config = {}) {
  const candidates = [
    config.binaryPath,
    process.env.IRONDESK_BIN,
    join(PACKAGE_ROOT, 'bin', 'irondesk.exe'),
    join(PACKAGE_ROOT, 'target', 'release', 'irondesk.exe'),
    join(PACKAGE_ROOT, '..', '..', '..', '..', '..', 'Projects', 'RustWin', 'target', 'release', 'irondesk.exe'),
    join(PACKAGE_ROOT, 'target', 'debug', 'irondesk.exe'),
    join(PACKAGE_ROOT, 'target', 'release', 'irondesk'),
    join(PACKAGE_ROOT, 'target', 'debug', 'irondesk'),
  ].filter(Boolean);
  for (const candidate of candidates) {
    try { await access(candidate, constants.X_OK); return candidate; } catch {}
  }
  throw new Error('IronDesk binary not found. Build with `cargo build --release` or set IRONDESK_BIN.');
}

function runRust(binary, request, timeoutMs) {
  return new Promise((resolvePromise, reject) => {
    const child = spawn(binary, [], { stdio: ['pipe', 'pipe', 'pipe'], windowsHide: true });
    let stdout = '';
    let stderr = '';
    const timer = setTimeout(() => {
      child.kill();
      reject(new Error(`Windows control plugin timed out after ${timeoutMs} ms`));
    }, timeoutMs);
    child.stdout.setEncoding('utf8');
    child.stderr.setEncoding('utf8');
    child.stdout.on('data', chunk => { stdout += chunk; });
    child.stderr.on('data', chunk => { stderr += chunk; });
    child.once('error', error => { clearTimeout(timer); reject(error); });
    child.once('close', code => {
      clearTimeout(timer);
      const line = stdout.trim().split(/\r?\n/, 1)[0];
      if (!line) return reject(new Error(`Rust plugin returned no JSON (exit ${code}): ${stderr}`));
      try { resolvePromise(JSON.parse(line)); }
      catch (error) { reject(new Error(`Rust plugin returned invalid JSON: ${error.message}`)); }
    });
    child.stdin.end(`${JSON.stringify(request)}\n`);
  });
}

async function execute(args = {}, execution, config) {
  const command = String(args.command || '').trim();
  if (!COMMANDS.includes(command)) {
    throw new Error(`Unknown Windows command '${command}'. Allowed: ${COMMANDS.join(', ')}`);
  }
  const binary = await executablePath(config);
  const response = await runRust(binary, {
    id: args.id ?? null,
    command,
    args: args.args && typeof args.args === 'object' ? args.args : {},
  }, Number(config.timeoutMs) || 20000);
  if (response?.ok === false) throw new Error(response.error || 'Windows control command failed');
  // The tool schema accepts error only as a string. Omit Rust's null success field.
  if (response && response.error == null) delete response.error;
  return response;
}

export const name = 'dsh-plugin-irondesk';

export function apply(ctx, config = {}) {
  ctx.tools.register({
    name: 'irondesk',
    description: 'Control a Windows desktop through an explicit allowlisted Rust windows-rs command. Privileged actions (launch, kill_process, keyboard/mouse input, foreground changes) require user intent and must not be inferred. Never use this tool for arbitrary shell execution.',
    parameters: {
      type: 'object',
      required: ['command'],
      properties: {
        id: { type: ['string', 'number', 'null'] },
        command: { type: 'string', enum: COMMANDS },
        args: { type: 'object', additionalProperties: true },
      },
      additionalProperties: false,
    },
    output: OUTPUT,
    execute: (args, execution) => execute(args, execution, config),
  });
}
