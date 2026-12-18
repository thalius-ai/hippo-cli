# Contributing to hippo

## Build and test

Rust 1.85 or newer (CI uses the version in `rust-toolchain.toml`).

```sh
cargo build --release          # target/release/hippo
cargo test
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo deny check               # advisories, licences, sources (cargo install cargo-deny)
```

| Path | Holds |
| --- | --- |
| `crates/hippo-core` | API client, sign-in (device flow, refresh, API clients), token storage. Shared with the future desktop apps. |
| `crates/hippo-cli` | The `hippo` program: commands, output, man pages, the full-screen app (`src/tui`). |
| `packaging/` | Release scripts: archives, `.deb`, Homebrew formula, npm packages, apt repository, install script, macOS signing. |
| `docs/images/` | README screenshots. |

Point a build at another API with `HIPPO_API_URL` (https, or http on 127.0.0.1 for a local test server).

## Dependencies

Every new crate needs a reason in the PR: its job, licence, maintainer and downloads. `cargo deny check` must pass: RustSec advisories, permissive licences only, crates.io only, no OpenSSL. Renovate proposes updates after a 7-day wait; nothing merges by itself.

## Pull requests

Branch from `main` and open a PR. CI runs format, lint and tests on Linux, macOS and Windows, and the dependency audit on Linux. Changes to output or the full-screen app need a screenshot in the PR.

## Releasing

Releases are cut by the repository owner; see [RELEASING.md](RELEASING.md).
