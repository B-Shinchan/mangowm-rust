#!/usr/bin/env bash
# Verify the installed package independently of the development shell.
set -euo pipefail

package=${1:?pass the absolute path to the installed Mango package}
[[ "$package" == /* ]] || { echo "Package path must be absolute: $package" >&2; exit 1; }
test -d "$package" || { echo "Missing package directory: $package" >&2; exit 1; }

sandbox=$(mktemp -d)
trap 'rm -rf "$sandbox"' EXIT

require_exec() {
    local path=$1
    test -f "$path" && test -x "$path" || {
        echo "Missing or non-executable binary: $path" >&2
        exit 1
    }
}

require_file() {
    local path=$1
    test -f "$path" && test -s "$path" || {
        echo "Missing or empty asset: $path" >&2
        exit 1
    }
}

require_line() {
    local line=$1
    local file=$2
    grep -Fxq "$line" "$file" || {
        echo "Expected line '$line' missing in $file" >&2
        exit 1
    }
}

run_mango_check() {
    local home_dir=$1
    local xdg_dir=$2
    shift 2
    if [[ -n "$xdg_dir" ]]; then
        env -i HOME="$home_dir" XDG_CONFIG_HOME="$xdg_dir" PATH="$package/bin:$PATH" \
            "$package/bin/mango" -p "$@"
    else
        env -i HOME="$home_dir" PATH="$package/bin:$PATH" \
            "$package/bin/mango" -p "$@"
    fi
}

for binary in mango mango-rust mmsg mangonag; do
    require_exec "$package/bin/$binary"
done

entry="$package/share/wayland-sessions/mango.desktop"
require_file "$entry"
require_line '[Desktop Entry]' "$entry"
require_line 'Type=Application' "$entry"
require_line 'Name=Mango Rust' "$entry"
require_line 'DesktopNames=mango;wlroots' "$entry"
require_line 'Exec=mango --native' "$entry"
require_line 'TryExec=mango' "$entry"
require_line 'Icon=mango' "$entry"
grep -qE '^Comment=.+' "$entry" || {
    echo "Missing Comment entry in $entry" >&2
    exit 1
}
require_file "$package/share/icons/hicolor/scalable/apps/mango.svg"

portals="$package/share/xdg-desktop-portal/mango-portals.conf"
require_file "$portals"
require_line '[preferred]' "$portals"
require_line 'default=gtk' "$portals"

target="$package/lib/systemd/user/mango-session.target"
require_file "$target"
require_line '[Unit]' "$target"
require_line 'BindsTo=graphical-session.target' "$target"

for tool in mmsg mangonag; do
    page="$package/share/man/man1/$tool.1"
    if [[ -f "$page.gz" ]]; then
        require_file "$page.gz"
        gzip -dc "$page.gz" > "$sandbox/page"
    elif [[ -f "$page" ]]; then
        require_file "$page"
        cat "$page" > "$sandbox/page"
    else
        echo "Missing man page: $page(.gz)" >&2
        exit 1
    fi
    require_file "$sandbox/page"
    grep -Fq ".TH \"$tool\" \"1\"" "$sandbox/page" || {
        echo "Unexpected man header in $page" >&2
        exit 1
    }
    if grep -Fq '@VERSION@' "$sandbox/page"; then
        echo "Unexpanded version in $page" >&2
        exit 1
    fi
done

bindings="$package/etc/mango/layout-bindings.conf"
require_file "$bindings"
test "$(grep -c ',setlayout,' "$bindings")" -eq 14 || {
    echo "Expected 14 setlayout bindings in $bindings" >&2
    exit 1
}
run_mango_check "$sandbox" "$sandbox/config" -c "$bindings"

for format in conf toml; do
    file="$package/etc/mango/config.$format"
    require_file "$file"
    run_mango_check "$sandbox" "$sandbox/config" -c "$file"
done

# Portable includes of layout-bindings.conf across disposable HOME/XDG configs.
mkdir -p "$sandbox/xdg-conf/mango" "$sandbox/xdg-conf-home"
ln -s "$package/etc/mango/config.conf" "$sandbox/xdg-conf/mango/base.conf"
ln -s "$bindings" "$sandbox/xdg-conf/mango/layout-bindings.conf"
printf 'source=base.conf\nsource=layout-bindings.conf\n' > "$sandbox/xdg-conf/mango/config.conf"
run_mango_check "$sandbox/xdg-conf-home" "$sandbox/xdg-conf"

mkdir -p "$sandbox/tilde-home/.config/mango"
ln -s "$bindings" "$sandbox/tilde-home/.config/mango/layout-bindings.conf"
printf 'source=~/.config/mango/layout-bindings.conf\n' > "$sandbox/tilde-home/.config/mango/config.conf"
run_mango_check "$sandbox/tilde-home" ""

mkdir -p "$sandbox/xdg-toml/mango" "$sandbox/xdg-toml-home"
ln -s "$package/etc/mango/config.toml" "$sandbox/xdg-toml/mango/base.toml"
ln -s "$bindings" "$sandbox/xdg-toml/mango/layout-bindings.conf"
printf '[global]\nsource = ["base.toml", "layout-bindings.conf"]\n' > "$sandbox/xdg-toml/mango/config.toml"
run_mango_check "$sandbox/xdg-toml-home" "$sandbox/xdg-toml"

# Verify included bindings are parsed and missing vs optional includes behave accurately.
printf 'bind=SUPER+CTRL,t,killclient\nsource=xdg-conf/mango/layout-bindings.conf\n' > "$sandbox/conflict.conf"
if run_mango_check "$sandbox" "$sandbox/config" -c "$sandbox/conflict.conf" >/dev/null 2>&1; then
    echo "Included layout-bindings.conf did not trigger expected conflict check" >&2
    exit 1
fi

printf 'source=missing-layout-bindings.conf\n' > "$sandbox/missing-include.conf"
if run_mango_check "$sandbox" "$sandbox/config" -c "$sandbox/missing-include.conf" >/dev/null 2>&1; then
    echo "Missing source include unexpectedly passed validation" >&2
    exit 1
fi

printf 'source_optional=missing-layout-bindings.conf\nsource=xdg-conf/mango/layout-bindings.conf\n' > "$sandbox/optional-include.conf"
run_mango_check "$sandbox" "$sandbox/config" -c "$sandbox/optional-include.conf"

echo "Installed Mango binaries, session files and both configuration formats passed"
