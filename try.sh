#!/bin/bash
# Runs the balloon by itself, beside the user's shell and without touching it.
# What would be typed goes to $DITANDO_OUT instead of the focused window.
here=$(dirname "$(realpath "$0")")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for item in "${OMARCHY_PATH:-/usr/share/omarchy}"/shell/*; do
  [[ $(basename "$item") == shell.qml ]] || ln -s "$item" "$work/$(basename "$item")"
done
ln -s "$here/plugin" "$work/ditando"
mkdir -p "$work/fake/bin"
printf '#!/bin/bash\nprintf "%%s\\n" "$2" >>"$DITANDO_OUT"\n' >"$work/fake/bin/omarchy-clipboard-paste-text"
chmod +x "$work/fake/bin/omarchy-clipboard-paste-text"
cat >"$work/shell.qml" <<EOF
import QtQuick
import Quickshell
import "ditando"
ShellRoot { Service { omarchyPath: "$work/fake" } }
EOF
export DITANDO_ENGINE="$here/engine/target/release/ditando" DITANDO_OUT="${DITANDO_OUT:-/dev/stdout}"
echo "$work"
exec 3< <(exec quickshell -p "$work" --no-color 2>&1)
cat <&3
