# Contributing to IronDesk

## Development setup

IronDesk is a Windows-first Rust project with a small Node.js DSH bridge.

1. Install stable Rust, Node.js 20+, and npm.
2. Clone the repository.
3. Run `cargo build` and `node --check lib/index.js`.

## Before opening a pull request

```powershell
cargo fmt -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
cargo build --release
node --check lib/index.js
```

Keep Windows API operations explicit and allowlisted. Do not add arbitrary
shell execution, hidden input injection, or undocumented privileged behavior.

