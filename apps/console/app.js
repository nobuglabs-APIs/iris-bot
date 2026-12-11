/* Iris-Bot Console — vanilla JS, no build step. */
(() => {
  "use strict";

  const STORAGE_GATEWAY = "iris_gateway_url";
  const STORAGE_TOKEN = "iris_gateway_admin_token";
  const DEFAULT_GATEWAY =
    location.protocol === "file:"
      ? "http://localhost:8088"
      : `${location.protocol}//${location.hostname}:8088`;

  const PROVIDERS = {
    mock: { model: "mock-iris", base: "" },
    openai: { model: "gpt-4o-mini", base: "https://api.openai.com/v1" },
    openrouter: { model: "openai/gpt-4o-mini", base: "https://openrouter.ai/api/v1" },
    groq: { model: "llama-3.1-8b-instant", base: "https://api.groq.com/openai/v1" },
    ollama: { model: "llama3.1", base: "http://host.docker.internal:11434/v1" },
    custom: { model: "", base: "" },
  };

  const state = {
    gateway: (localStorage.getItem(STORAGE_GATEWAY) || DEFAULT_GATEWAY).replace(/\/+$/, ""),
    token: localStorage.getItem(STORAGE_TOKEN) || "",
    projects: [],
    project: null,
    snippet: "",
    llm: null,
    usage: null,
    decisions: [],
    cases: [],
    signals: [],
    conversations: [],
    tools: [],
    audit: [],
    knowledge: [],
    mcpServers: [],
    mcpTools: [],
    approvals: [],
    tab: "overview",
  };

  const $ = (selector) => document.querySelector(selector);
  const $$ = (selector) => Array.from(document.querySelectorAll(selector));

  const elements = {
    welcome: $("#welcome"),
    shell: $("#shell"),
    connectionStatus: $("#connection-status"),
    gatewayLabel: $("#gateway-label"),
    projectList: $("#project-list"),
    projectName: $("#project-name"),
    projectEngineId: $("#project-engine-id"),
    demoLink: $("#demo-link"),
    demoLink2: $("#demo-link-2"),
    connectionDialog: $("#connection-dialog"),
    connectionForm: $("#connection-form"),
    connectionMessage: $("#connection-message"),
    gatewayUrl: $("#gateway-url"),
    gatewayToken: $("#gateway-token"),
    projectDialog: $("#project-dialog"),
    projectForm: $("#project-form"),
    projectMessage: $("#project-message"),
  };

  // ── API ───────────────────────────────────────────────────────────────────

  async function api(path, options = {}) {
    const { method = "GET", body, admin = true } = options;
    const headers = {};
    if (body !== undefined) headers["Content-Type"] = "application/json";
    if (admin && state.token) headers["x-gateway-admin-token"] = state.token;
    const response = await fetch(`${state.gateway}${path}`, {
      method,
      headers,
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const text = await response.text();
    let data = {};
    try {
      data = text ? JSON.parse(text) : {};
    } catch {
      data = { raw: text };
    }
    if (!response.ok) {
      const message =
        data?.error?.message || data?.message || data?.detail || `HTTP ${response.status}`;
      const error = new Error(message);
      error.status = response.status;
      throw error;
    }
    return data;
  }

  function setStatus(online) {
    elements.connectionStatus.className = `status ${online ? "status-online" : "status-offline"}`;
    elements.connectionStatus.innerHTML = `<span class="dot"></span> ${online ? "Connected" : "Not connected"}`;
  }

  async function connect(gateway, token, { silent = false } = {}) {
    const normalized = gateway.trim().replace(/\/+$/, "");
    if (!normalized || !token.trim()) {
      if (!silent) setMessage(elements.connectionMessage, "Gateway URL and admin token are required.", "error");
      return false;
    }
    const previous = { gateway: state.gateway, token: state.token };
    state.gateway = normalized;
    state.token = token.trim();
    try {
      await api("/v1/admin/projects");
      localStorage.setItem(STORAGE_GATEWAY, state.gateway);
      localStorage.setItem(STORAGE_TOKEN, state.token);
      setStatus(true);
      elements.gatewayLabel.textContent = state.gateway;
      elements.welcome.hidden = true;
      elements.shell.hidden = true;
      elements.connectionDialog.close();
      if (!silent) setMessage(elements.connectionMessage, "");
      await loadProjects();
      elements.shell.hidden = false;
      return true;
    } catch (error) {
      state.gateway = previous.gateway;
      state.token = previous.token;
      if (!silent) {
        setMessage(elements.connectionMessage, `Could not connect: ${error.message}`, "error");
      }
      setStatus(false);
      return false;
    }
  }

  function disconnect() {
    state.token = "";
    state.projects = [];
    state.project = null;
    localStorage.removeItem(STORAGE_TOKEN);
    setStatus(false);
    elements.welcome.hidden = false;
    elements.shell.hidden = true;
    elements.connectionDialog.close();
  }

  // ── Projects ──────────────────────────────────────────────────────────────

  async function loadProjects({ keepSelection = true } = {}) {
    const data = await api("/v1/admin/projects");
    state.projects = data.data || [];
    renderProjectList();
    if (!state.projects.length) {
      state.project = null;
      elements.shell.hidden = false;
      elements.welcome.hidden = true;
      openProjectDialog();
      return;
    }
    const currentId = keepSelection && state.project ? state.project.id : null;
    const target =
      state.projects.find((project) => project.id === currentId) || state.projects[0];
    await selectProject(target.id);
  }

  async function selectProject(projectId) {
    const changed = !state.project || state.project.id !== projectId;
    state.project = state.projects.find((project) => project.id === projectId) || null;
    if (!state.project) return;
    renderProjectList();
    elements.projectName.textContent = state.project.name;
    elements.projectEngineId.textContent = `Engine project · ${state.project.engine_project_id}`;

    const results = await Promise.allSettled([
      api(`/v1/admin/projects/${projectId}`),
      api(`/v1/admin/projects/${projectId}/llm`),
      api(`/v1/admin/projects/${projectId}/usage`),
      api(`/v1/admin/projects/${projectId}/decisions`),
      api(`/v1/admin/projects/${projectId}/cases`),
      api(`/v1/admin/projects/${projectId}/signals`),
      api(`/v1/admin/projects/${projectId}/conversations`),
      api(`/v1/admin/projects/${projectId}/tools`),
      api(`/v1/admin/projects/${projectId}/audit?limit=20`),
      api(`/v1/admin/projects/${projectId}/knowledge`),
      api(`/v1/admin/projects/${projectId}/mcp/servers`),
      api(`/v1/admin/projects/${projectId}/approvals?limit=50`),
    ]);

    const value = (index, fallback) =>
      results[index].status === "fulfilled" ? results[index].value : fallback;

    const detail = value(0, { project: state.project, snippet: "" });
    state.project = detail.project || state.project;
    state.snippet = detail.snippet || "";
    state.llm = value(1, { error: results[1].reason?.message });
    state.usage = value(2, { error: results[2].reason?.message });
    state.decisions = value(3, { data: [] }).data || [];
    state.cases = value(4, { data: [] }).data || [];
    state.signals = value(5, { data: [] }).data || [];
    state.conversations = value(6, { data: [] }).data || [];
    state.tools = value(7, { data: [] }).data || [];
    state.audit = value(8, { data: [] }).data || [];
    state.knowledge = value(9, { data: [] }).data || [];
    state.mcpServers = value(10, { data: [] }).data || [];
    state.approvals = value(11, { data: [] }).data || [];
    state.mcpTools = state.mcpServers.flatMap((server) => server.tools || []);

    if (changed) {
      resetToolForm();
      resetKnowledgeForm();
      resetMcpForm();
    }

    if (!state.projects.some((project) => project.id === state.project.id)) {
      state.projects.unshift(state.project);
      renderProjectList();
    }
    renderProject();
  }

  function renderProjectList() {
    elements.projectList.innerHTML = "";
    for (const project of state.projects) {
      const button = document.createElement("button");
      button.type = "button";
      button.className = `project-item${state.project?.id === project.id ? " active" : ""}`;
      button.innerHTML = `${escapeHtml(project.name)}<small>${escapeHtml(project.allowed_origins?.[0] || "no origin yet")}</small>`;
      button.addEventListener("click", () => selectProject(project.id));
      elements.projectList.appendChild(button);
    }
  }

  function renderProject() {
    const project = state.project;
    if (!project) return;
    elements.projectName.textContent = project.name;
    elements.projectEngineId.textContent = `Engine project · ${project.engine_project_id}`;
    elements.demoLink.href = demoUrl();
    elements.demoLink2.href = demoUrl();

    renderOverview();
    renderLlm();
    renderSignals();
    renderWidget();
    renderTools();
    renderKnowledge();
    renderMcp();
    renderSettings();
  }

  // ── Overview ──────────────────────────────────────────────────────────────

  function renderOverview() {
    $("#kpi-decisions").textContent = String(state.decisions.length);
    $("#kpi-cases").textContent = String(state.cases.length);
    $("#kpi-signals").textContent = String(state.signals.length);
    $("#kpi-conversations").textContent = String(state.conversations.length);
    renderDecisions();
    renderCases();
    renderConversations();
  }

  function renderDecisions() {
    const container = $("#decisions");
    container.innerHTML = "";
    if (!state.decisions.length) {
      container.innerHTML = `<div class="empty">No ranked decisions yet. Send a signal or chat with the widget, then refresh.</div>`;
      return;
    }
    for (const decision of state.decisions.slice(0, 6)) {
      const action =
        decision.recommendation?.action ||
        decision.recommendation?.title ||
        decision.root_cause ||
        "Investigate the issue";
      const reason = decision.recommendation?.reason || decision.reason || "";
      const card = document.createElement("div");
      card.className = "item";
      card.innerHTML = `
        <div class="item-head">
          <span class="item-title"><span class="rank">#${decision.rank ?? "-"}</span>${escapeHtml(action)}</span>
          <span class="badge ${priorityClass(decision.priority)}">${escapeHtml(decision.priority || "low")}</span>
        </div>
        <div class="item-body">${escapeHtml(reason)}</div>
        <div class="item-meta">Score <span class="score">${formatNumber(decision.score)}</span> · confidence ${formatPercent(decision.confidence)}</div>`;
      container.appendChild(card);
    }
  }

  function renderCases() {
    const container = $("#cases");
    container.innerHTML = "";
    if (!state.cases.length) {
      container.innerHTML = `<div class="empty">No cases yet. Each valid signal creates or updates a case immediately.</div>`;
      return;
    }
    for (const item of state.cases.slice(0, 8)) {
      const summary = item.case || {};
      const title = summary.title || summary.summary || "Product issue";
      const description = summary.description || summary.narrative || "";
      const layers = Array.isArray(summary.layers) && summary.layers.length
        ? `Layers: ${summary.layers.join(", ")}`
        : "";
      const card = document.createElement("div");
      card.className = "item";
      card.innerHTML = `
        <div class="item-head">
          <span class="item-title">${escapeHtml(title)}</span>
          ${summary.pattern ? `<span class="badge">${escapeHtml(summary.pattern)}</span>` : ""}
        </div>
        <div class="item-body">${escapeHtml(description || layers || "Awaiting more signals.")}</div>
        <div class="item-meta">${escapeHtml(layers)} ${item.updated_at ? `· ${formatDate(item.updated_at)}` : ""}</div>`;
      container.appendChild(card);
    }
  }

  function renderConversations() {
    const container = $("#conversations");
    container.innerHTML = "";
    if (!state.conversations.length) {
      container.innerHTML = `<div class="empty">No conversations yet. Open the demo and say hello.</div>`;
      return;
    }
    for (const conversation of state.conversations.slice(0, 6)) {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "item";
      button.style.textAlign = "left";
      button.style.cursor = "pointer";
      button.innerHTML = `
        <div class="item-head">
          <span class="item-title">${escapeHtml(conversation.visitor_id || "Anonymous visitor")}</span>
          <span class="badge">${conversation.message_count} messages</span>
        </div>
        <div class="item-body">${escapeHtml(conversation.last_message || "No messages")}</div>
        <div class="item-meta">${formatDate(conversation.updated_at)}</div>`;
      button.addEventListener("click", () => openConversation(conversation.id));
      container.appendChild(button);
    }
  }

  async function openConversation(id) {
    try {
      const data = await api(`/v1/admin/conversations/${id}`);
      const container = $("#conversation-messages");
      container.innerHTML = "";
      for (const message of data.messages || []) {
        if (message.role === "tool" || (message.role === "assistant" && !message.content)) continue;
        const turn = document.createElement("div");
        turn.className = `turn ${message.role}`;
        turn.innerHTML = `<div class="role">${escapeHtml(message.role)}</div><div class="item-body">${escapeHtml(message.content || "")}</div>`;
        container.appendChild(turn);
      }
      const dialog = $("#conversation-dialog");
      if (!dialog.open) dialog.showModal();
    } catch (error) {
      toast(error.message);
    }
  }

  // ── LLM ───────────────────────────────────────────────────────────────────

  function renderLlm() {
    const llm = state.llm || {};
    const configured = !llm.error && llm.configured !== false;
    const badge = $("#llm-state");
    badge.textContent = configured ? `${llm.provider} · ${llm.model}` : "Not configured";
    badge.className = `badge ${configured ? "badge-ok" : ""}`;

    $("#llm-provider").value = llm.provider || "mock";
    $("#llm-model").value = llm.model || "mock-iris";
    $("#llm-base-url").value = llm.base_url || "";
    $("#llm-temperature").value = String(llm.temperature ?? 0.4);
    $("#llm-max-tokens").value = String(llm.max_tokens ?? 800);
    $("#llm-api-key").value = "";
    const isMock = (llm.provider || "mock") === "mock";
    $("#llm-base-url").disabled = isMock;
    $("#llm-api-key").disabled = isMock;
    $("#llm-api-key").placeholder = llm.has_api_key
      ? "A key is stored — leave blank to keep it"
      : "Paste a provider key (never sent to the runtime)";

    const usage = state.usage || {};
    $("#usage").innerHTML = usage.error
      ? `<div class="empty">${escapeHtml(usage.error)}</div>`
      : `<div><span>Today</span><strong>${formatNumber(usage.today_tokens)}</strong><small class="muted">tokens</small></div>
         <div><span>Total</span><strong>${formatNumber(usage.total_tokens)}</strong><small class="muted">tokens</small></div>
         <div><span>Requests</span><strong>${formatNumber(usage.requests)}</strong><small class="muted">successful turns</small></div>
         <div><span>Daily limit</span><strong>${usage.daily_limit ? formatNumber(usage.daily_limit) : "∞"}</strong><small class="muted">${usage.daily_limit ? "fair use" : "unlimited"}</small></div>`;
  }

  async function saveLlm(event) {
    event.preventDefault();
    const projectId = state.project?.id;
    if (!projectId) {
      setMessage($("#llm-message"), "Connect to the Gateway and select a project first.", "error");
      return;
    }
    const provider = $("#llm-provider").value;
    const payload = {
      provider,
      model: $("#llm-model").value.trim(),
      base_url: $("#llm-base-url").value.trim(),
      temperature: Number($("#llm-temperature").value || 0.4),
      max_tokens: Number($("#llm-max-tokens").value || 800),
    };
    const apiKey = $("#llm-api-key").value.trim();
    if (apiKey) payload.api_key = apiKey;
    if (provider === "mock") {
      payload.model = payload.model || "mock-iris";
      payload.base_url = "";
    }
    try {
      setMessage($("#llm-message"), "Saving…");
      state.llm = await api(`/v1/admin/projects/${projectId}/llm`, {
        method: "PUT",
        body: payload,
      });
      setMessage($("#llm-message"), "Provider saved.", "ok");
      await selectProject(projectId);
    } catch (error) {
      setMessage($("#llm-message"), error.message, "error");
    }
  }

  async function testLlm() {
    const projectId = state.project?.id;
    if (!projectId) {
      setMessage($("#llm-message"), "Connect to the Gateway and select a project first.", "error");
      return;
    }
    try {
      setMessage($("#llm-message"), "Testing provider…");
      const result = await api(`/v1/admin/projects/${projectId}/llm/test`, {
        method: "POST",
        body: { message: "Reply with the single word OK." },
      });
      setMessage($("#llm-message"), `Reply: ${result.reply || "(empty)"}`, "ok");
    } catch (error) {
      setMessage($("#llm-message"), error.message, "error");
    }
  }

  async function clearKey() {
    const projectId = state.project?.id;
    if (!projectId) {
      setMessage($("#llm-message"), "Connect to the Gateway and select a project first.", "error");
      return;
    }
    try {
      await api(`/v1/admin/projects/${projectId}/llm`, {
        method: "PUT",
        body: {
          provider: $("#llm-provider").value,
          model: $("#llm-model").value.trim() || "mock-iris",
          base_url: $("#llm-base-url").value.trim(),
          api_key: "",
        },
      });
      setMessage($("#llm-message"), "Stored key removed.", "ok");
      await selectProject(projectId);
    } catch (error) {
      setMessage($("#llm-message"), error.message, "error");
    }
  }

  // ── Signals ───────────────────────────────────────────────────────────────

  function renderSignals() {
    const container = $("#signals");
    container.innerHTML = "";
    if (!state.signals.length) {
      container.innerHTML = `<div class="empty">No signals yet. Send one above or chat with the widget.</div>`;
      return;
    }
    for (const signal of state.signals) {
      const payload = signal.signal || {};
      const content = payload.content || "(no content)";
      const card = document.createElement("div");
      card.className = "item";
      card.innerHTML = `
        <div class="item-head">
          <span class="item-title">${escapeHtml(payload.source || signal.source || "signal")}</span>
          <span class="badge ${signal.status === "processed" ? "badge-ok" : ""}">${escapeHtml(signal.status || "")}</span>
        </div>
        <div class="item-body">${escapeHtml(content)}</div>
        <div class="item-meta">${formatDate(signal.created_at)}${signal.error ? ` · ${escapeHtml(signal.error)}` : ""}</div>`;
      container.appendChild(card);
    }
  }

  async function sendSignal(event) {
    event.preventDefault();
    const projectId = state.project?.id;
    if (!projectId) {
      setMessage($("#signal-message"), "Connect to the Gateway and select a project first.", "error");
      return;
    }
    const content = $("#signal-content").value.trim();
    if (!content) return;
    try {
      setMessage($("#signal-message"), "Sending…");
      await api(`/v1/admin/projects/${projectId}/signals`, {
        method: "POST",
        body: { content, source: $("#signal-source").value.trim() || "console" },
      });
      $("#signal-content").value = "";
      setMessage($("#signal-message"), "Signal queued. The Engine processes it in under a second.", "ok");
      await selectProject(projectId);
    } catch (error) {
      setMessage($("#signal-message"), error.message, "error");
    }
  }

  // ── Widget & settings ─────────────────────────────────────────────────────

  function renderWidget() {
    const project = state.project;
    $("#snippet").textContent = state.snippet;
    $("#widget-gateway").textContent = state.gateway;
    $("#widget-project").textContent = project.id;
    $("#widget-engine").textContent = project.engine_project_id;
    $("#widget-origins").textContent = (project.allowed_origins || []).join(", ") || "not configured";
    $("#widget-brand-name").textContent = project.brand_name || "(uses project name)";
    $("#widget-brand-color").textContent = project.brand_primary_color || "(default)";
    $("#widget-brand-logo").textContent = project.brand_logo_url || "(none)";
  }

  function renderSettings() {
    const project = state.project;
    $("#settings-name").value = project.name || "";
    $("#settings-origins").value = (project.allowed_origins || []).join(", ");
    $("#settings-assistant").value = project.assistant_name || "Iris";
    $("#settings-greeting").value = project.greeting || "";
    $("#settings-prompt").value = project.system_prompt || "";
    $("#settings-instructions").value = project.instructions || "";
    $("#settings-chat-rate").value = String(project.chat_rate_limit_per_minute ?? 60);
    $("#settings-visitor-rate").value = String(project.visitor_rate_limit_per_minute ?? 20);
    $("#settings-brand-name").value = project.brand_name || "";
    $("#settings-brand-color").value = project.brand_primary_color || "";
    $("#settings-brand-logo").value = project.brand_logo_url || "";
    $("#settings-brand-css").value = project.brand_custom_css || "";
  }

  async function saveSettings(event) {
    event.preventDefault();
    const projectId = state.project?.id;
    if (!projectId) {
      setMessage($("#settings-message"), "Connect to the Gateway and select a project first.", "error");
      return;
    }
    const origins = $("#settings-origins")
      .value.split(",")
      .map((value) => value.trim())
      .filter(Boolean);
    try {
      setMessage($("#settings-message"), "Saving…");
      await api(`/v1/admin/projects/${projectId}`, {
        method: "PATCH",
        body: {
          name: $("#settings-name").value.trim(),
          allowed_origins: origins,
          assistant_name: $("#settings-assistant").value.trim(),
          greeting: $("#settings-greeting").value.trim(),
          system_prompt: $("#settings-prompt").value.trim(),
          instructions: $("#settings-instructions").value.trim(),
          chat_rate_limit_per_minute: Number($("#settings-chat-rate").value || 60),
          visitor_rate_limit_per_minute: Number($("#settings-visitor-rate").value || 20),
          brand_name: $("#settings-brand-name").value.trim(),
          brand_primary_color: $("#settings-brand-color").value.trim(),
          brand_logo_url: $("#settings-brand-logo").value.trim(),
          brand_custom_css: $("#settings-brand-css").value.trim(),
        },
      });
      setMessage($("#settings-message"), "Settings saved.", "ok");
      await loadProjects();
    } catch (error) {
      setMessage($("#settings-message"), error.message, "error");
    }
  }

  // ── Tools & audit ─────────────────────────────────────────────────────────

  function renderTools() {
    const container = $("#tools");
    container.innerHTML = "";
    if (!state.tools.length) {
      container.innerHTML = `<div class="empty">No custom tools yet. Add one on the right to extend the assistant.</div>`;
    } else {
      for (const tool of state.tools) {
        const card = document.createElement("div");
        card.className = "item";
        const headers = tool.has_headers
          ? `headers: ${(tool.header_names || []).join(", ") || "stored"}`
          : "no stored headers";
        card.innerHTML = `
          <div class="item-head">
            <span class="item-title">${escapeHtml(tool.name)}</span>
            <span class="badge ${tool.enabled ? "badge-ok" : ""}">${tool.enabled ? "enabled" : "disabled"}</span>
          </div>
          <div class="item-body">${escapeHtml(tool.description)}</div>
          <div class="item-meta">${escapeHtml(tool.method)} ${escapeHtml(tool.url)} · ${formatNumber(tool.timeout_ms)} ms · ${escapeHtml(headers)}</div>
          <div class="tool-actions"></div>`;
        const actions = card.querySelector(".tool-actions");
        const edit = document.createElement("button");
        edit.type = "button";
        edit.className = "btn btn-small";
        edit.textContent = "Edit";
        edit.addEventListener("click", () => editTool(tool));
        const test = document.createElement("button");
        test.type = "button";
        test.className = "btn btn-small";
        test.textContent = "Test";
        test.addEventListener("click", () => testTool(tool));
        const remove = document.createElement("button");
        remove.type = "button";
        remove.className = "btn btn-small btn-ghost";
        remove.textContent = "Delete";
        remove.addEventListener("click", () => deleteTool(tool));
        actions.append(edit, test, remove);
        container.appendChild(card);
      }
    }
    renderAudit();
  }

  function renderAudit() {
    const container = $("#audit");
    container.innerHTML = "";
    if (!state.audit.length) {
      container.innerHTML = `<div class="empty">No audit events yet. Tool calls and tests appear here.</div>`;
      return;
    }
    for (const event of state.audit) {
      const card = document.createElement("div");
      card.className = "item";
      card.innerHTML = `
        <div class="item-head">
          <span class="item-title">${escapeHtml(event.tool_name || event.kind)}</span>
          <span class="badge ${event.ok ? "badge-ok" : "badge-high"}">${event.ok ? "ok" : "failed"}</span>
        </div>
        <div class="item-meta">${escapeHtml(event.kind)} · ${formatNumber(event.latency_ms)} ms · ${formatDate(event.created_at)}</div>`;
      container.appendChild(card);
    }
  }

  function resetToolForm() {
    $("#tool-id").value = "";
    $("#tool-form-title").textContent = "New tool";
    $("#tool-name").value = "";
    $("#tool-description").value = "";
    $("#tool-method").value = "GET";
    $("#tool-timeout").value = "10000";
    $("#tool-url").value = "";
    $("#tool-parameters").value = `{
  "type": "object",
  "properties": {},
  "required": []
}`;
    $("#tool-headers").value = "";
    $("#tool-headers").placeholder = '{"Authorization": "Bearer ..."}';
    $("#tool-enabled").checked = true;
    $("#tool-test-result").hidden = true;
    $("#tool-test-result").textContent = "";
    setMessage($("#tool-form-message"), "");
  }

  function editTool(tool) {
    $("#tool-id").value = tool.id;
    $("#tool-form-title").textContent = `Edit ${tool.name}`;
    $("#tool-name").value = tool.name || "";
    $("#tool-description").value = tool.description || "";
    $("#tool-method").value = tool.method || "GET";
    $("#tool-timeout").value = String(tool.timeout_ms || 10000);
    $("#tool-url").value = tool.url || "";
    $("#tool-parameters").value = JSON.stringify(tool.parameters || {}, null, 2);
    $("#tool-headers").value = "";
    $("#tool-headers").placeholder = tool.has_headers
      ? `Stored: ${(tool.header_names || []).join(", ") || "headers"}. Leave blank to keep, send {} to clear.`
      : '{"Authorization": "Bearer ..."}';
    $("#tool-enabled").checked = tool.enabled !== false;
    $("#tool-test-result").hidden = true;
    setMessage($("#tool-form-message"), "");
    $("#tool-name").focus();
  }

  async function saveTool(event) {
    event.preventDefault();
    const projectId = state.project?.id;
    if (!projectId) {
      setMessage($("#tool-form-message"), "Connect to the Gateway and select a project first.", "error");
      return;
    }
    let parameters;
    try {
      parameters = JSON.parse($("#tool-parameters").value || "{}");
    } catch {
      setMessage($("#tool-form-message"), "Parameters must be valid JSON.", "error");
      return;
    }
    const body = {
      name: $("#tool-name").value.trim(),
      description: $("#tool-description").value.trim(),
      method: $("#tool-method").value,
      url: $("#tool-url").value.trim(),
      timeout_ms: Number($("#tool-timeout").value || 10000),
      enabled: $("#tool-enabled").checked,
      parameters,
    };
    const headers = $("#tool-headers").value.trim();
    if (headers) {
      try {
        body.headers = JSON.parse(headers);
      } catch {
        setMessage($("#tool-form-message"), "Headers must be valid JSON.", "error");
        return;
      }
    }
    const toolId = $("#tool-id").value;
    try {
      setMessage($("#tool-form-message"), "Saving…");
      await api(`/v1/admin/projects/${projectId}/tools${toolId ? `/${toolId}` : ""}`, {
        method: toolId ? "PATCH" : "POST",
        body,
      });
      resetToolForm();
      await selectProject(projectId);
      setMessage($("#tool-form-message"), "Tool saved.", "ok");
    } catch (error) {
      setMessage($("#tool-form-message"), error.message, "error");
    }
  }

  async function testTool(tool) {
    const projectId = state.project?.id;
    if (!projectId) return;
    const result = $("#tool-test-result");
    result.hidden = false;
    result.textContent = "Running…";
    result.scrollIntoView({ block: "nearest" });
    try {
      const data = await api(`/v1/admin/projects/${projectId}/tools/${tool.id}/test`, {
        method: "POST",
        body: { arguments: {} },
      });
      result.textContent = JSON.stringify(data, null, 2);
    } catch (error) {
      result.textContent = error.message;
    }
    await selectProject(projectId).catch(() => {});
  }

  async function testSavedTool() {
    const toolId = $("#tool-id").value;
    if (!toolId) {
      setMessage($("#tool-form-message"), "Save the tool before testing it.", "error");
      return;
    }
    const tool = state.tools.find((item) => item.id === toolId);
    if (tool) await testTool(tool);
  }

  async function deleteTool(tool) {
    if (!window.confirm(`Delete tool "${tool.name}"?`)) return;
    const projectId = state.project?.id;
    if (!projectId) return;
    try {
      await api(`/v1/admin/projects/${projectId}/tools/${tool.id}`, { method: "DELETE" });
      toast("Tool deleted.");
      resetToolForm();
      await selectProject(projectId);
    } catch (error) {
      toast(error.message);
    }
  }

  // ── Knowledge & taxonomy ───────────────────────────────────────────────────

  function renderKnowledge() {
    const container = $("#knowledge");
    container.innerHTML = "";
    if (!state.knowledge.length) {
      container.innerHTML = `<div class="empty">No documents yet. Add one so the assistant answers with your product facts.</div>`;
    } else {
      for (const entry of state.knowledge) {
        const card = document.createElement("div");
        card.className = "item";
        card.innerHTML = `
          <div class="item-head">
            <span class="item-title">${escapeHtml(entry.title)}</span>
            <span class="badge ${entry.enabled ? "badge-ok" : ""}">${entry.enabled ? "enabled" : "disabled"}</span>
          </div>
          <div class="item-body">${escapeHtml(entry.content)}</div>
          <div class="item-meta">${formatDate(entry.created_at)}</div>
          <div class="tool-actions"></div>`;
        const actions = card.querySelector(".tool-actions");
        const edit = document.createElement("button");
        edit.type = "button";
        edit.className = "btn btn-small";
        edit.textContent = "Edit";
        edit.addEventListener("click", () => editKnowledge(entry));
        const remove = document.createElement("button");
        remove.type = "button";
        remove.className = "btn btn-small btn-ghost";
        remove.textContent = "Delete";
        remove.addEventListener("click", () => deleteKnowledge(entry));
        actions.append(edit, remove);
        container.appendChild(card);
      }
    }

    const taxonomy = state.project?.taxonomy;
    $("#taxonomy-json").value = JSON.stringify(
      Array.isArray(taxonomy) && taxonomy.length ? taxonomy : [],
      null,
      2,
    );
  }

  function resetKnowledgeForm() {
    $("#knowledge-id").value = "";
    $("#knowledge-form-title").textContent = "New document";
    $("#knowledge-title").value = "";
    $("#knowledge-content").value = "";
    $("#knowledge-enabled").checked = true;
    setMessage($("#knowledge-form-message"), "");
  }

  function editKnowledge(document) {
    $("#knowledge-id").value = document.id;
    $("#knowledge-form-title").textContent = `Edit ${document.title}`;
    $("#knowledge-title").value = document.title || "";
    $("#knowledge-content").value = document.content || "";
    $("#knowledge-enabled").checked = document.enabled !== false;
    setMessage($("#knowledge-form-message"), "");
    $("#knowledge-title").focus();
  }

  async function saveKnowledge(event) {
    event.preventDefault();
    const projectId = state.project?.id;
    if (!projectId) {
      setMessage($("#knowledge-form-message"), "Connect to the Gateway and select a project first.", "error");
      return;
    }
    const knowledgeId = $("#knowledge-id").value;
    const body = {
      title: $("#knowledge-title").value.trim(),
      content: $("#knowledge-content").value.trim(),
      enabled: $("#knowledge-enabled").checked,
    };
    try {
      setMessage($("#knowledge-form-message"), "Saving…");
      await api(
        `/v1/admin/projects/${projectId}/knowledge${knowledgeId ? `/${knowledgeId}` : ""}`,
        { method: knowledgeId ? "PATCH" : "POST", body },
      );
      resetKnowledgeForm();
      await selectProject(projectId);
      setMessage($("#knowledge-form-message"), "Document saved.", "ok");
    } catch (error) {
      setMessage($("#knowledge-form-message"), error.message, "error");
    }
  }

  async function deleteKnowledge(document) {
    if (!window.confirm(`Delete document "${document.title}"?`)) return;
    const projectId = state.project?.id;
    if (!projectId) return;
    try {
      await api(`/v1/admin/projects/${projectId}/knowledge/${document.id}`, { method: "DELETE" });
      toast("Document deleted.");
      resetKnowledgeForm();
      await selectProject(projectId);
    } catch (error) {
      toast(error.message);
    }
  }

  async function saveTaxonomy(event) {
    event.preventDefault();
    const projectId = state.project?.id;
    if (!projectId) {
      setMessage($("#taxonomy-message"), "Connect to the Gateway and select a project first.", "error");
      return;
    }
    let taxonomy;
    try {
      taxonomy = JSON.parse($("#taxonomy-json").value || "[]");
    } catch {
      setMessage($("#taxonomy-message"), "Taxonomy must be valid JSON.", "error");
      return;
    }
    try {
      setMessage($("#taxonomy-message"), "Saving…");
      await api(`/v1/admin/projects/${projectId}`, {
        method: "PATCH",
        body: { taxonomy },
      });
      setMessage($("#taxonomy-message"), "Taxonomy saved.", "ok");
      await loadProjects();
    } catch (error) {
      setMessage($("#taxonomy-message"), error.message, "error");
    }
  }

  // ── MCP ────────────────────────────────────────────────────────────────────

  function renderMcp() {
    const container = $("#mcp-servers");
    container.innerHTML = "";
    if (!state.mcpServers.length) {
      container.innerHTML = `<div class="empty">No MCP servers registered for this project.</div>`;
    } else {
      for (const server of state.mcpServers) {
        const card = document.createElement("div");
        card.className = "item";
        card.innerHTML = `
          <div class="item-head">
            <span class="item-title">${escapeHtml(server.name)}</span>
            <span class="badge ${server.enabled ? "badge-ok" : ""}">${server.enabled ? "enabled" : "disabled"}</span>
          </div>
          <div class="item-meta">${escapeHtml(server.url)} · ${(server.tools || []).length} tool(s)${server.protocol_version ? ` · ${escapeHtml(server.protocol_version)}` : ""}</div>
          <div class="tool-actions"></div>`;
        const actions = card.querySelector(".tool-actions");
        const edit = document.createElement("button");
        edit.type = "button";
        edit.className = "btn btn-small";
        edit.textContent = "Edit";
        edit.addEventListener("click", () => editMcpServer(server));
        const refresh = document.createElement("button");
        refresh.type = "button";
        refresh.className = "btn btn-small";
        refresh.textContent = "Refresh tools";
        refresh.addEventListener("click", () => refreshMcpServer(server));
        const remove = document.createElement("button");
        remove.type = "button";
        remove.className = "btn btn-small btn-ghost";
        remove.textContent = "Delete";
        remove.addEventListener("click", () => deleteMcpServer(server));
        actions.append(edit, refresh, remove);
        container.appendChild(card);
      }
    }

    const tools = $("#mcp-tools");
    tools.innerHTML = "";
    if (!state.mcpTools.length) {
      tools.innerHTML = `<div class="empty">No MCP tools discovered yet.</div>`;
    } else {
      for (const tool of state.mcpTools) {
        const card = document.createElement("div");
        card.className = "item";
        card.innerHTML = `
          <div class="item-head">
            <span class="item-title">${escapeHtml(tool.name)}</span>
            <span class="badge ${tool.enabled ? "badge-ok" : ""}">${tool.enabled ? "enabled" : "disabled"}</span>
          </div>
          <div class="item-body">${escapeHtml(tool.description || "")}</div>
          <div class="item-meta">${escapeHtml(tool.qualified_name)}</div>
          <div class="tool-actions"></div>`;
        const actions = card.querySelector(".tool-actions");
        const toggle = document.createElement("button");
        toggle.type = "button";
        toggle.className = "btn btn-small";
        toggle.textContent = tool.enabled ? "Disable" : "Enable";
        toggle.addEventListener("click", () => updateMcpTool(tool, { enabled: !tool.enabled }));
        const approval = document.createElement("button");
        approval.type = "button";
        approval.className = "btn btn-small";
        approval.textContent = tool.requires_approval ? "Approval off" : "Require approval";
        approval.addEventListener("click", () =>
          updateMcpTool(tool, { requires_approval: !tool.requires_approval }),
        );
        actions.append(toggle, approval);
        tools.appendChild(card);
      }
    }

    const approvals = $("#approvals");
    approvals.innerHTML = "";
    if (!state.approvals.length) {
      approvals.innerHTML = `<div class="empty">No approval requests.</div>`;
    } else {
      for (const approval of state.approvals) {
        const card = document.createElement("div");
        card.className = "item";
        card.innerHTML = `
          <div class="item-head">
            <span class="item-title">${escapeHtml(approval.tool_name)}</span>
            <span class="badge ${approval.status === "pending" ? "badge-high" : "badge-ok"}">${escapeHtml(approval.status)}</span>
          </div>
          <div class="item-body">${escapeHtml(JSON.stringify(approval.arguments || {}))}</div>
          <div class="item-meta">${formatDate(approval.requested_at)}</div>
          <div class="tool-actions"></div>`;
        const actions = card.querySelector(".tool-actions");
        if (approval.status === "pending") {
          const approve = document.createElement("button");
          approve.type = "button";
          approve.className = "btn btn-small btn-primary";
          approve.textContent = "Approve";
          approve.addEventListener("click", () => decideApproval(approval, "approve"));
          const deny = document.createElement("button");
          deny.type = "button";
          deny.className = "btn btn-small btn-ghost";
          deny.textContent = "Deny";
          deny.addEventListener("click", () => decideApproval(approval, "deny"));
          actions.append(approve, deny);
        }
        approvals.appendChild(card);
      }
    }
  }

  function resetMcpForm() {
    $("#mcp-id").value = "";
    $("#mcp-form-title").textContent = "New MCP server";
    $("#mcp-name").value = "";
    $("#mcp-url").value = "";
    $("#mcp-headers").value = "";
    $("#mcp-headers").placeholder = '{"Authorization": "Bearer ..."}';
    $("#mcp-enabled").checked = true;
    setMessage($("#mcp-form-message"), "");
  }

  function editMcpServer(server) {
    $("#mcp-id").value = server.id;
    $("#mcp-form-title").textContent = `Edit ${server.name}`;
    $("#mcp-name").value = server.name || "";
    $("#mcp-url").value = server.url || "";
    $("#mcp-headers").value = "";
    $("#mcp-headers").placeholder = server.has_headers
      ? `Stored: ${(server.header_names || []).join(", ") || "headers"}. Leave blank to keep.`
      : '{"Authorization": "Bearer ..."}';
    $("#mcp-enabled").checked = server.enabled !== false;
    setMessage($("#mcp-form-message"), "");
    $("#mcp-name").focus();
  }

  async function saveMcpServer(event) {
    event.preventDefault();
    const projectId = state.project?.id;
    if (!projectId) {
      setMessage($("#mcp-form-message"), "Connect to the Gateway and select a project first.", "error");
      return;
    }
    const body = {
      name: $("#mcp-name").value.trim(),
      url: $("#mcp-url").value.trim(),
      enabled: $("#mcp-enabled").checked,
    };
    const headers = $("#mcp-headers").value.trim();
    if (headers) {
      try {
        body.headers = JSON.parse(headers);
      } catch {
        setMessage($("#mcp-form-message"), "Headers must be valid JSON.", "error");
        return;
      }
    }
    const serverId = $("#mcp-id").value;
    try {
      setMessage($("#mcp-form-message"), "Saving…");
      const response = await api(
        `/v1/admin/projects/${projectId}/mcp/servers${serverId ? `/${serverId}` : ""}`,
        { method: serverId ? "PATCH" : "POST", body },
      );
      const discoveryError = response.server?.discovery_error;
      resetMcpForm();
      await selectProject(projectId);
      setMessage(
        $("#mcp-form-message"),
        discoveryError ? `Server saved, but discovery failed: ${discoveryError}` : "Server saved.",
        discoveryError ? "error" : "ok",
      );
    } catch (error) {
      setMessage($("#mcp-form-message"), error.message, "error");
    }
  }

  async function refreshMcpServer(server) {
    const projectId = state.project?.id;
    if (!projectId) return;
    setMessage($("#mcp-message"), "Refreshing tools…");
    try {
      const response = await api(
        `/v1/admin/projects/${projectId}/mcp/servers/${server.id}/refresh`,
        { method: "POST" },
      );
      await selectProject(projectId);
      setMessage($("#mcp-message"), `${(response.tools || []).length} tool(s) discovered.`, "ok");
    } catch (error) {
      setMessage($("#mcp-message"), error.message, "error");
    }
  }

  async function updateMcpTool(tool, changes) {
    const projectId = state.project?.id;
    if (!projectId) return;
    try {
      await api(`/v1/admin/projects/${projectId}/mcp/tools/${tool.id}`, {
        method: "PATCH",
        body: changes,
      });
      await selectProject(projectId);
    } catch (error) {
      toast(error.message);
    }
  }

  async function decideApproval(approval, decision) {
    const projectId = state.project?.id;
    if (!projectId) return;
    try {
      await api(`/v1/admin/projects/${projectId}/approvals/${approval.id}/${decision}`, {
        method: "POST",
      });
      toast(`Tool call ${decision}d.`);
      await selectProject(projectId);
    } catch (error) {
      toast(error.message);
    }
  }

  async function deleteMcpServer(server) {
    if (!window.confirm(`Delete MCP server "${server.name}" and its tools?`)) return;
    const projectId = state.project?.id;
    if (!projectId) return;
    try {
      await api(`/v1/admin/projects/${projectId}/mcp/servers/${server.id}`, { method: "DELETE" });
      toast("MCP server deleted.");
      resetMcpForm();
      await selectProject(projectId);
    } catch (error) {
      toast(error.message);
    }
  }

  // ── Dialogs & events ──────────────────────────────────────────────────────

  function openConnectionDialog(prefill = true) {
    if (prefill) {
      elements.gatewayUrl.value = state.gateway || DEFAULT_GATEWAY;
      elements.gatewayToken.value = state.token || "";
    }
    setMessage(elements.connectionMessage, "");
    if (!elements.connectionDialog.open) elements.connectionDialog.showModal();
  }

  function openProjectDialog() {
    elements.projectForm.reset();
    $("#project-origins-input").value = "http://localhost:8080";
    $("#project-assistant-input").value = "Iris";
    $("#project-greeting-input").value = "Olá! Sou a Iris. Em que posso ajudar?";
    setMessage(elements.projectMessage, "");
    if (!elements.projectDialog.open) elements.projectDialog.showModal();
  }

  async function createProject(event) {
    event.preventDefault();
    const origins = $("#project-origins-input")
      .value.split(",")
      .map((value) => value.trim())
      .filter(Boolean);
    const body = {
      name: $("#project-name-input").value.trim(),
      allowed_origins: origins,
      assistant_name: $("#project-assistant-input").value.trim() || "Iris",
      greeting: $("#project-greeting-input").value.trim(),
      chat_rate_limit_per_minute: 60,
      visitor_rate_limit_per_minute: 20,
    };
    const prompt = $("#project-prompt-input").value.trim();
    if (prompt) body.system_prompt = prompt;

    try {
      setMessage(elements.projectMessage, "Creating project…");
      const created = await api("/v1/admin/projects", { method: "POST", body });
      const project = created.project;
      await api(`/v1/admin/projects/${project.id}/llm`, {
        method: "PUT",
        body: { provider: "mock", model: "mock-iris", temperature: 0.4, max_tokens: 800 },
      });
      elements.projectDialog.close();
      toast("Project created with the offline mock provider.");
      state.project = project;
      await loadProjects();
    } catch (error) {
      setMessage(elements.projectMessage, error.message, "error");
    }
  }

  function demoUrl() {
    if (!state.project) return "#";
    const base =
      location.protocol === "file:"
        ? "http://localhost:8080"
        : `${location.protocol}//${location.host}`;
    const url = new URL(`${base}/demo/`);
    url.searchParams.set("apiUrl", state.gateway);
    url.searchParams.set("apiKey", state.project.widget_key);
    return url.toString();
  }

  function setMessage(element, message, kind = "") {
    element.textContent = message || "";
    element.className = `message${kind ? ` ${kind}` : ""}`;
  }

  let toastTimer = 0;
  function toast(message) {
    const element = $("#toast");
    element.textContent = message;
    element.classList.add("show");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => element.classList.remove("show"), 3200);
  }

  function escapeHtml(value) {
    return String(value ?? "")
      .replaceAll("&", "&amp;")
      .replaceAll("<", "&lt;")
      .replaceAll(">", "&gt;")
      .replaceAll('"', "&quot;")
      .replaceAll("'", "&#39;");
  }

  function formatNumber(value) {
    const number = Number(value || 0);
    return Number.isFinite(number) ? number.toLocaleString() : "0";
  }

  function formatPercent(value) {
    const number = Number(value);
    if (!Number.isFinite(number)) return "–";
    return `${Math.round(number * 100)}%`;
  }

  function formatDate(value) {
    if (!value) return "";
    const date = new Date(value);
    return Number.isNaN(date.getTime()) ? "" : date.toLocaleString();
  }

  function priorityClass(priority) {
    if (priority === "high" || priority === "critical") return "badge-high";
    if (priority === "medium" || priority === "med") return "badge-mid";
    return "";
  }

  function wireEvents() {
    $("#open-connection").addEventListener("click", () => openConnectionDialog());
    $("#welcome-connect").addEventListener("click", () => openConnectionDialog());
    $("#disconnect").addEventListener("click", disconnect);
    $("#new-project").addEventListener("click", openProjectDialog);
    $("#refresh").addEventListener("click", () => {
      const projectId = state.project?.id;
      if (!projectId) {
        toast("Connect to the Gateway and select a project first.");
        return;
      }
      selectProject(projectId).catch((error) => toast(error.message));
    });
    $("#close-conversation").addEventListener("click", () => $("#conversation-dialog").close());
    $("#copy-snippet").addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(state.snippet);
        toast("Snippet copied.");
      } catch {
        toast("Could not copy automatically. Select the snippet manually.");
      }
    });

    elements.connectionForm.addEventListener("submit", (event) => {
      if (event.submitter && event.submitter.value === "cancel") return;
      event.preventDefault();
      connect(elements.gatewayUrl.value, elements.gatewayToken.value);
    });
    elements.projectForm.addEventListener("submit", (event) => {
      if (event.submitter && event.submitter.value === "cancel") return;
      createProject(event);
    });
    $("#llm-form").addEventListener("submit", saveLlm);
    $("#llm-test").addEventListener("click", testLlm);
    $("#llm-clear-key").addEventListener("click", clearKey);
    $("#signal-form").addEventListener("submit", sendSignal);
    $("#settings-form").addEventListener("submit", saveSettings);
    $("#tool-form").addEventListener("submit", saveTool);
    $("#tool-reset").addEventListener("click", resetToolForm);
    $("#tool-test").addEventListener("click", testSavedTool);
    $("#knowledge-form").addEventListener("submit", saveKnowledge);
    $("#knowledge-reset").addEventListener("click", resetKnowledgeForm);
    $("#taxonomy-form").addEventListener("submit", saveTaxonomy);
    $("#mcp-form").addEventListener("submit", saveMcpServer);
    $("#mcp-reset").addEventListener("click", resetMcpForm);

    $("#llm-provider").addEventListener("change", (event) => {
      const defaults = PROVIDERS[event.target.value];
      if (!defaults) return;
      if (defaults.model) $("#llm-model").value = defaults.model;
      $("#llm-base-url").value = defaults.base;
      $("#llm-api-key").value = "";
      $("#llm-base-url").disabled = event.target.value === "mock";
      $("#llm-api-key").disabled = event.target.value === "mock";
    });

    $$(".tab").forEach((tab) => {
      tab.addEventListener("click", () => {
        state.tab = tab.dataset.tab;
        $$(".tab").forEach((item) => item.classList.toggle("active", item === tab));
        $$(".panel").forEach((panel) =>
          panel.classList.toggle("active", panel.dataset.panel === state.tab)
        );
      });
    });

    // Close dialogs when clicking the backdrop.
    $$("dialog").forEach((dialog) => {
      dialog.addEventListener("click", (event) => {
        if (event.target === dialog) dialog.close();
      });
    });
  }

  async function boot() {
    wireEvents();
    elements.gatewayUrl.value = state.gateway;
    elements.gatewayLabel.textContent = state.gateway;
    const provider = $("#llm-provider").value;
    $("#llm-base-url").disabled = provider === "mock";
    $("#llm-api-key").disabled = provider === "mock";

    if (!state.token) {
      openConnectionDialog(false);
      return;
    }
    const connected = await connect(state.gateway, state.token, { silent: true });
    if (!connected) {
      openConnectionDialog();
    }
  }

  boot();
})();
