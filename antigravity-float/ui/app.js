const { invoke } = window.__TAURI__.core;
const { getCurrentWindow, LogicalSize } = window.__TAURI__.window;
const { listen } = window.__TAURI__.event;

const COMPACT_SIZE = { width: 560, height: 108 };
const GHOST_SIZE = { width: 560, height: 44 };
const DIALOG_SIZE = { width: 560, height: 380 };
const POPUP_PLACEHOLDER =
  "Nhập yêu cầu (Enter gửi, /ss chụp vùng, /full toàn màn hình, /help xem lệnh)";

const appWindow = getCurrentWindow();

const el = {
  statusDot: document.getElementById("status-dot"),
  metaText: document.getElementById("meta-text"),
  promptInput: document.getElementById("prompt-input"),
  feedbackLine: document.getElementById("feedback-line"),
  answerPanel: document.getElementById("answer-panel"),
  answerContent: document.getElementById("answer-content"),
  copyAnswerBtn: document.getElementById("copy-answer-btn"),
  tableDialog: document.getElementById("table-dialog"),
  tableSearch: document.getElementById("table-search"),
  tableList: document.getElementById("table-list"),
  apikeyDialog: document.getElementById("apikey-dialog"),
  providerSelect: document.getElementById("provider-select"),
  apikeyInput: document.getElementById("apikey-input"),
  baseurlInput: document.getElementById("baseurl-input"),
  geminiModelInput: document.getElementById("gemini-model-input"),
  apikeyHint: document.getElementById("apikey-hint"),
};

let currentTargetId = "dbeaver";
let currentUiMode = "popup";
let currentBundle = null;
let promptHistory = [];
let historyIndex = -1;
let draftBeforeHistory = "";
let isBusy = false;
let draftSelectedTables = new Set();

const copyTimers = new WeakMap();
let lastCopyMessage = "";

function legacyCopy(text) {
  const previousFocus = document.activeElement;
  const field = Object.assign(document.createElement("textarea"), { value: text });
  field.setAttribute("readonly", "");
  field.style.cssText = "position:fixed;inset-block-start:0;opacity:0";
  document.body.append(field);
  field.select();
  try {
    return document.execCommand("copy");
  } finally {
    field.remove();
    previousFocus?.focus?.({ preventScroll: true });
  }
}

function reportCopy(button, ok) {
  if (!button) return;
  const tip = button.nextElementSibling;
  clearTimeout(copyTimers.get(button));
  button.removeAttribute("data-copied");
  button.removeAttribute("data-failed");
  let message = ok ? "Copied" : "Copy failed";
  if (message === lastCopyMessage) message += "\u00A0";
  lastCopyMessage = message;
  if (tip) tip.textContent = "";
  void button.offsetWidth;
  button.setAttribute(ok ? "data-copied" : "data-failed", "");
  requestAnimationFrame(() => {
    if (tip) tip.textContent = message;
  });
  copyTimers.set(
    button,
    setTimeout(() => {
      button.removeAttribute("data-copied");
      button.removeAttribute("data-failed");
      if (tip) tip.textContent = "";
    }, 2000)
  );
}

async function copyTarget(button, target) {
  const text = target.matches("input, textarea")
    ? target.value
    : target.innerText.trim();
  if (!text) return;
  try {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      if (!legacyCopy(text)) throw new Error("Copy failed");
    }
    reportCopy(button, true);
  } catch {
    reportCopy(button, false);
  }
}

document.addEventListener(
  "command",
  (event) => {
    if (event.command?.startsWith("--copy")) {
      copyTarget(event.source, event.target);
    }
  },
  true
);

if (!("CommandEvent" in window)) {
  document.addEventListener("click", (event) => {
    if (event.defaultPrevented) return;
    const button = event.target.closest('button[command^="--copy"]');
    if (!button) return;
    const target = document.getElementById(button.getAttribute("commandfor"));
    if (target) copyTarget(button, target);
  });
}

async function setWindowSize(size) {
  try {
    await appWindow.setSize(new LogicalSize(size.width, size.height));
  } catch (_) {}
}

async function resizeForCurrentContent() {
  if (el.tableDialog.open) {
    await setWindowSize(DIALOG_SIZE);
    return;
  }
  if (!el.answerPanel.hidden) {
    // Allow layout to settle before measuring scrollHeight
    await new Promise((r) => requestAnimationFrame(r));
    const contentH = Math.min(el.answerContent.scrollHeight || 60, currentUiMode === "ghost" ? 310 : 270);
    if (currentUiMode === "ghost") {
      await setWindowSize({ width: 560, height: Math.min(380, Math.max(104, 56 + contentH)) });
    } else {
      await setWindowSize({ width: 560, height: Math.min(440, Math.max(185, 146 + contentH)) });
    }
    return;
  }
  await setWindowSize(currentUiMode === "ghost" ? GHOST_SIZE : COMPACT_SIZE);
}

async function showInlineAnswer(text) {
  el.answerContent.textContent = text;
  el.answerPanel.hidden = false;
  el.answerContent.scrollTop = 0;
  await resizeForCurrentContent();
}

async function hideInlineAnswer() {
  el.answerPanel.hidden = true;
  el.answerContent.textContent = "";
  await resizeForCurrentContent();
}

async function applyUiMode(mode) {
  currentUiMode = mode === "ghost" ? "ghost" : "popup";
  if (currentUiMode === "ghost") {
    document.body.classList.remove("mode-popup");
    document.body.classList.add("mode-ghost");
    el.promptInput.placeholder = isBusy ? "Đang xử lý (agy)..." : "";
    el.promptInput.rows = 1;
  } else {
    document.body.classList.remove("mode-ghost");
    document.body.classList.add("mode-popup");
    el.promptInput.placeholder = POPUP_PLACEHOLDER;
    el.promptInput.rows = 2;
  }
  await resizeForCurrentContent();
  el.promptInput.focus();
}

function setFeedback(text, dotClass = "dot-idle") {
  el.feedbackLine.textContent = text;
  el.feedbackLine.title = text;
  el.statusDot.className = `status-dot ${dotClass}`;
  if (currentUiMode === "ghost") {
    if (dotClass === "dot-busy") {
      el.promptInput.placeholder = text;
    } else if (!isBusy) {
      el.promptInput.placeholder = "";
    }
  }
}

// Global capture-phase key handlers: Esc hides & clears panel; Ctrl+Shift+C copies inline answer
window.addEventListener(
  "keydown",
  (e) => {
    if (e.key === "Escape") {
      if (el.tableDialog.open) return;
      e.preventDefault();
      hideInlineAnswer();
      appWindow.hide();
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key.toLowerCase() === "c") {
      if (!el.answerPanel.hidden && el.answerContent.textContent.trim()) {
        e.preventDefault();
        copyTarget(el.copyAnswerBtn, el.answerContent);
        setFeedback("Đã sao chép câu trả lời vào clipboard.", "dot-ok");
      }
    }
  },
  true
);

// Drag freely via top/bottom strip in popup mode, OR by dragging >5px directly on text in ghost mode
document.addEventListener("mousedown", (e) => {
  if (e.button !== 0) return;
  if (el.tableDialog.open) return;

  if (currentUiMode === "ghost") {
    if (e.target.closest("#answer-content")) return;
    const startX = e.screenX;
    const startY = e.screenY;
    const onMove = (mv) => {
      if (Math.abs(mv.screenX - startX) > 5 || Math.abs(mv.screenY - startY) > 5) {
        window.removeEventListener("mousemove", onMove);
        window.removeEventListener("mouseup", onUp);
        appWindow.startDragging().catch(() => {});
      }
    };
    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return;
  }

  if (e.target.closest("textarea, input, button, label, dialog, pre")) return;
  if (e.target.closest("[data-tauri-drag-region]")) {
    appWindow.startDragging().catch(() => {});
  }
});

function formatRouteLabel(route) {
  if (route === "INLINE") return "Tại chỗ";
  if (route === "DBEAVER") return "DBeaver";
  return "Auto";
}

function applyTheme(t) {
  if (!t) return;
  const r = document.documentElement.style;
  r.setProperty("--bg", t.bg);
  r.setProperty("--surface", t.surface);
  r.setProperty("--border", t.border);
  r.setProperty("--border-focus", t.borderFocus);
  r.setProperty("--text", t.text);
  r.setProperty("--muted", t.muted);
  r.setProperty("--accent", t.accent);
  r.setProperty("--ok", t.ok);
  r.setProperty("--radius", `${t.radiusPx}px`);
  if (t.isDark) {
    r.setProperty("--ghost-text", "#f0f4ff");
    r.setProperty("--ghost-shadow", "0 1px 4px rgba(0, 0, 0, 0.95), 0 0 10px rgba(0, 0, 0, 0.75)");
  } else {
    r.setProperty("--ghost-text", "#14161a");
    r.setProperty("--ghost-shadow", "0 1px 3px rgba(255, 255, 255, 0.95), 0 0 8px rgba(255, 255, 255, 0.8)");
  }
}

async function handleThemeCommand(arg) {
  const parts = arg.trim().split(/\s+/).filter(Boolean);
  const sub = (parts[0] || "").toLowerCase();
  const val = parts[1] || "";
  if (!sub) {
    setFeedback(`Theme: ${currentBundle?.theme?.source || "?"} — /theme auto|dbeaver-dark|dbeaver-light|datagrip|vscode|pgadmin|neutral-dark|neutral-light|bg <#hex>|border <#hex>|radius <px>|reset`, "dot-ok");
    return;
  }
  try {
    const action = ["bg", "border", "radius"].includes(sub) ? sub : sub === "reset" ? "reset" : sub;
    const saved = await invoke("set_theme_config", { action, value: val });
    setFeedback(`Đã đặt theme: ${saved}`, "dot-ok");
    await pollContext();
  } catch (e) {
    setFeedback(String(e), "dot-err");
  }
}

async function pollContext() {
  try {
    const bundle = await invoke("poll_target_context", { targetId: currentTargetId });
    currentBundle = bundle;
    applyTheme(bundle.theme);
    const ctx = bundle.context;
    promptHistory = bundle.promptHistory || [];

    const deliveryLabel = bundle.deliveryMode === "AUTOTYPE" ? "Auto-Type" : "Guided";
    const insertLabel = bundle.insertMode === "REPLACE" ? "Replace" : "Append";
    const routeLabel = formatRouteLabel(bundle.outputRoute);

    if (bundle.outputRoute === "INLINE") {
      el.metaText.textContent = `Trả lời tại chỗ · /ss chụp vùng · /full toàn màn hình`;
      if (!isBusy) setFeedback("Sẵn sàng | Trả lời ngay dưới thanh nổi", "dot-ok");
      return;
    }

    if (!ctx.bridgeOnline || !ctx.hasEditor) {
      el.metaText.textContent = `App khác (Tại chỗ) · Route: ${routeLabel}`;
      if (!isBusy) setFeedback("Sẵn sàng | Trả lời ngay dưới thanh nổi (hoặc mở DBeaver)", "dot-ok");
      return;
    }

    const total = ctx.tableCount || 0;
    const selCount = (bundle.selectedTables || []).length;
    const countText = selCount > 0 ? `${selCount}/${total}` : `${total}`;

    if (!ctx.connected) {
      el.metaText.textContent = `${ctx.connectionName} (offline) · ${deliveryLabel} · ${routeLabel}`;
      if (!isBusy) setFeedback(ctx.statusHint, "dot-warn");
    } else {
      const selHint = ctx.selectedSql ? " · Đang chọn SQL" : "";
      el.metaText.textContent = `${ctx.connectionName} (${countText} bảng) · ${deliveryLabel} · ${insertLabel} · ${routeLabel}${selHint}`;
      if (!isBusy) {
        const badge = bundle.hasSession ? "Phiên liên tục" : "Phiên mới";
        const targetHint = bundle.dbeaverFocused ? ctx.dialect : `${ctx.dialect} / Tại chỗ`;
        setFeedback(`Sẵn sàng | ${targetHint} | ${badge}`, "dot-ok");
      }
    }
  } catch (err) {
    if (!isBusy) setFeedback(`Lỗi kết nối: ${err}`, "dot-err");
  }
}

async function handleResponse(res) {
  promptHistory = res.promptHistory || promptHistory;
  setFeedback(res.message, "dot-ok");
  if (res.inlineAnswer) {
    await showInlineAnswer(res.inlineAnswer);
  } else {
    await hideInlineAnswer();
    await appWindow.hide();
  }
}

async function triggerScreenshot(mode, customPrompt = "") {
  if (isBusy) return;
  isBusy = true;
  document.body.classList.add("is-busy");
  setFeedback(
    mode === "full" ? "Đang chụp toàn màn hình..." : "Chọn vùng màn hình (Esc huỷ)...",
    "dot-busy"
  );

  try {
    const res = await invoke("capture_and_send_screenshot", {
      targetId: currentTargetId,
      mode,
      customPrompt,
    });
    await handleResponse(res);
  } catch (err) {
    const msg = String(err);
    if (msg === "CANCELLED") {
      setFeedback("Đã huỷ chụp màn hình.", "dot-idle");
    } else {
      setFeedback(msg, "dot-err");
      if (currentUiMode === "ghost") {
        await showInlineAnswer(`Lỗi: ${msg}`);
      }
    }
  } finally {
    isBusy = false;
    document.body.classList.remove("is-busy");
  }
}

async function handleSlashCommand(raw) {
  const parts = raw.trim().split(/\s+/);
  const cmd = parts[0].toLowerCase();
  const arg = parts.slice(1).join(" ").trim();

  // /question is forwarded to AI backend (not a local command)
  if (cmd === "/question" || cmd.startsWith("/question:")) {
    return false;
  }

  switch (cmd) {
    case "/ss":
    case "/shot":
      await triggerScreenshot("region", arg);
      return true;
    case "/full":
      await triggerScreenshot("full", arg);
      return true;
    case "/theme":
      await handleThemeCommand(arg);
      return true;
    case "/inline":
      await invoke("set_output_route", { route: "INLINE" });
      setFeedback("Đã chuyển sang chế độ Trả lời tại chỗ (ngay dưới thanh nổi).", "dot-ok");
      await pollContext();
      return true;
    case "/dbeaver":
      await invoke("set_output_route", { route: "DBEAVER" });
      setFeedback("Đã chuyển sang chế độ luôn gửi vào DBeaver.", "dot-ok");
      await pollContext();
      return true;
    case "/output": {
      const lower = arg.toLowerCase();
      if (!lower) {
        const cur = formatRouteLabel(currentBundle?.outputRoute || "AUTO");
        setFeedback(`Đầu ra hiện tại: ${cur} — dùng /output auto|dbeaver|inline`, "dot-ok");
        return true;
      }
      const route =
        lower === "inline" ? "INLINE" : lower === "dbeaver" ? "DBEAVER" : "AUTO";
      await invoke("set_output_route", { route });
      setFeedback(`Đã đặt chế độ đầu ra: ${formatRouteLabel(route)}`, "dot-ok");
      await pollContext();
      return true;
    }
    case "/guided":
      await invoke("set_delivery_mode", { mode: "GUIDED" });
      setFeedback("Đã chuyển sang chế độ Guided Typing (tự gõ, sai tự sửa).", "dot-ok");
      await pollContext();
      return true;
    case "/auto":
      await invoke("set_delivery_mode", { mode: "AUTOTYPE" });
      setFeedback("Đã chuyển sang chế độ Auto-Type (máy tự gõ chậm như người thật).", "dot-ok");
      await pollContext();
      return true;
    case "/append":
      await invoke("set_insert_mode", { mode: "APPEND" });
      setFeedback("Chế độ ghi: Append (nối xuống cuối).", "dot-ok");
      await pollContext();
      return true;
    case "/replace":
      await invoke("set_insert_mode", { mode: "REPLACE" });
      setFeedback("Chế độ ghi: Replace (ghi đè tab).", "dot-ok");
      await pollContext();
      return true;
    case "/new": {
      const msg = await invoke("reset_session", { targetId: currentTargetId });
      await hideInlineAnswer();
      setFeedback(msg, "dot-ok");
      await pollContext();
      return true;
    }
    case "/tables":
      await openTableDialog();
      return true;
    case "/apikey": {
      if (!arg) {
        await openApiKeyDialog();
      } else if (arg.toLowerCase() === "clear") {
        await invoke("set_api_key", { apiKey: "clear" });
        setFeedback("Đã xoá Gemini API Key.", "dot-warn");
        await pollContext();
      } else {
        const masked = await invoke("set_api_key", { apiKey: arg });
        setFeedback(`Đã lưu Gemini API Key (${masked}) và chuyển sang Gemini API.`, "dot-ok");
        await pollContext();
      }
      return true;
    }
    case "/provider": {
      const p = arg.toLowerCase();
      const map = {
        auto: "AUTO",
        gemini: "GEMINIAPI",
        "gemini-api": "GEMINIAPI",
        api: "GEMINIAPI",
        geminiapi: "GEMINIAPI",
        openai: "OPENAI",
        openrouter: "OPENAI",
        deepseek: "OPENAI",
        claude: "CLAUDEAPI",
        "claude-api": "CLAUDEAPI",
        claudeapi: "CLAUDEAPI",
        ollama: "OLLAMA",
        local: "OLLAMA",
        agy: "AGY",
        "claude-cli": "CLAUDECLI",
        claudecli: "CLAUDECLI",
        "gemini-cli": "GEMINICLI",
        geminicli: "GEMINICLI",
        codex: "CODEXCLI",
        codexcli: "CODEXCLI",
      };
      if (map[p]) {
        await invoke("set_provider", { provider: map[p] });
        await pollContext();
        setFeedback(`Provider: ${currentBundle?.effectiveProvider || map[p]}`, "dot-ok");
      } else {
        const cur = currentBundle?.effectiveProvider || "Auto";
        const avail = (currentBundle?.detectedProviders || []).join(", ") || "chưa có";
        setFeedback(`Đang dùng: ${cur} | Có sẵn: ${avail} — /provider auto|gemini|openai|claude|ollama|agy|claude-cli|gemini-cli|codex`, "dot-ok");
      }
      return true;
    }
    case "/baseurl": {
      const saved = await invoke("set_base_url", { baseUrl: arg || "default" });
      setFeedback(`Base URL: ${saved}`, "dot-ok");
      await pollContext();
      return true;
    }
    case "/mcp": {
      setFeedback("Đang cài MCP cho Claude Desktop & Antigravity Desktop...", "dot-busy");
      const res = await invoke("install_mcp_for_desktop_apps");
      setFeedback(res, "dot-ok");
      return true;
    }
    case "/model": {
      if (!arg) {
        const isApi = currentBundle?.provider === "GEMINIAPI";
        const cur = isApi
          ? (currentBundle?.geminiModel || "gemini-2.5-flash")
          : (currentBundle?.model || "(Mặc định agy)");
        setFeedback(`Model hiện tại: ${cur} — dùng /model <tên> hoặc /model default`, "dot-ok");
      } else {
        const saved = await invoke("set_model", { model: arg });
        setFeedback(`Đã đặt model: ${saved || "(Mặc định)"}`, "dot-ok");
        await pollContext();
      }
      return true;
    }
    case "/speed": {
      let ms = 68;
      if (arg === "fast") ms = 40;
      else if (arg === "normal") ms = 68;
      else if (arg === "slow") ms = 110;
      else if (/^\d+$/.test(arg)) ms = Number(arg);
      else {
        setFeedback(
          `Tốc độ Auto-Type: ${currentBundle?.typingDelayMs || 68}ms — dùng /speed fast|normal|slow|<ms>`,
          "dot-ok"
        );
        return true;
      }
      const saved = await invoke("set_typing_speed", { delayMs: ms });
      setFeedback(`Đã đặt tốc độ Auto-Type: ~${saved}ms/ký tự`, "dot-ok");
      await pollContext();
      return true;
    }
    case "/cancel":
      await invoke("cancel_request", { targetId: currentTargetId });
      isBusy = false;
      document.body.classList.remove("is-busy");
      setFeedback("Đã huỷ yêu cầu và tắt chế độ gõ trong DBeaver.", "dot-warn");
      return true;
    case "/cli": {
      setFeedback("Đang kiểm tra Antigravity CLI (agy)...", "dot-busy");
      const res = await invoke("test_cli", { cliPath: "" });
      setFeedback(res, res.startsWith("OK:") ? "dot-ok" : "dot-err");
      return true;
    }
    case "/stealth": {
      const lower = arg.toLowerCase();
      if (!lower) {
        const on = currentBundle?.contentProtected !== false;
        setFeedback(`Chống share/chụp màn hình: ${on ? "BẬT" : "TẮT"} — dùng /stealth on|off`, "dot-ok");
        return true;
      }
      if (["on", "true", "1"].includes(lower)) {
        await invoke("set_stealth", { enabled: true });
        setFeedback("Đã BẬT chống share/chụp màn hình (toàn bộ cửa sổ & khung chụp).", "dot-ok");
        await pollContext();
      } else if (["off", "false", "0"].includes(lower)) {
        await invoke("set_stealth", { enabled: false });
        setFeedback("Đã TẮT chống share/chụp màn hình (chế độ demo).", "dot-warn");
        await pollContext();
      } else {
        setFeedback("Dùng /stealth on hoặc /stealth off", "dot-warn");
      }
      return true;
    }
    case "/help":
      setFeedback(
        "Lệnh: /ss [hỏi] | /full [hỏi] | /stealth on|off | /output | /question | /guided | /auto | /new | /tables | /cancel",
        "dot-ok"
      );
      return true;
    default:
      return false;
  }
}

async function triggerSend() {
  const raw = el.promptInput.value.trim();
  if (!raw) return;

  if (raw.startsWith("/")) {
    el.promptInput.value = "";
    try {
      const handled = await handleSlashCommand(raw);
      if (handled) return;
    } catch (err) {
      setFeedback(String(err), "dot-err");
      return;
    }
  }

  if (isBusy) return;
  isBusy = true;
  document.body.classList.add("is-busy");
  historyIndex = -1;
  draftBeforeHistory = "";
  el.promptInput.value = "";

  const isQuestion = /^\s*\/question(?:\s*[:\-]\s*|\s+)/i.test(raw);
  setFeedback(isQuestion ? "Đang hỏi đáp (agy)..." : "Đang gửi tới agy...", "dot-busy");

  try {
    const res = await invoke("send_prompt", {
      targetId: currentTargetId,
      rawPrompt: raw,
      dbeaverFocusedHint: null,
    });
    await handleResponse(res);
  } catch (err) {
    const msg = String(err);
    setFeedback(msg, "dot-err");
    if (currentUiMode === "ghost") {
      await showInlineAnswer(`Lỗi: ${msg}`);
    }
  } finally {
    isBusy = false;
    document.body.classList.remove("is-busy");
  }
}

function navigateHistory(delta) {
  if (!promptHistory.length) return;
  if (historyIndex === -1) {
    if (delta < 0) {
      draftBeforeHistory = el.promptInput.value;
      historyIndex = promptHistory.length - 1;
    } else {
      return;
    }
  } else {
    historyIndex += delta;
    if (historyIndex < 0) {
      historyIndex = 0;
    } else if (historyIndex >= promptHistory.length) {
      historyIndex = -1;
      el.promptInput.value = draftBeforeHistory;
      return;
    }
  }
  el.promptInput.value = promptHistory[historyIndex];
  el.promptInput.selectionStart = el.promptInput.value.length;
  el.promptInput.selectionEnd = el.promptInput.value.length;
}

function renderTableList(filterText = "") {
  const allTables = currentBundle?.context?.tables || [];
  const q = filterText.trim().toLowerCase();
  el.tableList.innerHTML = "";
  if (allTables.length === 0) {
    const empty = document.createElement("div");
    empty.className = "dialog-hint";
    empty.textContent = "Chưa tìm thấy bảng nào (hãy kết nối DB trong DBeaver).";
    el.tableList.appendChild(empty);
    return;
  }
  for (const name of allTables) {
    if (q && !name.toLowerCase().includes(q)) continue;
    const label = document.createElement("label");
    label.className = "table-item";
    const cb = document.createElement("input");
    cb.type = "checkbox";
    cb.checked = draftSelectedTables.has(name);
    cb.addEventListener("change", () => {
      if (cb.checked) draftSelectedTables.add(name);
      else draftSelectedTables.delete(name);
    });
    const span = document.createElement("span");
    span.textContent = name;
    label.appendChild(cb);
    label.appendChild(span);
    el.tableList.appendChild(label);
  }
}

async function openTableDialog() {
  await pollContext();
  draftSelectedTables = new Set(currentBundle?.selectedTables || []);
  el.tableSearch.value = "";
  renderTableList("");
  await setWindowSize(DIALOG_SIZE);
  el.tableDialog.showModal();
}

async function openApiKeyDialog() {
  await pollContext();
  const prov = currentBundle?.provider || "AUTO";
  el.providerSelect.value = prov;
  el.apikeyInput.value = "";
  el.baseurlInput.value =
    prov === "OLLAMA"
      ? (currentBundle?.ollamaBaseUrl || "http://127.0.0.1:11434/v1")
      : (currentBundle?.openaiBaseUrl || "https://api.openai.com/v1");
  el.geminiModelInput.value =
    prov === "OPENAI"
      ? (currentBundle?.openaiModel || "gpt-4o-mini")
      : prov === "CLAUDEAPI"
        ? (currentBundle?.claudeModel || "claude-sonnet-4-20250514")
        : prov === "OLLAMA"
          ? (currentBundle?.ollamaModel || "qwen2.5-coder:7b")
          : (currentBundle?.geminiModel || "gemini-2.5-flash");
  const avail = (currentBundle?.detectedProviders || []).join(", ") || "chưa có";
  el.apikeyHint.textContent = `Đang dùng: ${currentBundle?.effectiveProvider || "?"} | Có sẵn: ${avail}`;
  await setWindowSize({ width: 560, height: 325 });
  el.apikeyDialog.showModal();
}

el.apikeyDialog.addEventListener("close", async () => {
  const action = el.apikeyDialog.returnValue;
  el.apikeyDialog.returnValue = "";
  if (currentUiMode === "ghost") {
    await updateGhostWidth(true);
  } else if (currentUiMode === "invisible") {
    await setWindowSize({ width: 48, height: GHOST_HEIGHT });
  } else {
    await setWindowSize(COMPACT_SIZE);
  }
  if (action === "save") {
    try {
      const keyVal = el.apikeyInput.value.trim();
      const chosenProvider = el.providerSelect.value;
      const baseUrlVal = el.baseurlInput.value.trim();
      const modelVal = el.geminiModelInput.value.trim();
      await invoke("set_provider", { provider: chosenProvider });
      if (keyVal) {
        const masked = await invoke("set_api_key", { apiKey: keyVal });
        setFeedback(`Đã lưu API Key (${masked}).`, "dot-ok");
      }
      if ((chosenProvider === "OPENAI" || chosenProvider === "OLLAMA") && baseUrlVal) {
        await invoke("set_base_url", { baseUrl: baseUrlVal });
      }
      if (modelVal) {
        await invoke("set_model", { model: modelVal });
      }
      await pollContext();
    } catch (err) {
      setFeedback(String(err), "dot-err");
    }
  }
  el.promptInput.focus();
});

el.promptInput.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    e.preventDefault();
    hideInlineAnswer();
    appWindow.hide();
    return;
  }
  if (e.key === "Enter" && !e.shiftKey) {
    e.preventDefault();
    triggerSend();
    return;
  }
  const val = el.promptInput.value;
  const pos = el.promptInput.selectionStart;
  if (e.key === "ArrowUp" && !val.slice(0, pos).includes("\n")) {
    e.preventDefault();
    navigateHistory(-1);
  } else if (e.key === "ArrowDown" && !val.slice(pos).includes("\n")) {
    e.preventDefault();
    navigateHistory(1);
  }
});

el.tableSearch.addEventListener("input", () => renderTableList(el.tableSearch.value));
el.tableDialog.addEventListener("close", async () => {
  const action = el.tableDialog.returnValue;
  el.tableDialog.returnValue = "";
  await resizeForCurrentContent();
  if (action === "save") {
    try {
      await invoke("set_selected_tables", {
        targetId: currentTargetId,
        tables: Array.from(draftSelectedTables),
      });
      setFeedback("Đã lưu danh sách bảng Schema.", "dot-ok");
      await pollContext();
    } catch (err) {
      setFeedback(String(err), "dot-err");
    }
  }
  el.promptInput.focus();
});

listen("agy-mode", async (event) => {
  await hideInlineAnswer();
  await applyUiMode(event.payload);
  pollContext();
});

listen("agy-shot-sending", () => {
  setFeedback("Đang phân tích ảnh (agy)...", "dot-busy");
});

listen("agy-shot-captured", async (event) => {
  const payload = event.payload || {};
  const imagePath = payload.imagePath;
  if (!imagePath || isBusy) return;

  isBusy = true;
  document.body.classList.add("is-busy");
  await hideInlineAnswer();
  setFeedback("Đang phân tích ảnh (agy)...", "dot-busy");

  try {
    const res = await invoke("send_captured_screenshot", {
      targetId: currentTargetId,
      imagePath,
      customPrompt: "",
      dbeaverFocused:
        typeof payload.dbeaverFocused === "boolean" ? payload.dbeaverFocused : null,
    });
    await handleResponse(res);
  } catch (err) {
    const msg = String(err);
    setFeedback(msg, "dot-err");
    if (currentUiMode === "ghost") {
      await showInlineAnswer(`Lỗi: ${msg}`);
    }
  } finally {
    isBusy = false;
    document.body.classList.remove("is-busy");
  }
});

listen("agy-shot-error", async (event) => {
  const msg = String(event.payload || "Lỗi chụp màn hình.");
  setFeedback(msg, "dot-err");
  if (currentUiMode === "ghost") {
    await showInlineAnswer(`Lỗi: ${msg}`);
  }
});

(async () => {
  const initialMode = await invoke("get_initial_mode");
  await applyUiMode(initialMode);
  await pollContext();
  setInterval(() => {
    if (document.visibilityState === "visible") {
      pollContext();
    }
  }, 2500);
})();
