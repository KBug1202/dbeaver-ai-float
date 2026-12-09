package com.dbeaver.gemini.chat;

import com.dbeaver.gemini.chat.bridge.BridgeServer;
import org.eclipse.core.runtime.IStatus;
import org.eclipse.core.runtime.Status;
import org.eclipse.ui.plugin.AbstractUIPlugin;
import org.osgi.framework.BundleContext;

import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Locale;

public class Activator extends AbstractUIPlugin {
    public static final String PLUGIN_ID = "com.dbeaver.gemini.chat";
    private static Activator plugin;
    private BridgeServer bridgeServer;

    @Override
    public void start(BundleContext context) throws Exception {
        super.start(context);
        plugin = this;
    }

    @Override
    public void stop(BundleContext context) throws Exception {
        if (bridgeServer != null) {
            bridgeServer.stop();
            bridgeServer = null;
        }
        plugin = null;
        super.stop(context);
    }

    public static Activator getDefault() {
        return plugin;
    }

    public void setBridgeServer(BridgeServer server) {
        this.bridgeServer = server;
    }

    public BridgeServer getBridgeServer() {
        return bridgeServer;
    }

    public static boolean isWindows() {
        String os = System.getProperty("os.name", "").toLowerCase(Locale.ROOT);
        return os.contains("win");
    }

    public static Path getDataDir() {
        if (isWindows()) {
            String appData = System.getenv("LOCALAPPDATA");
            if (appData == null || appData.isBlank()) {
                appData = System.getenv("APPDATA");
            }
            if (appData != null && !appData.isBlank()) {
                return Paths.get(appData, "dbeaver-gemini-chat");
            }
            return Paths.get(System.getProperty("user.home", "."), ".dbeaver-gemini-chat");
        }
        String xdg = System.getenv("XDG_CONFIG_HOME");
        if (xdg != null && !xdg.isBlank()) {
            return Paths.get(xdg, "dbeaver-gemini-chat");
        }
        return Paths.get(System.getProperty("user.home", "."), ".config", "dbeaver-gemini-chat");
    }

    public static void logInfo(String message) {
        if (plugin != null) {
            plugin.getLog().log(new Status(IStatus.INFO, PLUGIN_ID, message));
        }
    }

    public static void logError(String message, Throwable t) {
        if (plugin != null) {
            plugin.getLog().log(new Status(IStatus.ERROR, PLUGIN_ID, message, t));
        }
    }
}
