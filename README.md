<p align="center">
  <img src="docs/images/logo.png" width="88" alt="">
</p>

<h1 align="center">hippo</h1>

<p align="center">
  <b>Hippocampus in your terminal.</b><br>
  Search your team's documents, import files and read folder summaries,<br>
  from a script or in a full-screen app. macOS and Linux.
</p>

<p align="center">
  <a href="https://github.com/thalius-ai/hippo-cli/actions/workflows/ci.yml"><img src="https://github.com/thalius-ai/hippo-cli/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-8a5cf6" alt="MIT licence"></a>
  <img src="https://img.shields.io/badge/macOS-arm64%20%7C%20x64-555" alt="macOS arm64 and x64">
  <img src="https://img.shields.io/badge/Linux-x64%20%7C%20arm64-555" alt="Linux x64 and arm64">
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#everyday-use">Everyday use</a> ·
  <a href="#the-full-screen-app">Full-screen app</a> ·
  <a href="#scripts-and-automation">Scripts</a> ·
  <a href="#troubleshooting">Troubleshooting</a>
</p>

<p align="center">
  <img src="docs/images/cli-search.png" alt="hippo cli: searching all folders for notice periods; four extracts on the left, the selected one in full on the right" width="900">
</p>

**hippo** is the command-line client for [Hippocampus](https://www.thalius.ai), your team's shared memory of documents. It signs in as you and sees exactly what you see in the web app.

- **Search by meaning**, in any language, and get the exact extract with its document, section and page.
- **Import** files or whole folders, with progress for each file.
- **Browse** folders and read the summary Hippocampus keeps for each, with the questions it can answer.
- **Automate**: `--json` output, stable exit codes and API-client sign-in for CI jobs.

---

## Install

| | macOS | Ubuntu / Debian | Other Linux |
| --- | :---: | :---: | :---: |
| [Homebrew](#homebrew) | ✓ recommended | ✓ | ✓ |
| [apt](#apt-ubuntu-and-debian) | | ✓ recommended | |
| [npm](#npm) | ✓ | ✓ | ✓ |
| [Install script](#install-script) | ✓ | ✓ | ✓ recommended |
| [Download](#download) | ✓ | ✓ | ✓ |

Supported: macOS 12 or newer (Apple silicon and Intel), Ubuntu 22.04 or newer, Debian 11 or newer, and any Linux on x64 or arm64. On Linux, hippo is a single static program with no dependencies, so it also runs on Fedora, Arch, Alpine and in containers.

### Homebrew

macOS and Linux:

```sh
brew install thalius-ai/tap/hippo
```

Updates come with `brew upgrade`. Shell completions and man pages are installed for you.

### apt (Ubuntu and Debian)

Add the Thalius package repository once:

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
```

Then install:

```sh
sudo apt update
sudo apt install hippo
```

Updates come with `sudo apt upgrade`. Works on amd64 and arm64 (Raspberry Pi 4 and 5 included).

### npm

Needs Node.js 18 or newer:

```sh
npm install -g @thalius/hippo
```

npm installs only the program for your computer; nothing runs during installation. Updates: `npm update -g @thalius/hippo`.

### Install script

For servers, containers and any Linux:

```sh
curl -fsSL https://github.com/thalius-ai/hippo-cli/releases/latest/download/install.sh | sh
```

The script downloads the latest release, checks it against the published SHA-256 checksums and installs it to `~/.local/bin`. Nothing runs as root. To install elsewhere or pin a version:

```sh
curl -fsSL https://github.com/thalius-ai/hippo-cli/releases/latest/download/install.sh \
  | HIPPO_INSTALL_DIR=/usr/local/bin HIPPO_VERSION=0.1.0 sh
```

In a Dockerfile:

```dockerfile
RUN curl -fsSL https://github.com/thalius-ai/hippo-cli/releases/latest/download/install.sh \
    | HIPPO_INSTALL_DIR=/usr/local/bin sh
```

### Download

Every [release](https://github.com/thalius-ai/hippo-cli/releases) has:

| File | For |
| --- | --- |
| `hippo-<version>-macos-universal.tar.gz` | macOS, Apple silicon and Intel |
| `hippo-<version>-linux-x64.tar.gz` | Linux on x64 |
| `hippo-<version>-linux-arm64.tar.gz` | Linux on arm64 |
| `hippo_<version>_amd64.deb`, `hippo_<version>_arm64.deb` | Ubuntu and Debian without the repository: `sudo apt install ./hippo_<version>_amd64.deb` |
| `SHA256SUMS` | Checksums of all of the above |

Each archive holds the `hippo` program, shell completions and man pages. To check that a download was built here from this repository:

```sh
sha256sum --check --ignore-missing SHA256SUMS
gh attestation verify hippo-<version>-linux-x64.tar.gz --repo thalius-ai/hippo-cli
```

### Windows

Not yet. Until there is a Windows build, install hippo in [WSL](https://learn.microsoft.com/windows/wsl/install) with the Linux instructions above.

### More package catalogues

Planned, so hippo can be installed with each system's own tools:

| Catalogue | Install command, once listed |
| --- | --- |
| Homebrew core | `brew install hippo` |
| Ubuntu PPA | `sudo add-apt-repository ppa:thalius/hippo` |
| Debian archive | `sudo apt install hippo`, without adding a repository |
| Fedora COPR | `sudo dnf copr enable thalius/hippo && sudo dnf install hippo` |
| Arch User Repository | `yay -S hippo-bin` |
| Nix | `nix profile install nixpkgs#hippo` |
| winget, Scoop | With the Windows build |

---

## Quick start

```sh
hippo login                                   # sign in once
hippo ls                                      # the folders you can see
hippo search "notice period" --folder Contracts
hippo cli                                     # the full-screen app
```

---

## Signing in

```sh
hippo login
```

hippo shows a short code and opens your browser. Sign in to Hippocampus, check that the code matches and approve. That's all: hippo keeps the sign-in and renews it by itself.

| Where you are | What happens |
| --- | --- |
| Mac | The browser opens by itself. |
| Linux desktop | The browser opens by itself. |
| SSH session, server, container | hippo prints the address and the code. Open the address on any device, your phone included, and enter the code. |
| CI job | Sign in as an API client instead; see [Scripts and automation](#scripts-and-automation). |

The connection appears in Hippocampus under **Connect to your AI**, where you can remove it at any time. On the computer itself:

```sh
hippo status    # who you are signed in as, plan and credits
hippo logout    # sign out and revoke this computer's access
```

**Where the sign-in is kept:** in the macOS Keychain on a Mac. On Linux, in `~/.config/hippo/`, in a file only your user can read. hippo never prints or logs it.

**Several accounts or workspaces:** give each its own profile.

```sh
hippo login --profile work
hippo --profile work search "quarterly targets"
export HIPPO_PROFILE=work                     # or for the whole shell session
```

---

## Everyday use

### Search

```sh
hippo search "notice period" --folder Contracts
```

<img src="docs/images/search.png" alt="hippo search: four extracts, each with document, section, page and text" width="760">

| Option | Does |
| --- | --- |
| `--folder <name>` | Only one folder |
| `--tag <tag>` | Only documents with this tag; repeat for more |
| `--all-tags` | With several tags, match all of them |
| `--doc <id>` | Only these documents; repeat for more |
| `--long` | Whole extracts instead of the first lines |

Search by meaning, not exact words, and in any language: `hippo search "uppsägningstid"` finds notice periods in English contracts too. Each search uses credits.

### Import

```sh
hippo ingest report.pdf --folder Reports
hippo ingest ~/Downloads/contracts/*.pdf --folder Contracts
hippo ingest ./handbook --recursive --folder "HR policies"
```

<img src="docs/images/ingest.png" alt="hippo ingest: three files, one imported, two still processing with a percentage" width="760">

hippo uploads each file, then waits until Hippocampus has read it. A folder that doesn't exist yet is created. Files of a type Hippocampus doesn't take are skipped with a note. Accepted types: PDF, Word (`.docx`), PowerPoint (`.pptx`), Excel (`.xlsx`), Markdown and plain text. Importing uses credits per page.

`--no-wait` returns right after the upload and prints a job id; `hippo job <id>` shows how far it got.

### Folders, credits and documents

```sh
hippo ls                     # your folders
hippo ls Contracts           # what a folder holds, and the questions it answers
hippo credits                # plan, credits left, prices, accepted file types
hippo info <document-id>     # title, tags, date
hippo pdf <document-id>      # download the original PDF
```

<img src="docs/images/credits.png" alt="hippo credits and hippo ls: plan, credits left, prices and the list of folders" width="760">

Only `search` and `ingest` use credits; every other command is free.

### Help

```sh
hippo --help
hippo search --help
man hippo                    # the manual, with examples
man hippo-search             # one page per command
```

---

## The full-screen app

```sh
hippo cli
```

Search, browse and import in one screen. Press **1**, **2** or **3** to switch.

<table>
  <tr>
    <td width="50%"><img src="docs/images/cli-browse.png" alt="Browse view: folders on the left, the selected folder's summary and questions on the right"></td>
    <td width="50%"><img src="docs/images/cli-import.png" alt="Import view: files and target folder, with progress for three files"></td>
  </tr>
  <tr>
    <td align="center"><b>2 Browse</b>: folders and their summaries</td>
    <td align="center"><b>3 Import</b>: a file or a whole folder</td>
  </tr>
</table>

| Key | Search | Browse | Import |
| --- | --- | --- | --- |
| Enter | Search | Search in this folder | Next field, then start |
| ↑ ↓ | Move through results | Move through folders | |
| `i` | | Import into this folder | |
| `a` | | | Search what you just imported |
| Esc | Stop typing · back to all folders | | Stop typing |
| `1` `2` `3` or F1 F2 F3 | Switch view | Switch view | Switch view |
| `q` or Ctrl+C | Quit | Quit | Quit |

The credits in the top-right corner update after every search and import.

---

## Scripts and automation

Every command takes `--json` and prints Hippocampus's answer as JSON, ready for `jq`:

```sh
# The titles of the documents that match
hippo search "data retention" --json | jq -r '.sources[].document_title' | sort -u

# Credits left, as a number
hippo credits --json | jq '.meter.included_granted - .meter.included_consumed + .meter.added_balance'

# Every folder, one per line
hippo ls --json | jq -r '.folders[]'
```

Without a terminal, colours and spinners switch off by themselves. `NO_COLOR=1` or `--no-color` turns colours off anywhere.

### Exit codes

| Code | Means |
| :---: | --- |
| 0 | Done |
| 1 | Error |
| 2 | Bad input: a missing file, a wrong id or option |
| 3 | Not signed in, or the sign-in expired |
| 4 | Not enough credits |
| 5 | Not found |
| 6 | No access |
| 7 | Too many requests; try again shortly |
| 8 | No connection to Hippocampus |

### Sign-in for CI jobs and servers

Create an API client in Hippocampus under **Settings → API clients**, then give hippo its id and secret:

```sh
export HIPPO_CLIENT_ID=...
export HIPPO_CLIENT_SECRET=...
hippo ls
```

A GitHub Actions job that keeps a repository's docs in Hippocampus:

```yaml
- name: Send the docs to Hippocampus
  env:
    HIPPO_CLIENT_ID: ${{ secrets.HIPPO_CLIENT_ID }}
    HIPPO_CLIENT_SECRET: ${{ secrets.HIPPO_CLIENT_SECRET }}
  run: |
    npm install -g @thalius/hippo
    hippo ingest docs --recursive --folder "Engineering docs"
```

### Environment variables

| Variable | Does |
| --- | --- |
| `HIPPO_CLIENT_ID`, `HIPPO_CLIENT_SECRET` | Sign in as an API client |
| `HIPPO_TOKEN` | Use this access token instead of `hippo login` |
| `HIPPO_PROFILE` | Sign-in profile, as `--profile` |
| `HIPPO_TOKEN_STORE=file` | On macOS, keep the sign-in in a file instead of the Keychain |
| `HIPPO_CONFIG_DIR` | Where hippo keeps its settings |
| `HTTPS_PROXY`, `NO_PROXY` | Reach Hippocampus through a proxy |
| `NO_COLOR` | No colours |

### Any API call

`hippo api` calls any route of the [Hippocampus API](https://www.thalius.ai/developers) with your sign-in and prints the JSON:

```sh
hippo api GET /folders
hippo api POST /search -d '{"query": "renewal", "folder_name": "Contracts"}'
```

---

## Shell completions

Homebrew and apt install them for you. After npm, the install script or a download, add one line to your shell's startup file:

| Shell | Add to | Line |
| --- | --- | --- |
| zsh | `~/.zshrc` | `source <(hippo completions zsh)` |
| bash | `~/.bashrc` | `source <(hippo completions bash)` |
| fish | `~/.config/fish/config.fish` | `hippo completions fish \| source` |

---

## Update and remove

| Installed with | Update | Remove |
| --- | --- | --- |
| Homebrew | `brew upgrade hippo` | `brew uninstall hippo` |
| apt | `sudo apt update && sudo apt upgrade` | `sudo apt remove hippo` |
| npm | `npm update -g @thalius/hippo` | `npm uninstall -g @thalius/hippo` |
| Install script | Run the script again | `rm ~/.local/bin/hippo` |

Run `hippo logout` first if you also want to revoke this computer's access. Settings live in `~/.config/hippo/` on Linux and `~/Library/Application Support/ai.thalius.hippo/` on macOS.

---

## Troubleshooting

| You see | Do this |
| --- | --- |
| `Not signed in. Run hippo login first.` | Run `hippo login`. With `--profile`, sign in to that profile. |
| `Your sign-in has expired or was revoked.` | The connection was removed in Hippocampus or not used for a long time. Run `hippo login` again. |
| The browser doesn't open at sign-in | Open the address hippo prints on any device and enter the code. |
| `Not enough credits` | `hippo credits` shows what is left and when it renews. Add credits in Hippocampus under Billing. |
| `skipped: type not accepted` | Convert the file to PDF, Word, PowerPoint, Excel, Markdown or text. |
| `no original PDF for this document` | Text and Markdown imports keep no PDF. |
| `Could not reach Hippocampus` | Check the connection. Behind a company proxy, set `HTTPS_PROXY`. |
| `command not found: hippo` after the install script | Add `~/.local/bin` to your `PATH`, as the script suggests. |
| Odd characters in `hippo cli` | Use a terminal with UTF-8 and a font that has box-drawing characters (any modern terminal does). |

Still stuck? [Open an issue](https://github.com/thalius-ai/hippo-cli/issues) with the command you ran and what it printed. Leave out anything private.

---

## Privacy and security

- hippo talks only to Hippocampus, over HTTPS, and only when you run a command. No tracking and no telemetry.
- It reads only the files you name and sends them only to the folder you choose.
- Your sign-in stays in the Keychain or a file only your user can read, and `hippo logout` revokes it on the server too.
- Releases are built on GitHub from this repository, with published checksums and build attestations.

Found a security problem? Report it privately through [GitHub security advisories](https://github.com/thalius-ai/hippo-cli/security/advisories/new), not as an issue.

## Contributing

Bug reports and ideas are welcome as [issues](https://github.com/thalius-ai/hippo-cli/issues). To build hippo yourself, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

[MIT](LICENSE) © 2026 Thalius AI AB
