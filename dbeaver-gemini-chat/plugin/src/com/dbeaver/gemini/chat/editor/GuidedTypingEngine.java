package com.dbeaver.gemini.chat.editor;

import java.util.ArrayDeque;
import java.util.Deque;

/**
 * Pure SWT-independent state machine for Guided Typing.
 * Arms a target SQL/text buffer without mutating the editor; on each keystroke,
 * produces the exact next expected character (or newline + leading indentation in 1 step),
 * and supports exact Backspace reversal across characters and newline+indent chunks.
 */
public class GuidedTypingEngine {

    public static final class EditAction {
        public static final EditAction NOOP = new EditAction(false, 0, 0, "", 0, false);

        public final boolean apply;
        public final int replaceOffset;
        public final int replaceLength;
        public final String insertText;
        public final int newCaretOffset;
        public final boolean completed;

        public EditAction(
                boolean apply,
                int replaceOffset,
                int replaceLength,
                String insertText,
                int newCaretOffset,
                boolean completed) {
            this.apply = apply;
            this.replaceOffset = replaceOffset;
            this.replaceLength = replaceLength;
            this.insertText = insertText;
            this.newCaretOffset = newCaretOffset;
            this.completed = completed;
        }
    }

    private static final class Step {
        final int docOffset;
        final int insertedLength;
        final String replacedOriginalText;
        final int prevCursorIndex;
        final boolean wasFirstKey;

        Step(int docOffset, int insertedLength, String replacedOriginalText, int prevCursorIndex, boolean wasFirstKey) {
            this.docOffset = docOffset;
            this.insertedLength = insertedLength;
            this.replacedOriginalText = replacedOriginalText;
            this.prevCursorIndex = prevCursorIndex;
            this.wasFirstKey = wasFirstKey;
        }
    }

    private boolean armed = false;
    private String targetText = "";
    private int cursorIndex = 0;
    private boolean replaceMode = false;
    private String lineDelimiter = "\n";
    private boolean firstKeyApplied = false;
    private int activeDocOffset = 0;
    private final Deque<Step> appliedSteps = new ArrayDeque<>();

    public synchronized void arm(String rawContent, String mode, String delimiter) {
        this.lineDelimiter = (delimiter == null || delimiter.isEmpty()) ? "\n" : delimiter;
        String safe = rawContent == null ? "" : rawContent;
        this.targetText = safe.replace("\r\n", "\n").replace("\r", "\n").replace("\n", this.lineDelimiter);
        this.replaceMode = "REPLACE".equalsIgnoreCase(mode);
        this.cursorIndex = 0;
        this.firstKeyApplied = false;
        this.activeDocOffset = 0;
        this.appliedSteps.clear();
        this.armed = !this.targetText.isEmpty();
    }

    public synchronized void disarm() {
        this.armed = false;
        this.targetText = "";
        this.cursorIndex = 0;
        this.firstKeyApplied = false;
        this.activeDocOffset = 0;
        this.appliedSteps.clear();
    }

    public synchronized boolean isArmed() {
        return armed;
    }

    public synchronized int totalChars() {
        return targetText.length();
    }

    public synchronized int remainingChars() {
        return armed ? Math.max(0, targetText.length() - cursorIndex) : 0;
    }

    public synchronized EditAction onTypingKey(String currentDocText, int caretOffset) {
        if (!armed || cursorIndex >= targetText.length()) {
            armed = false;
            return EditAction.NOOP;
        }

        String doc = currentDocText == null ? "" : currentDocText;
        int prevCursor = cursorIndex;
        String chunk = nextChunk();
        cursorIndex += chunk.length();

        int replaceOffset;
        int replaceLen;
        String toInsert;
        String replacedOriginal;
        boolean wasFirst = !firstKeyApplied;

        if (!firstKeyApplied) {
            firstKeyApplied = true;
            if (replaceMode) {
                replaceOffset = 0;
                replaceLen = doc.length();
                replacedOriginal = doc;
                toInsert = chunk;
            } else {
                if (doc.trim().isEmpty()) {
                    replaceOffset = 0;
                    replaceLen = doc.length();
                    replacedOriginal = doc;
                    toInsert = chunk;
                } else {
                    String prefix = computeAppendPrefix(doc, lineDelimiter);
                    replaceOffset = doc.length();
                    replaceLen = 0;
                    replacedOriginal = "";
                    toInsert = prefix + chunk;
                }
            }
            activeDocOffset = replaceOffset + toInsert.length();
        } else {
            replaceOffset = Math.max(0, Math.min(activeDocOffset, doc.length()));
            replaceLen = 0;
            replacedOriginal = "";
            toInsert = chunk;
            activeDocOffset = replaceOffset + toInsert.length();
        }

        appliedSteps.push(new Step(replaceOffset, toInsert.length(), replacedOriginal, prevCursor, wasFirst));

        boolean completed = cursorIndex >= targetText.length();
        if (completed) {
            armed = false;
        }
        return new EditAction(true, replaceOffset, replaceLen, toInsert, activeDocOffset, completed);
    }

    public synchronized EditAction onBackspace(String currentDocText) {
        if (!armed || appliedSteps.isEmpty()) {
            return EditAction.NOOP;
        }
        String doc = currentDocText == null ? "" : currentDocText;
        Step step = appliedSteps.pop();

        int offset = Math.max(0, Math.min(step.docOffset, doc.length()));
        int len = Math.max(0, Math.min(step.insertedLength, doc.length() - offset));

        cursorIndex = step.prevCursorIndex;
        if (step.wasFirstKey) {
            firstKeyApplied = false;
            activeDocOffset = 0;
        } else {
            activeDocOffset = offset;
        }

        int newCaret = offset + step.replacedOriginalText.length();
        return new EditAction(true, offset, len, step.replacedOriginalText, newCaret, false);
    }

    private String nextChunk() {
        if (targetText.startsWith(lineDelimiter, cursorIndex)) {
            int end = cursorIndex + lineDelimiter.length();
            // Consume leading horizontal indentation (spaces/tabs) on the next line in the same step,
            // stopping before another lineDelimiter so blank lines remain a clean separate step.
            while (end < targetText.length()) {
                char c = targetText.charAt(end);
                if (c == ' ' || c == '\t') {
                    end++;
                } else {
                    break;
                }
            }
            return targetText.substring(cursorIndex, end);
        }
        int cp = targetText.codePointAt(cursorIndex);
        int charCount = Character.charCount(cp);
        return targetText.substring(cursorIndex, cursorIndex + charCount);
    }

    public static String computeAppendPrefix(String existingDoc, String delimiter) {
        if (existingDoc == null || existingDoc.trim().isEmpty()) {
            return "";
        }
        if (existingDoc.endsWith(delimiter + delimiter)) {
            return "";
        }
        if (existingDoc.endsWith(delimiter)) {
            return delimiter;
        }
        return delimiter + delimiter;
    }
}
