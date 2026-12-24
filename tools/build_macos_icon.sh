#!/usr/bin/env bash
# Compiles apps/halokey/icons/AppIcon.icon (Icon Composer format) into apps/halokey/icons/Assets.car.
# macOS 26 only recognises native icons inside Assets.car; with just an icns, the system shrinks the icon and shows it on a grey plate.
# Needs actool from Xcode 26 or newer. The output is committed to the repository, so CI does not have to compile it.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
icons="$root/apps/halokey/icons"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# actool writes its diagnostics to stdout: keep them in a log and print it on failure.
if ! xcrun actool "$icons/AppIcon.icon" \
  --compile "$tmp" \
  --app-icon AppIcon \
  --platform macosx \
  --minimum-deployment-target 10.13 \
  --output-partial-info-plist "$tmp/partial.plist" >"$tmp/actool.log" 2>&1; then
  echo "actool failed:" >&2
  cat "$tmp/actool.log" >&2
  exit 1
fi
# actool before Xcode 26 does not know .icon and may exit "successfully" without producing Assets.car.
if [[ ! -f "$tmp/Assets.car" ]]; then
  echo "actool did not produce Assets.car (Xcode 26 or newer is required). actool output:" >&2
  cat "$tmp/actool.log" >&2
  exit 1
fi
cp "$tmp/Assets.car" "$icons/Assets.car"
echo "Generated $icons/Assets.car"
