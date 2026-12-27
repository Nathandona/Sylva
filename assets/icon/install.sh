#!/bin/sh
# Puts Sylva among the applications of this Linux desktop, with its icon. It starts the last build
# of this checkout. To take it away: sh assets/icon/install.sh remove
here=$(cd "$(dirname "$0")" && pwd); root=$(cd "$here/../.." && pwd)
data=${XDG_DATA_HOME:-$HOME/.local/share}; entry=$data/applications/sylva.desktop
for size in 16 32 48 64 128 256 512; do
    folder=$data/icons/hicolor/${size}x${size}/apps
    if [ "$1" = remove ]; then rm -f "$folder/sylva.png"; else mkdir -p "$folder" && cp "$here/sylva-$size.png" "$folder/sylva.png"; fi
done
if [ "$1" = remove ]; then rm -f "$entry"; exit; fi
mkdir -p "$data/applications"
cat > "$entry" <<END
[Desktop Entry]
Type=Application
Name=Sylva
Comment=Third-person voxel action RPG in a procedural world
Exec="$root/target/debug/sylva"
Path=$root
Icon=sylva
Categories=Game;
StartupWMClass=sylva
END
