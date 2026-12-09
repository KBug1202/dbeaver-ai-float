#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BUILD_DIR="$ROOT_DIR/build"
CLASSES_DIR="$BUILD_DIR/classes"
TEST_CLASSES_DIR="$BUILD_DIR/test-classes"
STAGING_DIR="$BUILD_DIR/staging"
P2_REPO_DIR="$BUILD_DIR/p2-repo"

PLUGIN_ID="com.dbeaver.gemini.chat"
FEATURE_ID="com.dbeaver.gemini.chat.feature"
VERSION="1.0.0"

find_dbeaver_plugins() {
    if [[ -n "${DBEAVER_HOME:-}" && -d "$DBEAVER_HOME/plugins" ]]; then
        echo "$DBEAVER_HOME/plugins"
        return 0
    fi
    for candidate in /usr/lib/dbeaver/plugins /usr/share/dbeaver/plugins /opt/dbeaver/plugins "$HOME/.local/share/dbeaver/plugins"; do
        if [[ -d "$candidate" ]]; then
            echo "$candidate"
            return 0
        fi
    done
    return 1
}

DBEAVER_PLUGINS="$(find_dbeaver_plugins)" || {
    echo "ERROR: Could not locate DBeaver plugins directory. Set DBEAVER_HOME." >&2
    exit 1
}
echo "Using DBeaver plugins: $DBEAVER_PLUGINS"

rm -rf "$BUILD_DIR"
mkdir -p "$CLASSES_DIR" "$TEST_CLASSES_DIR" "$STAGING_DIR/plugins" "$STAGING_DIR/features" "$P2_REPO_DIR"

CP="$(printf '%s:' "$DBEAVER_PLUGINS"/*.jar)"
mapfile -t JAVA_FILES < <(find "$ROOT_DIR/plugin/src" -name '*.java' | sort)

echo "Compiling ${#JAVA_FILES[@]} plugin Java files..."
javac --release 21 -encoding UTF-8 -cp "$CP" -d "$CLASSES_DIR" "${JAVA_FILES[@]}"

echo "Packaging plugin JAR..."
cp "$ROOT_DIR/plugin/plugin.xml" "$CLASSES_DIR/"
cp -r "$ROOT_DIR/plugin/icons" "$CLASSES_DIR/"
jar cfm "$STAGING_DIR/plugins/${PLUGIN_ID}_${VERSION}.jar" \
    "$ROOT_DIR/plugin/META-INF/MANIFEST.MF" \
    -C "$CLASSES_DIR" .

echo "Packaging feature JAR..."
jar cf "$STAGING_DIR/features/${FEATURE_ID}_${VERSION}.jar" \
    -C "$ROOT_DIR/feature" feature.xml

echo "Running unit tests..."
javac --release 21 -encoding UTF-8 -cp "$CLASSES_DIR:$CP" -d "$TEST_CLASSES_DIR" \
    "$ROOT_DIR/tests/com/dbeaver/gemini/chat/PluginUnitTests.java"
java -cp "$TEST_CLASSES_DIR:$CLASSES_DIR:$CP" com.dbeaver.gemini.chat.PluginUnitTests

echo "Publishing local Eclipse p2 repository..."
LAUNCHER_JAR="$(ls "$DBEAVER_PLUGINS"/org.eclipse.equinox.launcher_*.jar | head -n 1)"
java -jar "$LAUNCHER_JAR" \
    -application org.eclipse.equinox.p2.publisher.FeaturesAndBundlesPublisher \
    -metadataRepository "file://$P2_REPO_DIR" \
    -artifactRepository "file://$P2_REPO_DIR" \
    -source "$STAGING_DIR" \
    -compress \
    -publishArtifacts

echo "Build complete: $P2_REPO_DIR"
