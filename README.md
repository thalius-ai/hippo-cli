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
  <a href="#macos">macOS</a> ·
  <a href="#linux">Linux</a> ·
  <a href="#windows">Windows</a> ·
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

- **Ask** in any language and get a short answer with its sources, written by the AI you choose (Claude, Gemini, OpenAI, Vertex AI in your Google Cloud, or a local Ollama).
- **Search by meaning**, in any language, and get the exact extract with its document, section and page.
- **Import** files or whole folders, with progress for each file.
- **Browse** your folders with the arrow keys and read the summary Hippocampus keeps for each, with the questions it can answer.
- **Automate**: `--json` output, stable exit codes and API-client sign-in for CI jobs.

---

## Install

hippo is new and its packages go live one by one. Each table says what works today; the rest follows soon.

### macOS

macOS 12 or newer, on Apple silicon or Intel.

| Way | Command | Status |
| --- | --- | --- |
| Homebrew | `brew install thalius-ai/tap/hippo` | Coming soon |
| npm | `npm install -g @thalius/hippo` | Coming soon |
| Install script | `curl -fsSL https://github.com/thalius-ai/hippo-cli/releases/latest/download/install.sh \| sh` | With the first release |
| Download | `hippo-<version>-macos-universal.tar.gz` from [Releases](https://github.com/thalius-ai/hippo-cli/releases) | With the first release |
| From source | [Build from source](#build-from-source) | **Available now** |

- **Homebrew** keeps hippo up to date with `brew upgrade` and installs shell completions and man pages.
- **npm** needs Node.js 18 or newer. It installs only the program for your Mac and runs nothing during installation.

### Linux

Ubuntu 22.04 or newer, Debian 11 or newer, and any other Linux on x64 or arm64: Fedora, Arch, Alpine, Raspberry Pi OS (64-bit) and containers. hippo is one program with no dependencies.

| Way | Command | Status |
| --- | --- | --- |
| apt (Ubuntu, Debian) | `sudo apt install hippo`, after adding the repository below | Coming soon |
| Homebrew | `brew install thalius-ai/tap/hippo` | Coming soon |
| npm | `npm install -g @thalius/hippo` | Coming soon |
| Install script | `curl -fsSL https://github.com/thalius-ai/hippo-cli/releases/latest/download/install.sh \| sh` | With the first release |
| `.deb` file | `sudo apt install ./hippo_<version>_amd64.deb` from [Releases](https://github.com/thalius-ai/hippo-cli/releases) | With the first release |
| Download | `hippo-<version>-linux-x64.tar.gz` or `hippo-<version>-linux-arm64.tar.gz` | With the first release |
| From source | [Build from source](#build-from-source) | **Available now** |

**apt** will be the usual way on Ubuntu and Debian. Add the repository once, then install:

```sh
sudo install -d -m 0755 /etc/apt/keyrings
curl -fsSL https://apt.thalius.ai/hippo.gpg | sudo tee /etc/apt/keyrings/thalius-hippo.gpg > /dev/null
printf 'Types: deb\nURIs: https://apt.thalius.ai\nSuites: stable\nComponents: main\nSigned-By: /etc/apt/keyrings/thalius-hippo.gpg\n' \
  | sudo tee /etc/apt/sources.list.d/thalius-hippo.sources > /dev/null
sudo apt update && sudo apt install hippo
```

**The install script** suits servers and containers. It checks the download against the published SHA-256 checksums and installs to `~/.local/bin`, without root. `HIPPO_INSTALL_DIR` and `HIPPO_VERSION` pick the folder and the version, for example in a Dockerfile:

```dockerfile
RUN curl -fsSL https://github.com/thalius-ai/hippo-cli/releases/latest/download/install.sh \
    | HIPPO_INSTALL_DIR=/usr/local/bin sh
```

### Windows

A Windows version is planned. Until then, run hippo in [WSL](https://learn.microsoft.com/windows/wsl/install), the Windows Subsystem for Linux. In PowerShell:

```powershell
wsl --install -d Ubuntu
```

Then open Ubuntu and follow the [Linux](#linux) instructions.

### Build from source

Works today on macOS and Linux. Install Rust from [rustup.rs](https://rustup.rs), then:

```sh
cargo install --locked --git https://github.com/thalius-ai/hippo-cli hippo-cli
hippo --version
```

`hippo` lands in `~/.cargo/bin`. For the man pages and shell completions, see [Help](#help) and [Shell completions](#shell-completions).

### Check a download

Every release carries `SHA256SUMS` and build attestations, so you can confirm a file was built here from this repository:

```sh
sha256sum --check --ignore-missing SHA256SUMS
gh attestation verify hippo-<version>-linux-x64.tar.gz --repo thalius-ai/hippo-cli
```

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
| winget, Scoop | With the Windows version |

---

## Quick start

```sh
hippo login                                   # sign in once
hippo ls                                      # the folders you can see
hippo search "notice period" --folder Contracts
hippo setup                                   # once: the AI that writes the answers
hippo ask "Which contracts renew automatically?"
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

### Ask

```sh
hippo ask "Which supplier contracts renew automatically?"
hippo ask "What is our notice period?" --folder Contracts
```

Hippocampus finds the matching extracts (one search), and an AI you choose writes a short answer that cites them as [S1], [S2]…, followed by the sources. Questions and answers can be in any language.

The answer comes from your own AI account. Choose it once: open `hippo cli` and Chat asks for it (pick the provider, paste the key, pick the model), or run:

```sh
hippo setup             # pick Anthropic, Gemini, OpenAI, Vertex AI or Ollama, then the key (or project), then the model
hippo setup --status    # which AI and model are in use
hippo setup --forget    # remove saved keys
```

The key is checked right away by listing the models it can use, which costs nothing. In Chat, press `a` to change the AI later.

| AI | Key | Default model |
| --- | --- | --- |
| Anthropic Claude | `ANTHROPIC_API_KEY` or `hippo setup` | `claude-opus-5-5` |
| Google Gemini (key from Google AI Studio, or a Google Cloud API key with the Gemini API on) | `GEMINI_API_KEY` or `hippo setup` | `gemini-flash-latest` |
| OpenAI | `OPENAI_API_KEY` or `hippo setup` | `gpt-5.4-mini` |
| Google Cloud Vertex AI: Claude or Gemini in your Google Cloud project | none: uses your `gcloud` sign-in (`gcloud auth application-default login`, or a service account) | `claude-opus-5-5` |
| Ollama, on your computer | none | the first model you pulled |

`hippo setup` keeps the key in the macOS Keychain on a Mac and in a file only you can read on Linux. Each question costs one Hippocampus search plus what your AI provider charges. The extracts from your documents go to the provider you choose; with Vertex AI they stay in your Google Cloud project, and with Ollama on your computer. For Claude on Vertex AI, enable the model in the project's Model Garden first.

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

**Cloud drives.** hippo reads the folder that the Google Drive, OneDrive, Dropbox, iCloud Drive or Box app keeps on your computer; it never signs in to those services. Two things to know:

- **Online-only files** (shown in the cloud app with a cloud icon) are not on your computer yet. `hippo ingest` leaves them out and says how many; add `--download` to let the cloud app fetch and import them. In `hippo cli`, hippo asks first and shows their number and size. hippo recognises online-only files on macOS.
- **Google Docs, Sheets and Slides** appear as small link files (`.gdoc`, `.gsheet`, `.gslides`) that hold no content. Download them as PDF or Word in Google Drive first.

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

Only `search`, `ask` and `ingest` use credits; every other command is free.

### Help

```sh
hippo --help
hippo search --help
man hippo                    # the manual, with examples
man hippo-search             # one page per command
```

Built from source? Write the man pages with `hippo man --dir ~/.local/share/man/man1`.

---

## The full-screen app

```sh
hippo cli
```

Chat, search, browse and import in one screen. Press **1** to **4** (or F1 to F4) to switch.

<table>
  <tr>
    <td width="50%"><img src="docs/images/cli-browse.png" alt="Browse view: folders on the left, the selected folder's summary and questions on the right"></td>
    <td width="50%"><img src="docs/images/cli-import.png" alt="Import view: files and target folder, with progress for three files"></td>
  </tr>
  <tr>
    <td align="center"><b>3 Browse</b>: folders and their summaries</td>
    <td align="center"><b>4 Import</b>: pick files on your computer</td>
  </tr>
</table>

| View | What you do there |
| --- | --- |
| **1 Chat** | Type a question and press Enter. Answers stream in with their sources; follow-up questions keep the conversation. Ctrl+N starts a new chat; `a` changes the AI. The first time, Chat asks which AI to use and for its key. |
| **2 Search** | Type and press Enter; ↑ ↓ move through the extracts. `/` starts a new search with an empty field. |
| **3 Browse** | ↑ ↓ move, → opens a folder, ← goes back one level. The right side shows the folder's summary and the questions it answers. `c`, `s` and `i` chat about, search or import into the highlighted folder. |
| **4 Import** | Opens on the places to import from: this folder, your home folder and the Google Drive, OneDrive, Dropbox, iCloud Drive or Box folders that sync to this computer. ↑ ↓ move, → into a folder, ← back up, Space marks a file or folder, `a` marks every file here, Enter imports, `s` returns to the places. `f` types the Hippocampus folder to import into. |

Everywhere: Esc stops typing, `q` or Ctrl+C quits.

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
| `HIPPO_AI_PROVIDER`, `HIPPO_AI_MODEL` | The AI and model for answers, instead of `hippo setup` |
| `ANTHROPIC_API_KEY`, `GEMINI_API_KEY`, `OPENAI_API_KEY` | That provider's key |
| `OLLAMA_HOST` | Where Ollama runs (default `http://127.0.0.1:11434`) |
| `GOOGLE_CLOUD_PROJECT`, `GOOGLE_CLOUD_LOCATION` | Project and region for Vertex AI (default region `global`) |
| `HIPPO_AI_BASE_URL` | Send AI requests through a company gateway or proxy |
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
| From source | Run the `cargo install` line again | `cargo uninstall hippo-cli` |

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

Still stuck? Write to [support@thalius.ai](mailto:support@thalius.ai) or [open an issue](https://github.com/thalius-ai/hippo-cli/issues) with the command you ran and what it printed. Leave out anything private.

---

## Privacy and security

- hippo talks only to Hippocampus, over HTTPS, and only when you run a command. No tracking and no telemetry.
- It reads only the files you name and sends them only to the folder you choose.
- Your sign-in stays in the Keychain or a file only your user can read, and `hippo logout` revokes it on the server too.
- Releases are built on GitHub from this repository, with published checksums and build attestations.

Found a security problem? Report it privately through [GitHub security advisories](https://github.com/thalius-ai/hippo-cli/security/advisories/new), not as an issue.

## Contributing

Bug reports and ideas are welcome as [issues](https://github.com/thalius-ai/hippo-cli/issues); questions go to [support@thalius.ai](mailto:support@thalius.ai). To work on hippo, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

[MIT](LICENSE) © 2026 Thalius AI AB
