# IronDesk — Windows Control Plugin for DSH

[![CI](https://github.com/YOUR-ORG/irondesk/actions/workflows/ci.yml/badge.svg)](https://github.com/YOUR-ORG/irondesk/actions/workflows/ci.yml)

IronDesk is a Windows desktop control plugin for DeepSeek Harness (DSH),
implemented in Rust with [`microsoft/windows-rs`](https://github.com/microsoft/windows-rs).
It uses an explicit JSONL protocol and an allowlisted DSH tool bridge instead
of arbitrary shell execution.

> Replace `YOUR-ORG/irondesk` in this badge after creating the GitHub repository.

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

## Запуск

```powershell
cargo build --release
'{"id":1,"command":"capabilities"}' | .\target\release\irondesk.exe
```

Каждая строка stdin — JSON-запрос, каждая строка stdout — JSON-ответ:

```json
{"id":1,"command":"list_windows"}
{"id":2,"command":"launch","args":{"command":"notepad.exe"}}
{"id":3,"command":"send_keys","args":{"virtual_keys":[65]}}
```

## Команды

`capabilities`, `system_info`, `list_windows`, `foreground_window`, `launch`, `kill_process`, `send_keys`, `mouse_move`, `mouse_click`, `clipboard_get`, `set_foreground_window`.

The command list is also returned by `capabilities` at runtime.

Процесс не исполняет произвольный shell-код. Опасные операции (`kill_process`, ввод, запуск процесса) доступны только отдельными явно названными командами. `clipboard_get`, реестр и скриншоты пока возвращают явный `unsupported`: они зарезервированы до добавления policy/permission слоя, корректного владения буфером и кодировщика изображений.

## Архитектура и расширение

* `Request`/`Response` — стабильный JSONL транспорт, пригодный для DSH/Cordis bridge или stdio-hosted plugin.
* `platform` изолирует Windows API и оставляет диагностический fallback на других ОС.
* Новые возможности windows-rs следует добавлять отдельными командами с валидацией аргументов и capability discovery.
* Для production рекомендуется запускать процесс с отдельным Windows token/job object, allowlist команд и audit log.

Библиотека `windows` подключена с модулями Foundation, GDI, Registry, Threading, ToolHelp, Shell, Accessibility, Input и WindowsAndMessaging, чтобы расширять покрытие API без смены транспорта.

## License

IronDesk is available under the [MIT License](LICENSE).
