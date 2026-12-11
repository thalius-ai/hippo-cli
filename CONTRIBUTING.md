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

Branch from `main` and open a PR. CI runs format, lint, tests and the dependency audit on Linux and macOS. Changes to output or the full-screen app need a screenshot in the PR.

## Releasing

Releases are cut by the maintainers. Bump `version` in the root `Cargo.toml`, merge to `main`, then push a tag `vX.Y.Z`. [`release.yml`](.github/workflows/release.yml) then:

1. checks (format, lint, tests, `cargo deny`);
2. builds macOS arm64 + x64 (joined into one universal binary) and static Linux x64 + arm64;
3. signs and notarizes the macOS binary;
4. publishes the GitHub release with archives, `.deb` files, `install.sh`, `SHA256SUMS` and build attestations;
5. updates the Homebrew tap, the npm packages and the apt repository.

Run it from the Actions tab (`workflow_dispatch`) to build everything without publishing.

| Secret or variable | Used for |
| --- | --- |
| `APPLE_CERT_P12`, `APPLE_CERT_PASSWORD`, `APPLE_TEAM_ID`, `APPLE_ID`, `APPLE_APP_PASSWORD` | Developer ID signing and notarization |
| `HOMEBREW_TAP_TOKEN` | Pushing the formula to `thalius-ai/homebrew-tap` |
| npm trusted publisher for this repository and `release.yml` (no token) | `@thalius/hippo` and its four platform packages |
| `APT_GPG_KEY`, `R2_ACCOUNT_ID`, `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY`, variable `APT_R2_BUCKET` | The signed apt repository at `apt.thalius.ai` |

A publishing step whose secrets are missing skips and says so.
