package com.dbeaver.gemini.chat.editor;

import com.dbeaver.gemini.chat.Activator;
import com.google.gson.JsonObject;
import org.eclipse.jface.text.IDocument;
import org.eclipse.jface.text.TextUtilities;
import org.eclipse.swt.SWT;
import org.eclipse.swt.custom.StyledText;
import org.eclipse.swt.custom.VerifyKeyListener;
import org.eclipse.swt.events.VerifyEvent;
import org.eclipse.swt.widgets.Control;
import org.eclipse.swt.widgets.Display;
import org.eclipse.ui.PlatformUI;
import org.jkiss.dbeaver.ui.editors.sql.SQLEditor;

import java.util.concurrent.ThreadLocalRandom;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * Manages Guided Typing (keystroke-driven auto-correct) and human-like Slow Auto-Type
 * directly on DBeaver's active SQLEditor StyledText + IDocument.
 */
public class EditorDeliveryManager {

    private final GuidedTypingEngine engine = new GuidedTypingEngine();
    private final AtomicBoolean autoTyping = new AtomicBoolean(false);
    private volatile int autoRemaining = 0;
    private volatile int autoTotal = 0;

    private StyledText attachedWidget;
    private VerifyKeyListener activeListener;
    private Thread autoTypeThread;

    public synchronized void cancelAll() {
        autoTyping.set(false);
        autoRemaining = 0;
        autoTotal = 0;
        if (autoTypeThread != null) {
            autoTypeThread.interrupt();
            autoTypeThread = null;
        }
        engine.disarm();
        detachListenerOnUi();
    }

    public JsonObject getDeliveryState() {
        JsonObject obj = new JsonObject();
        if (engine.isArmed()) {
            obj.addProperty("mode", "GUIDED");
            obj.addProperty("remaining", engine.remainingChars());
            obj.addProperty("total", engine.totalChars());
        } else if (autoTyping.get()) {
            obj.addProperty("mode", "AUTOTYPE");
            obj.addProperty("remaining", autoRemaining);
            obj.addProperty("total", autoTotal);
        } else {
            obj.addProperty("mode", "IDLE");
            obj.addProperty("remaining", 0);
            obj.addProperty("total", 0);
        }
        return obj;
    }

    public void armGuided(SQLEditor editor, String content, String mode) throws Exception {
        if (editor == null || content == null || content.isBlank()) {
            return;
        }
        cancelAll();

        IDocument doc = editor.getDocumentProvider().getDocument(editor.getEditorInput());
        if (doc == null) {
            throw new IllegalStateException("Không thể truy cập tài liệu SQL Editor.");
        }
        StyledText styledText = getStyledText(editor);
        if (styledText == null || styledText.isDisposed()) {
            throw new IllegalStateException("Không tìm thấy vùng gõ SQL Editor.");
        }

        String delimiter = resolveDelimiter(doc);
        engine.arm(content, mode, delimiter);

        VerifyKeyListener listener = new VerifyKeyListener() {
            @Override
            public void verifyKey(VerifyEvent e) {
                if (!engine.isArmed()) {
                    detachListenerOnUi();
                    return;
                }
                if (e.keyCode == SWT.ESC) {
                    e.doit = false;
                    cancelAll();
                    return;
                }
                // Let Ctrl/Alt/Cmd shortcuts pass through (Ctrl+Z, Ctrl+C, Ctrl+Enter, etc.)
                if ((e.stateMask & (SWT.CTRL | SWT.ALT | SWT.COMMAND)) != 0) {
                    return;
                }
                // Let navigation and pure modifier keys pass through
                if (isPassthroughKey(e.keyCode)) {
                    return;
                }

                if (e.keyCode == SWT.BS) {
                    e.doit = false;
                    GuidedTypingEngine.EditAction action = engine.onBackspace(doc.get());
                    applyEdit(doc, styledText, action);
                    return;
                }

                boolean isEnter = (e.keyCode == SWT.CR || e.keyCode == SWT.KEYPAD_CR);
                boolean isTab = (e.keyCode == SWT.TAB);
                boolean isPrintable = (e.character >= 32 && e.character != 127);

                if (isPrintable || isEnter || isTab) {
                    e.doit = false;
                    GuidedTypingEngine.EditAction action = engine.onTypingKey(doc.get(), styledText.getCaretOffset());
                    applyEdit(doc, styledText, action);
                    if (action.completed) {
                        detachListenerOnUi();
                    }
                }
            }
        };

        attachListener(styledText, listener);
        styledText.setFocus();
    }

    public void startAutoType(SQLEditor editor, String content, String mode, int baseDelayMs) throws Exception {
        if (editor == null || content == null || content.isBlank()) {
            return;
        }
        cancelAll();

        IDocument doc = editor.getDocumentProvider().getDocument(editor.getEditorInput());
        if (doc == null) {
            throw new IllegalStateException("Không thể truy cập tài liệu SQL Editor.");
        }
        StyledText styledText = getStyledText(editor);
        if (styledText == null || styledText.isDisposed()) {
            throw new IllegalStateException("Không tìm thấy vùng gõ SQL Editor.");
        }

        String delimiter = resolveDelimiter(doc);
        String normalized = content.replace("\r\n", "\n").replace("\r", "\n").replace("\n", delimiter);
        boolean replace = "REPLACE".equalsIgnoreCase(mode);
        int safeDelay = Math.max(20, Math.min(250, baseDelayMs <= 0 ? 68 : baseDelayMs));

        // Attach Esc listener so user can abort Auto-Type cleanly at any time
        VerifyKeyListener escListener = e -> {
            if (e.keyCode == SWT.ESC) {
                e.doit = false;
                cancelAll();
            }
        };
        attachListener(styledText, escListener);

        // Prepare initial insertion position
        int startPos;
        if (replace) {
            doc.replace(0, doc.getLength(), "");
            startPos = 0;
        } else {
            String existing = doc.get();
            if (existing.trim().isEmpty()) {
                doc.replace(0, doc.getLength(), "");
                startPos = 0;
            } else {
                String prefix = GuidedTypingEngine.computeAppendPrefix(existing, delimiter);
                int end = doc.getLength();
                if (!prefix.isEmpty()) {
                    doc.replace(end, 0, prefix);
                }
                startPos = doc.getLength();
            }
        }
        styledText.setSelection(startPos);
        styledText.showSelection();

        autoTyping.set(true);
        autoTotal = normalized.length();
        autoRemaining = normalized.length();

        final int initialOffset = startPos;
        Thread worker = new Thread(() -> {
            int offset = initialOffset;
            int idx = 0;
            try {
                while (autoTyping.get() && idx < normalized.length()) {
                    String chunk;
                    if (normalized.startsWith(delimiter, idx)) {
                        chunk = delimiter;
                    } else {
                        int cp = normalized.codePointAt(idx);
                        chunk = normalized.substring(idx, idx + Character.charCount(cp));
                    }
                    idx += chunk.length();
                    autoRemaining = Math.max(0, normalized.length() - idx);

                    final int insertAt = offset;
                    final String toInsert = chunk;
                    final boolean[] ok = new boolean[]{true};
                    runOnUiSync(() -> {
                        if (styledText.isDisposed()) {
                            ok[0] = false;
                            return;
                        }
                        try {
                            int safePos = Math.max(0, Math.min(insertAt, doc.getLength()));
                            doc.replace(safePos, 0, toInsert);
                            int nextCaret = safePos + toInsert.length();
                            styledText.setSelection(nextCaret);
                            styledText.showSelection();
                        } catch (Exception ex) {
                            ok[0] = false;
                        }
                    });
                    if (!ok[0]) {
                        break;
                    }
                    offset += toInsert.length();

                    if (idx < normalized.length() && autoTyping.get()) {
                        long sleepMs = computeHumanDelay(chunk, delimiter, safeDelay);
                        Thread.sleep(sleepMs);
                    }
                }
            } catch (InterruptedException ignored) {
                Thread.currentThread().interrupt();
            } finally {
                autoTyping.set(false);
                autoRemaining = 0;
                detachListenerOnUi();
            }
        }, "dbeaver-autotype-worker");
        worker.setDaemon(true);
        autoTypeThread = worker;
        worker.start();
    }

    private static long computeHumanDelay(String chunk, String delimiter, int baseMs) {
        ThreadLocalRandom rng = ThreadLocalRandom.current();
        if (chunk.equals(delimiter) || ";".equals(chunk)) {
            return rng.nextLong(160, 281);
        }
        if (",".equals(chunk) || " ".equals(chunk)) {
            long min = Math.max(30, (long) (baseMs * 1.1));
            long max = Math.max(min + 25, (long) (baseMs * 1.7));
            return rng.nextLong(min, max + 1);
        }
        long min = Math.max(20, (long) (baseMs * 0.65));
        long max = Math.max(min + 15, (long) (baseMs * 1.35));
        return rng.nextLong(min, max + 1);
    }

    private static void applyEdit(IDocument doc, StyledText styledText, GuidedTypingEngine.EditAction action) {
        if (!action.apply || styledText.isDisposed()) {
            return;
        }
        try {
            doc.replace(action.replaceOffset, action.replaceLength, action.insertText);
            int caret = Math.max(0, Math.min(action.newCaretOffset, doc.getLength()));
            styledText.setSelection(caret);
            styledText.showSelection();
        } catch (Exception e) {
            Activator.logError("Guided typing edit failed", e);
        }
    }

    private synchronized void attachListener(StyledText widget, VerifyKeyListener listener) {
        this.attachedWidget = widget;
        this.activeListener = listener;
        widget.addVerifyKeyListener(listener);
    }

    private synchronized void detachListenerOnUi() {
        StyledText widget = this.attachedWidget;
        VerifyKeyListener listener = this.activeListener;
        this.attachedWidget = null;
        this.activeListener = null;
        if (widget != null && listener != null) {
            runOnUiAsync(() -> {
                if (!widget.isDisposed()) {
                    widget.removeVerifyKeyListener(listener);
                }
            });
        }
    }

    private static StyledText getStyledText(SQLEditor editor) {
        Control ctrl = editor.getAdapter(Control.class);
        if (ctrl instanceof StyledText st) {
            return st;
        }
        return null;
    }

    private static String resolveDelimiter(IDocument doc) {
        String delimiter = TextUtilities.getDefaultLineDelimiter(doc);
        return (delimiter == null || delimiter.isEmpty()) ? System.lineSeparator() : delimiter;
    }

    private static boolean isPassthroughKey(int keyCode) {
        return keyCode == SWT.SHIFT
                || keyCode == SWT.CTRL
                || keyCode == SWT.ALT
                || keyCode == SWT.COMMAND
                || keyCode == SWT.CAPS_LOCK
                || keyCode == SWT.ARROW_UP
                || keyCode == SWT.ARROW_DOWN
                || keyCode == SWT.ARROW_LEFT
                || keyCode == SWT.ARROW_RIGHT
                || keyCode == SWT.HOME
                || keyCode == SWT.END
                || keyCode == SWT.PAGE_UP
                || keyCode == SWT.PAGE_DOWN
                || keyCode == SWT.INSERT
                || (keyCode >= SWT.F1 && keyCode <= SWT.F20);
    }

    private static void runOnUiSync(Runnable action) {
        if (!PlatformUI.isWorkbenchRunning()) {
            action.run();
            return;
        }
        Display display = PlatformUI.getWorkbench().getDisplay();
        if (display == null || display.isDisposed()) {
            return;
        }
        if (Display.getCurrent() == display) {
            action.run();
        } else {
            display.syncExec(action);
        }
    }

    private static void runOnUiAsync(Runnable action) {
        if (!PlatformUI.isWorkbenchRunning()) {
            action.run();
            return;
        }
        Display display = PlatformUI.getWorkbench().getDisplay();
        if (display != null && !display.isDisposed()) {
            display.asyncExec(action);
        }
    }
}
