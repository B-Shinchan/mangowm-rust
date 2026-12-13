#!/usr/bin/env bash
# Verify the installed package independently of the development shell.
set -euo pipefail
package=${1:?pass the absolute path to the installed Mango package}
[[ "$package" == /* ]]
for binary in mango mango-rust mmsg mangonag; do
    test -x "$package/bin/$binary" || { echo "Missing executable $binary" >&2; exit 1; }
done
entry="$package/share/wayland-sessions/mango.desktop"
grep -Fxq 'Exec=mango --native' "$entry"
grep -Fxq 'TryExec=mango' "$entry"
test -s "$package/share/xdg-desktop-portal/mango-portals.conf"
test -s "$package/lib/systemd/user/mango-session.target"
sandbox=$(mktemp -d)
trap 'rm -rf "$sandbox"' EXIT
test -s "$package/share/icons/hicolor/scalable/apps/mango.svg"
grep -Fxq 'BindsTo=graphical-session.target' "$package/lib/systemd/user/mango-session.target"
grep -Fxq 'default=gtk' "$package/share/xdg-desktop-portal/mango-portals.conf"
for tool in mmsg mangonag; do
    page="$package/share/man/man1/$tool.1"
    if [[ -f "$page.gz" ]]; then
        gzip -dc "$page.gz" > "$sandbox/page"
    else
        cat "$page" > "$sandbox/page"
    fi
    grep -Fq ".TH \"$tool\" \"1\"" "$sandbox/page"
    if grep -Fq '@VERSION@' "$sandbox/page"; then
        echo "Unexpanded version in $page" >&2
        exit 1
    fi
done
bindings="$package/etc/mango/layout-bindings.conf"
test "$(grep -c ',setlayout,' "$bindings")" -eq 14
env -i HOME="$sandbox" XDG_CONFIG_HOME="$sandbox/config" PATH="$package/bin:$PATH" \
    "$package/bin/mango" -p -c "$bindings"
for format in conf toml; do
    file="$package/etc/mango/config.$format"
    test -s "$file"
    env -i HOME="$sandbox" XDG_CONFIG_HOME="$sandbox/config" PATH="$package/bin:$PATH" \
        "$package/bin/mango" -p -c "$file"
done
echo "Installed Mango binaries, session files and both configuration formats passed"
