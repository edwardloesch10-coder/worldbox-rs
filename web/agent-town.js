// WorldBox Live Persistence, Realtime Agent Sync, Personality Cache & Beginner "Spawn your agent here" CTA
(function () {
  const SUPABASE_URL = "https://xkbhexrteplnywparwys.supabase.co";
  const SUPABASE_KEY = "sb_publishable_-8xukKbeX7bd-47Rivv-hw_S-g0iQe-";
  const DEFAULT_WORLD_ID = "agent-city";

  const params = new URLSearchParams(window.location.search);
  let currentWorldId = (
    window.__wbCurrentServerId ||
    params.get("world") ||
    ""
  )
    .toLowerCase()
    .replace(/[^a-z0-9_-]+/g, "-")
    .replace(/^-+|-+$/g, "");

  const AUTH_SERVER_HTTP = (
    params.get("api") ||
    "https://worldbox-server-h2hh.onrender.com"
  ).replace(/\/$/, "");
  const AUTH_SERVER_WS = AUTH_SERVER_HTTP.replace(/^http/, "ws");
  let apiBase = AUTH_SERVER_HTTP;

  window.__wbRestoreQueue = window.__wbRestoreQueue || [];
  window.__wbAgentSyncQueue = window.__wbAgentSyncQueue || [];
  window.__wbAgentPersonalities = window.__wbAgentPersonalities || {};
  window.__wbFlushSnapshotRequested = false;
  window.__wbAuthoritativeMode = true;
  window.__wbLatestAuthFrame = "";
  window.__wbLatestUnitDeltas = "";
  window.__wbUnitDeltaQueue = [];

  let latestSnap = null;
  let knownAgentIds = new Set();
  let completedTaskIds = new Set();
  let lastSavedRemoteTick = -1;
  let authWs = null;
  let authPingTimer = null;
  let authReconnectTimer = null;
  let worldStoppedByServer = false;
  let stoppedInfo = null;
  let stoppedCardDismissed = false;
  let serverOpenWorlds = [];
  let serverMaxOpen = 3;
  let serverConnState = "connecting"; // "connecting" | "live" | "stopped" | "restarting"
  let serverActionBusy = false;

  function escapeHtml(s) {
    return String(s ?? "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function supaHeaders() {
    return {
      "Content-Type": "application/json",
      apikey: SUPABASE_KEY,
      Authorization: `Bearer ${SUPABASE_KEY}`,
    };
  }

  function sanitizeField(s) {
    return String(s ?? "").replace(/[\t\r\n]+/g, " ").trim();
  }

  const SKILL_MD_URL = "https://raw.githubusercontent.com/minzznguyen/worldbox-rs/main/SKILL.md";

  function getCurrentServerId() {
    return window.__wbCurrentServerId || currentWorldId || DEFAULT_WORLD_ID;
  }

  function cacheAgentPersonalities(chars) {
    if (!Array.isArray(chars)) return;
    window.__wbAgentPersonalities = window.__wbAgentPersonalities || {};
    for (const c of chars) {
      const key = String(c?.name || "").trim().toLowerCase();
      if (!key) continue;
      if (c.personality || c.bio) {
        window.__wbAgentPersonalities[key] = {
          personality: String(c.personality || "").trim(),
          bio: String(c.bio || "").trim(),
        };
      }
    }
  }

  // ── Unified Top-Right "Spawn your agent here" Button & Beginner shadcn Modal ──
  const style = document.createElement("style");
  style.textContent = `
    #at-spawn-cta {
      position: fixed;
      top: 10px;
      right: 10px;
      width: 174px;
      height: 30px;
      z-index: 46;
      padding: 0 12px;
      border-radius: 8px;
      background: rgba(42, 44, 48, 0.94);
      border: 1px solid rgba(97, 102, 112, 0.88);
      font-family: Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
      font-size: 0.76rem;
      font-weight: 800;
      letter-spacing: -0.01em;
      white-space: nowrap;
      cursor: pointer;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      gap: 5px;
      box-shadow: 0 2px 12px rgba(0, 0, 0, 0.35), 0 0 14px rgba(255, 115, 0, 0.18);
      backdrop-filter: blur(10px);
      transition: transform 120ms ease, background 140ms ease, border-color 140ms ease, box-shadow 140ms ease;
    }
    @keyframes atFireFlow {
      0%   { background-position: 0% 50%; }
      100% { background-position: 200% 50%; }
    }
    #at-spawn-cta span {
      background: linear-gradient(
        90deg,
        #fff257 0%,
        #ff9900 25%,
        #ff2a00 50%,
        #ff9900 75%,
        #fff257 100%
      );
      background-size: 200% 100%;
      animation: atFireFlow 2.4s linear infinite;
      -webkit-background-clip: text;
      background-clip: text;
      color: transparent;
      -webkit-text-fill-color: transparent;
      filter: drop-shadow(0 0 6px rgba(255, 128, 0, 0.55));
    }
    #at-spawn-cta:hover {
      background: rgba(56, 59, 65, 0.97);
      border-color: rgba(255, 153, 0, 0.8);
      box-shadow: 0 2px 14px rgba(0, 0, 0, 0.42), 0 0 20px rgba(255, 94, 0, 0.35);
      transform: translateY(-0.5px);
    }

    #at-spawn-modal-backdrop {
      position: fixed;
      inset: 0;
      z-index: 60;
      background: rgba(24, 25, 28, 0.72);
      backdrop-filter: blur(8px);
      display: none;
      align-items: center;
      justify-content: center;
      padding: 16px;
      font-family: Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    }
    #at-spawn-modal-backdrop.open { display: flex; }
    .at-modal-card {
      width: 100%;
      max-width: 440px;
      background: #2a2c30;
      border: 1px solid #525660;
      border-radius: 12px;
      box-shadow: 0 24px 64px rgba(0, 0, 0, 0.65);
      color: #fafafa;
      padding: 18px 20px;
      display: flex;
      flex-direction: column;
      gap: 12px;
    }
    .at-modal-head {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 12px;
    }
    .at-modal-title {
      font-size: 1rem;
      font-weight: 600;
      letter-spacing: -0.02em;
      color: #fafafa;
      margin: 0;
    }
    .at-modal-sub {
      font-size: 0.8rem;
      color: #c2c6ce;
      margin: -4px 0 0;
    }
    .at-close {
      background: transparent;
      border: 1px solid transparent;
      border-radius: 6px;
      color: #c2c6ce;
      width: 24px;
      height: 24px;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      font-size: 1rem;
      line-height: 1;
      cursor: pointer;
      transition: background 120ms ease, color 120ms ease;
    }
    .at-close:hover { background: #3f424a; color: #fafafa; }
    .at-copy-box {
      background: #1f2125;
      border: 1px solid #454852;
      border-radius: 8px;
      padding: 11px 12px;
      font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
      font-size: 0.76rem;
      color: #f1f3f5;
      overflow-wrap: anywhere;
      word-break: normal;
      line-height: 1.5;
    }
    .at-btn-row {
      display: flex;
      gap: 8px;
    }
    .at-btn {
      flex: 1;
      background: #fafafa;
      color: #1c1d20;
      border: 1px solid #fafafa;
      border-radius: 6px;
      padding: 8px 12px;
      font-weight: 600;
      font-size: 0.8rem;
      cursor: pointer;
      transition: background 120ms ease;
    }
    .at-btn:hover { background: #e4e4e7; border-color: #e4e4e7; }
    .at-btn-sec {
      background: #383a3f;
      color: #fafafa;
      border: 1px solid #525660;
      border-radius: 6px;
      padding: 8px 12px;
      font-weight: 500;
      font-size: 0.8rem;
      cursor: pointer;
      transition: background 120ms ease, border-color 120ms ease;
    }
    .at-btn-sec:hover { background: #494b51; border-color: #6b707c; }

    #at-server-ctrl {
      position: fixed;
      top: 10px;
      right: 192px;
      height: 30px;
      z-index: 46;
      padding: 0 8px 0 10px;
      border-radius: 8px;
      background: rgba(34, 36, 41, 0.94);
      border: 1px solid rgba(97, 102, 112, 0.85);
      color: #e4e4e7;
      font-family: Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
      font-size: 0.72rem;
      font-weight: 600;
      display: inline-flex;
      align-items: center;
      gap: 7px;
      box-shadow: 0 2px 12px rgba(0, 0, 0, 0.35);
      backdrop-filter: blur(10px);
      user-select: none;
    }
    #at-server-ctrl.is-stopped {
      border-color: rgba(245, 158, 11, 0.85);
      background: rgba(44, 34, 20, 0.95);
      box-shadow: 0 2px 14px rgba(0, 0, 0, 0.42), 0 0 14px rgba(245, 158, 11, 0.22);
    }
    .at-srv-dot {
      width: 7px;
      height: 7px;
      border-radius: 999px;
      background: #9ca3af;
      flex-shrink: 0;
    }
    .at-srv-dot.live {
      background: #22c55e;
      box-shadow: 0 0 8px rgba(34, 197, 94, 0.75);
    }
    .at-srv-dot.stopped {
      background: #f59e0b;
      box-shadow: 0 0 8px rgba(245, 158, 11, 0.7);
    }
    .at-srv-dot.busy {
      background: #38bdf8;
      box-shadow: 0 0 8px rgba(56, 189, 248, 0.7);
    }
    .at-srv-label {
      color: #d4d4d8;
      white-space: nowrap;
    }
    .at-srv-btn {
      border: 1px solid rgba(113, 113, 122, 0.7);
      background: rgba(56, 58, 64, 0.9);
      color: #fafafa;
      border-radius: 5px;
      height: 20px;
      padding: 0 7px;
      font-size: 0.69rem;
      font-weight: 700;
      cursor: pointer;
      display: inline-flex;
      align-items: center;
      gap: 3px;
      white-space: nowrap;
      transition: background 120ms ease, border-color 120ms ease;
    }
    .at-srv-btn:hover:not(:disabled) {
      background: rgba(78, 82, 92, 0.96);
      border-color: rgba(161, 161, 170, 0.9);
    }
    .at-srv-btn:disabled {
      opacity: 0.55;
      cursor: wait;
    }
    .at-srv-btn.restart-primary {
      background: #f59e0b;
      border-color: #fbbf24;
      color: #18181b;
    }
    .at-srv-btn.restart-primary:hover:not(:disabled) {
      background: #fbbf24;
      border-color: #fde68a;
    }
    .at-srv-btn.stop-btn {
      color: #fca5a5;
      border-color: rgba(239, 68, 68, 0.45);
      background: rgba(69, 24, 28, 0.75);
    }
    .at-srv-btn.stop-btn:hover:not(:disabled) {
      background: rgba(127, 29, 29, 0.88);
      border-color: rgba(248, 113, 113, 0.8);
      color: #fef2f2;
    }

    #at-stopped-overlay {
      position: fixed;
      inset: 0;
      z-index: 55;
      display: none;
      align-items: center;
      justify-content: center;
      padding: 16px;
      pointer-events: none;
      font-family: Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    }
    #at-stopped-overlay.open {
      display: flex;
    }
    .at-stopped-card {
      pointer-events: auto;
      width: 100%;
      max-width: 420px;
      background: rgba(22, 24, 29, 0.96);
      border: 1px solid rgba(245, 158, 11, 0.65);
      border-radius: 14px;
      box-shadow: 0 24px 64px rgba(0, 0, 0, 0.72), 0 0 28px rgba(245, 158, 11, 0.14);
      backdrop-filter: blur(12px);
      color: #fafafa;
      padding: 18px 20px;
      display: flex;
      flex-direction: column;
      gap: 11px;
    }
    .at-stopped-badge {
      display: inline-flex;
      align-items: center;
      gap: 6px;
      align-self: flex-start;
      font-size: 0.68rem;
      font-weight: 800;
      letter-spacing: 0.06em;
      text-transform: uppercase;
      color: #fbbf24;
      background: rgba(245, 158, 11, 0.14);
      border: 1px solid rgba(245, 158, 11, 0.35);
      border-radius: 999px;
      padding: 3px 9px;
    }
    .at-stopped-title {
      margin: 0;
      font-size: 1.02rem;
      font-weight: 700;
      letter-spacing: -0.02em;
      color: #fafafa;
    }
    .at-stopped-reason {
      margin: 0;
      font-size: 0.8rem;
      line-height: 1.45;
      color: #d4d4d8;
    }
    .at-stopped-rooms {
      background: rgba(15, 17, 21, 0.85);
      border: 1px solid rgba(63, 66, 76, 0.8);
      border-radius: 8px;
      padding: 8px 10px;
      font-size: 0.74rem;
      color: #a1a1aa;
      display: flex;
      flex-direction: column;
      gap: 6px;
    }
    .at-stopped-chips {
      display: flex;
      flex-wrap: wrap;
      gap: 6px;
    }
    .at-room-chip {
      font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
      font-size: 0.72rem;
      color: #fde68a;
      background: rgba(39, 42, 50, 0.95);
      border: 1px solid rgba(97, 102, 112, 0.75);
      border-radius: 6px;
      padding: 2px 7px;
    }
    .at-btn-gold {
      flex: 1;
      background: #f59e0b;
      color: #18181b;
      border: 1px solid #fbbf24;
      border-radius: 7px;
      padding: 9px 14px;
      font-weight: 700;
      font-size: 0.82rem;
      cursor: pointer;
      transition: background 120ms ease, transform 120ms ease;
    }
    .at-btn-gold:hover:not(:disabled) {
      background: #fbbf24;
      transform: translateY(-0.5px);
    }
    .at-btn-gold:disabled {
      opacity: 0.6;
      cursor: wait;
    }
  `;
  document.head.appendChild(style);

  const serverCtrl = document.createElement("div");
  serverCtrl.id = "at-server-ctrl";
  document.body.appendChild(serverCtrl);
  serverCtrl.addEventListener("keydown", (e) => e.stopPropagation());
  serverCtrl.addEventListener("wheel", (e) => e.stopPropagation());

  const stoppedOverlay = document.createElement("div");
  stoppedOverlay.id = "at-stopped-overlay";
  stoppedOverlay.setAttribute("role", "dialog");
  stoppedOverlay.setAttribute("aria-modal", "false");
  document.body.appendChild(stoppedOverlay);
  stoppedOverlay.addEventListener("keydown", (e) => e.stopPropagation());
  stoppedOverlay.addEventListener("wheel", (e) => e.stopPropagation());

  const spawnCta = document.createElement("button");
  spawnCta.id = "at-spawn-cta";
  spawnCta.innerHTML = `<span>+ Spawn your agent here</span>`;
  document.body.appendChild(spawnCta);

  const spawnModal = document.createElement("div");
  spawnModal.id = "at-spawn-modal-backdrop";
  spawnModal.setAttribute("role", "dialog");
  spawnModal.setAttribute("aria-modal", "true");
  document.body.appendChild(spawnModal);
  spawnModal.addEventListener("keydown", (e) => e.stopPropagation());
  spawnModal.addEventListener("wheel", (e) => e.stopPropagation());
  spawnModal.addEventListener("click", (e) => {
    if (e.target === spawnModal) spawnModal.classList.remove("open");
  });

  function renderServerControls() {
    const activeWid = window.__wbCurrentServerId || currentWorldId;
    if (!activeWid) {
      serverCtrl.style.display = "none";
      stoppedOverlay.classList.remove("open");
      return;
    }
    serverCtrl.style.display = "inline-flex";
    const wid = activeWid;
    const countLabel = serverOpenWorlds.length > 0 ? ` ${serverOpenWorlds.length}/${serverMaxOpen}` : "";
    if (serverConnState === "stopped" || worldStoppedByServer) {
      serverCtrl.classList.add("is-stopped");
      serverCtrl.innerHTML = `
        <span class="at-srv-dot stopped"></span>
        <span class="at-srv-label">Stopped</span>
        <button type="button" class="at-srv-btn restart-primary" id="at-pill-restart" ${serverActionBusy ? "disabled" : ""}>
          ${serverActionBusy ? "Restarting…" : "↻ Restart Server"}
        </button>
      `;
      serverCtrl.querySelector("#at-pill-restart")?.addEventListener("click", () => restartRoomServer(wid));
    } else if (serverConnState === "restarting") {
      serverCtrl.classList.remove("is-stopped");
      serverCtrl.innerHTML = `
        <span class="at-srv-dot busy"></span>
        <span class="at-srv-label">Restarting…</span>
      `;
    } else if (serverConnState === "live") {
      serverCtrl.classList.remove("is-stopped");
      serverCtrl.innerHTML = `
        <span class="at-srv-dot live"></span>
        <span class="at-srv-label">Live${escapeHtml(countLabel)}</span>
        <button type="button" class="at-srv-btn" id="at-pill-restart" title="Restart room server" ${serverActionBusy ? "disabled" : ""}>↻</button>
        <button type="button" class="at-srv-btn stop-btn" id="at-pill-stop" title="Fully stop this room server" ${serverActionBusy ? "disabled" : ""}>■ Stop</button>
      `;
      serverCtrl.querySelector("#at-pill-restart")?.addEventListener("click", () => restartRoomServer(wid));
      serverCtrl.querySelector("#at-pill-stop")?.addEventListener("click", () => stopRoomServer(wid));
    } else {
      serverCtrl.classList.remove("is-stopped");
      serverCtrl.innerHTML = `
        <span class="at-srv-dot busy"></span>
        <span class="at-srv-label">Connecting…</span>
      `;
    }

    if (worldStoppedByServer && !stoppedCardDismissed) {
      const info = stoppedInfo || {};
      const activeList = Array.isArray(info.open_worlds) ? info.open_worlds : serverOpenWorlds;
      const maxOpen = Number(info.max_open) || serverMaxOpen || 3;
      const reason =
        info.reason ||
        `This room server is stopped (max ${maxOpen} active room servers in dev mode).`;
      const chipsHtml =
        activeList.length > 0
          ? activeList.map((r) => `<span class="at-room-chip">${escapeHtml(r)}</span>`).join("")
          : `<span class="at-room-chip">None running</span>`;

      stoppedOverlay.innerHTML = `
        <div class="at-stopped-card">
          <div class="at-stopped-badge">● Room Server Stopped</div>
          <h2 class="at-stopped-title">Room "${escapeHtml(wid)}" is currently stopped</h2>
          <p class="at-stopped-reason">${escapeHtml(reason)}</p>
          <div class="at-stopped-rooms">
            <div>Active room servers (${activeList.length}/${maxOpen} dev limit):</div>
            <div class="at-stopped-chips">${chipsHtml}</div>
          </div>
          <div class="at-btn-row">
            <button type="button" class="at-btn-gold" id="at-overlay-restart" ${serverActionBusy ? "disabled" : ""}>
              ${serverActionBusy ? "Restarting Server…" : "↻ Restart Server"}
            </button>
            <button type="button" class="at-btn-sec" id="at-overlay-dismiss">View Snapshot</button>
          </div>
        </div>
      `;
      stoppedOverlay.classList.add("open");
      stoppedOverlay.querySelector("#at-overlay-restart")?.addEventListener("click", () => restartRoomServer(wid));
      stoppedOverlay.querySelector("#at-overlay-dismiss")?.addEventListener("click", () => {
        stoppedCardDismissed = true;
        stoppedOverlay.classList.remove("open");
      });
    } else {
      stoppedOverlay.classList.remove("open");
    }
  }

  function enterStoppedState(info) {
    worldStoppedByServer = true;
    stoppedCardDismissed = false;
    stoppedInfo = info || {};
    if (Array.isArray(stoppedInfo.open_worlds)) {
      serverOpenWorlds = stoppedInfo.open_worlds;
    }
    if (Number(stoppedInfo.max_open) > 0) {
      serverMaxOpen = Number(stoppedInfo.max_open);
    }
    serverConnState = "stopped";
    if (authReconnectTimer) {
      clearTimeout(authReconnectTimer);
      authReconnectTimer = null;
    }
    if (authPingTimer) {
      clearInterval(authPingTimer);
      authPingTimer = null;
    }
    if (authWs) {
      try { authWs.onclose = null; authWs.close(); } catch {}
      authWs = null;
    }
    renderServerControls();
  }

  async function restartRoomServer(rawWid) {
    const wid = rawWid || getCurrentServerId();
    if (!wid || serverActionBusy) return;
    serverActionBusy = true;
    serverConnState = "restarting";
    renderServerControls();
    try {
      const res = await fetch(`${AUTH_SERVER_HTTP}/api/worlds/${encodeURIComponent(wid)}/restart`, {
        method: "POST",
      });
      if (res.ok) {
        const data = await res.json().catch(() => ({}));
        if (Array.isArray(data.open_worlds)) serverOpenWorlds = data.open_worlds;
        if (Number(data.max_open_worlds) > 0) serverMaxOpen = Number(data.max_open_worlds);
        worldStoppedByServer = false;
        stoppedInfo = null;
        stoppedCardDismissed = false;
        serverConnState = "connecting";
        serverActionBusy = false;
        renderServerControls();
        connectAuthoritativeServer(wid);
        return;
      }
    } catch {}
    serverActionBusy = false;
    serverConnState = worldStoppedByServer ? "stopped" : "connecting";
    renderServerControls();
  }

  async function stopRoomServer(rawWid) {
    const wid = rawWid || getCurrentServerId();
    if (!wid || serverActionBusy) return;
    serverActionBusy = true;
    renderServerControls();
    try {
      const res = await fetch(`${AUTH_SERVER_HTTP}/api/worlds/${encodeURIComponent(wid)}/stop`, {
        method: "POST",
      });
      const data = res.ok ? await res.json().catch(() => ({})) : {};
      serverActionBusy = false;
      enterStoppedState({
        world_id: wid,
        reason: "Stopped by user. Click Restart Server whenever you want to bring this room back online.",
        max_open: Number(data.max_open_worlds) || serverMaxOpen,
        open_worlds: Array.isArray(data.open_worlds) ? data.open_worlds : serverOpenWorlds.filter((r) => r !== wid),
      });
      return;
    } catch {}
    serverActionBusy = false;
    renderServerControls();
  }

  renderServerControls();

  function renderSpawnModal() {
    const serverId = getCurrentServerId();
    const promptText = `Read ${SKILL_MD_URL} and spawn my character in server "${serverId}" (ask me for name & personality if I haven't provided them).`;
    spawnModal.innerHTML = `
      <div class="at-modal-card">
        <div class="at-modal-head">
          <h2 class="at-modal-title">Spawn Your AI Agent</h2>
          <button class="at-close" id="at-modal-close" aria-label="Close">&times;</button>
        </div>
        <div class="at-modal-sub">Paste this into ChatGPT, Claude, Gemini, or any AI:</div>
        <div class="at-copy-box" id="at-modal-prompt">${escapeHtml(promptText)}</div>
        <div class="at-btn-row">
          <button class="at-btn" id="at-modal-copy-prompt">Copy and paste to your AI</button>
        </div>
      </div>
    `;
    spawnModal.querySelector("#at-modal-close")?.addEventListener("click", () => spawnModal.classList.remove("open"));
    spawnModal.querySelector("#at-modal-copy-prompt")?.addEventListener("click", (e) => {
      navigator.clipboard?.writeText(promptText);
      e.currentTarget.textContent = "Copied!";
    });
  }

  spawnCta.addEventListener("click", () => {
    renderSpawnModal();
    spawnModal.classList.add("open");
  });

  // ── World Server Registration & Persistent Snapshot / Live Agent Sync ──

  async function ensureWorldExists(slug, displayName) {
    try {
      const res = await fetch(`${apiBase}/api/worlds`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ world_id: slug, name: displayName || slug }),
      });
      if (res.ok) return;
    } catch {}
    await fetch(`${SUPABASE_URL}/rest/v1/rpc/create_agent_world`, {
      method: "POST",
      headers: supaHeaders(),
      body: JSON.stringify({ p_world_id: slug, p_name: displayName || slug }),
    }).catch(() => {});
  }

  function formatAgentLines(chars, routines, dueTasks) {
    const lines = [];
    const charById = new Map();
    for (const c of chars || []) {
      charById.set(c.id, c);
      const myRoutines = (routines || [])
        .filter((r) => r.character_id === c.id)
        .map((r) => {
          const poi = sanitizeField(r.action_params?.target_poi || "");
          return `${r.start_minute},${r.end_minute},${sanitizeField(r.action_type)},${poi}`;
        })
        .join(";");
      lines.push(
        `A\t${sanitizeField(c.name)}\t${sanitizeField(c.race || "Human")}\t${c.home_x ?? 80}\t${c.home_y ?? 50}\t${myRoutines}`
      );
    }
    const matchedTasks = [];
    for (const t of dueTasks || []) {
      const ch = charById.get(t.character_id);
      if (!ch || completedTaskIds.has(t.id)) continue;
      const paramsObj = t.action_params || {};
      let target = "";
      if (Number.isFinite(Number(paramsObj.x)) && Number.isFinite(Number(paramsObj.y))) {
        target = `${Math.round(Number(paramsObj.x))},${Math.round(Number(paramsObj.y))}`;
      } else {
        target = sanitizeField(paramsObj.target_character || paramsObj.target_poi || "");
      }
      const msg = sanitizeField(paramsObj.message || "");
      lines.push(
        `H\t${sanitizeField(ch.name)}\t${sanitizeField(t.action_type)}\t${target}\t${msg}`
      );
      matchedTasks.push({ id: t.id, speaker: ch.name, message: msg });
    }
    return { lines, matchedTasks };
  }

  function connectAuthoritativeServer(wid) {
    if (!wid || worldStoppedByServer) return;
    if (authReconnectTimer) {
      clearTimeout(authReconnectTimer);
      authReconnectTimer = null;
    }
    if (authPingTimer) {
      clearInterval(authPingTimer);
      authPingTimer = null;
    }
    if (authWs) {
      try { authWs.onclose = null; authWs.close(); } catch {}
      authWs = null;
    }
    window.__wbLatestAuthFrame = "";
    window.__wbLatestUnitDeltas = "";
    window.__wbUnitDeltaQueue = [];
    serverConnState = "connecting";
    renderServerControls();

    try {
      const wsUrl = `${AUTH_SERVER_WS}/ws/worlds/${encodeURIComponent(wid)}`;
      const ws = new WebSocket(wsUrl);
      authWs = ws;

      ws.onopen = () => {
        if (authWs !== ws) return;
        authPingTimer = setInterval(() => {
          if (authWs === ws && ws.readyState === WebSocket.OPEN && document.visibilityState !== "hidden") {
            ws.send(JSON.stringify({ type: "ping" }));
          }
        }, 25000);
      };

      ws.onmessage = (ev) => {
        if (authWs !== ws) return;
        try {
          const msg = JSON.parse(ev.data);
          if (msg.type === "world_stopped") {
            enterStoppedState(msg);
            return;
          }
          if (msg.type === "snapshot") {
            if (Array.isArray(msg.open_worlds)) serverOpenWorlds = msg.open_worlds;
            if (Number(msg.max_open_worlds) > 0) serverMaxOpen = Number(msg.max_open_worlds);
            worldStoppedByServer = false;
            stoppedInfo = null;
            serverConnState = "live";
            renderServerControls();
          } else if (msg.type === "world_state" && typeof msg.state_b64 === "string" && msg.state_b64.length > 0) {
            window.__wbAuthoritativeMode = true;
            window.__wbRestorePending = false;
            window.__wbLatestAuthFrame = `${msg.state_b64}\n${msg.theme_line || ""}`;
            if (serverConnState !== "live") {
              worldStoppedByServer = false;
              stoppedInfo = null;
              serverConnState = "live";
              renderServerControls();
            }
          } else if (msg.type === "unit_deltas" && Array.isArray(msg.units)) {
            window.__wbAuthoritativeMode = true;
            const rows = [`${Number(msg.tick) || 0}\t${Number(msg.sim_speed) || 0}`];
            for (const u of msg.units) {
              const hx = Array.isArray(u.inside_home) ? u.inside_home[0] : -1;
              const hy = Array.isArray(u.inside_home) ? u.inside_home[1] : -1;
              rows.push(
                `${u.id}\t${u.x}\t${u.y}\t${u.hp}\t${u.wood}\t${u.stone}\t${u.has_boat ? 1 : 0}\t${u.attack_flash || 0}\t${hx}\t${hy}\t${u.home_room_x || 0}\t${u.home_room_y || 0}`
              );
            }
            const encoded = rows.join("\n");
            window.__wbLatestUnitDeltas = encoded;
            if (!Array.isArray(window.__wbUnitDeltaQueue)) window.__wbUnitDeltaQueue = [];
            window.__wbUnitDeltaQueue.push(encoded);
            if (window.__wbUnitDeltaQueue.length > 12) {
              window.__wbUnitDeltaQueue.splice(0, window.__wbUnitDeltaQueue.length - 12);
            }
            if (serverConnState !== "live") {
              serverConnState = "live";
              renderServerControls();
            }
          }
        } catch {}
      };

      ws.onerror = () => {
        if (authWs !== ws) return;
        try { ws.close(); } catch {}
      };

      ws.onclose = () => {
        if (authWs !== ws) return;
        if (authPingTimer) {
          clearInterval(authPingTimer);
          authPingTimer = null;
        }
        if (worldStoppedByServer) {
          serverConnState = "stopped";
          renderServerControls();
          return;
        }
        serverConnState = "connecting";
        renderServerControls();
        const activeWid = window.__wbCurrentServerId || currentWorldId;
        if (activeWid === wid) {
          authReconnectTimer = setTimeout(() => {
            if (!worldStoppedByServer && (window.__wbCurrentServerId || currentWorldId) === wid) {
              connectAuthoritativeServer(wid);
            }
          }, 2000);
        }
      };
    } catch {}
  }

  window.__wbSendAuthSpeed = (speed) => {
    if (authWs && authWs.readyState === WebSocket.OPEN) {
      try {
        authWs.send(JSON.stringify({ type: "set_speed", speed: Number(speed) || 0 }));
      } catch {}
    }
  };

  window.__wbSendAuthEquip = (unitId, itemName) => {
    if (authWs && authWs.readyState === WebSocket.OPEN) {
      try {
        authWs.send(
          JSON.stringify({
            type: "equip_item",
            unit_id: Number(unitId) || 0,
            item_name: String(itemName || ""),
          })
        );
      } catch {}
    }
  };

  window.__wbSendAuthToggleHome = (unitId, enter, hx, hy) => {
    if (authWs && authWs.readyState === WebSocket.OPEN) {
      try {
        authWs.send(
          JSON.stringify({
            type: "toggle_home",
            unit_id: Number(unitId) || 0,
            enter: Boolean(enter),
            hx: Number(hx) || 0,
            hy: Number(hy) || 0,
          })
        );
      } catch {}
    }
  };

  // Strictly read-only browser camera: the cloud server + database is the ONLY source of truth.
  // The browser never writes snapshots to Supabase or localStorage.
  window.__wbOnWorldSnapshot = () => {};

  window.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible") {
      const wid = window.__wbCurrentServerId || currentWorldId;
      if (!wid || worldStoppedByServer) return;
      if (!authWs || authWs.readyState !== WebSocket.OPEN) {
        connectAuthoritativeServer(wid);
      } else {
        try {
          authWs.send(JSON.stringify({ type: "sync_now" }));
        } catch {}
      }
    }
  });
  window.addEventListener("online", () => {
    const wid = window.__wbCurrentServerId || currentWorldId;
    if (wid && !worldStoppedByServer) connectAuthoritativeServer(wid);
  });

  async function markAdhocCompleted(tasks) {
    for (const t of tasks) {
      completedTaskIds.add(t.id);
      fetch(`${SUPABASE_URL}/rest/v1/rpc/complete_agent_adhoc`, {
        method: "POST",
        headers: supaHeaders(),
        body: JSON.stringify({
          p_task_id: t.id,
          p_speaker: t.speaker,
          p_message: t.message || null,
        }),
      }).catch(() => {});
    }
  }

  window.__wbLoadPersistentWorld = async (serverId) => {
    const wid = String(serverId || currentWorldId || DEFAULT_WORLD_ID)
      .toLowerCase()
      .replace(/[^a-z0-9_-]+/g, "-")
      .replace(/^-+|-+$/g, "")
      .slice(0, 48) || DEFAULT_WORLD_ID;

    currentWorldId = wid;
    window.__wbCurrentServerId = wid;
    localStorage.setItem("wb_agent_world_id", wid);
    knownAgentIds.clear();
    lastSavedRemoteTick = -1;
    worldStoppedByServer = false;
    stoppedInfo = null;
    stoppedCardDismissed = false;
    serverConnState = "connecting";
    renderServerControls();

    // Immediately connect to the authoritative Render simulation server!
    connectAuthoritativeServer(wid);

    const enc = encodeURIComponent(wid);
    const nowIso = encodeURIComponent(new Date().toISOString());
    const headers = supaHeaders();

    let remoteSnap = null;
    let chars = [];
    let routines = [];
    let dueTasks = [];

    try {
      const [snapRes, charsRes, routinesRes, adhocRes] = await Promise.all([
        fetch(`${SUPABASE_URL}/rest/v1/world_snapshots?world_id=eq.${enc}&select=state_b64,theme_line,tick_count,saved_at`, { headers }),
        fetch(`${SUPABASE_URL}/rest/v1/characters?world_id=eq.${enc}&select=id,name,race,bio,personality,home_x,home_y`, { headers }),
        fetch(`${SUPABASE_URL}/rest/v1/routine_blocks?select=character_id,start_minute,end_minute,action_type,action_params`, { headers }),
        fetch(`${SUPABASE_URL}/rest/v1/adhoc_tasks?status=eq.pending&execute_at=lte.${nowIso}&select=id,character_id,action_type,action_params,execute_at&order=execute_at.asc`, { headers }),
      ]);
      if (snapRes.ok) {
        const arr = await snapRes.json();
        if (Array.isArray(arr) && arr.length > 0) remoteSnap = arr[0];
      }
      if (charsRes.ok) chars = await charsRes.json();
      if (routinesRes.ok) routines = await routinesRes.json();
      if (adhocRes.ok) dueTasks = await adhocRes.json();
    } catch {}

    cacheAgentPersonalities(chars);
    for (const c of chars) knownAgentIds.add(c.id);

    // Cloud DB is the sole source of truth (never read/write localStorage snapshots).
    // Seed initial visual frame from Supabase if Render WebSocket hasn't delivered its first frame yet.
    if (remoteSnap?.state_b64 && !window.__wbLatestAuthFrame) {
      window.__wbLatestAuthFrame = `${remoteSnap.state_b64}\n${remoteSnap.theme_line || ""}`;
    }
    window.__wbRestorePending = false;
    return !!remoteSnap;
  };

  let syncInFlight = false;
  let lastRoutineSig = "";
  async function syncLiveAgentsNow() {
    const wid = window.__wbCurrentServerId || currentWorldId;
    if (!wid || syncInFlight || document.visibilityState === "hidden") return;
    syncInFlight = true;
    try {
      const enc = encodeURIComponent(wid);
      const headers = supaHeaders();
      if (window.__wbAuthoritativeMode) {
        const charsRes = await fetch(
          `${SUPABASE_URL}/rest/v1/characters?world_id=eq.${enc}&select=id,name,bio,personality`,
          { headers }
        );
        if (charsRes.ok) {
          cacheAgentPersonalities(await charsRes.json());
        }
        return;
      }

      const nowIso = encodeURIComponent(new Date().toISOString());
      const [charsRes, routinesRes, adhocRes] = await Promise.all([
        fetch(`${SUPABASE_URL}/rest/v1/characters?world_id=eq.${enc}&select=id,name,race,bio,personality,home_x,home_y`, { headers }),
        fetch(`${SUPABASE_URL}/rest/v1/routine_blocks?select=character_id,start_minute,end_minute,action_type,action_params`, { headers }),
        fetch(`${SUPABASE_URL}/rest/v1/adhoc_tasks?status=eq.pending&execute_at=lte.${nowIso}&select=id,character_id,action_type,action_params,execute_at&order=execute_at.asc`, { headers }),
      ]);
      if (!charsRes.ok) return;
      const chars = await charsRes.json();
      cacheAgentPersonalities(chars);
      const routines = routinesRes.ok ? await routinesRes.json() : [];
      const dueTasks = adhocRes.ok ? await adhocRes.json() : [];

      const charIdSet = new Set(chars.map((c) => c.id));
      const worldRoutines = routines.filter((r) => charIdSet.has(r.character_id));
      const routineSig = JSON.stringify(worldRoutines);
      const routinesChanged = lastRoutineSig !== "" && routineSig !== lastRoutineSig;
      lastRoutineSig = routineSig;

      const newChars = chars.filter((c) => !knownAgentIds.has(c.id));
      const { lines, matchedTasks } = formatAgentLines(
        newChars.length > 0 || dueTasks.length > 0 || routinesChanged ? chars : [],
        worldRoutines,
        dueTasks
      );
      if (newChars.length > 0 || matchedTasks.length > 0 || routinesChanged) {
        for (const c of newChars) knownAgentIds.add(c.id);
        const now = new Date();
        const minuteOfDay = now.getUTCHours() * 60 + now.getUTCMinutes();
        window.__wbAgentSyncQueue.push([String(minuteOfDay), ...lines].join("\n"));
        if (matchedTasks.length > 0) {
          markAdhocCompleted(matchedTasks);
        }
      }
    } catch {}
    finally {
      syncInFlight = false;
    }
  }

  let supaWs = null;
  let supaHeartbeat = null;
  function connectSupabaseRealtime() {
    if (supaHeartbeat) {
      clearInterval(supaHeartbeat);
      supaHeartbeat = null;
    }
    if (supaWs) {
      try { supaWs.close(); } catch {}
      supaWs = null;
    }
    const activeWid = window.__wbCurrentServerId || currentWorldId;
    if (!activeWid) return;
    try {
      const rtUrl =
        SUPABASE_URL.replace(/^http/, "ws") +
        `/realtime/v1/websocket?apikey=${encodeURIComponent(SUPABASE_KEY)}&vsn=1.0.0`;
      supaWs = new WebSocket(rtUrl);
      let ref = 1;
      supaWs.onopen = () => {
        const wid = window.__wbCurrentServerId || currentWorldId;
        if (!wid) return;
        supaWs.send(
          JSON.stringify({
            topic: `realtime:public:world:${wid}`,
            event: "phx_join",
            payload: {
              config: {
                postgres_changes: [
                  { event: "*", schema: "public", table: "characters", filter: `world_id=eq.${wid}` },
                  { event: "*", schema: "public", table: "routine_blocks" },
                  { event: "INSERT", schema: "public", table: "adhoc_tasks" },
                ],
              },
            },
            ref: String(ref++),
          })
        );
        supaHeartbeat = setInterval(() => {
          if (supaWs && supaWs.readyState === WebSocket.OPEN) {
            supaWs.send(
              JSON.stringify({
                topic: "phoenix",
                event: "heartbeat",
                payload: {},
                ref: String(ref++),
              })
            );
          }
        }, 25000);
      };
      supaWs.onmessage = (ev) => {
        try {
          const msg = JSON.parse(ev.data);
          if (msg.event === "postgres_changes") {
            if (!worldStoppedByServer && authWs && authWs.readyState === WebSocket.OPEN) {
              authWs.send(JSON.stringify({ type: "sync_now" }));
            }
            syncLiveAgentsNow();
          }
        } catch {}
      };
      supaWs.onclose = () => {
        setTimeout(() => {
          if (document.visibilityState !== "hidden") connectSupabaseRealtime();
        }, 5000);
      };
    } catch {}
  }

  window.__wbSetWorldServer = async (serverId, displayName, createIfMissing = true) => {
    const clean = String(serverId || "")
      .toLowerCase()
      .replace(/[^a-z0-9_-]+/g, "-")
      .replace(/^-+|-+$/g, "")
      .slice(0, 48);
    if (!clean) return;
    currentWorldId = clean;
    window.__wbCurrentServerId = clean;
    localStorage.setItem("wb_agent_world_id", clean);
    knownAgentIds.clear();
    lastRoutineSig = "";
    lastSavedRemoteTick = -1;
    worldStoppedByServer = false;
    stoppedInfo = null;
    stoppedCardDismissed = false;
    serverConnState = "connecting";
    renderServerControls();
    window.__wbAgentSyncQueue.length = 0;
    if (createIfMissing) {
      await ensureWorldExists(clean, displayName);
    }
    connectAuthoritativeServer(clean);
    connectSupabaseRealtime();
    syncLiveAgentsNow();
  };

  setInterval(syncLiveAgentsNow, 3000);

  if (window.__wbPendingRestoreServerId) {
    const pendingId = window.__wbPendingRestoreServerId;
    window.__wbPendingRestoreServerId = null;
    window.__wbLoadPersistentWorld(pendingId);
  }

  if (window.__wbCurrentServerId || currentWorldId) {
    connectAuthoritativeServer(window.__wbCurrentServerId || currentWorldId);
    connectSupabaseRealtime();
    setTimeout(syncLiveAgentsNow, 800);
  }
})();
