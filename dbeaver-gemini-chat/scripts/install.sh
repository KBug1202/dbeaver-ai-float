#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PLUGIN_ID="com.dbeaver.gemini.chat"
VERSION="1.0.0"
PLUGIN_JAR="$ROOT_DIR/build/staging/plugins/${PLUGIN_ID}_${VERSION}.jar"

find_base_bundles_info() {
    for candidate in \
        "${DBEAVER_HOME:-}/configuration/org.eclipse.equinox.simpleconfigurator/bundles.info" \
        /usr/share/dbeaver/configuration/org.eclipse.equinox.simpleconfigurator/bundles.info \
        /usr/lib/dbeaver/configuration/org.eclipse.equinox.simpleconfigurator/bundles.info \
        /opt/dbeaver/configuration/org.eclipse.equinox.simpleconfigurator/bundles.info; do
        if [[ -n "$candidate" && -f "$candidate" ]]; then
            echo "$candidate"
            return 0
        fi
    done
    return 1
}

find_user_eclipse_dir() {
    local dir
    dir="$(ls -dt "$HOME"/.eclipse/org.jkiss.dbeaver.product_* 2>/dev/null | head -n 1 || true)"
    if [[ -n "$dir" && -d "$dir" ]]; then
        echo "$dir"
        return 0
    fi
    return 1
}

USER_ECLIPSE_DIR="$(find_user_eclipse_dir)" || {
    echo "ERROR: Could not find ~/.eclipse/org.jkiss.dbeaver.product_*." >&2
    echo "Please launch DBeaver once and close it, then re-run this script." >&2
    exit 1
}

USER_PLUGINS_DIR="$USER_ECLIPSE_DIR/plugins"
USER_SC_DIR="$USER_ECLIPSE_DIR/configuration/org.eclipse.equinox.simpleconfigurator"
USER_BUNDLES_INFO="$USER_SC_DIR/bundles.info"
INSTALLED_JAR="$USER_PLUGINS_DIR/${PLUGIN_ID}_${VERSION}.jar"

if [[ "${1:-}" == "--uninstall" ]]; then
    echo "Uninstalling $PLUGIN_ID from $USER_ECLIPSE_DIR..."
    rm -f "$INSTALLED_JAR"
    if [[ -f "$USER_BUNDLES_INFO" ]]; then
        grep -v "^${PLUGIN_ID}," "$USER_BUNDLES_INFO" > "${USER_BUNDLES_INFO}.tmp" || true
        mv "${USER_BUNDLES_INFO}.tmp" "$USER_BUNDLES_INFO"
    fi
    rm -rf "$USER_ECLIPSE_DIR/configuration/org.eclipse.core.runtime"
    echo "Uninstalled successfully. Restart DBeaver."
    exit 0
fi

if [[ ! -f "$PLUGIN_JAR" ]]; then
    "$ROOT_DIR/scripts/build.sh"
fi

BASE_BUNDLES_INFO="$(find_base_bundles_info)" || {
    echo "ERROR: Could not locate DBeaver base bundles.info. Set DBEAVER_HOME." >&2
    exit 1
}

echo "Target DBeaver user config: $USER_ECLIPSE_DIR"
mkdir -p "$USER_PLUGINS_DIR" "$USER_SC_DIR"
cp "$PLUGIN_JAR" "$INSTALLED_JAR"

# Merge base bundles.info + our plugin entry (no sudo required)
tr -d '\r' < "$BASE_BUNDLES_INFO" | grep -v "^${PLUGIN_ID}," > "$USER_BUNDLES_INFO"
echo "${PLUGIN_ID},${VERSION},file:${INSTALLED_JAR},4,false" >> "$USER_BUNDLES_INFO"

# Clear cached extension registry so DBeaver picks up the new view & keybinding on next start
rm -rf "$USER_ECLIPSE_DIR/configuration/org.eclipse.core.runtime"

echo ""
echo "Installed $PLUGIN_ID $VERSION successfully!"
echo "  Plugin JAR : $INSTALLED_JAR"
echo "  Registry   : $USER_BUNDLES_INFO"
echo ""
echo "Next steps:"
echo "  1. Uses your existing Antigravity CLI (agy) login directly (no extra login needed)."
echo "  2. Restart DBeaver and press Ctrl+Alt+A (or click the Gemini SQL toolbar button)."
