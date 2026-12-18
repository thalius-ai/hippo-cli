#!/bin/bash
# Checks hippo's cloud-drive support on a Mac (PR #5) and prints a plain-text report
# to paste back. It reads names, sizes and file flags only: it never opens, reads or
# downloads a file, never imports anything and uses no credits.
#
#   scripts/mac-cloud-test.sh [path/to/hippo] [cloud folder for the dry run]
#
# Without a folder, the dry run uses the cloud folder with the most online-only files.
# Listing a folder that was never opened may make the cloud app fetch its list of
# names (not the files themselves).
set -u

hippo="${1:-$(dirname "$0")/hippo}"
folder="${2:-}"

if [ ! -x "$hippo" ]; then
  echo "No hippo binary at $hippo. Pass its path as the first argument." >&2
  exit 2
fi

section() { printf '\n== %s ==\n' "$1"; }

section "hippo"
"$hippo" --version
# `file`, not `lipo`: lipo asks to install the developer tools on a Mac without them.
echo "binary: $(file -b "$hippo" | head -n 1)"
echo "this Mac: $(uname -m) · macOS $(sw_vers -productVersion 2>/dev/null)"

section "Places hippo finds, with its own count (metadata only)"
places="$("$hippo" places --count 2>&1)"
echo "$places"

# The cloud folders, one per line.
paths="$(printf '%s\n' "$places" | sed -n 's/^    \(\/.*\)$/\1/p')"
if [ -z "$paths" ]; then
  echo
  echo "No cloud folder found: nothing more to check."
  exit 0
fi

section "macOS's own count, for comparison (stat flags, no file opened)"
# SF_DATALESS = 0x40000000: the file's content is still in the cloud. Hidden, temporary
# and system files are left out, as hippo does; Google Docs links count as files here.
printf '%s\n' "$paths" | while IFS= read -r d; do
  find "$d" -type f ! -path '*/.*' ! -name '~$*' ! -iname '~*.tmp' \
    ! -iname 'thumbs.db' ! -iname 'desktop.ini' -exec stat -f '%Xf' {} + 2>/dev/null |
    awk -v d="$d" '
      { s = $1; sub(/^0[xX]/, "", s); c = (length(s) >= 8) ? substr(s, length(s) - 7, 1) : "0" }
      c ~ /[4567cdefCDEF]/ { online++; next }
      { local++ }
      END { printf "%s\n    %d files on this computer · %d online only (SF_DATALESS)\n", d, local, online }'
done

if [ -z "$folder" ]; then
  # The folder with the most online-only files in hippo's count, else the first one.
  folder="$(printf '%s\n' "$places" | awk '
    /^    \// { p = substr($0, 5); next }
    /files on this computer/ && p != "" {
      split($0, a, " · "); split(a[2], b, " "); n = b[1] + 0
      if (pick == "" || n > best) { best = n; pick = p }
      p = ""
    }
    END { print pick }')"
fi
[ -n "$folder" ] || folder="$(printf '%s\n' "$paths" | head -n 1)"

section "Dry run on $folder (nothing imported, nothing downloaded)"
"$hippo" ingest "$folder" --recursive --dry-run 2>&1

section "Done"
echo "Nothing was imported or downloaded."
