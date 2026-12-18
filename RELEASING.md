# Releasing hippo (repository owner)

The owner's checklist: what to set up once so a release reaches every channel, and how to cut a release. Tick items as they are done; the README's install tables turn from "Coming soon" to available as each channel goes live.

## 1. One-time setup

| # | Item | Where | Needed for | Status |
| :---: | --- | --- | --- | --- |
| 1 | Mailbox `support@thalius.ai` | Mail provider | Contact in README and `.deb` packages | ☐ |
| 2 | Repository `thalius-ai/hippo-cli`, public, Actions on | GitHub | Everything | ☑ |
| 3 | Private vulnerability reporting on | GitHub → hippo-cli → Settings → Security | README "Privacy and security" link | ☑ |
| 4 | Repository `thalius-ai/homebrew-tap` + deploy key with write access, private key in secret `HOMEBREW_TAP_SSH_KEY` | GitHub | `brew install thalius-ai/tap/hippo` | ☑ |
| 5 | npm organisation `thalius` and trusted publishers for 5 packages | npmjs.com | `npm install -g @thalius/hippo` | ☐ |
| 6 | Apt signing key, private key in secret `APT_GPG_KEY` | GitHub secrets | apt repository | ☑ (fingerprint 9FBB A06D 114D 2A1C 5452 072F 618E FAB6 C7CE CEC8) |
| 7 | R2 bucket served at `apt.thalius.ai`, API token in secrets | Cloudflare | apt repository | Bucket `hippo-apt`, domain, `R2_ACCOUNT_ID`, `APT_R2_BUCKET` ☑ · token ☐ |
| 8 | Developer ID certificate (personal account for now) and notarization password in secrets | developer.apple.com | Signed macOS downloads, no Gatekeeper warning | Key, team, Apple ID ☑ · certificate, app password ☐ |
| 9 | Windows code-signing certificate (not set up; the Windows zip ships unsigned) | A certificate authority or Azure Trusted Signing | Signed `hippo.exe`, fewer SmartScreen warnings | ☐ |
| 10 | Repository `thalius-ai/scoop-bucket` + deploy key with write access, private key in secret `SCOOP_BUCKET_SSH_KEY` | GitHub | `scoop install thalius/hippo` | ☑ |
| 11 | First winget submission, by hand (see below) | microsoft/winget-pkgs | `winget install Thalius.Hippo` | ☐ |

The release workflow skips any channel whose secrets are missing and says so, so a release can go out before every item is ticked.

### 4. Homebrew tap

1. Create the public repository `thalius-ai/homebrew-tap` with a README.
2. Make an SSH key pair for it (`ssh-keygen -t ed25519 -N "" -f tap_key`).
3. In homebrew-tap → Settings → Deploy keys, add `tap_key.pub` with **Allow write access**.
4. In hippo-cli → Settings → Secrets and variables → Actions, add secret `HOMEBREW_TAP_SSH_KEY` with the contents of `tap_key`. Delete both files.

### 5. npm

1. Sign in at npmjs.com with two-factor authentication on.
2. Create the free organisation `thalius` (Add organisation, unlimited public packages).
3. For each package, add a trusted publisher of type GitHub Actions: organisation `thalius-ai`, repository `hippo-cli`, workflow `release.yml`, and leave "Allow npm publish" unticked (staged publishing only). Packages: `@thalius/hippo`, `@thalius/hippo-darwin-arm64`, `@thalius/hippo-darwin-x64`, `@thalius/hippo-linux-x64`, `@thalius/hippo-linux-arm64`.
4. Set the repository variable `NPM_PUBLISH` to `true`.
5. Release within 2 days: npm drops a new trusted publisher that is not used in that time. If it lapses, add it again.
6. After each release, approve the 5 staged versions on npmjs.com (your avatar → Staged Packages) with your security key: the 4 platform packages first, then `@thalius/hippo`.

No npm token is stored anywhere; npm checks that the publish comes from this repository's release workflow.

### 6. Apt signing key

Make a signing key without a passphrase, used only for this repository:

```sh
export GNUPGHOME="$(mktemp -d)"
gpg --batch --passphrase '' --quick-gen-key "Thalius hippo apt <support@thalius.ai>" ed25519 sign 5y
gpg --armor --export-secret-keys | gh secret set APT_GPG_KEY --repo thalius-ai/hippo-cli
gpg --armor --export > hippo-apt-public.asc     # keep; the workflow publishes it too
```

Keep an offline copy of the secret key in the company password manager. Losing it means every apt user must re-add the repository.

### 7. Cloudflare R2 for apt.thalius.ai

1. Cloudflare → R2 → Create bucket `hippo-apt` (location automatic).
2. Bucket → Settings → Custom domains → Connect `apt.thalius.ai`.
3. R2 → Manage API tokens → Create API token: permission **Object Read & Write**, only bucket `hippo-apt`. An **Account** API token keeps working if a person leaves; it needs the Super Administrator of the Cloudflare account. A **User** API token works the same until its owner leaves the account.
4. In hippo-cli → Settings → Secrets and variables → Actions:
   - secrets `R2_ACCOUNT_ID` (shown on the R2 overview), `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY`;
   - variable `APT_R2_BUCKET` = `hippo-apt`.

### 8. Apple signing and notarization

Signed with the Developer ID Application certificate of Maksym Moneta's Apple Developer account (team `8LV55TY28E`), valid until January 2028. The private key was made on the devbox and never left it except as a GitHub secret; a backup is in `/config/.staging/apple-devid/` (move it to the password manager).

| Secret | Holds | Set |
| --- | --- | --- |
| `APPLE_DEVID_KEY` | The private key (PEM) | ☑ |
| `APPLE_TEAM_ID` | `8LV55TY28E` | ☑ |
| `APPLE_ID` | The Apple ID e-mail of the account | ☑ |
| `APPLE_DEVID_CERT` | The certificate from Apple, base64: `base64 -i ~/Downloads/developerID_application.cer \| gh secret set APPLE_DEVID_CERT -R thalius-ai/hippo-cli` | ☐ |
| `APPLE_APP_PASSWORD` | An app-specific password from account.apple.com → Sign-In and Security, named "hippo notarization": `gh secret set APPLE_APP_PASSWORD -R thalius-ai/hippo-cli` and paste it | ☐ |

Without `APPLE_DEVID_CERT` the build stays unsigned; without `APPLE_APP_PASSWORD` it is signed but not notarized.

### 10. Scoop bucket

Set up on 18 Dec 2026 like the Homebrew tap: public repository `thalius-ai/scoop-bucket` (MIT), a write deploy key "hippo-cli release workflow", its private key in secret `SCOOP_BUCKET_SSH_KEY`. After each release the `scoop` job writes `bucket/hippo.json` there. Without the secret the job prints the manifest and pushes nothing.

### 11. winget, first submission

Each release carries `winget-manifests-<version>.zip` with the three manifests for `Thalius.Hippo`, in the folder layout of [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs). Nothing submits them automatically: that needs a GitHub token with access to a fork of winget-pkgs, which does not exist. For the first release with a Windows build, on a Windows computer:

```powershell
winget install Microsoft.WingetCreate
Expand-Archive winget-manifests-<version>.zip -DestinationPath winget
winget validate --manifest winget\manifests\t\Thalius\Hippo\<version>
winget install --manifest winget\manifests\t\Thalius\Hippo\<version>   # needs "winget settings --enable LocalManifestFiles" as admin
wingetcreate submit winget\manifests\t\Thalius\Hippo\<version>        # opens the PR to microsoft/winget-pkgs; signs in to GitHub
```

Or copy the folder into a fork of winget-pkgs and open the PR by hand. Microsoft's checks and review take a few days. Later versions: `wingetcreate update Thalius.Hippo --version <version> --urls <zip url> --submit`, or the same steps.

## 2. Cut a release

1. Set `version` in the root `Cargo.toml` (for example `0.1.0`), run `cargo build` so `Cargo.lock` follows, open a PR and merge it.
2. Optional dry run: Actions → release → Run workflow (dry run on). It builds every file and publishes nothing.
3. Tag and push:

   ```sh
   git checkout main && git pull
   git tag v0.1.0 && git push origin v0.1.0
   ```

4. Watch Actions → release. When it is green:
   - [Releases](https://github.com/thalius-ai/hippo-cli/releases) has the archives, `.deb` files, `install.sh` and `SHA256SUMS`;
   - `brew install thalius-ai/tap/hippo` works;
   - after you approve the staged versions, `npm view @thalius/hippo version` shows the new version;
   - `curl -fsSL https://apt.thalius.ai/dists/stable/InRelease` answers.
5. In the README, change each channel that now works from "Coming soon" to its plain command.

## 3. Later: more catalogues

| Catalogue | What it takes |
| --- | --- |
| Homebrew core | A few releases and some users first; then a formula PR to Homebrew that builds from source |
| Ubuntu PPA | Launchpad account and team, a source package that builds with vendored crates |
| Debian archive | A Debian maintainer to sponsor the package |
| Fedora COPR | COPR project with a spec file; builds from the release archives |
| Arch User Repository | `hippo-bin` PKGBUILD that downloads the release archives |
| Nix | PR to nixpkgs |
| winget | Manifests come with each release; submit them (one-time setup item 11) |
