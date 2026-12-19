# IronDesk — Windows Control Plugin for DSH

[![CI](https://github.com/YOUR-ORG/irondesk/actions/workflows/ci.yml/badge.svg)](https://github.com/YOUR-ORG/irondesk/actions/workflows/ci.yml)

IronDesk is a Windows desktop control plugin for DeepSeek Harness (DSH),
implemented in Rust with [`microsoft/windows-rs`](https://github.com/microsoft/windows-rs).
It uses an explicit JSONL protocol and an allowlisted DSH tool bridge instead
of arbitrary shell execution.

> Update the badge URL if the repository is moved to another GitHub organization.

## DSH plugin wrapper

This directory is also a DSH bundle. `lib/index.js` registers the
`irondesk` model tool and bridges each call to the Rust JSONL binary
without invoking a shell. On Windows, package installation automatically
runs `cargo build --release` when the binary is missing:

```powershell
npm install
```

Automatic build requires Rust/Cargo to be installed and available on `PATH`.
For deployment without Rust, publish a package containing
`bin/irondesk.exe`, or set `IRONDESK_BIN` to an existing executable.

Set `IRONDESK_BIN` if the executable is outside this package.
The bundle manifest is [cordis.patch.yml](cordis.patch.yml), and the tool
bridge is [lib/index.js](lib/index.js).

## Repository layout

* `src/main.rs` — Rust JSONL controller.
* `lib/index.js` — DSH/Cordis bridge.
* `cordis.patch.yml` — DSH bundle manifest.
* `.github/workflows/ci.yml` — Windows Rust and Node.js CI.

## Running the controller

```powershell
cargo build --release
'{"id":1,"command":"capabilities"}' | .\target\release\irondesk.exe
```

Each line on stdin is a JSON request, and each line on stdout is a JSON response:

```json
{"id":1,"command":"list_windows"}
{"id":2,"command":"launch","args":{"command":"notepad.exe"}}
{"id":3,"command":"send_keys","args":{"virtual_keys":[65]}}
```

## Commands

`capabilities`, `system_info`, `list_windows`, `foreground_window`, `launch`, `kill_process`, `send_keys`, `mouse_move`, `mouse_click`, `clipboard_get`, `set_foreground_window`.

The command list is also returned by `capabilities` at runtime.

The process never executes arbitrary shell code. Dangerous operations (`kill_process`, input, and process launch) are exposed only through explicitly named commands. `clipboard_get`, registry access, and screenshots currently return an explicit `unsupported` response; they are reserved until a policy/permission layer, correct clipboard ownership, and an image encoder are implemented.

## Architecture and extension

* `Request`/`Response` provide a stable JSONL transport suitable for a DSH/Cordis bridge or a stdio-hosted plugin.
* `platform` isolates the Windows API and provides a diagnostic fallback on other operating systems.
* Add new windows-rs capabilities as separate commands with argument validation and capability discovery.
* For production, run the process with a separate Windows token/job object, an allowlisted command set, and an audit log.

The `windows` crate is configured with the Foundation, GDI, Registry, Threading, ToolHelp, Shell, Accessibility, Input, and WindowsAndMessaging modules so API coverage can be extended without changing the transport.

## License

IronDesk is available under the [MIT License](LICENSE).
