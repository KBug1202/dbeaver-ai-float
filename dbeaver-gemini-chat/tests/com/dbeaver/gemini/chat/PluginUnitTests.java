package com.dbeaver.gemini.chat;

import com.dbeaver.gemini.chat.bridge.BridgeServer;
import com.dbeaver.gemini.chat.editor.GuidedTypingEngine;
import com.dbeaver.gemini.chat.schema.ThemeExtractor;

import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;

public class PluginUnitTests {
    private static int passed = 0;

    private static void assertTrue(boolean cond, String msg) {
        if (!cond) {
            throw new AssertionError("Assertion failed: " + msg);
        }
        passed++;
    }

    private static void assertEquals(Object expected, Object actual, String msg) {
        if (expected == null ? actual != null : !expected.equals(actual)) {
            throw new AssertionError("Assertion failed (" + msg + "): expected=<" + expected + "> actual=<" + actual + ">");
        }
        passed++;
    }

    private static String applyEdit(String doc, GuidedTypingEngine.EditAction act) {
        if (!act.apply) {
            return doc;
        }
        return doc.substring(0, act.replaceOffset) + act.insertText + doc.substring(act.replaceOffset + act.replaceLength);
    }

    public static void main(String[] args) throws Exception {
        testThemeExtractor();
        testBridgeServerLifecycleAndAuth();
        testGuidedBasicWrongKeys();
        testGuidedMultilineIndentAndMidlineEnter();
        testGuidedConsecutiveBlankLines();
        testGuidedWindowsCrlf();
        testGuidedBackspaceMidlineAndNewlineIndent();
        testGuidedQuotesBracketsAndVietnamese();
        testGuidedAppendAndReplaceFirstKey();
        testGuidedDisarmMidway();
        System.out.println("ALL BRIDGE & GUIDED TYPING TESTS PASSED (" + passed + " assertions)");
    }

    private static void testThemeExtractor() {
        assertEquals("#0a0b0c", ThemeExtractor.toHex(10, 11, 12), "toHex");
        assertEquals("#ffffff", ThemeExtractor.toHex(300, 255, 999), "toHex clamp");
        assertTrue(ThemeExtractor.isDarkRgb(47, 47, 47), "dark");
        assertTrue(!ThemeExtractor.isDarkRgb(255, 255, 255), "light");
        com.google.gson.JsonObject t = ThemeExtractor.extract(null);
        assertEquals("dbeaver-fallback", t.get("source").getAsString(), "fallback source");
        assertEquals("#2f2f2f", t.get("bg").getAsString(), "fallback bg");
        assertEquals("#242424", t.get("surface").getAsString(), "fallback surface");
        assertEquals("#4a4a4a", t.get("border").getAsString(), "fallback border");
        assertEquals("#739eca", t.get("accent").getAsString(), "fallback accent");
        assertEquals("#669768", t.get("ok").getAsString(), "fallback ok");
        assertEquals(6, t.get("radiusPx").getAsInt(), "radius");
    }

    private static void testBridgeServerLifecycleAndAuth() throws Exception {
        Path tmp = Files.createTempDirectory("dbeaver-bridge-test-");
        BridgeServer server = new BridgeServer(tmp, () -> null);
        try {
            server.start();
            assertTrue(server.getPort() > 0, "bridge bound to port");
            Path bridgeFile = tmp.resolve(BridgeServer.BRIDGE_FILE_NAME);
            assertTrue(Files.exists(bridgeFile), "dbeaver-bridge.json created");
            String json = Files.readString(bridgeFile, StandardCharsets.UTF_8);
            assertTrue(json.contains(server.getToken()), "bridge file contains token");

            HttpClient client = HttpClient.newHttpClient();
            URI healthUri = URI.create("http://127.0.0.1:" + server.getPort() + "/health");

            HttpResponse<String> unauth = client.send(
                    HttpRequest.newBuilder(healthUri).GET().build(),
                    HttpResponse.BodyHandlers.ofString(StandardCharsets.UTF_8));
            assertEquals(401, unauth.statusCode(), "unauthorized without token");

            HttpResponse<String> ok = client.send(
                    HttpRequest.newBuilder(healthUri)
                            .header("X-Bridge-Token", server.getToken())
                            .GET()
                            .build(),
                    HttpResponse.BodyHandlers.ofString(StandardCharsets.UTF_8));
            assertEquals(200, ok.statusCode(), "health returns 200 with token");
            assertTrue(ok.body().contains("\"ok\":true"), "health body has ok:true");
        } finally {
            server.stop();
            assertTrue(!Files.exists(tmp.resolve(BridgeServer.BRIDGE_FILE_NAME)), "bridge file cleaned up on stop");
            Files.deleteIfExists(tmp);
        }
    }

    private static void testGuidedBasicWrongKeys() {
        GuidedTypingEngine eng = new GuidedTypingEngine();
        String target = "SELECT * FROM users;";
        eng.arm(target, "APPEND", "\n");
        assertTrue(eng.isArmed(), "armed after arm()");
        String doc = "";
        int caret = 0;
        for (int i = 0; i < target.length(); i++) {
            GuidedTypingEngine.EditAction act = eng.onTypingKey(doc, caret);
            doc = applyEdit(doc, act);
            caret = act.newCaretOffset;
        }
        assertEquals(target, doc, "all wrong keys produce exact SQL");
        assertTrue(!eng.isArmed(), "auto-disarmed after final char");
    }

    private static void testGuidedMultilineIndentAndMidlineEnter() {
        GuidedTypingEngine eng = new GuidedTypingEngine();
        String target = "SELECT id,\n    name\nFROM users;";
        eng.arm(target, "APPEND", "\n");
        String doc = "";
        int caret = 0;
        int presses = 0;
        while (eng.isArmed()) {
            GuidedTypingEngine.EditAction act = eng.onTypingKey(doc, caret);
            doc = applyEdit(doc, act);
            caret = act.newCaretOffset;
            presses++;
            if (presses == 11) {
                // Right after "SELECT id," + 1 press at "\n    " -> should have inserted newline + 4 spaces in 1 step
                assertEquals("SELECT id,\n    ", doc, "newline + 4-space indent inserted in 1 keypress");
            }
        }
        assertEquals(target, doc, "multiline indented SQL matches exactly");
        assertEquals(target.length() - 4, presses, "4 indent spaces consumed in the single newline keypress");
    }

    private static void testGuidedConsecutiveBlankLines() {
        GuidedTypingEngine eng = new GuidedTypingEngine();
        String target = "SELECT 1;\n\nSELECT 2;";
        eng.arm(target, "APPEND", "\n");
        String doc = "";
        int caret = 0;
        while (eng.isArmed()) {
            GuidedTypingEngine.EditAction act = eng.onTypingKey(doc, caret);
            doc = applyEdit(doc, act);
            caret = act.newCaretOffset;
        }
        assertEquals(target, doc, "consecutive blank lines preserved cleanly");
    }

    private static void testGuidedWindowsCrlf() {
        GuidedTypingEngine eng = new GuidedTypingEngine();
        eng.arm("SELECT 1\n  FROM dual;", "APPEND", "\r\n");
        String doc = "";
        int caret = 0;
        while (eng.isArmed()) {
            GuidedTypingEngine.EditAction act = eng.onTypingKey(doc, caret);
            doc = applyEdit(doc, act);
            caret = act.newCaretOffset;
        }
        assertEquals("SELECT 1\r\n  FROM dual;", doc, "CRLF line endings normalized and preserved");
    }

    private static void testGuidedBackspaceMidlineAndNewlineIndent() {
        GuidedTypingEngine eng = new GuidedTypingEngine();
        String target = "AB\n    CD";
        eng.arm(target, "APPEND", "\n");
        String doc = "";
        int caret = 0;

        // Backspace at index 0 is a safe no-op
        GuidedTypingEngine.EditAction noop = eng.onBackspace(doc);
        assertTrue(!noop.apply, "backspace at start is noop");

        // Type 'A', 'B', then '\n    '
        for (int i = 0; i < 3; i++) {
            GuidedTypingEngine.EditAction act = eng.onTypingKey(doc, caret);
            doc = applyEdit(doc, act);
            caret = act.newCaretOffset;
        }
        assertEquals("AB\n    ", doc, "typed AB + newline+indent");

        // Backspace once -> should remove entire "\n    " chunk in 1 step!
        GuidedTypingEngine.EditAction bs1 = eng.onBackspace(doc);
        doc = applyEdit(doc, bs1);
        caret = bs1.newCaretOffset;
        assertEquals("AB", doc, "single backspace reverses entire newline+indent chunk");

        // Backspace again -> removes 'B'
        GuidedTypingEngine.EditAction bs2 = eng.onBackspace(doc);
        doc = applyEdit(doc, bs2);
        caret = bs2.newCaretOffset;
        assertEquals("A", doc, "backspace removes B");

        // Resume typing to completion
        while (eng.isArmed()) {
            GuidedTypingEngine.EditAction act = eng.onTypingKey(doc, caret);
            doc = applyEdit(doc, act);
            caret = act.newCaretOffset;
        }
        assertEquals(target, doc, "resuming after multiple backspaces completes exact SQL");
    }

    private static void testGuidedQuotesBracketsAndVietnamese() {
        GuidedTypingEngine eng = new GuidedTypingEngine();
        String target = "WHERE city = 'Hà Nội' AND id IN (1, 2);";
        eng.arm(target, "APPEND", "\n");
        String doc = "";
        int caret = 0;
        while (eng.isArmed()) {
            GuidedTypingEngine.EditAction act = eng.onTypingKey(doc, caret);
            doc = applyEdit(doc, act);
            caret = act.newCaretOffset;
        }
        assertEquals(target, doc, "quotes, brackets, and Vietnamese UTF-8 characters exact");
    }

    private static void testGuidedAppendAndReplaceFirstKey() {
        // APPEND into non-empty doc
        GuidedTypingEngine app = new GuidedTypingEngine();
        app.arm("SELECT 2;", "APPEND", "\n");
        String doc = "SELECT 1;";
        GuidedTypingEngine.EditAction first = app.onTypingKey(doc, doc.length());
        doc = applyEdit(doc, first);
        assertEquals("SELECT 1;\n\nS", doc, "APPEND prepends blank line + first char on first key");

        // Backspace on first key restores original doc untouched!
        GuidedTypingEngine.EditAction undoFirst = app.onBackspace(doc);
        doc = applyEdit(doc, undoFirst);
        assertEquals("SELECT 1;", doc, "backspace on first key restores original doc");

        // REPLACE mode
        GuidedTypingEngine rep = new GuidedTypingEngine();
        rep.arm("SELECT 9;", "REPLACE", "\n");
        String repDoc = "OLD QUERY;";
        GuidedTypingEngine.EditAction repFirst = rep.onTypingKey(repDoc, 0);
        repDoc = applyEdit(repDoc, repFirst);
        assertEquals("S", repDoc, "REPLACE replaces old doc with first char on first key");
    }

    private static void testGuidedDisarmMidway() {
        GuidedTypingEngine eng = new GuidedTypingEngine();
        eng.arm("SELECT 1;", "APPEND", "\n");
        String doc = "";
        GuidedTypingEngine.EditAction a1 = eng.onTypingKey(doc, 0);
        doc = applyEdit(doc, a1);
        assertEquals("S", doc, "typed S");
        eng.disarm();
        assertTrue(!eng.isArmed(), "disarmed cleanly");
        GuidedTypingEngine.EditAction a2 = eng.onTypingKey(doc, 1);
        assertTrue(!a2.apply, "no edits after disarm");
    }
}
