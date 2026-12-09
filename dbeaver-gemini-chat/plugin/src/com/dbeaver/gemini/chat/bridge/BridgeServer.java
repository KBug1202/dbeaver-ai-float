package com.dbeaver.gemini.chat.bridge;

import com.dbeaver.gemini.chat.Activator;
import com.dbeaver.gemini.chat.editor.EditorDeliveryManager;
import com.dbeaver.gemini.chat.editor.SqlEditorBridge;
import com.dbeaver.gemini.chat.schema.SchemaExtractor;
import com.dbeaver.gemini.chat.schema.SchemaInfo;
import com.dbeaver.gemini.chat.schema.ThemeExtractor;
import com.google.gson.Gson;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import org.eclipse.swt.widgets.Display;
import org.eclipse.ui.PlatformUI;
import org.jkiss.dbeaver.ui.editors.sql.SQLEditor;

import java.io.BufferedInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicReference;
import java.util.function.Supplier;

public class BridgeServer {
    public static final String BRIDGE_FILE_NAME = "dbeaver-bridge.json";
    private static final Gson GSON = new Gson();

    private final Path dataDir;
    private final Supplier<SQLEditor> editorSupplier;
    private final EditorDeliveryManager deliveryManager = new EditorDeliveryManager();
    private final String token = UUID.randomUUID().toString();
    private final ExecutorService workers = Executors.newCachedThreadPool(r -> {
        Thread t = new Thread(r, "dbeaver-bridge-worker");
        t.setDaemon(true);
        return t;
    });

    private volatile boolean running = false;
    private ServerSocket serverSocket;
    private Thread acceptThread;
    private int port = -1;

    public BridgeServer(Path dataDir, Supplier<SQLEditor> editorSupplier) {
        this.dataDir = dataDir;
        this.editorSupplier = editorSupplier;
    }

    public int getPort() {
        return port;
    }

    public String getToken() {
        return token;
    }

    public void start() throws IOException {
        if (running) {
            return;
        }
        InetAddress loopback = InetAddress.getLoopbackAddress();
        try {
            serverSocket = new ServerSocket(18765, 32, loopback);
        } catch (IOException e) {
            serverSocket = new ServerSocket(0, 32, loopback);
        }
        port = serverSocket.getLocalPort();
        running = true;
        writeBridgeFile();

        acceptThread = new Thread(() -> {
            while (running && !serverSocket.isClosed()) {
                try {
                    Socket client = serverSocket.accept();
                    workers.submit(() -> handleClient(client));
                } catch (IOException e) {
                    if (running) {
                        Activator.logError("Bridge accept error", e);
                    }
                }
            }
        }, "dbeaver-bridge-accept");
        acceptThread.setDaemon(true);
        acceptThread.start();
    }

    public void stop() {
        running = false;
        deliveryManager.cancelAll();
        if (serverSocket != null) {
            try {
                serverSocket.close();
            } catch (IOException ignored) {
            }
        }
        workers.shutdownNow();
        try {
            Files.deleteIfExists(dataDir.resolve(BRIDGE_FILE_NAME));
        } catch (IOException ignored) {
        }
    }

    private void writeBridgeFile() throws IOException {
        Files.createDirectories(dataDir);
        JsonObject info = new JsonObject();
        info.addProperty("port", port);
        info.addProperty("token", token);
        info.addProperty("pid", ProcessHandle.current().pid());
        Files.writeString(dataDir.resolve(BRIDGE_FILE_NAME), GSON.toJson(info), StandardCharsets.UTF_8);
    }

    private void handleClient(Socket socket) {
        try (socket) {
            socket.setSoTimeout(15000);
            InputStream in = new BufferedInputStream(socket.getInputStream());
            OutputStream out = socket.getOutputStream();

            String requestLine = readLine(in);
            if (requestLine == null || requestLine.isBlank()) {
                return;
            }
            String[] parts = requestLine.split(" ");
            if (parts.length < 2) {
                writeJson(out, 400, errorJson("Bad request"));
                return;
            }
            String method = parts[0].toUpperCase(Locale.ROOT);
            String path = parts[1];
            int qIdx = path.indexOf('?');
            if (qIdx >= 0) {
                path = path.substring(0, qIdx);
            }

            Map<String, String> headers = new HashMap<>();
            String line;
            while ((line = readLine(in)) != null && !line.isEmpty()) {
                int colon = line.indexOf(':');
                if (colon > 0) {
                    headers.put(line.substring(0, colon).trim().toLowerCase(Locale.ROOT),
                            line.substring(colon + 1).trim());
                }
            }

            String reqToken = headers.getOrDefault("x-bridge-token", "");
            if (!token.equals(reqToken)) {
                writeJson(out, 401, errorJson("Unauthorized"));
                return;
            }

            int contentLength = 0;
            if (headers.containsKey("content-length")) {
                try {
                    contentLength = Integer.parseInt(headers.get("content-length"));
                } catch (NumberFormatException ignored) {
                }
            }
            String body = "";
            if (contentLength > 0 && contentLength <= 4 * 1024 * 1024) {
                byte[] buf = in.readNBytes(contentLength);
                body = new String(buf, StandardCharsets.UTF_8);
            }

            if ("GET".equals(method) && "/health".equals(path)) {
                JsonObject res = new JsonObject();
                res.addProperty("ok", true);
                res.addProperty("app", "dbeaver");
                writeJson(out, 200, res);
            } else if ("GET".equals(method) && "/context".equals(path)) {
                writeJson(out, 200, handleContext());
            } else if ("POST".equals(method) && "/schema".equals(path)) {
                writeJson(out, 200, handleSchema(body));
            } else if ("POST".equals(method) && "/write".equals(path)) {
                writeJson(out, 200, handleWrite(body));
            } else if ("POST".equals(method) && "/cancel".equals(path)) {
                deliveryManager.cancelAll();
                JsonObject res = new JsonObject();
                res.addProperty("ok", true);
                writeJson(out, 200, res);
            } else {
                writeJson(out, 404, errorJson("Not found"));
            }
        } catch (Exception e) {
            Activator.logError("Bridge request error", e);
        }
    }

    private JsonObject handleContext() {
        SQLEditor editor = resolveEditorOnUi();
        JsonObject res = new JsonObject();
        if (editor == null) {
            res.addProperty("hasEditor", false);
            res.addProperty("connectionId", "default");
            res.addProperty("connectionName", "Chưa mở SQL Editor");
            res.addProperty("dialect", "SQL");
            res.addProperty("connected", false);
            res.addProperty("selectedSql", "");
            res.add("tables", new JsonArray());
            res.addProperty("tableCount", 0);
            return res;
        }

        String selectedSql = readSelectedSqlOnUi(editor);
        SchemaInfo info = SchemaExtractor.listContext(editor);
        res.addProperty("hasEditor", true);
        res.addProperty("connectionId", info.getConnectionId());
        res.addProperty("connectionName", info.getConnectionName());
        res.addProperty("dialect", info.getDialectName());
        res.addProperty("connected", info.isConnected());
        res.addProperty("selectedSql", selectedSql);
        JsonArray tables = new JsonArray();
        for (String t : info.getAllTableNames()) {
            tables.add(t);
        }
        res.add("tables", tables);
        res.addProperty("tableCount", info.getAllTableNames().size());
        res.add("delivery", deliveryManager.getDeliveryState());
        return res;
    }

    private JsonObject handleSchema(String body) {
        SQLEditor editor = resolveEditorOnUi();
        List<String> selectedTables = new ArrayList<>();
        if (body != null && !body.isBlank()) {
            try {
                JsonObject req = JsonParser.parseString(body).getAsJsonObject();
                if (req.has("selectedTables") && req.get("selectedTables").isJsonArray()) {
                    for (JsonElement el : req.getAsJsonArray("selectedTables")) {
                        if (el.isJsonPrimitive()) {
                            selectedTables.add(el.getAsString());
                        }
                    }
                }
            } catch (Exception ignored) {
            }
        }
        SchemaInfo info = SchemaExtractor.extract(editor, selectedTables);
        JsonObject res = new JsonObject();
        res.addProperty("connectionId", info.getConnectionId());
        res.addProperty("connectionName", info.getConnectionName());
        res.addProperty("dialect", info.getDialectName());
        res.addProperty("connected", info.isConnected());
        res.addProperty("schemaText", info.getSchemaText());
        res.addProperty("schemaDigest", info.getSchemaDigest());
        res.addProperty("includedCount", info.getIncludedTableCount());
        res.addProperty("totalCount", info.getAllTableNames().size());
        JsonArray tables = new JsonArray();
        for (String t : info.getAllTableNames()) {
            tables.add(t);
        }
        res.add("tables", tables);
        return res;
    }

    private JsonObject handleWrite(String body) {
        SQLEditor editor = resolveEditorOnUi();
        if (editor == null) {
            return errorJson("Chưa có tab SQL Editor đang mở trong DBeaver.");
        }
        String content = "";
        String mode = "APPEND";
        String delivery = "GUIDED";
        int delayMs = 68;
        try {
            JsonObject req = JsonParser.parseString(body).getAsJsonObject();
            if (req.has("content") && !req.get("content").isJsonNull()) {
                content = req.get("content").getAsString();
            }
            if (req.has("mode") && !req.get("mode").isJsonNull()) {
                mode = req.get("mode").getAsString();
            }
            if (req.has("delivery") && !req.get("delivery").isJsonNull()) {
                delivery = req.get("delivery").getAsString();
            }
            if (req.has("delayMs") && !req.get("delayMs").isJsonNull()) {
                delayMs = req.get("delayMs").getAsInt();
            }
        } catch (Exception e) {
            return errorJson("Payload JSON không hợp lệ.");
        }

        final String finalContent = content;
        final String finalMode = mode;
        final String finalDelivery = delivery;
        final int finalDelayMs = delayMs;
        AtomicReference<Exception> errRef = new AtomicReference<>();
        runOnUiSync(() -> {
            try {
                if ("GUIDED".equalsIgnoreCase(finalDelivery)) {
                    deliveryManager.armGuided(editor, finalContent, finalMode);
                } else if ("AUTOTYPE".equalsIgnoreCase(finalDelivery)) {
                    deliveryManager.startAutoType(editor, finalContent, finalMode, finalDelayMs);
                } else {
                    deliveryManager.cancelAll();
                    SqlEditorBridge.writeToEditor(editor, finalContent, finalMode);
                }
            } catch (Exception e) {
                errRef.set(e);
            }
        });

        if (errRef.get() != null) {
            return errorJson("Lỗi ghi vào Editor: " + errRef.get().getMessage());
        }
        JsonObject res = new JsonObject();
        res.addProperty("ok", true);
        return res;
    }

    private SQLEditor resolveEditorOnUi() {
        AtomicReference<SQLEditor> ref = new AtomicReference<>();
        runOnUiSync(() -> ref.set(editorSupplier.get()));
        return ref.get();
    }

    private String readSelectedSqlOnUi(SQLEditor editor) {
        AtomicReference<String> ref = new AtomicReference<>("");
        runOnUiSync(() -> ref.set(SqlEditorBridge.getSelectedText(editor)));
        return ref.get();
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

    private static JsonObject errorJson(String message) {
        JsonObject obj = new JsonObject();
        obj.addProperty("ok", false);
        obj.addProperty("error", message == null ? "Unknown error" : message);
        return obj;
    }

    private static void writeJson(OutputStream out, int status, JsonObject body) throws IOException {
        byte[] payload = GSON.toJson(body).getBytes(StandardCharsets.UTF_8);
        String reason = switch (status) {
            case 200 -> "OK";
            case 400 -> "Bad Request";
            case 401 -> "Unauthorized";
            case 404 -> "Not Found";
            default -> "Error";
        };
        String header = "HTTP/1.1 " + status + " " + reason + "\r\n"
                + "Content-Type: application/json; charset=utf-8\r\n"
                + "Content-Length: " + payload.length + "\r\n"
                + "Connection: close\r\n\r\n";
        out.write(header.getBytes(StandardCharsets.US_ASCII));
        out.write(payload);
        out.flush();
    }

    private static String readLine(InputStream in) throws IOException {
        ByteArrayOutputStream baos = new ByteArrayOutputStream();
        int b;
        boolean sawAny = false;
        while ((b = in.read()) != -1) {
            sawAny = true;
            if (b == '\n') {
                break;
            }
            if (b != '\r') {
                baos.write(b);
            }
            if (baos.size() > 16384) {
                break;
            }
        }
        if (!sawAny) {
            return null;
        }
        return baos.toString(StandardCharsets.UTF_8);
    }
}
