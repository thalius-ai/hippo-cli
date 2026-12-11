# hippo

Hippocampus in your terminal. Sign in, search your workspace's documents, import files and read folder summaries, from scripts or in the full-screen `hippo cli` app. Runs on macOS and Linux (Ubuntu 22.04+, Debian 11+), x64 and arm64.

## Install

| Where | Command |
| --- | --- |
| Homebrew (macOS, Linux) | `brew install thalius-ai/tap/hippo` |
| npm (Node 18+) | `npm install -g @thalius/hippo` |
| apt (Ubuntu, Debian) | see below |
| Script | `curl -fsSL https://github.com/thalius-ai/hippo-apps/releases/latest/download/install.sh \| sh` |

apt, once:

```sh
sudo install -d -m 0755 /etc/apt/keyrings
curl -fsSL https://apt.thalius.ai/hippo.gpg | sudo tee /etc/apt/keyrings/thalius-hippo.gpg > /dev/null
sudo tee /etc/apt/sources.list.d/thalius-hippo.sources > /dev/null <<'EOF'
Types: deb
URIs: https://apt.thalius.ai
Suites: stable
Components: main
Signed-By: /etc/apt/keyrings/thalius-hippo.gpg
EOF
sudo apt update && sudo apt install hippo
```

## Sign in

```sh
hippo login
```

`hippo login` shows a code and opens the browser. Sign in, check the code matches and approve. Over SSH or without a browser, open the address on any device (a phone works). The connection then appears in Hippocampus under Connect to your AI, where it can be removed. `hippo logout` revokes it.

The sign-in renews itself. It is kept in the macOS Keychain, or on Linux in `~/.config/hippo/` as a file only you can read.

## Commands

| Command | What it does | Credits |
| --- | --- | --- |
| `hippo status` | API address, sign-in, plan, credits | free |
| `hippo credits` | Plan, credits left, prices, accepted file types | free |
| `hippo ls` | Folders you can see | free |
| `hippo ls <folder>` | A folder's summary and the questions it answers | free |
| `hippo search <words> [--folder F] [--tag T] [--doc ID] [--long]` | Extracts that match, by meaning, with document, section and page | per search |
| `hippo ingest <files…> --folder F [--recursive] [--no-wait]` | Import files with progress | per page |
| `hippo job <id>` | An import's state | free |
| `hippo info <id>` | A document's title, tags, date | free |
| `hippo pdf <id> [-o file]` | Download the original PDF | free |
| `hippo cli` | Full-screen app: Search, Browse, Import | as above |
| `hippo api GET\|POST <path> [-d json]` | Any API route, raw JSON | as the route |
| `hippo completions bash\|zsh\|fish` | Shell completions | |

### hippo cli

| Key | Does |
| --- | --- |
| `1` `2` `3` (or F1–F3) | Search, Browse, Import |
| Enter | Search · search in the selected folder · next field / start import |
| ↑ ↓ | Move through results or folders |
| `i` (Browse) | Import into the selected folder |
| `a` (after an import) | Search the folder you imported into |
| Esc | Stop typing · in Search, back to all folders |
| `q` or Ctrl+C | Quit |

## Scripts and CI

- `--json` on every command prints the API's answer as JSON.
- Without a terminal, colours and spinners switch off. `NO_COLOR` and `--no-color` work too.
- Exit codes: 0 ok · 1 error · 2 bad input · 3 not signed in · 4 out of credits · 5 not found · 6 no access · 7 too many requests · 8 no connection.
- In CI, sign in as an API client from Settings → API clients: set `HIPPO_CLIENT_ID` and `HIPPO_CLIENT_SECRET`. `HIPPO_TOKEN` takes a ready access token.
- `--profile <name>` or `HIPPO_PROFILE` keeps several sign-ins apart.

```sh
hippo search "notice period" --folder Contracts --json | jq '.sources[0].text'
```

## Build from source

Rust 1.85 or newer:

```sh
cargo build --release      # target/release/hippo
cargo test
cargo clippy --all-targets -- -D warnings
cargo deny check           # advisories, licences, sources
```

`crates/hippo-core` holds the API client, sign-in and token storage; `crates/hippo-cli` the `hippo` binary. The desktop apps will share `hippo-core`.

## Releasing

Push a tag `vX.Y.Z` on main. [`.github/workflows/release.yml`](.github/workflows/release.yml) checks, builds four binaries (macOS universal, Linux x64 and arm64 static), signs and notarizes the macOS one, and publishes to GitHub Releases (with SHA256SUMS and build attestations), the Homebrew tap, npm and the apt repository. Run it by hand with `dry_run` to build without publishing.

| Secret or variable | For |
| --- | --- |
| `APPLE_CERT_P12`, `APPLE_CERT_PASSWORD`, `APPLE_TEAM_ID`, `APPLE_ID`, `APPLE_APP_PASSWORD` | Developer ID signing and notarization |
| `HOMEBREW_TAP_TOKEN` | Push to `thalius-ai/homebrew-tap` |
| npm trusted publisher for this repository and workflow (no token) | `@thalius/hippo` and its four platform packages |
| `APT_GPG_KEY`, `R2_ACCOUNT_ID`, `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY`, variable `APT_R2_BUCKET` | Signed apt repository on Cloudflare R2 (`apt.thalius.ai`) |

A step whose secrets are missing skips publishing and says so.

## Licence

MIT © 2026 Thalius AI AB
