#!/usr/bin/env bash
# Stage the LightZ Nightly-only handoff for the Arch packager.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
source_tree="$1"
work="$2"
destination="$3"
basename="$4"
stage="$work/$basename"

mkdir -p "$work"
cp -R "$source_tree" "$stage"
mkdir "$stage/bin/.lightz-nightly"
mv "$stage/bin/lightz" "$stage/bin/.lightz-nightly/lightz"
mv "$stage/bin/lightz-cli" "$stage/bin/.lightz-nightly/lightz-cli"
cp "$here/nightly-arch-launch.sh" "$stage/bin/lightz"
cp "$here/nightly-arch-launch.sh" "$stage/bin/lightz-cli"
chmod 755 "$stage/bin/lightz" "$stage/bin/lightz-cli"

# Leave share/ at the canonical com.pintaz.lightz IDs so arch-package.sh derives
# com.pintaz.lightz.nightly and performs the nightly renames cleanly without double-suffixing.
# Swap the hicolor icon content to the Nightly badge under the canonical name so arch-package.sh
# renames it to com.pintaz.lightz.nightly.png.
app_id=com.pintaz.lightz
if [[ -d "$stage/share/icons/hicolor" ]]; then
  nightly_icon="$here/../../assets/app-icon/lightz-nightly.png"
  if [[ -f "$nightly_icon" ]]; then
    rm -rf "$stage/share/icons/hicolor"
    install -Dm644 "$nightly_icon" "$stage/share/icons/hicolor/256x256/apps/$app_id.png"
  fi
fi
tar -C "$work" -czf "$destination/$basename.tar.gz" "$basename"
echo "wrote $destination/$basename.tar.gz"
