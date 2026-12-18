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
- **Automate**: `--json` output and stable exit codes, for scripts, cron jobs and CI.

---

## Install

hippo is new and its packages go live one by one. Each table says what works today; the rest follows soon.

### macOS

macOS 12 or newer, on Apple silicon or Intel.

| Way | Command | Status |
| --- | --- | --- |
| Homebrew | `brew install thalius-ai/tap/hippo` | **Available** |
| Install script | `curl -fsSL https://github.com/thalius-ai/hippo-cli/releases/latest/download/install.sh \| sh` | **Available** |
| Download | `hippo-<version>-macos-universal.tar.gz` from [Releases](https://github.com/thalius-ai/hippo-cli/releases) | **Available** |
| npm | `npm install -g @thalius/hippo` | **Available** |
| From source | [Build from source](#build-from-source) | **Available** |

**Homebrew** is the easiest way. `brew upgrade` keeps hippo up to date, and shell completions and man pages come with it:

```sh
brew install thalius-ai/tap/hippo
hippo login
```

hippo is signed with a Developer ID and notarized by Apple, so macOS opens it without a warning.

### Linux

Ubuntu 22.04 or newer, Debian 11 or newer, and any other Linux on x64 or arm64: Fedora, Arch, Alpine, Raspberry Pi OS (64-bit) and containers. hippo is one program with no dependencies.

| Way | Command | Status |
| --- | --- | --- |
| Install script | `curl -fsSL https://github.com/thalius-ai/hippo-cli/releases/latest/download/install.sh \| sh` | **Available** |
| Homebrew | `brew install thalius-ai/tap/hippo` | **Available** |
| `.deb` file | `sudo apt install ./hippo_<version>_amd64.deb` from [Releases](https://github.com/thalius-ai/hippo-cli/releases) | **Available** |
| Download | `hippo-<version>-linux-x64.tar.gz` or `hippo-<version>-linux-arm64.tar.gz` | **Available** |
| apt (Ubuntu, Debian) | `sudo apt install hippo`, after adding the repository below | **Available** |
| npm | `npm install -g @thalius/hippo` | **Available** |
| From source | [Build from source](#build-from-source) | **Available** |

**The install script** is the quickest way on any Linux:

```sh
curl -fsSL https://github.com/thalius-ai/hippo-cli/releases/latest/download/install.sh | sh
```

**apt** is the usual way on Ubuntu and Debian, and `apt upgrade` keeps hippo up to date. Add the repository once, then install:

```sh
sudo install -d -m 0755 /etc/apt/keyrings
curl -fsSL https://apt.thalius.ai/hippo.gpg | sudo tee /etc/apt/keyrings/thalius-hippo.gpg > /dev/null
printf 'Types: deb\nURIs: https://apt.thalius.ai\nSuites: stable\nComponents: main\nSigned-By: /etc/apt/keyrings/thalius-hippo.gpg\n' \
  | sudo tee /etc/apt/sources.list.d/thalius-hippo.sources > /dev/null
sudo apt update && sudo apt install hippo
```

The install script checks the download against the published SHA-256 checksums and installs to `~/.local/bin`, without root. `HIPPO_INSTALL_DIR` and `HIPPO_VERSION` pick the folder and the version, for example in a Dockerfile:

```dockerfile
RUN curl -fsSL https://github.com/thalius-ai/hippo-cli/releases/latest/download/install.sh \
    | HIPPO_INSTALL_DIR=/usr/local/bin sh
```

### Windows

Windows 10 or 11, on x64.

| Way | Command | Status |
| --- | --- | --- |
| Scoop | `scoop bucket add thalius https://github.com/thalius-ai/scoop-bucket` then `scoop install thalius/hippo` | Coming with the next release |
| winget | `winget install Thalius.Hippo` | Coming with the next release |
| Download | `hippo-<version>-windows-x64.zip` from [Releases](https://github.com/thalius-ai/hippo-cli/releases) | Coming with the next release |
| WSL | Run the Linux version in [WSL](https://learn.microsoft.com/windows/wsl/install), the Windows Subsystem for Linux | **Available** |
| From source | [Build from source](#build-from-source) | **Available** |

**The download** is one program, `hippo.exe`. Unzip it and put `hippo.exe` in a folder on your `PATH`. For example, in PowerShell:

```powershell
Expand-Archive hippo-<version>-windows-x64.zip -DestinationPath $env:LOCALAPPDATA\hippo
$dir = "$env:LOCALAPPDATA\hippo\hippo-<version>-windows-x64"
[Environment]::SetEnvironmentVariable("Path", [Environment]::GetEnvironmentVariable("Path", "User") + ";$dir", "User")
```

Then open a new PowerShell window and run `hippo login`. To update, unzip the new version over the old one.

The download is not code-signed yet, so Windows SmartScreen may warn the first time you run it. Check it against `SHA256SUMS` first; see [Check a download](#check-a-download).

**WSL** works today. In PowerShell:

```powershell
wsl --install -d Ubuntu
```

Then open Ubuntu and follow the [Linux](#linux) instructions.

### Build from source

Works on macOS, Linux and Windows. Install Rust from [rustup.rs](https://rustup.rs) (on Windows it also installs the Visual Studio C++ build tools it needs), then:

```sh
cargo install --locked --git https://github.com/thalius-ai/hippo-cli hippo-cli
hippo --version
```

`hippo` lands in `~/.cargo/bin` (`%USERPROFILE%\.cargo\bin` on Windows). For the man pages and shell completions, see [Help](#help) and [Shell completions](#shell-completions).

### Check a download

Every release carries `SHA256SUMS` and build attestations, so you can confirm a file was built here from this repository:

```sh
sha256sum --check --ignore-missing SHA256SUMS
gh attestation verify hippo-<version>-linux-x64.tar.gz --repo thalius-ai/hippo-cli
```

On Windows, `Get-FileHash hippo-<version>-windows-x64.zip` in PowerShell prints the SHA-256 to compare with the line in `SHA256SUMS`.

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

hippo prints a link and a short code, and opens your browser where it can. Sign in to Hippocampus, check that the page shows the same code and approve. That's all: hippo keeps the sign-in and renews it by itself, so you sign in once per computer.

| Where you are | What happens |
| --- | --- |
| Mac | The browser opens by itself. |
| Linux desktop | The browser opens by itself. |
| Windows | The browser opens by itself. |
| SSH session, server, container, WSL | Open the link hippo prints on any device, your laptop or phone included, sign in and approve. |
| CI job | Nobody is there to approve. Use an API client; see [CI jobs](#ci-jobs-sign-in-as-an-api-client). |

`hippo login --no-browser` never opens a browser and only prints the link and the code.

The connection appears in Hippocampus under **Connect to your AI** → **Connected apps**, where you can revoke it at any time. On the computer itself:

```sh
hippo status    # sign-in, plan and credits
hippo logout    # sign out and revoke this computer's access
```

**Where the sign-in is kept:** in the macOS Keychain on a Mac. On Linux, in `~/.config/hippo/`, in a file only your user can read. On Windows, in `%LOCALAPPDATA%\thalius\hippo\data\`, in the local part of your user profile: only you, Windows itself (SYSTEM) and the computer's administrators can read it, and it never roams to other computers. hippo never prints or logs it.

**Several accounts or workspaces:** give each its own profile.

```sh
hippo login --profile work
hippo --profile work search "quarterly targets"
export HIPPO_PROFILE=work                     # or for the whole shell session
```

### On a server or in a cron job

Sign in once on the machine itself, over SSH. You approve on your laptop or phone.

1. Connect to the machine as the user that will run the job.
2. Run `hippo login`. It prints a link and a code.
3. Open the link on your laptop or phone, sign in, check the code and approve.
4. Run `hippo status`. It shows `signed in (renews by itself)`.

Jobs that run as this user now use this sign-in. For example, a crontab line that imports a folder of reports every morning at 6:

```sh
0 6 * * * /usr/bin/hippo ingest /srv/reports --recursive --folder Reports >> "$HOME/hippo.log" 2>&1
```

Cron does not read your shell's `PATH`, so give hippo's full path: `command -v hippo` shows it. If a job ends with exit code 3, the sign-in has ended (for example, it was revoked under **Connected apps**): run `hippo login` on the machine again.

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

`hippo setup` keeps the key in the macOS Keychain on a Mac and in a file only you can read on Linux and Windows. Each question costs one Hippocampus search plus what your AI provider charges. The extracts from your documents go to the provider you choose; with Vertex AI they stay in your Google Cloud project, and with Ollama on your computer. For Claude on Vertex AI, enable the model in the project's Model Garden first.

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

**Cloud drives.** hippo reads the folder that the Google Drive, OneDrive, Dropbox, iCloud Drive or Box app keeps on your computer; it never signs in to those services. On a Mac they are in `~/Library/CloudStorage` and iCloud Drive; on Windows, Google Drive is its own drive (often `G:`), and OneDrive, Dropbox and iCloud Drive are in your user folder. Two things to know:

- **Online-only files** (shown in the cloud app with a cloud icon) are not on your computer yet. `hippo ingest` leaves them out and says how many; add `--download` to let the cloud app fetch and import them. In `hippo cli`, hippo asks first and shows their number and size. hippo recognises online-only files on macOS and Windows, from the file's details alone: it never opens one to find out.
- **Google Docs, Sheets and Slides** appear as small link files (`.gdoc`, `.gsheet`, `.gslides`) that hold no content. Download them as PDF or Word in Google Drive first.

`--dry-run` shows what an import would take and what it would leave out, without importing or downloading anything. It uses no credits and needs no sign-in:

```sh
hippo ingest ~/Library/CloudStorage/GoogleDrive-*/"My Drive"/Contracts --recursive --dry-run
```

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
| **4 Import** | Opens on the places to import from: this folder, your home folder and the Google Drive, OneDrive, Dropbox, iCloud Drive or Box folders that sync to this computer, and on Windows every drive. Online-only files are marked; hippo asks before it downloads them. ↑ ↓ move, → into a folder, ← back up, Space marks a file or folder, `a` marks every file here, Enter imports, `s` returns to the places. `f` types the Hippocampus folder to import into. |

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

### CI jobs: sign in as an API client

On a CI runner nobody can approve a sign-in. Use an API client instead: a program with its own id and secret, not a person. It reads only the folders shared with it, and its searches and imports use the workspace's credits.

1. In Hippocampus, open **Settings** → **Workspace** → **API clients**. You see it if you are the workspace's owner or an administrator, and the workspace's plan includes API access.
2. Create a client: give it a name and choose **Read** or **Read and import** (needed for `hippo ingest`). Copy the client id and secret. The secret is shown only once.
3. Share each folder the job needs: open the folder, choose **Share**, and pick the client under **Share with an API client**. **Viewer** lets it read; **Editor** also lets it import. A new client can read nothing until you share a folder with it.
4. Give hippo the id and secret:

```sh
export HIPPO_CLIENT_ID=...
export HIPPO_CLIENT_SECRET=...
hippo status    # shows "API client from HIPPO_CLIENT_ID"
hippo ls        # the folders shared with the client
```

When both are set, hippo uses the API client instead of `hippo login`. Each hippo command gets a new token, and a client gets at most 30 tokens an hour, so keep a job under 30 hippo commands an hour.

A GitHub Actions job that keeps a repository's docs in a folder shared with the client as Editor:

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
| `HIPPO_CLIENT_ID`, `HIPPO_CLIENT_SECRET` | Sign in as an API client; see [CI jobs](#ci-jobs-sign-in-as-an-api-client) |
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
| PowerShell | `$PROFILE` | `hippo completions powershell \| Out-String \| Invoke-Expression` |

---

## Update and remove

| Installed with | Update | Remove |
| --- | --- | --- |
| Homebrew | `brew upgrade hippo` | `brew uninstall hippo` |
| apt | `sudo apt update && sudo apt upgrade` | `sudo apt remove hippo` |
| npm | `npm update -g @thalius/hippo` | `npm uninstall -g @thalius/hippo` |
| Install script | Run the script again | `rm ~/.local/bin/hippo` |
| From source | Run the `cargo install` line again | `cargo uninstall hippo-cli` |
| Scoop | `scoop update hippo` | `scoop uninstall hippo` |
| winget | `winget upgrade Thalius.Hippo` | `winget uninstall Thalius.Hippo` |
| Windows download | Unzip the new version over the old one | Delete the folder with `hippo.exe` and take it off your `PATH` |

Run `hippo logout` first if you also want to revoke this computer's access. Settings live in `~/.config/hippo/` on Linux, `~/Library/Application Support/ai.thalius.hippo/` on macOS and `%APPDATA%\thalius\hippo\config\` on Windows, where the sign-in is in `%LOCALAPPDATA%\thalius\hippo\data\`.

---

## Troubleshooting

| You see | Do this |
| --- | --- |
| ``Not signed in. Run `hippo login` first.`` | Run `hippo login`. With `--profile`, sign in to that profile. On a server, sign in as the user that runs the job. |
| `Your sign-in has expired or was revoked.` | The connection was revoked under **Connect to your AI** → **Connected apps**, or Hippocampus ended the sign-in. Run `hippo login` again. |
| The browser doesn't open at sign-in | Open the link hippo prints on any device, check the code and approve. |
| `Sign-in failed: Client authentication failed.` | `HIPPO_CLIENT_ID` or `HIPPO_CLIENT_SECRET` is wrong, or the API client was deleted. Check both, or make a new secret with **Rotate secret** under **Settings** → **Workspace** → **API clients**. |
| `Not enough credits` | `hippo credits` shows what is left and when it renews. Add credits in Hippocampus under Billing. |
| `skipped: type not accepted` | Convert the file to PDF, Word, PowerPoint, Excel, Markdown or text. |
| `no original PDF for this document` | Text and Markdown imports keep no PDF. |
| `Could not reach Hippocampus` | Check the connection. Behind a company proxy, set `HTTPS_PROXY`. |
| `command not found: hippo` after the install script | Add `~/.local/bin` to your `PATH`, as the script suggests. |
| `hippo` is not recognized, on Windows | Put the folder with `hippo.exe` on your `PATH`, then open a new PowerShell window. |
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
