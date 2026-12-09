package com.dbeaver.gemini.chat.bridge;

import com.dbeaver.gemini.chat.Activator;
import com.dbeaver.gemini.chat.editor.SqlEditorBridge;
import org.eclipse.swt.widgets.Display;
import org.eclipse.ui.IPartListener2;
import org.eclipse.ui.IStartup;
import org.eclipse.ui.IWindowListener;
import org.eclipse.ui.IWorkbench;
import org.eclipse.ui.IWorkbenchPage;
import org.eclipse.ui.IWorkbenchPart;
import org.eclipse.ui.IWorkbenchPartReference;
import org.eclipse.ui.IWorkbenchWindow;
import org.eclipse.ui.PlatformUI;
import org.jkiss.dbeaver.ui.editors.sql.SQLEditor;

public class BridgeStartup implements IStartup {
    private volatile SQLEditor lastSqlEditor;

    private final IPartListener2 partListener = new IPartListener2() {
        @Override
        public void partActivated(IWorkbenchPartReference partRef) {
            IWorkbenchPart part = partRef.getPart(false);
            if (part instanceof SQLEditor sqlEditor) {
                lastSqlEditor = sqlEditor;
            }
        }

        @Override
        public void partOpened(IWorkbenchPartReference partRef) {
            IWorkbenchPart part = partRef.getPart(false);
            if (part instanceof SQLEditor sqlEditor) {
                lastSqlEditor = sqlEditor;
            }
        }

        @Override
        public void partClosed(IWorkbenchPartReference partRef) {
            IWorkbenchPart part = partRef.getPart(false);
            if (part == lastSqlEditor) {
                lastSqlEditor = null;
            }
        }
    };

    @Override
    public void earlyStartup() {
        IWorkbench workbench = PlatformUI.getWorkbench();
        Display display = workbench.getDisplay();
        display.asyncExec(() -> {
            for (IWorkbenchWindow win : workbench.getWorkbenchWindows()) {
                attachToWindow(win);
            }
            workbench.addWindowListener(new IWindowListener() {
                @Override
                public void windowActivated(IWorkbenchWindow window) {
                    attachToWindow(window);
                }

                @Override
                public void windowDeactivated(IWorkbenchWindow window) {
                }

                @Override
                public void windowClosed(IWorkbenchWindow window) {
                }

                @Override
                public void windowOpened(IWorkbenchWindow window) {
                    attachToWindow(window);
                }
            });
        });

        try {
            BridgeServer server = new BridgeServer(
                    Activator.getDataDir(),
                    () -> SqlEditorBridge.resolveSqlEditor(lastSqlEditor));
            server.start();
            Activator activator = Activator.getDefault();
            if (activator != null) {
                activator.setBridgeServer(server);
            }
            Activator.logInfo("DBeaver Antigravity Bridge listening on 127.0.0.1:" + server.getPort());
        } catch (Exception e) {
            Activator.logError("Failed to start DBeaver Antigravity Bridge", e);
        }
    }

    private void attachToWindow(IWorkbenchWindow window) {
        if (window == null) {
            return;
        }
        IWorkbenchPage page = window.getActivePage();
        if (page != null) {
            page.removePartListener(partListener);
            page.addPartListener(partListener);
            if (page.getActiveEditor() instanceof SQLEditor sqlEditor) {
                lastSqlEditor = sqlEditor;
            }
        }
    }
}
