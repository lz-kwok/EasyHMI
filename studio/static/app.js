const $ = (id) => document.getElementById(id);

const state = {
  path: null,
  data: null,
  validation: null,
  projects: [],
  templates: [],
  currentView: "project",
};

async function api(url, options = {}) {
  const opts = { headers: { "Content-Type": "application/json" }, ...options };
  if (opts.body && typeof opts.body !== "string") opts.body = JSON.stringify(opts.body);
  const res = await fetch(url, opts);
  let data;
  try {
    data = await res.json();
  } catch (e) {
    data = { ok: false, error: `HTTP ${res.status}` };
  }
  return data;
}

function showMessage(text, kind = "info") {
  const el = $("message");
  el.className = `message ${kind}`;
  el.textContent = text;
}

function hideMessage() {
  $("message").className = "message hidden";
}

function updateBadge(validation) {
  const badge = $("validationBadge");
  if (!validation) {
    badge.className = "badge muted";
    badge.textContent = "未校验";
    return;
  }
  const valid = !!validation.valid;
  badge.className = `badge ${valid ? "ok" : "bad"}`;
  const errs = validation.errors || [];
  badge.textContent = valid ? "Schema 校验通过" : `校验失败 (${errs.length})`;
  if (!valid) showMessage("校验失败：\n" + errs.join("\n"), "bad");
}

function switchView(name) {
  state.currentView = name;
  document.querySelectorAll(".view").forEach((v) => v.classList.toggle("active", v.id === `view-${name}`));
  document.querySelectorAll(".nav-item").forEach((b) => b.classList.toggle("active", b.dataset.view === name));
}

async function loadProjectLists() {
  const [p, t] = await Promise.all([api("/api/projects"), api("/api/templates")]);
  state.projects = p.projects || [];
  state.templates = t.templates || [];
  const sel = $("projectSelect");
  sel.innerHTML = "";
  for (const item of state.projects) {
    const opt = document.createElement("option");
    opt.value = item.path;
    opt.textContent = `${item.name || item.id || item.path}  (${item.path})`;
    sel.appendChild(opt);
  }
  const tmpl = $("newTemplate");
  tmpl.innerHTML = "";
  for (const item of state.templates) {
    const opt = document.createElement("option");
    opt.value = item.id;
    opt.textContent = `${item.name}  [${item.id}]`;
    tmpl.appendChild(opt);
  }
  const list = $("projectList");
  list.innerHTML = "";
  for (const item of state.projects) {
    const card = document.createElement("div");
    card.className = "project-card";
    card.innerHTML = `<strong>${escapeHtml(item.name || item.id || item.path)}</strong>
      <small>${escapeHtml(item.path)} · ${escapeHtml(item.target || "")} · ${escapeHtml(item.source || "")}</small>`;
    card.onclick = () => loadProject(item.path);
    list.appendChild(card);
  }
}

function escapeHtml(s) {
  return String(s ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function applyPayload(r) {
  if (!r || !r.ok || !r.manifest) {
    const errs = (r && r.errors) || [r && r.error ? r.error : "操作失败"];
    showMessage(Array.isArray(errs) ? errs.join("\n") : String(errs), "bad");
    return false;
  }
  state.path = r.path;
  state.data = {
    project: r.manifest,
    device: r.device,
    logic: r.logic,
    scene: r.scene,
    simulation: r.simulation || { schema_version: "1.0" },
  };
  state.validation = r.validation;
  localStorage.setItem("easyhmi-studio-project", r.path);
  const sel = $("projectSelect");
  if (![...sel.options].some((o) => o.value === r.path)) {
    const opt = document.createElement("option");
    opt.value = r.path;
    opt.textContent = r.path;
    sel.appendChild(opt);
  }
  sel.value = r.path;
  renderAll();
  updateBadge(r.validation);
  return true;
}

async function loadProject(path) {
  hideMessage();
  const r = await api(`/api/project?path=${encodeURIComponent(path)}`);
  if (!applyPayload(r)) return;
  showMessage(`已加载工程：${r.path}`, "ok");
  setTimeout(hideMessage, 1500);
}

function renderAll() {
  if (!state.data) return;
  $("projectPath").textContent = state.path;
  renderProject();
  renderDevice();
  renderScene();
  renderLogic();
  renderSimulator();
  renderDeployButtons();
}

function renderProject() {
  const m = state.data.project;
  $("projId").value = m.id || "";
  $("projName").value = m.name || "";
  $("projTarget").value = m.target || "";
  $("projScenarios").value = `${(m.scenarios || []).length}`;
}

function options(list, selected) {
  return list
    .map((v) => `<option value="${escapeHtml(v)}" ${v === selected ? "selected" : ""}>${escapeHtml(v)}</option>`)
    .join("");
}

function renderDevice() {
  const d = state.data.device;
  const ident = d.identity || {};
  $("devVendor").value = ident.vendor || "";
  $("devModel").value = ident.model || "";
  $("devHw").value = ident.hardware_version || "";
  $("devFw").value = ident.firmware_version || "";
  const tbody = $("propertyRows");
  tbody.innerHTML = "";
  Object.entries(d.properties || {}).forEach(([name, p]) => {
    const tr = document.createElement("tr");
    tr.dataset.original = name;
    tr.innerHTML = `
      <td><input class="prop-name" value="${escapeHtml(name)}" readonly></td>
      <td><select class="prop-type">${options(["number", "integer", "boolean", "string"], p.type || "number")}</select></td>
      <td><input class="prop-unit" value="${escapeHtml(p.unit || "")}"></td>
      <td><input class="prop-initial" value="${escapeHtml(JSON.stringify(p.initial ?? 0))}"></td>
      <td><select class="prop-access">${options(["read", "write", "read_write"], p.access || "read")}</select></td>
      <td><input class="prop-min" type="number" step="any" value="${p.range && p.range.min !== undefined ? p.range.min : ""}"></td>
      <td><input class="prop-max" type="number" step="any" value="${p.range && p.range.max !== undefined ? p.range.max : ""}"></td>
      <td><input class="prop-desc" value="${escapeHtml(p.description || "")}"></td>
      <td><button class="btn danger remove-row">删</button></td>`;
    tr.querySelector(".remove-row").onclick = () => tr.remove();
    tbody.appendChild(tr);
  });
  refreshRenameOptions();
  renderAlarmSummary();
}

function refreshRenameOptions() {
  const names = [...$("propertyRows").querySelectorAll("tr")].map((tr) => tr.querySelector(".prop-name").value).filter(Boolean);
  const sel = $("renameFrom");
  const prev = sel.value;
  sel.innerHTML = options(names, names.includes(prev) ? prev : names[0]);
}

function renderAlarmSummary() {
  const alarms = state.data.device.alarms || {};
  const el = $("alarmSummary");
  el.innerHTML = "";
  const entries = Object.entries(alarms);
  if (!entries.length) {
    el.innerHTML = `<div class="muted-text">无报警定义</div>`;
    return;
  }
  for (const [name, a] of entries) {
    const div = document.createElement("div");
    div.className = "summary-item";
    div.innerHTML = `<span><strong>${escapeHtml(name)}</strong> · ${escapeHtml(a.code || "")} · ${escapeHtml(a.severity || "")}${a.latched ? " · latched" : ""}</span>
      <span class="mono">${escapeHtml(JSON.stringify(a.condition || {}))}</span>`;
    el.appendChild(div);
  }
}

function collectDevice() {
  const d = JSON.parse(JSON.stringify(state.data.device));
  d.identity = d.identity || {};
  d.identity.vendor = $("devVendor").value.trim();
  d.identity.model = $("devModel").value.trim();
  d.identity.hardware_version = $("devHw").value.trim();
  d.identity.firmware_version = $("devFw").value.trim();
  const props = {};
  for (const tr of $("propertyRows").querySelectorAll("tr")) {
    const name = tr.querySelector(".prop-name").value.trim();
    if (!name) throw new Error("属性名称不能为空");
    if (props[name]) throw new Error(`属性名称重复：${name}`);
    let initial;
    try {
      initial = JSON.parse(tr.querySelector(".prop-initial").value);
    } catch (e) {
      throw new Error(`属性 ${name} 的初始值不是合法 JSON`);
    }
    const minText = tr.querySelector(".prop-min").value.trim();
    const maxText = tr.querySelector(".prop-max").value.trim();
    const p = {
      type: tr.querySelector(".prop-type").value,
      unit: tr.querySelector(".prop-unit").value.trim(),
      access: tr.querySelector(".prop-access").value,
      description: tr.querySelector(".prop-desc").value.trim(),
      initial,
    };
    if (minText !== "" || maxText !== "") {
      if (minText === "" || maxText === "") throw new Error(`属性 ${name} 的 min/max 需要同时填写或同时留空`);
      p.range = { min: Number(minText), max: Number(maxText) };
    }
    props[name] = p;
  }
  d.properties = props;
  return d;
}

function renderScene() {
  const s = state.data.scene;
  $("sceneId").value = s.id || "";
  $("sceneTitle").value = s.title || "";
  const page = (s.pages || [])[0] || { id: "main", title: "", widgets: [] };
  $("pageId").value = page.id || "";
  $("pageTitle").value = page.title || "";
  $("sceneW").value = (s.viewport && s.viewport.width) || 800;
  $("sceneH").value = (s.viewport && s.viewport.height) || 480;
  const tbody = $("widgetRows");
  tbody.innerHTML = "";
  (page.widgets || []).forEach((w) => addWidgetRow(w));
}

function addWidgetRow(w = {}) {
  const tbody = $("widgetRows");
  const tr = document.createElement("tr");
  const types = ["label", "value", "status", "button", "alarm_list"];
  tr.innerHTML = `
    <td><input class="w-id" value="${escapeHtml(w.id || `widget_${tbody.children.length + 1}`)}"></td>
    <td><select class="w-type">${options(types, w.type || "label")}</select></td>
    <td><input class="w-text" value="${escapeHtml(w.text || "")}"></td>
    <td><input class="w-binding" value="${escapeHtml(w.binding || "")}" placeholder="property.pressure / state / alarms.active"></td>
    <td><input class="w-unit" value="${escapeHtml(w.unit || "")}"></td>
    <td><input class="w-action" value="${escapeHtml(w.action || "")}" placeholder="command.start"></td>
    <td><button class="btn danger remove-row">删</button></td>`;
  tr.querySelector(".remove-row").onclick = () => tr.remove();
  tbody.appendChild(tr);
}

function collectScene() {
  const s = JSON.parse(JSON.stringify(state.data.scene));
  s.id = $("sceneId").value.trim();
  s.title = $("sceneTitle").value.trim();
  s.viewport = { ...(s.viewport || {}), width: Number($("sceneW").value), height: Number($("sceneH").value) };
  if (!Array.isArray(s.pages) || !s.pages.length) s.pages = [{ id: "main", title: "", widgets: [] }];
  s.pages[0].id = $("pageId").value.trim();
  s.pages[0].title = $("pageTitle").value.trim();
  s.pages[0].widgets = [...$("widgetRows").querySelectorAll("tr")].map((tr) => {
    const w = {
      id: tr.querySelector(".w-id").value.trim(),
      type: tr.querySelector(".w-type").value,
      text: tr.querySelector(".w-text").value,
      binding: tr.querySelector(".w-binding").value.trim(),
      unit: tr.querySelector(".w-unit").value.trim(),
      action: tr.querySelector(".w-action").value.trim(),
    };
    for (const k of ["text", "binding", "unit", "action"]) if (!w[k]) delete w[k];
    return w;
  });
  return s;
}

function renderLogic() {
  const l = state.data.logic;
  $("logicId").value = l.id || "";
  $("logicDeviceId").value = l.device_id || "";
  const states = (state.data.device.states || []).map((s) => s.id);
  $("logicInitial").innerHTML = options(states, l.initial_state);
  const tbody = $("transitionRows");
  tbody.innerHTML = "";
  (l.transitions || []).forEach((t) => addTransitionRow(t));
}

function addTransitionRow(t = {}) {
  const tbody = $("transitionRows");
  const tr = document.createElement("tr");
  const fromText = Array.isArray(t.from) ? t.from.join(",") : (t.from || "stopped");
  tr.innerHTML = `
    <td><input class="t-id" value="${escapeHtml(t.id || `t_${tbody.children.length + 1}`)}"></td>
    <td><input class="t-from" value="${escapeHtml(fromText)}"></td>
    <td><input class="t-to" value="${escapeHtml(t.to || "stopped")}"></td>
    <td><input class="t-on" value="${escapeHtml(t.on || "timer")}"></td>
    <td><input class="t-after" type="number" min="0" value="${t.after_ms ?? ""}"></td>
    <td><textarea class="t-condition">${escapeHtml(t.condition ? JSON.stringify(t.condition) : "")}</textarea></td>
    <td><textarea class="t-actions">${escapeHtml(JSON.stringify(t.actions || []))}</textarea></td>
    <td><button class="btn danger remove-row">删</button></td>`;
  tr.querySelector(".remove-row").onclick = () => tr.remove();
  tbody.appendChild(tr);
}

function collectLogic() {
  const l = JSON.parse(JSON.stringify(state.data.logic));
  l.id = $("logicId").value.trim();
  l.device_id = $("logicDeviceId").value.trim();
  l.initial_state = $("logicInitial").value;
  l.transitions = [...$("transitionRows").querySelectorAll("tr")].map((tr) => {
    const id = tr.querySelector(".t-id").value.trim();
    const fromRaw = tr.querySelector(".t-from").value.trim();
    const parts = fromRaw.split(",").map((x) => x.trim()).filter(Boolean);
    if (!parts.length) throw new Error(`迁移 ${id} 的 from 不能为空`);
    const t = {
      id,
      from: parts.length === 1 ? parts[0] : parts,
      to: tr.querySelector(".t-to").value.trim(),
      on: tr.querySelector(".t-on").value.trim(),
    };
    const after = tr.querySelector(".t-after").value.trim();
    if (after !== "") t.after_ms = Number(after);
    const condText = tr.querySelector(".t-condition").value.trim();
    if (condText) {
      try {
        t.condition = JSON.parse(condText);
      } catch (e) {
        throw new Error(`迁移 ${id} 的 condition 不是合法 JSON`);
      }
    }
    const actText = tr.querySelector(".t-actions").value.trim();
    if (actText) {
      try {
        t.actions = JSON.parse(actText);
      } catch (e) {
        throw new Error(`迁移 ${id} 的 actions 不是合法 JSON`);
      }
      if (!Array.isArray(t.actions)) throw new Error(`迁移 ${id} 的 actions 必须是数组`);
    } else {
      t.actions = [];
    }
    return t;
  });
  return l;
}

function renderSimulator() {
  const scenarios = (state.data.project.scenarios || []);
  const sel = $("scenarioSelect");
  const prev = sel.value;
  sel.innerHTML = options(scenarios, scenarios.includes(prev) ? prev : scenarios[0]);
}

function renderDeployButtons() {}

function parseInitial(text) {
  try {
    return JSON.parse(text);
  } catch (e) {
    return text;
  }
}

async function saveSection(section, data) {
  const r = await api("/api/project/save", {
    method: "POST",
    body: { path: state.path, section, data },
  });
  if (applyPayload(r)) {
    showMessage(`已保存 ${section}，校验与 IR 编译通过`, "ok");
    setTimeout(hideMessage, 1600);
  }
}

async function doValidate() {
  const r = await api("/api/validate", { method: "POST", body: { path: state.path } });
  state.validation = r;
  updateBadge(r);
  if (r.valid) showMessage("Schema / 引用校验通过", "ok");
  return r;
}

async function doCompile() {
  const r = await api("/api/compile", { method: "POST", body: { path: state.path } });
  if (r.ok) showMessage(`IR 编译成功：${r.ir_path || "generated/ir.json"}`, "ok");
  else showMessage((r.errors || [r.error || "编译失败"]).join("\n"), "bad");
  return r;
}

async function runSimulator(mode) {
  const scenario = $("scenarioSelect").value;
  $("simSummary").textContent = "运行中...";
  const r = await api("/api/simulate", { method: "POST", body: { path: state.path, scenario, mode } });
  if (mode === "replay") {
    $("simSummary").textContent = `replay ok=${r.ok} deterministic=${r.deterministic}\n${r.message || r.error || ""}`;
    $("simCoverage").textContent = "-";
    $("simTrace").innerHTML = "";
    $("simEvents").textContent = "-";
    return;
  }
  if (!r.ok && !r.result) {
    $("simSummary").textContent = JSON.stringify(r, null, 2);
    return;
  }
  const res = r.result || r;
  const cov = r.coverage || {};
  $("simSummary").textContent =
    `ok=${res.ok}  scenario=${res.scenario_id}\nstate=${res.final_state}  active_alarms=${JSON.stringify(res.active_alarms || [])}\n` +
    `failures=${JSON.stringify(res.failures || [])}\nsteps_run=${res.steps_run}`;
  $("simCoverage").textContent =
    `transitions ${(cov.transitions_visited || []).length}/${cov.transitions_total ?? "-"}: ${JSON.stringify(cov.transitions_visited || [])}\n` +
    `missed: ${JSON.stringify(cov.transitions_missed || [])}\n` +
    `alarms ${(cov.alarms_triggered || []).length}/${cov.alarms_total ?? "-"}: ${JSON.stringify(cov.alarms_triggered || [])}\n` +
    `commands: ${JSON.stringify(cov.commands_executed || [])}\nstates: ${JSON.stringify(cov.states_visited || [])}\nevents: ${cov.events_total ?? "-"}`;
  const tbody = $("simTrace");
  tbody.innerHTML = "";
  for (const t of res.trace || []) {
    const tr = document.createElement("tr");
    tr.innerHTML = `<td>${t.at_ms}</td><td>${escapeHtml(t.action)}</td>
      <td class="${t.ok ? "ok-text" : "bad-text"}">${t.ok}</td><td>${escapeHtml(t.detail)}</td>`;
    tbody.appendChild(tr);
  }
  $("simEvents").textContent = JSON.stringify((res.snapshot && res.snapshot.events) || [], null, 2);
}

async function doDeploy(action) {
  const out = $("deployOutput");
  out.textContent = `执行 ${action} ...`;
  const r = await api("/api/deploy", { method: "POST", body: { path: state.path, action } });
  out.textContent = r.output || JSON.stringify(r, null, 2);
  showMessage(r.ok ? `${action} 成功` : `${action} 失败：${r.error || "见输出"}`, r.ok ? "ok" : "bad");
}

function bindEvents() {
  document.querySelectorAll(".nav-item").forEach((b) => (b.onclick = () => switchView(b.dataset.view)));
  $("projectSelect").onchange = (e) => loadProject(e.target.value);
  $("refreshProjects").onclick = async () => {
    await loadProjectLists();
    if (state.path) $("projectSelect").value = state.path;
  };
  $("validateBtn").onclick = doValidate;
  $("deployValidateBtn").onclick = doValidate;
  $("compileBtn").onclick = async () => {
    const r = await doCompile();
    if (state.currentView === "deploy") $("deployOutput").textContent = JSON.stringify(r, null, 2);
  };
  $("deployCompileBtn").onclick = async () => {
    const r = await doCompile();
    $("deployOutput").textContent = JSON.stringify(r, null, 2);
  };
  $("saveProjectBtn").onclick = async () => {
    const p = JSON.parse(JSON.stringify(state.data.project));
    p.name = $("projName").value.trim();
    p.target = $("projTarget").value.trim();
    await saveSection("project", p);
  };
  $("newProjectBtn").onclick = async () => {
    const r = await api("/api/project/new", {
      method: "POST",
      body: {
        template: $("newTemplate").value,
        id: $("newId").value.trim(),
        name: $("newName").value.trim(),
        target: $("newTarget").value.trim(),
      },
    });
    if (!r.ok) {
      showMessage((r.errors || [r.error || "创建失败"]).join("\n"), "bad");
      return;
    }
    await loadProjectLists();
    applyPayload(r);
    showMessage(`已创建工程 ${r.path}`, "ok");
    switchView("device");
  };
  $("addPropertyBtn").onclick = () => {
    const tbody = $("propertyRows");
    const tr = document.createElement("tr");
    tr.dataset.original = "";
    tr.innerHTML = `
      <td><input class="prop-name" placeholder="new_property"></td>
      <td><select class="prop-type">${options(["number", "integer", "boolean", "string"], "number")}</select></td>
      <td><input class="prop-unit" value=""></td>
      <td><input class="prop-initial" value="0"></td>
      <td><select class="prop-access">${options(["read", "write", "read_write"], "read")}</select></td>
      <td><input class="prop-min" type="number" step="any" value=""></td>
      <td><input class="prop-max" type="number" step="any" value=""></td>
      <td><input class="prop-desc" value=""></td>
      <td><button class="btn danger remove-row">删</button></td>`;
    tr.querySelector(".remove-row").onclick = () => {
      tr.remove();
      refreshRenameOptions();
    };
    tr.querySelector(".prop-name").oninput = refreshRenameOptions;
    tbody.appendChild(tr);
  };
  $("saveDeviceBtn").onclick = async () => {
    try {
      await saveSection("device", collectDevice());
    } catch (e) {
      showMessage(e.message, "bad");
    }
  };
  $("renamePropertyBtn").onclick = async () => {
    const from = $("renameFrom").value;
    const to = $("renameTo").value.trim();
    const r = await api("/api/project/rename_property", { method: "POST", body: { path: state.path, from, to } });
    if (applyPayload(r)) showMessage(`属性 ${from} 已级联重命名为 ${to}`, "ok");
  };
  $("addWidgetBtn").onclick = () => addWidgetRow();
  $("saveSceneBtn").onclick = async () => {
    try {
      await saveSection("scene", collectScene());
    } catch (e) {
      showMessage(e.message, "bad");
    }
  };
  $("addTransitionBtn").onclick = () => addTransitionRow();
  $("saveLogicBtn").onclick = async () => {
    try {
      await saveSection("logic", collectLogic());
    } catch (e) {
      showMessage(e.message, "bad");
    }
  };
  $("simRunBtn").onclick = () => runSimulator("report");
  $("simReplayBtn").onclick = () => runSimulator("replay");
  $("deployDeployBtn").onclick = () => doDeploy("deploy");
  $("deployStatusBtn").onclick = () => doDeploy("status");
  $("deployRestoreBtn").onclick = () => doDeploy("restore");
}

async function init() {
  bindEvents();
  await loadProjectLists();
  const params = new URLSearchParams(location.search);
  const desired =
    params.get("path") ||
    localStorage.getItem("easyhmi-studio-project") ||
    "examples/pump_rtu";
  const exists = state.projects.some((p) => p.path === desired);
  await loadProject(exists ? desired : "examples/pump_rtu");
}

init();
