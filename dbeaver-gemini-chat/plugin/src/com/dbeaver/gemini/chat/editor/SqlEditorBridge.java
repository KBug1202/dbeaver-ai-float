package com.dbeaver.gemini.chat.editor;

import org.eclipse.jface.text.IDocument;
import org.eclipse.jface.text.IRewriteTarget;
import org.eclipse.jface.text.ITextSelection;
import org.eclipse.jface.text.TextUtilities;
import org.eclipse.jface.viewers.ISelection;
import org.eclipse.jface.viewers.ISelectionProvider;
import org.eclipse.ui.IEditorPart;
import org.eclipse.ui.IEditorReference;
import org.eclipse.ui.IWorkbenchPage;
import org.eclipse.ui.IWorkbenchWindow;
import org.eclipse.ui.PlatformUI;
import org.jkiss.dbeaver.ui.editors.sql.SQLEditor;

public final class SqlEditorBridge {
    private SqlEditorBridge() {
    }

    public static SQLEditor resolveSqlEditor(SQLEditor lastTracked) {
        if (!PlatformUI.isWorkbenchRunning()) {
            return lastTracked;
        }
        IWorkbenchWindow activeWin = PlatformUI.getWorkbench().getActiveWorkbenchWindow();
        if (activeWin != null && activeWin.getActivePage() != null) {
            IEditorPart active = activeWin.getActivePage().getActiveEditor();
            if (active instanceof SQLEditor sqlEditor) {
                return sqlEditor;
            }
        }
        if (lastTracked != null && lastTracked.getEditorSite() != null) {
            return lastTracked;
        }
        for (IWorkbenchWindow win : PlatformUI.getWorkbench().getWorkbenchWindows()) {
            IWorkbenchPage page = win.getActivePage();
            if (page == null) {
                continue;
            }
            IEditorPart active = page.getActiveEditor();
            if (active instanceof SQLEditor sqlEditor) {
                return sqlEditor;
            }
            for (IEditorReference ref : page.getEditorReferences()) {
                IEditorPart part = ref.getEditor(false);
                if (part instanceof SQLEditor sqlEditor) {
                    return sqlEditor;
                }
            }
        }
        return null;
    }

    public static String getSelectedText(SQLEditor editor) {
        if (editor == null) {
            return "";
        }
        ISelectionProvider provider = editor.getSelectionProvider();
        if (provider == null) {
            return "";
        }
        ISelection selection = provider.getSelection();
        if (selection instanceof ITextSelection textSelection) {
            String text = textSelection.getText();
            return text == null ? "" : text.trim();
        }
        return "";
    }

    public static void writeToEditor(SQLEditor editor, String content, String mode) throws Exception {
        if (editor == null || content == null || content.isBlank()) {
            return;
        }
        IDocument doc = editor.getDocumentProvider().getDocument(editor.getEditorInput());
        if (doc == null) {
            throw new IllegalStateException("Không thể truy cập tài liệu SQL Editor.");
        }

        String delimiter = TextUtilities.getDefaultLineDelimiter(doc);
        if (delimiter == null || delimiter.isEmpty()) {
            delimiter = System.lineSeparator();
        }
        String normalized = content.replace("\r\n", "\n").replace("\r", "\n").replace("\n", delimiter);
        boolean replace = "REPLACE".equalsIgnoreCase(mode);

        IRewriteTarget rewriteTarget = editor.getAdapter(IRewriteTarget.class);
        if (rewriteTarget != null) {
            rewriteTarget.beginCompoundChange();
        }
        try {
            if (replace) {
                doc.replace(0, doc.getLength(), normalized);
                editor.selectAndReveal(0, 0);
            } else {
                String existing = doc.get();
                if (existing.trim().isEmpty()) {
                    doc.replace(0, doc.getLength(), normalized);
                    editor.selectAndReveal(0, 0);
                } else {
                    String prefix;
                    if (existing.endsWith(delimiter + delimiter)) {
                        prefix = "";
                    } else if (existing.endsWith(delimiter)) {
                        prefix = delimiter;
                    } else {
                        prefix = delimiter + delimiter;
                    }
                    int insertPos = doc.getLength();
                    String toInsert = prefix + normalized;
                    doc.replace(insertPos, 0, toInsert);
                    int revealPos = insertPos + prefix.length();
                    editor.selectAndReveal(revealPos, 0);
                }
            }
        } finally {
            if (rewriteTarget != null) {
                rewriteTarget.endCompoundChange();
            }
        }
    }
}
