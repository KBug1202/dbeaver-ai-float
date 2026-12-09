package com.dbeaver.gemini.chat.schema;

import com.google.gson.JsonObject;
import org.eclipse.swt.custom.StyledText;
import org.eclipse.swt.graphics.Color;
import org.eclipse.swt.widgets.Control;
import org.jkiss.dbeaver.ui.editors.sql.SQLEditor;

/** Extracts live DBeaver editor theme colors for the chat UI. */
public final class ThemeExtractor {
    private ThemeExtractor() {}

    public static String toHex(int r, int g, int b) {
        return String.format("#%02x%02x%02x", clamp(r), clamp(g), clamp(b));
    }

    public static boolean isDarkRgb(int r, int g, int b) {
        return 0.299 * r + 0.587 * g + 0.114 * b < 128;
    }

    private static int clamp(int v) {
        return Math.max(0, Math.min(255, v));
    }

    private static int mix(int a, int b, double t) {
        return (int) Math.round(a + (b - a) * t);
    }

    private static String mixHex(Color a, Color b, double t) {
        return toHex(mix(a.getRed(), b.getRed(), t), mix(a.getGreen(), b.getGreen(), t), mix(a.getBlue(), b.getBlue(), t));
    }

    public static JsonObject extract(SQLEditor editor) {
        if (editor != null) {
            try {
                Control ctrl = editor.getAdapter(Control.class);
                if (ctrl != null && !ctrl.isDisposed()) {
                    Color bg = ctrl.getBackground();
                    Color fg = ctrl.getForeground();
                    if (ctrl instanceof StyledText) {
                        bg = ((StyledText) ctrl).getBackground();
                        fg = ((StyledText) ctrl).getForeground();
                    }
                    Color surf = ctrl.getParent() != null ? ctrl.getParent().getBackground() : bg;
                    if (bg != null && fg != null && surf != null) {
                        boolean dark = isDarkRgb(bg.getRed(), bg.getGreen(), bg.getBlue());
                        return build("dbeaver-live", dark, toHex(bg.getRed(), bg.getGreen(), bg.getBlue()),
                                toHex(surf.getRed(), surf.getGreen(), surf.getBlue()),
                                mixHex(bg, fg, 0.25), toHex(fg.getRed(), fg.getGreen(), fg.getBlue()), mixHex(bg, fg, 0.6));
                    }
                }
            } catch (Throwable ignored) {
                // fall through to fallback
            }
        }
        return build("dbeaver-fallback", true, "#2f2f2f", "#242424", "#4a4a4a", "#dcdcdc", "#9c9c9c");
    }

    private static JsonObject build(String source, boolean dark, String bg, String surface, String border, String text, String muted) {
        JsonObject o = new JsonObject();
        String accent = dark ? "#739eca" : "#2d6fb8";
        o.addProperty("source", source);
        o.addProperty("isDark", dark);
        o.addProperty("bg", bg);
        o.addProperty("surface", surface);
        o.addProperty("border", border);
        o.addProperty("borderFocus", accent);
        o.addProperty("text", text);
        o.addProperty("muted", muted);
        o.addProperty("accent", accent);
        o.addProperty("ok", dark ? "#669768" : "#2e7d32");
        o.addProperty("radiusPx", 6);
        return o;
    }
}
