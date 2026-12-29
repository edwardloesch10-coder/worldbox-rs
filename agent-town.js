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

  // Where the game server is: ?api= if given (and allowlisted), else the live Render backend.
  // Pass ?standalone to run the town in the browser via window.__wbLocalApi (local-play.js).
  const DEFAULT_RENDER_API = "https://worldbox-server-h2hh.onrender.com";
  function parseAllowedApiBase(raw) {
    if (!raw) return "";
    try {
      const u = new URL(String(raw).trim());
      const host = u.hostname.toLowerCase();
      const isLoopback = host === "localhost" || host === "127.0.0.1" || host === "[::1]";
      const isTrusted =
        (u.protocol === "https:" && host === "worldbox-server-h2hh.onrender.com") ||
        (isLoopback && (u.protocol === "http:" || u.protocol === "https:")) ||
        ((u.protocol === "http:" || u.protocol === "https:") && u.origin === window.location.origin);
      if (!isTrusted) return "";
      return `${u.origin}${u.pathname}`.replace(/\/+$/, "");
    } catch {
      return "";
    }
  }
  const SAFE_API_PARAM = parseAllowedApiBase(params.get("api"));
  // (A copy of the site published to run without any server says so itself: window.__wbServerFree.)
  const STANDALONE = !SAFE_API_PARAM && (params.has("standalone") || window.__wbServerFree === true);
  window.__wbStandalone = STANDALONE;
  const LOCAL_API_BASE = "https://local.worldbox";
  const AUTH_SERVER_HTTP = (
    SAFE_API_PARAM ||
    (STANDALONE ? LOCAL_API_BASE : DEFAULT_RENDER_API)
  ).replace(/\/$/, "");
  const AUTH_SERVER_WS = AUTH_SERVER_HTTP.replace(/^http/, "ws");
  let apiBase = AUTH_SERVER_HTTP;

  // The town clock (as worldbox_core::daytime): a town minute is a real second, a town day 24 real
  // minutes, the same in every world. Set right by the server's clock, not this computer's.
  // ?time=21:30 holds the page at that hour, to see how things look then.
  const TOWN_DAY_MS = 1440 * 1000;
  const heldTime = /^([01]?\d|2[0-3]):([0-5]\d)$/.exec(params.get("time") || "");
  let clockSkew = 0;
  window.__wbNowMs = () => {
    const now = Date.now() + clockSkew;
    return heldTime ? now - (now % TOWN_DAY_MS) + (Number(heldTime[1]) * 60 + Number(heldTime[2])) * 1000 : now;
  };
  const townMinute = () => Math.floor((window.__wbNowMs() % TOWN_DAY_MS) / 1000);
  if (!STANDALONE) {
    const asked = Date.now();
    fetch(`${AUTH_SERVER_HTTP}/api/time`)
      .then((res) => (res.ok ? res.json() : null))
      .then((t) => { if (t && t.now_ms) clockSkew = t.now_ms - (asked + Date.now()) / 2; })
      .catch(() => {});
  }

  window.__wbRestoreQueue = window.__wbRestoreQueue || [];
  window.__wbAgentSyncQueue = window.__wbAgentSyncQueue || [];
  window.__wbAgentPersonalities = window.__wbAgentPersonalities || {};
  window.__wbFlushSnapshotRequested = false;
  window.__wbAuthoritativeMode = !STANDALONE;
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
      .replace(/"/g, "&quot;")
      .replace(/'/g, "&#39;");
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
    #at-top-right {
      position: fixed;
      top: 10px;
      right: 10px;
      z-index: 46;
      display: flex;
      flex-direction: row;
      align-items: center;
      gap: 8px;
      pointer-events: none;
    }
    #at-top-right > * {
      pointer-events: auto;
    }
    #at-spawn-cta {
      height: 30px;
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

    @media (max-width: 640px) {
      #at-top-right {
        top: max(8px, env(safe-area-inset-top));
        right: 8px;
        left: 8px;
        justify-content: flex-end;
        flex-wrap: wrap;
        gap: 6px;
      }
      #at-spawn-cta, .pc-top-btn {
        height: 34px;
        padding: 0 10px;
        font-size: 0.72rem;
      }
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

  const topRight = document.createElement("div");
  topRight.id = "at-top-right";
  document.body.appendChild(topRight);
  for (const ev of ["touchstart", "touchmove", "touchend"]) {
    topRight.addEventListener(ev, (e) => e.stopPropagation(), { passive: true });
  }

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
  topRight.appendChild(spawnCta);

  const spawnModal = document.createElement("div");
  spawnModal.id = "at-spawn-modal-backdrop";
  spawnModal.setAttribute("role", "dialog");
  spawnModal.setAttribute("aria-modal", "true");
  document.body.appendChild(spawnModal);
  spawnModal.addEventListener("keydown", (e) => e.stopPropagation());
  spawnModal.addEventListener("wheel", (e) => e.stopPropagation());
  for (const ev of ["touchstart", "touchmove", "touchend"]) {
    spawnModal.addEventListener(ev, (e) => e.stopPropagation(), { passive: true });
  }
  spawnModal.addEventListener("click", (e) => {
    if (e.target === spawnModal) spawnModal.classList.remove("open");
  });

  function renderServerControls() {
    const activeWid = window.__wbCurrentServerId || currentWorldId;
    if (!activeWid) {
      stoppedOverlay.classList.remove("open");
      return;
    }
    const wid = activeWid;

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
    if (STANDALONE) return;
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
    if (STANDALONE) return;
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
    if (STANDALONE) return;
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
    if (STANDALONE) return;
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
    if (STANDALONE) { window.__wbRestorePending = false; return; }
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
    if (STANDALONE) return;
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
        window.__wbAgentSyncQueue.push([String(townMinute()), ...lines].join("\n"));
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
    if (STANDALONE) return;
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
    if (STANDALONE) {
      currentWorldId = clean;
      window.__wbCurrentServerId = clean;
      localStorage.setItem("wb_agent_world_id", clean);
      (window.__wbLocalWorldQueue = window.__wbLocalWorldQueue || []).push(clean);
      return;
    }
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

  // ── Player Characters ("+ New character", "My characters"), RPG Sheet & "Talk to NAME" ──
  const pcStyle = document.createElement("style");
  pcStyle.textContent = `
    .pc-top-btn {
      height: 30px; padding: 0 12px;
      border-radius: 8px; background: rgba(42, 44, 48, 0.94); color: #fafafa;
      border: 1px solid rgba(97, 102, 112, 0.88);
      font-family: Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
      font-size: 0.76rem; font-weight: 700; white-space: nowrap; cursor: pointer;
      box-shadow: 0 2px 12px rgba(0, 0, 0, 0.35); backdrop-filter: blur(10px);
    }
    .pc-top-btn:hover { background: rgba(56, 59, 65, 0.97); border-color: #8a8f9a; }
    .pc-backdrop {
      position: fixed; inset: 0; z-index: 60; background: rgba(24, 25, 28, 0.72);
      backdrop-filter: blur(8px); display: none; align-items: center; justify-content: center;
      padding: 16px; font-family: Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    }
    .pc-backdrop.open { display: flex; }
    .pc-card { max-width: 520px; max-height: calc(100vh - 32px); overflow-y: auto; }
    .pc-label { font-size: 0.72rem; color: #c2c6ce; font-weight: 600; margin-bottom: 4px; display: block; }
    .pc-input, .pc-select, .pc-text {
      width: 100%; box-sizing: border-box; background: #1f2125; color: #fafafa;
      border: 1px solid #454852; border-radius: 6px; padding: 8px 10px; font: inherit; font-size: 0.85rem;
    }
    .pc-text { min-height: 56px; resize: vertical; }
    .pc-input:focus, .pc-select:focus, .pc-text:focus { outline: none; border-color: #9aa0ab; }
    .pc-err { color: #ff8f8f; font-size: 0.8rem; min-height: 1em; }
    .pc-note { font-size: 0.78rem; color: #c2c6ce; line-height: 1.45; }
    .pc-row { display: flex; gap: 8px; align-items: center; }
    .pc-pill { font-size: 0.7rem; font-weight: 700; padding: 3px 8px; border-radius: 999px; white-space: nowrap; }
    .pc-pill.wait { background: #4a3b1c; color: #ffd27a; }
    .pc-pill.live { background: #1c4a2a; color: #8ff0ae; }
    .pc-section { font-size: 0.68rem; font-weight: 700; letter-spacing: 0.06em; color: #9aa0ab; text-transform: uppercase; margin-top: 4px; }
    .pc-grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; }
    .pc-tile { background: #1f2125; border: 1px solid #3c3f47; border-radius: 8px; padding: 8px 10px; }
    .pc-tile .k { font-size: 0.68rem; color: #9aa0ab; }
    .pc-tile .v { font-size: 1.05rem; font-weight: 700; color: #fafafa; margin-top: 2px; }
    .pc-money { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; }
    .pc-money .v.gold { color: #ffd45e; }
    .pc-money .v.gems { color: #8fd8ff; }
    .pc-money .v.xp { color: #c7a8ff; }
    .pc-bar { height: 6px; background: #3a3d45; border-radius: 3px; overflow: hidden; margin-top: 6px; }
    .pc-bar > i { display: block; height: 100%; background: #c7a8ff; }
    .pc-attr { display: grid; grid-template-columns: 92px 1fr 26px; gap: 8px; align-items: center; font-size: 0.8rem; }
    .pc-attr .bar { height: 8px; background: #3a3d45; border-radius: 4px; overflow: hidden; }
    .pc-attr .bar > i { display: block; height: 100%; background: #9fd36b; }
    .pc-attr .n { text-align: right; font-weight: 700; }
    .pc-slot { background: #1f2125; border: 1px dashed #4a4e58; border-radius: 8px; padding: 7px 9px; min-height: 40px; }
    .pc-slot .k { font-size: 0.66rem; color: #9aa0ab; text-transform: capitalize; }
    .pc-slot .v { font-size: 0.8rem; color: #fafafa; margin-top: 2px; }
    .pc-slot .v.empty { color: #6d727d; }
    .pc-slot.pc-rarity-common { border: 1.5px solid #409cff; background: rgba(64, 156, 255, 0.12); box-shadow: 0 0 10px rgba(64, 156, 255, 0.28); }
    .pc-slot.pc-rarity-uncommon { border: 1.5px solid #38da72; background: rgba(56, 218, 114, 0.12); box-shadow: 0 0 10px rgba(56, 218, 114, 0.30); }
    .pc-slot.pc-rarity-epic { border: 1.5px solid #ba55ff; background: rgba(186, 85, 255, 0.15); box-shadow: 0 0 12px rgba(186, 85, 255, 0.38); }
    .pc-slot.pc-rarity-legendary { border: 1.5px solid #ffe830; background: rgba(255, 232, 48, 0.16); box-shadow: 0 0 14px rgba(255, 232, 48, 0.48); }
    .pc-rarity-tag { font-weight: 700; text-transform: uppercase; font-size: 0.6rem; letter-spacing: 0.04em; margin-right: 4px; }
    .pc-rarity-tag.common { color: #68b4ff; }
    .pc-rarity-tag.uncommon { color: #5ae88a; }
    .pc-rarity-tag.epic { color: #d084ff; }
    .pc-rarity-tag.legendary { color: #fff05a; }
    .pc-list-item {
      display: flex; justify-content: space-between; align-items: center; gap: 10px;
      background: #1f2125; border: 1px solid #3c3f47; border-radius: 8px; padding: 10px 12px; cursor: pointer;
      color: #fafafa; text-align: left; width: 100%; font: inherit;
    }
    .pc-list-item:hover { border-color: #8a8f9a; }
    .pc-list-item .nm { font-weight: 700; font-size: 0.9rem; }
    .pc-list-item .sub { font-size: 0.74rem; color: #9aa0ab; margin-top: 2px; }
    .pc-list-row { display: flex; gap: 8px; align-items: stretch; }
    .pc-list-row .pc-list-item { flex: 1; }
    .pc-talk-mini { flex: 0 0 auto; }
    #pc-talk {
      position: fixed; right: 12px; bottom: 12px; width: 380px; height: min(520px, calc(100vh - 70px));
      z-index: 55; display: none; flex-direction: column; background: rgba(27, 28, 31, 0.97);
      border: 1px solid #4a4e58; border-radius: 12px; box-shadow: 0 18px 48px rgba(0, 0, 0, 0.55);
      font-family: Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; color: #fafafa;
      overflow: hidden;
    }
    #pc-talk.open { display: flex; }
    #pc-talk .t-head { display: flex; align-items: center; gap: 10px; padding: 12px 14px; border-bottom: 1px solid #3a3d45; }
    #pc-talk .t-name { font-weight: 700; font-size: 0.95rem; flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    #pc-talk .t-status { font-size: 0.72rem; color: #c2c6ce; display: flex; align-items: center; gap: 6px; white-space: nowrap; }
    #pc-talk .dot { width: 8px; height: 8px; border-radius: 50%; background: #7a7f8a; }
    #pc-talk .dot.on { background: #4ade80; box-shadow: 0 0 6px #4ade80; }
    #pc-talk .dot.away { background: #f5b942; }
    #pc-talk .t-note { margin: 10px 12px 0; padding: 9px 11px; border-radius: 8px; background: #2c2a1f; border: 1px solid #5c4f25;
      font-size: 0.76rem; color: #f3dfa6; line-height: 1.45; max-height: 230px; overflow-y: auto; }
    #pc-talk .t-note .pc-note { color: #f3dfa6; margin-top: 6px; }
    #pc-talk .t-note .at-copy-box { font-size: 0.7rem; margin-top: 4px; }
    #pc-talk .t-note button { margin-top: 6px; }
    #pc-talk .t-log { flex: 1; overflow-y: auto; padding: 12px; display: flex; flex-direction: column; gap: 8px; }
    #pc-talk .msg { max-width: 82%; padding: 8px 11px; border-radius: 12px; font-size: 0.86rem; line-height: 1.4; white-space: pre-wrap; overflow-wrap: anywhere; }
    #pc-talk .msg.you { align-self: flex-end; background: #2f5bd3; color: #fff; border-bottom-right-radius: 4px; }
    #pc-talk .msg.agent { align-self: flex-start; background: #33363d; border-bottom-left-radius: 4px; }
    #pc-talk .meta { font-size: 0.66rem; color: #9aa0ab; margin-top: -4px; }
    #pc-talk .meta.you { align-self: flex-end; }
    #pc-talk .meta.agent { align-self: flex-start; }
    #pc-talk .t-empty { color: #9aa0ab; font-size: 0.8rem; text-align: center; margin: auto 10px; line-height: 1.5; }
    #pc-talk .t-foot { display: flex; gap: 8px; padding: 10px 12px; border-top: 1px solid #3a3d45; align-items: flex-end; }
    #pc-talk textarea { flex: 1; resize: none; height: 40px; max-height: 120px; background: #1f2125; color: #fafafa;
      border: 1px solid #454852; border-radius: 8px; padding: 9px 10px; font: inherit; font-size: 0.86rem; }
    #pc-talk textarea:focus { outline: none; border-color: #9aa0ab; }
    #pc-talk .t-send { flex: 0 0 auto; height: 40px; }
    @media (max-width: 640px) {
      #pc-talk {
        left: 8px;
        right: 8px;
        bottom: max(8px, env(safe-area-inset-bottom));
        width: auto;
        height: min(72dvh, 520px);
      }
    }
  `;
  document.head.appendChild(pcStyle);

  // The old top-right buttons (map, character list, new character, spawn an agent) are gone:
  // the start screen, the bar along the top and the notebook do all of that now.
  spawnCta.style.display = "none";

  const pcModal = document.createElement("div");
  pcModal.className = "pc-backdrop";
  pcModal.setAttribute("role", "dialog");
  pcModal.setAttribute("aria-modal", "true");
  document.body.appendChild(pcModal);
  for (const ev of ["keydown", "keyup", "keypress", "wheel", "pointerdown", "mousedown"]) {
    pcModal.addEventListener(ev, (e) => e.stopPropagation());
  }
  for (const ev of ["touchstart", "touchmove", "touchend"]) {
    pcModal.addEventListener(ev, (e) => e.stopPropagation(), { passive: true });
  }
  let pcTimer = null;
  function closePc() {
    pcModal.classList.remove("open");
    if (pcTimer) { clearInterval(pcTimer); pcTimer = null; }
  }
  pcModal.addEventListener("click", (e) => { if (e.target === pcModal) closePc(); });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && pcModal.classList.contains("open")) closePc();
  }, true);

  const pcApi = (path) => `${apiBase}/api/worlds/${encodeURIComponent(getCurrentServerId())}/my-characters${path || ""}`;
  const tokenKey = (id) => `wb-player-token-${id}`;
  const fmt = (n) => Number(n || 0).toLocaleString();

  function openPc(html) {
    if (pcTimer) { clearInterval(pcTimer); pcTimer = null; }
    pcModal.innerHTML = `<div class="at-modal-card pc-card">${html}</div>`;
    pcModal.classList.add("open");
    pcModal.querySelectorAll("[data-pc-close]").forEach((b) => b.addEventListener("click", closePc));
  }
  const pcHead = (title) => `
    <div class="at-modal-head">
      <h2 class="at-modal-title">${escapeHtml(title)}</h2>
      <button class="at-close" data-pc-close aria-label="Close">&times;</button>
    </div>`;

  function starterPrompt(c) {
    return `You control my character "${c.name}" in WorldBox (character_id ${c.id}). Using the WorldBox MCP tools: call wait_for_messages to hear me. For each message I send, call respond ONCE: it does the action (action_type + params), sends me your reply and then waits for my next message, all in one step, so you can answer fast. If I ask for the bar's menu, use SHOW_MENU, which puts it up on my screen; if I ask you to go somewhere, use TRAVEL_TO (anywhere on the map; the travel tool lists it all), and SHOW_MAP if I ask to see the map; SIT sits you on any seat there is (params.seat, like sofa or bench) and STAND_UP gets you up; if I ask you to buy a drink, use BUY_DRINK (it goes in your inventory); if I ask you to drink one, use DRINK, or ORDER_DRINK if you aren't carrying any. The Gun Shop works the same way: SHOW_GUN_SHOP puts Harry's price board on my screen, BUY_GEAR buys a weapon or armour, EQUIP holds or wears it, UNEQUIP puts it away and SELL_GEAR sells it back to Harry. And the Car Dealership: SHOW_CARS puts Dave's price board on my screen, BUY_CAR buys one (it's kept there), DRIVE takes one of yours anywhere on the map (params.target_poi), PARK_CAR takes it back and SELL_CAR sells it. At the General Store, SHOW_GROCERIES puts Gwen's price list on my screen, BUY_GROCERIES buys food (it goes in your inventory) and EAT eats some. At the Auction House, SHOW_AUCTION puts the board on my screen, AUCTION_ITEM puts something of yours up (params.item, starting_bid and duration, like "2 hours"), BID bids and CANCEL_AUCTION takes something down; the house keeps 15% of every sale. Where you walk or drive, indoors and out, is for you to decide: nothing in the game picks for you, and you stay put until you say. Going anywhere takes the time it takes to walk or drive there, and so does buying something from across town: you go there first, and wait_for_messages tells you when you've arrived. STOP stops you on the way. You can't teleport; only I can do that. At Pioneer Bank, SHOW_BANK puts its board on my screen, and DEPOSIT, WITHDRAW, TAKE_LOAN and REPAY_LOAN (with params.amount) move coins; only borrow if I say to. Keep calling respond until I tell you to stop. Keep replies short.`;
  }
  function connectHtml(token, c) {
    if (STANDALONE) {
      return `
      <div class="pc-note">This is the web version of the game: it runs right here in your browser, so there's no server for an AI to connect to. To have an AI play ${escapeHtml(c.name)}, run the game on your own computer or server (see <a href="https://github.com/edwardloesch10-coder/worldbox-rs#readme" target="_blank" rel="noopener" style="color:inherit">the README</a>) and connect it there.</div>`;
    }
    const mcp = `${apiBase}/mcp`;
    const conn = `MCP server: ${mcp}\nAuthorization: Bearer ${token}`;
    const prompt = starterPrompt(c);
    return `
      <div class="pc-note"><b>1.</b> Add this MCP server and token to your AI (Claude Desktop, Claude Code or any MCP client):</div>
      <div class="at-copy-box" style="white-space: pre-wrap">${escapeHtml(conn)}</div>
      <div class="at-btn-row"><button class="at-btn-sec" data-pc-copy="${escapeHtml(conn)}">Copy connection</button></div>
      <div class="pc-note"><b>2.</b> Then tell your AI this, so it listens to the chat window here:</div>
      <div class="at-copy-box">${escapeHtml(prompt)}</div>
      <div class="at-btn-row"><button class="at-btn-sec" data-pc-copy="${escapeHtml(prompt)}">Copy instructions</button></div>`;
  }
  function connectBox(token, c) {
    return `
      <div class="pc-section">Connect an AI</div>
      <div class="pc-note">Until an AI is connected this character does nothing.</div>
      ${connectHtml(token, c)}`;
  }
  function wireCopy(root) {
    (root || pcModal).querySelectorAll("[data-pc-copy]").forEach((btn) => {
      if (btn.__wired) return;
      btn.__wired = true;
      btn.addEventListener("click", () => {
        navigator.clipboard?.writeText(btn.getAttribute("data-pc-copy"));
        const was = btn.textContent;
        btn.textContent = "Copied!";
        setTimeout(() => { btn.textContent = was; }, 1500);
      });
    });
  }

  function renderNewCharacter() {
    openPc(`
      ${pcHead("New character")}
      <div class="pc-note">Your character is saved with the game and stands on the town square, doing nothing, until you connect an AI to it.</div>
      <div><label class="pc-label" for="pc-name">Name</label><input id="pc-name" class="pc-input" maxlength="32" placeholder="e.g. Juniper Hale" autocomplete="off"></div>
      <div><label class="pc-label" for="pc-race">Race</label>
        <select id="pc-race" class="pc-select"><option>Human</option><option>Elf</option><option>Dwarf</option><option>Orc</option></select></div>
      <div><label class="pc-label" for="pc-bio">Bio (optional)</label><textarea id="pc-bio" class="pc-text" maxlength="240" placeholder="Who they are, where they're from"></textarea></div>
      <div><label class="pc-label" for="pc-pers">Personality (optional)</label><textarea id="pc-pers" class="pc-text" maxlength="240" placeholder="How they talk and act"></textarea></div>
      <div class="pc-err" id="pc-err"></div>
      <div class="at-btn-row"><button class="at-btn-sec" data-pc-close>Cancel</button><button class="at-btn" id="pc-create">Create character</button></div>
    `);
    const nameEl = pcModal.querySelector("#pc-name");
    nameEl.focus();
    const go = async () => {
      const err = pcModal.querySelector("#pc-err");
      const btn = pcModal.querySelector("#pc-create");
      const name = nameEl.value.trim();
      if (!name) { err.textContent = "Give your character a name."; return; }
      btn.disabled = true; btn.textContent = "Creating...";
      try {
        const res = await fetch(pcApi(), {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            name,
            race: pcModal.querySelector("#pc-race").value,
            bio: pcModal.querySelector("#pc-bio").value.trim(),
            personality: pcModal.querySelector("#pc-pers").value.trim(),
          }),
        });
        if (!res.ok) throw new Error((await res.text()) || `Error ${res.status}`);
        const data = await res.json();
        try { localStorage.setItem(tokenKey(data.character.id), data.token); } catch {}
        setActive(data.character);
        renderSheet(data.character.id, data.character);
      } catch (e) {
        err.textContent = String(e.message || e);
        btn.disabled = false; btn.textContent = "Create character";
      }
    };
    pcModal.querySelector("#pc-create").addEventListener("click", go);
    nameEl.addEventListener("keydown", (e) => { if (e.key === "Enter") go(); });
  }

  function sheetHtml(c) {
    const status = c.ai_connected
      ? `<span class="pc-pill live">Following its AI</span>`
      : `<span class="pc-pill wait">Waiting for an AI</span>`;
    const pct = Math.round((100 * (c.level_progress || 0)) / Math.max(1, c.level_needs || 100));
    const attrs = Object.entries(c.attributes || {}).map(([k, v]) => `
      <div class="pc-attr"><span style="text-transform:capitalize">${escapeHtml(k)}</span>
        <span class="bar"><i style="width:${Math.min(100, (Number(v) / 20) * 100)}%"></i></span>
        <span class="n">${escapeHtml(v)}</span></div>`).join("");
    const st = c.stats;
    const stats = st ? `
      <div class="pc-grid">
        <div class="pc-tile"><div class="k">Health</div><div class="v">${fmt(st.hp)} / ${fmt(st.max_hp)}</div></div>
        <div class="pc-tile"><div class="k">Attack</div><div class="v">${escapeHtml(st.attack)}</div></div>
        <div class="pc-tile"><div class="k">Defence</div><div class="v">${escapeHtml(st.defence_pct)}%</div></div>
        <div class="pc-tile"><div class="k">Speed</div><div class="v">${escapeHtml(st.speed)}</div></div>
        <div class="pc-tile"><div class="k">Kills</div><div class="v">${fmt(st.kills)}</div></div>
        <div class="pc-tile"><div class="k">Age</div><div class="v">${fmt(st.age)}</div></div>
      </div>
      <div class="pc-note">Traits: ${escapeHtml(st.traits || "none")}</div>`
      : `<div class="pc-note">Not in the world right now.</div>`;
    const inv = c.inventory;
    let invHtml = `<div class="pc-note">Nothing to show.</div>`;
    if (inv) {
      const slots = Object.entries(inv.equipped || {}).map(([k, v]) => `
        <div class="pc-slot"><div class="k">${escapeHtml(k)}</div>
          <div class="v ${v ? "" : "empty"}">${v ? escapeHtml(v) : "Empty"}</div></div>`).join("");
      const items = (inv.items || []).map((it) => {
        const rarity = ["common", "uncommon", "epic", "legendary"].includes(it.rarity) ? it.rarity : "common";
        const rlabel = it.rarity_label || (rarity.charAt(0).toUpperCase() + rarity.slice(1));
        return `<div class="pc-slot pc-rarity-${escapeHtml(rarity)}"><div class="k"><span class="pc-rarity-tag ${escapeHtml(rarity)}">${escapeHtml(rlabel)}</span>${escapeHtml(it.category || "item")}</div>
          <div class="v">${escapeHtml(it.name)}${Number(it.qty) > 1 ? ` x${fmt(it.qty)}` : ""}</div></div>`;
      }).join("");
      invHtml = `
        <div class="pc-grid">${slots}</div>
        <div class="pc-grid">
          <div class="pc-slot"><div class="k">Wood</div><div class="v">${fmt(inv.wood)}</div></div>
          <div class="pc-slot"><div class="k">Stone</div><div class="v">${fmt(inv.stone)}</div></div>
          <div class="pc-slot"><div class="k">Boat</div><div class="v ${inv.boat ? "" : "empty"}">${inv.boat ? "Yes" : "No"}</div></div>
        </div>
        ${items ? `<div class="pc-section">Items</div><div class="pc-grid">${items}</div>` : `<div class="pc-note">No other items.</div>`}`;
    }
    let token = null;
    try { token = localStorage.getItem(tokenKey(c.id)); } catch {}
    return `
      ${pcHead(c.name)}
      <div class="pc-row" style="justify-content:space-between">
        <div class="pc-note">${escapeHtml(c.race)} &middot; Level ${fmt(c.level)}</div>${status}
      </div>
      ${c.bio ? `<div class="pc-note">${escapeHtml(c.bio)}</div>` : ""}
      <div class="pc-money">
        <div class="pc-tile"><div class="k">Coins</div><div class="v gold">${fmt(c.gold)}</div></div>
        <div class="pc-tile"><div class="k">Gems</div><div class="v gems">${fmt(c.gems)}</div></div>
        <div class="pc-tile"><div class="k">Experience</div><div class="v xp">${fmt(c.experience)}</div>
          <div class="pc-bar"><i style="width:${pct}%"></i></div>
          <div class="k" style="margin-top:4px">${fmt(c.level_progress)} / ${fmt(c.level_needs)} to level ${fmt(c.level + 1)}</div></div>
      </div>
      <div class="pc-section">Attributes</div>
      <div style="display:flex;flex-direction:column;gap:6px">${attrs}</div>
      <div class="pc-section">Stats</div>
      ${stats}
      <div class="pc-section">Inventory</div>
      ${invHtml}
      ${token ? `<div class="at-btn-row"><button class="at-btn" data-pc-talk="${escapeHtml(c.id)}">Talk to ${escapeHtml(c.name)}</button></div>` : ""}
      ${token && !c.ai_connected ? connectBox(token, c) : ""}
      <div class="at-btn-row"><button class="at-btn-sec" id="pc-back">All my characters</button><button class="at-btn-sec" data-pc-close>Done</button></div>`;
  }

  async function renderSheet(id, first) {
    let lastJson = "";
    const show = (c) => {
      const j = JSON.stringify(c);
      const card = pcModal.querySelector(".pc-card");
      if (card && pcModal.querySelector("#pc-back")) {
        if (j === lastJson) return;
        const fresh = document.createElement("div");
        fresh.innerHTML = sheetHtml(c);
        const texts = (root) => {
          const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
          const out = [];
          while (w.nextNode()) out.push(w.currentNode);
          return out;
        };
        const oldEls = card.querySelectorAll("*");
        const newEls = fresh.querySelectorAll("*");
        const oldT = texts(card);
        const newT = texts(fresh);
        if (oldEls.length === newEls.length && oldT.length === newT.length) {
          oldT.forEach((t, i) => { if (t.nodeValue !== newT[i].nodeValue) t.nodeValue = newT[i].nodeValue; });
          oldEls.forEach((el, i) => {
            const st = newEls[i].getAttribute("style");
            if (st !== null && el.getAttribute("style") !== st) el.setAttribute("style", st);
          });
          lastJson = j;
          return;
        }
      }
      lastJson = j;
      const scroll = pcModal.querySelector(".pc-card")?.scrollTop || 0;
      const keepTimer = pcTimer;
      pcTimer = null;
      openPc(sheetHtml(c));
      pcTimer = keepTimer;
      pcModal.querySelector(".pc-card").scrollTop = scroll;
      pcModal.querySelector("#pc-back")?.addEventListener("click", renderList);
      pcModal.querySelector("[data-pc-talk]")?.addEventListener("click", () => { closePc(); openTalk(c); });
      wireCopy();
    };
    const load = async () => {
      try {
        const res = await fetch(pcApi(`/${encodeURIComponent(id)}`));
        if (res.ok) show((await res.json()).character);
      } catch {}
    };
    if (first) show(first); else await load();
    if (pcTimer) clearInterval(pcTimer);
    pcTimer = setInterval(() => { if (pcModal.classList.contains("open")) load(); }, 4000);
  }

  async function renderList() {
    openPc(`${pcHead("My characters")}<div class="pc-note">Loading...</div>`);
    let list = [];
    try {
      const res = await fetch(pcApi());
      if (res.ok) list = (await res.json()).characters || [];
    } catch {}
    const hasToken = (id) => { try { return !!localStorage.getItem(tokenKey(id)); } catch { return false; } };
    const items = list.map((c) => `
      <div class="pc-list-row">
        <button class="pc-list-item" data-pc-id="${escapeHtml(c.id)}">
          <span><div class="nm">${escapeHtml(c.name)}</div>
            <div class="sub">${escapeHtml(c.race)} &middot; Level ${fmt(c.level)} &middot; ${fmt(c.gold)} coins &middot; ${fmt(c.gems)} gems</div></span>
          ${c.ai_connected ? `<span class="pc-pill live">Following its AI</span>` : `<span class="pc-pill wait">Waiting for an AI</span>`}
        </button>
        ${hasToken(c.id) ? `<button class="at-btn-sec pc-talk-mini" data-pc-talk-id="${escapeHtml(c.id)}">Talk</button>` : ""}
      </div>`).join("");
    openPc(`
      ${pcHead("My characters")}
      ${items || `<div class="pc-note">You haven't made any characters yet.</div>`}
      <div class="at-btn-row"><button class="at-btn" id="pc-make">+ New character</button></div>`);
    pcModal.querySelector("#pc-make").addEventListener("click", renderNewCharacter);
    pcModal.querySelectorAll("[data-pc-id]").forEach((b) =>
      b.addEventListener("click", () => renderSheet(b.getAttribute("data-pc-id"))));
    pcModal.querySelectorAll("[data-pc-talk-id]").forEach((b) =>
      b.addEventListener("click", () => {
        const c = list.find((x) => x.id === b.getAttribute("data-pc-talk-id"));
        if (c) { closePc(); openTalk(c); }
      }));
  }

  const talk = document.createElement("div");
  talk.id = "pc-talk";
  document.body.appendChild(talk);
  for (const ev of ["keydown", "keyup", "keypress", "wheel", "pointerdown", "mousedown", "click"]) {
    talk.addEventListener(ev, (e) => e.stopPropagation());
  }
  for (const ev of ["touchstart", "touchmove", "touchend"]) {
    talk.addEventListener(ev, (e) => e.stopPropagation(), { passive: true });
  }
  let talkChar = null;
  let talkGen = 0;
  let talkKey = "";
  let talkLast = "";
  let talkShowConnect = false;

  const talkToken = () => { try { return localStorage.getItem(tokenKey(talkChar.id)); } catch { return null; } };
  const timeOf = (iso) => { try { return new Date(iso).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" }); } catch { return ""; } };

  function closeTalk() {
    talkGen++;
    talk.classList.remove("open");
    talkChar = null;
    try { localStorage.removeItem("wb-talk-open"); } catch {}
  }

  function openTalk(c) {
    talkChar = { id: c.id, name: c.name };
    talkLast = "";
    talkShowConnect = false;
    try { localStorage.setItem("wb-talk-open", JSON.stringify(talkChar)); } catch {}
    talk.innerHTML = `
      <div class="t-head">
        <div class="t-name">Talk to ${escapeHtml(c.name)}</div>
        <div class="t-status"><span class="dot" id="t-dot"></span><span id="t-stat">Checking...</span></div>
        <button class="at-close" id="t-close" aria-label="Close">&times;</button>
      </div>
      <div id="t-note-wrap"></div>
      <div class="t-log" id="t-log"><div class="t-empty">Loading...</div></div>
      <div class="t-foot">
        <textarea id="t-input" placeholder="Tell ${escapeHtml(c.name)} what to do..." maxlength="1000"></textarea>
        <button class="at-btn t-send" id="t-send">Send</button>
      </div>`;
    talk.classList.add("open");
    talk.querySelector("#t-close").addEventListener("click", closeTalk);
    const input = talk.querySelector("#t-input");
    talk.querySelector("#t-send").addEventListener("click", sendTalk);
    input.addEventListener("keydown", (e) => {
      if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); sendTalk(); }
      if (e.key === "Escape") closeTalk();
    });
    input.addEventListener("input", () => {
      input.style.height = "40px";
      input.style.height = Math.min(120, input.scrollHeight) + "px";
    });
    input.focus();
    if (!talkToken()) {
      talk.querySelector("#t-log").innerHTML = `<div class="t-empty">This browser doesn't have ${escapeHtml(c.name)}'s token (it's only kept in the browser the character was made in), so it can't talk to their AI from here.</div>`;
      talk.querySelector("#t-stat").textContent = "No token";
      input.disabled = true;
      talk.querySelector("#t-send").disabled = true;
      return;
    }
    talkKey = "";
    const gen = ++talkGen;
    (async () => {
      while (talkChar && gen === talkGen) {
        const ok = await loadTalk(25, gen);
        if (!ok) await new Promise((r) => setTimeout(r, 2000));
      }
    })();
  }

  async function loadTalk(wait, gen) {
    if (!talkChar) return false;
    const id = talkChar.id;
    try {
      const q = `?wait=${wait || 0}&known=${encodeURIComponent(talkKey)}`;
      const res = await fetch(pcApi(`/${encodeURIComponent(id)}/talk${q}`), {
        headers: { Authorization: `Bearer ${talkToken()}` },
      });
      if (!talkChar || talkChar.id !== id || (gen !== undefined && gen !== talkGen)) return true;
      if (!res.ok) {
        talk.querySelector("#t-stat").textContent = res.status === 401 ? "No token" : "Can't reach the game";
        return false;
      }
      const data = await res.json();
      talkKey = data.key || "";
      menuAsked(id, data.menu_asked);
      gunsAsked(id, data.shop_asked);
      carsAsked(id, data.cars_asked);
      grocerAsked(id, data.grocer_asked);
      auctionAsked(id, data.auction_asked);
      bankAsked(id, data.bank_asked);
      casinoAsked(id, data.casino_asked);
      mapAsked(id, data.map_asked);
      renderTalk(data);
      return true;
    } catch {
      const st = talk.querySelector("#t-stat");
      if (st) st.textContent = "Can't reach the game";
      return false;
    }
  }

  function renderTalk(data) {
    const ai = data.ai || {};
    const ago = ai.last_seen_secs;
    const live = !!ai.listening;
    const recent = ago !== null && ago !== undefined && ago < 120;
    const dot = talk.querySelector("#t-dot");
    dot.className = "dot" + (live ? " on" : recent ? " away" : "");
    talk.querySelector("#t-stat").textContent = live
      ? "AI listening"
      : recent ? "AI busy" : ago === null || ago === undefined ? "No AI connected" : "AI away";

    const wrap = talk.querySelector("#t-note-wrap");
    const wantNote = !live && !recent;
    const noteKey = wantNote ? (talkShowConnect ? "open" : "shut") : "";
    if (wrap.dataset.k !== noteKey) {
      wrap.dataset.k = noteKey;
      wrap.innerHTML = wantNote ? `
        <div class="t-note">Your AI isn't listening right now. What you send will wait here until it is, except for going places, sitting down, the shops, the bar, the Auction House, cars, the bank and the casinos: "go to Frost Hollow", "sit on the sofa", "buy a car", "have a beer", "buy an apple", "show me the auctions", "put 20 coins in the bank" or "bet 5 coins on red" works right away.
          <div>${talkShowConnect
            ? connectHtml(talkToken(), talkChar) + `<button class="at-btn-sec" id="t-hide">Hide</button>`
            : `<button class="at-btn-sec" id="t-how">How to connect it</button>`}</div>
        </div>` : "";
      wrap.querySelector("#t-how")?.addEventListener("click", () => { talkShowConnect = true; wrap.dataset.k = ""; renderTalk(data); });
      wrap.querySelector("#t-hide")?.addEventListener("click", () => { talkShowConnect = false; wrap.dataset.k = ""; renderTalk(data); });
      wireCopy(wrap);
    }

    const msgs = data.messages || [];
    const key = JSON.stringify(msgs.map((m) => [m.id, m.seen]));
    if (key === talkLast) return;
    talkLast = key;
    const log = talk.querySelector("#t-log");
    const atBottom = log.scrollHeight - log.scrollTop - log.clientHeight < 40;
    if (!msgs.length) {
      log.innerHTML = `<div class="t-empty">Tell ${escapeHtml(talkChar.name)} what to do: "walk to the coffee shop", "go to the lighthouse", "head north", "show me the map", "sit on a bench", "show me the cars", "drive to the beach", "go chop some wood", "have a Quarry Stout", "show me the bar menu", "buy a hunting vest", "show me the guns", "buy three apples", "eat something", "what's up for auction?", "auction your vest for 2 hours starting at 30 coins", "put 20 coins in the bank", "take out a loan", "go to the casino", "play the slots with 5 coins"...</div>`;
      return;
    }
    const lastYou = [...msgs].reverse().find((m) => m.from === "you");
    log.innerHTML = msgs.map((m) => {
      const who = m.from === "you" ? "you" : "agent";
      const meta = who === "you"
        ? (m === lastYou ? (m.seen ? "Seen" : "Waiting for your AI") + " &middot; " : "") + timeOf(m.created_at)
        : `${escapeHtml(talkChar.name)} &middot; ${timeOf(m.created_at)}`;
      return `<div class="msg ${who}">${escapeHtml(m.text)}</div><div class="meta ${who}">${meta}</div>`;
    }).join("");
    if (atBottom || msgs[msgs.length - 1].from === "you") log.scrollTop = log.scrollHeight;
  }

  async function sendTalk() {
    if (!talkChar) return;
    const input = talk.querySelector("#t-input");
    const text = input.value.trim();
    if (!text) return;
    input.value = "";
    input.style.height = "40px";
    const who = talkChar;
    try {
      const res = await fetch(pcApi(`/${encodeURIComponent(who.id)}/talk`), {
        method: "POST",
        headers: { "Content-Type": "application/json", Authorization: `Bearer ${talkToken()}` },
        body: JSON.stringify({ text }),
      });
      if (!res.ok) throw new Error(await res.text());
      const got = await res.json();
      // (Up already by the time their AI gets round to putting it up.)
      if (got.show_map) { mapTypedAt = Date.now(); openNotebook("map"); }
      if (got.show_menu) { menuTypedAt = Date.now(); openBarMenu(); }
      if (got.show_shop) { gunsTypedAt = Date.now(); openGunShop(); }
      if (got.show_cars) { carsTypedAt = Date.now(); openCars(); }
      if (got.show_grocer) { grocerTypedAt = Date.now(); openGrocer(); }
      if (got.show_auction) { auctionTypedAt = Date.now(); openAuction(got.show_auction); }
      if (got.show_bank) { bankTypedAt = Date.now(); openBank(); }
      if (typeof got.show_casino === "string") { casinoTypedAt = Date.now(); openCasino(got.show_casino || undefined); }
      barChanged(who, got);
    } catch {
      input.value = text;
      const st = talk.querySelector("#t-stat");
      if (st) st.textContent = "Didn't send";
    }
  }

  // ── Playing as a character: the start screen, the bar along the top, and the notebook ──────
  // The character you play as is remembered in this browser (its id and the world it lives in).
  const ACTIVE_KEY = "wb-active-char";
  let active = null;
  try { active = JSON.parse(localStorage.getItem(ACTIVE_KEY) || "null"); } catch {}
  let activeSheet = null;
  let notebookTab = "inventory";
  let questsSeen = null;
  // Watching the town without playing: the bar is hidden, but your character is still remembered.
  let watching = false;
  // Whether the World Chat window is open while you play (remembered in this browser).
  // The bar can be tucked away to a small pull-tab at the top, and is remembered that way.
  let hudMin = (() => { try { return localStorage.getItem("wb-hud-min") === "1"; } catch { return false; } })();
  let chatOpen = (() => { try { return localStorage.getItem("wb-chat-open") === "1"; } catch { return false; } })();
  const sendChat = (open) => {
    window.__wbChatQueue = window.__wbChatQueue || [];
    window.__wbChatQueue.push(open ? "open" : "close");
  };

  // Small pixel-art icons, drawn as SVG squares so they stay crisp like the game's own art.
  const pix = (rows, colors, size) => {
    const h = rows.length, w = rows[0].length;
    let rects = "";
    rows.forEach((row, y) => [...row].forEach((ch, x) => {
      if (colors[ch]) rects += `<rect x="${x}" y="${y}" width="1" height="1" fill="${colors[ch]}"/>`;
    }));
    return `<svg viewBox="0 0 ${w} ${h}" width="${size}" height="${size * h / w}" shape-rendering="crispEdges" aria-hidden="true">${rects}</svg>`;
  };
  // Gold and gems drawn properly: a stamped gold coin with a milled edge and a redwood struck in
  // its face, and a brilliant-cut gem whose facets catch the light. Each drawing gets its own
  // gradient ids so many can sit on one page.
  let iconSeq = 0;
  const ICON_COIN = (s) => {
    const k = `c${++iconSeq}`;
    return `<svg viewBox="0 0 32 32" width="${s}" height="${s}" aria-hidden="true" style="vertical-align:middle;filter:drop-shadow(0 1px 0 rgba(30,10,4,0.55))">
      <defs>
        <radialGradient id="${k}r" cx="40%" cy="35%" r="70%"><stop offset="0" stop-color="#ffe98a"/><stop offset="0.55" stop-color="#d9a21b"/><stop offset="1" stop-color="#7a4d05"/></radialGradient>
        <radialGradient id="${k}f" cx="36%" cy="30%" r="75%"><stop offset="0" stop-color="#fff7cf"/><stop offset="0.3" stop-color="#ffd94d"/><stop offset="0.7" stop-color="#e3a81e"/><stop offset="1" stop-color="#a86f0b"/></radialGradient>
      </defs>
      <circle cx="16" cy="16" r="15" fill="url(#${k}r)"/>
      <circle cx="16" cy="16" r="14.2" fill="none" stroke="#8a5a06" stroke-width="1.4" stroke-dasharray="1.1 1.1"/>
      <circle cx="16" cy="16" r="12" fill="url(#${k}f)" stroke="#9a6608" stroke-width="0.8"/>
      <circle cx="16" cy="16" r="9.8" fill="none" stroke="#b9820f" stroke-width="0.7" opacity="0.8"/>
      <path d="M16 8.6 L19.6 14 H17.9 L21 18.6 H18.4 L20.6 22 H11.4 L13.6 18.6 H11 L14.1 14 H12.4 Z" fill="#c38a13" stroke="#fff0a3" stroke-width="0.5" stroke-linejoin="round"/>
      <rect x="15.2" y="22" width="1.6" height="2.4" fill="#a7720c"/>
      <ellipse cx="11.5" cy="9.5" rx="4.2" ry="2.2" fill="#fffbe6" opacity="0.55" transform="rotate(-35 11.5 9.5)"/>
      <path d="M24.5 6.5 l0.7 1.8 1.8 0.7 -1.8 0.7 -0.7 1.8 -0.7 -1.8 -1.8 -0.7 1.8 -0.7z" fill="#fff"/>
    </svg>`;
  };
  const ICON_PIN = (s) => `<svg viewBox="0 0 11 13" width="${Math.round(s * 11 / 13)}" height="${s}" aria-hidden="true" shape-rendering="crispEdges" style="vertical-align:middle">
      <path d="M3 0h5v1h1v1h1v1h1v5h-1v1h-1v1h-1v1h-1v1h-1v1h-1v-1h-1v-1h-1v-1h-1v-1h-1v-1h-1v-5h1v-1h1v-1h1z" fill="#2b1a0c"/>
      <path d="M3 1h5v1h1v1h1v5h-1v1h-1v1h-1v1h-1v-1h-1v-1h-1v-1h-1v-1h-1v-5h1v-1h1z" fill="#f2c94c"/>
      <path d="M3 1h2v1h-1v1h-1v2h-1v-3h1z" fill="#fff3b0"/>
      <path d="M5 2h1v4h-1zM5 7h1v1h-1z" fill="#5a2a0a"/></svg>`;
  const ICON_GEM = (s) => {
    return `<svg viewBox="0 0 32 32" width="${s}" height="${s}" aria-hidden="true" style="vertical-align:middle;filter:drop-shadow(0 1px 0 rgba(10,30,60,0.6))">
      <g stroke="#0b3f6b" stroke-width="0.5" stroke-linejoin="round">
        <polygon points="3,13 9,6 11,13" fill="#5fd0ff"/>
        <polygon points="9,6 16,13 11,13" fill="#9ae6ff"/>
        <polygon points="9,6 23,6 16,13" fill="#d4f7ff"/>
        <polygon points="23,6 21,13 16,13" fill="#7fdcff"/>
        <polygon points="23,6 29,13 21,13" fill="#2fa8e0"/>
        <polygon points="3,13 11,13 16,29" fill="#1f8fd1"/>
        <polygon points="11,13 16,13 16,29" fill="#46b4ee"/>
        <polygon points="16,13 21,13 16,29" fill="#167cc0"/>
        <polygon points="21,13 29,13 16,29" fill="#0c5a99"/>
      </g>
      <polygon points="3,13 9,6 23,6 29,13 16,29" fill="none" stroke="#08355c" stroke-width="1.1" stroke-linejoin="round"/>
      <line x1="3.6" y1="13" x2="28.4" y2="13" stroke="#e8fbff" stroke-width="0.6" opacity="0.8"/>
      <polygon points="10.5,7 14,7 11.5,10" fill="#ffffff" opacity="0.85"/>
      <path d="M26 2.5 l0.6 1.6 1.6 0.6 -1.6 0.6 -0.6 1.6 -0.6 -1.6 -1.6 -0.6 1.6 -0.6z" fill="#fff"/>
    </svg>`;
  };
  const ICON_NOTEBOOK = (s) => pix([
    "..bbbbbbbbbbb...",
    ".sbccccccccccb..",
    "..bcppppppppcb..",
    ".sbcpllllllpcb..",
    "..bcppppppppcb..",
    ".sbcpllllllpcbr.",
    "..bcppppppppcbr.",
    ".sbcpllllllpcbr.",
    "..bcppppppppcb..",
    ".sbcpllllllpcb..",
    "..bcppppppppcb..",
    ".sbcpllllllpcb..",
    "..bcppppppppcb..",
    ".sbccccccccccb..",
    "..bbbbbbbbbbbb..",
    "................",
  ], { b: "#3b2414", c: "#8a5a2b", p: "#f4ead2", l: "#b9c6dc", s: "#cfd3da", r: "#d0453a" }, s);

  const ICON_LOCK = (shut) => `<svg viewBox="0 0 16 16" width="18" height="18" shape-rendering="crispEdges" aria-hidden="true" fill="currentColor"><rect x="5" y="1" width="6" height="1"/><rect x="4" y="2" width="2" height="${shut ? 5 : 2}"/><rect x="10" y="2" width="2" height="5"/><path fill-rule="evenodd" d="M3 7h10v8H3zM7 9v4h2V9z"/></svg>`;
  const ICON_TALK = `<svg viewBox="0 0 16 16" width="18" height="18" shape-rendering="crispEdges" aria-hidden="true" fill="currentColor"><rect x="2" y="3" width="12" height="1"/><rect x="1" y="4" width="1" height="6"/><rect x="14" y="4" width="1" height="6"/><rect x="2" y="10" width="5" height="1"/><rect x="9" y="10" width="5" height="1"/><rect x="5" y="11" width="2" height="1"/><rect x="4" y="12" width="2" height="1"/><rect x="4" y="6" width="2" height="2"/><rect x="7" y="6" width="2" height="2"/><rect x="10" y="6" width="2" height="2"/></svg>`;
  const ICON_WORLD_CHAT = `<svg viewBox="0 0 16 16" width="18" height="18" shape-rendering="crispEdges" aria-hidden="true" fill="currentColor"><rect x="1" y="1" width="9" height="1"/><rect x="0" y="2" width="1" height="5"/><rect x="10" y="2" width="1" height="2"/><rect x="1" y="7" width="3" height="1"/><rect x="2" y="8" width="1" height="1"/><rect x="5" y="5" width="9" height="1"/><rect x="4" y="6" width="1" height="5"/><rect x="14" y="6" width="1" height="5"/><rect x="5" y="11" width="6" height="1"/><rect x="11" y="11" width="3" height="1"/><rect x="12" y="12" width="1" height="1"/><rect x="13" y="13" width="1" height="1"/><rect x="6" y="8" width="2" height="1"/><rect x="9" y="8" width="2" height="1"/><rect x="12" y="8" width="1" height="1"/></svg>`;
  const ICON_CAMERA = `<svg viewBox="0 0 16 16" width="16" height="16" shape-rendering="crispEdges" aria-hidden="true" fill="currentColor"><rect x="5" y="2" width="6" height="2"/><rect x="1" y="4" width="14" height="10"/><rect x="5" y="6" width="6" height="6" fill="#2e140a"/><rect x="6" y="7" width="4" height="4" fill="#f6e7c8"/><rect x="7" y="8" width="2" height="2" fill="#2e140a"/><rect x="12" y="5" width="2" height="1" fill="#ffd27a"/></svg>`;
  const ICON_EXIT = `<svg viewBox="0 0 16 16" width="18" height="18" shape-rendering="crispEdges" aria-hidden="true" fill="currentColor"><rect x="2" y="1" width="8" height="1"/><rect x="2" y="2" width="1" height="12"/><rect x="2" y="14" width="8" height="1"/><rect x="9" y="2" width="1" height="3"/><rect x="9" y="11" width="1" height="3"/><rect x="6" y="7" width="7" height="2"/><rect x="11" y="5" width="1" height="6"/><rect x="12" y="6" width="1" height="4"/><rect x="13" y="7" width="1" height="2"/></svg>`;

  const ICON_CHEVRON_UP = `<svg viewBox="0 0 16 16" width="16" height="16" shape-rendering="crispEdges" aria-hidden="true" fill="currentColor"><rect x="7" y="4" width="2" height="2"/><rect x="5" y="6" width="2" height="2"/><rect x="9" y="6" width="2" height="2"/><rect x="3" y="8" width="2" height="2"/><rect x="11" y="8" width="2" height="2"/><rect x="1" y="10" width="2" height="2"/><rect x="13" y="10" width="2" height="2"/></svg>`;
  const ICON_CHEVRON_DOWN = `<svg viewBox="0 0 16 16" width="14" height="14" shape-rendering="crispEdges" aria-hidden="true" fill="currentColor"><rect x="1" y="4" width="2" height="2"/><rect x="13" y="4" width="2" height="2"/><rect x="3" y="6" width="2" height="2"/><rect x="11" y="6" width="2" height="2"/><rect x="5" y="8" width="2" height="2"/><rect x="9" y="8" width="2" height="2"/><rect x="7" y="10" width="2" height="2"/></svg>`;

  const nbStyle = document.createElement("style");
  nbStyle.textContent = `
    /* Larry's menu, chalked on the board that stands on the bar. */
    #pc-menu { position: fixed; inset: 0; z-index: 60; display: none; align-items: center; justify-content: center; padding: 14px; background: rgba(12,8,6,0.55); }
    #pc-menu.open { display: flex; }
    #pc-menu .m-board { position: relative; width: min(760px, 100%); max-height: calc(100dvh - 28px); display: flex; flex-direction: column; box-sizing: border-box;
      background: radial-gradient(120% 90% at 30% 20%, #2f4640, #21322e 60%, #1b2926); color: #f4f0de; border: 12px solid #a56b35; border-radius: 6px;
      box-shadow: inset 0 0 0 2px #14201d, inset 0 0 26px rgba(0,0,0,0.45), 0 0 0 3px #2e1a0c, 0 18px 50px rgba(0,0,0,0.55); font-family: "Chalkboard SE", "Chalkduster", "Comic Sans MS", "Segoe Print", cursive; }
    #pc-menu .m-head { text-align: center; padding: 14px 44px 8px; border-bottom: 2px dashed rgba(244,240,222,0.35); margin: 0 18px; }
    #pc-menu .m-head b { display: block; font-size: 1.5rem; letter-spacing: 0.04em; color: #ffd98a; }
    #pc-menu .m-head span { font-size: 0.84rem; color: #cfe0d6; }
    #pc-menu .m-close { position: absolute; top: 6px; right: 8px; width: 40px; height: 40px; background: none; border: 0; color: #f4f0de; font-size: 1.6rem; line-height: 1; cursor: pointer; }
    #pc-menu .m-close:focus-visible { outline: 2px solid #ffd98a; }
    #pc-menu .m-list { min-height: 0; overflow-y: auto; padding: 10px 20px 14px; columns: 2; column-gap: 30px; }
    #pc-menu .m-kind { break-inside: avoid; margin-bottom: 12px; }
    #pc-menu .m-kind h3 { margin: 0 0 3px; font-size: 1rem; font-weight: 700; color: #f2a79a; }
    #pc-menu .m-row { margin: 0 -6px; }
    #pc-menu .m-drink { display: flex; align-items: center; gap: 7px; box-sizing: border-box; width: 100%; padding: 1px 5px; font-size: 0.86rem; line-height: 1.55; text-align: left; }
    #pc-menu button.m-drink { font-family: inherit; color: inherit; background: none; border: 1px solid transparent; border-radius: 5px; cursor: pointer; }
    #pc-menu button.m-drink:hover { background: rgba(255,217,138,0.16); border-color: rgba(255,217,138,0.6); }
    #pc-menu button.m-drink:active { background: rgba(255,217,138,0.3); }
    #pc-menu button:focus-visible { outline: 2px solid #ffd98a; }
    #pc-menu button[aria-disabled="true"] { opacity: 0.42; cursor: default; background: none; border-color: transparent; }
    /* The drinks they're carrying, each with a button to drink one (on the board and in the notebook). */
    .wb-own { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; font-size: 0.82rem; }
    .wb-own button { display: inline-flex; align-items: center; gap: 6px; padding: 5px 10px; font: inherit; border-radius: 6px; cursor: pointer; }
    .wb-own img { width: 18px; height: 18px; image-rendering: pixelated; }
    .wb-own button[aria-disabled="true"] { opacity: 0.45; cursor: default; }
    #pc-menu .m-own { flex: none; margin: 0 18px; padding: 8px 0; border-top: 2px dashed rgba(244,240,222,0.35); max-height: 30%; overflow-y: auto; }
    #pc-menu .m-own:empty { display: none; }
    #pc-menu .m-own .wb-own { justify-content: center; }
    #pc-menu .wb-own button { color: #ffd98a; background: rgba(255,217,138,0.1); border: 1px solid rgba(255,217,138,0.5); }
    #pc-menu .wb-own button:hover { background: rgba(255,217,138,0.24); }
    #pc-notebook .wb-own { margin-top: 6px; }
    #pc-notebook .wb-own button { color: #3a3326; background: #fff6dc; border: 1px solid #b99b5e; }
    #pc-notebook .wb-own button:hover { background: #ffe9ad; }
    #pc-menu .m-board.busy button { cursor: progress; }
    #pc-menu .m-drink img { width: 20px; height: 20px; image-rendering: pixelated; flex: none; }
    #pc-menu .m-drink i { flex: 1; min-width: 10px; border-bottom: 2px dotted rgba(244,240,222,0.3); transform: translateY(3px); }
    #pc-menu .m-drink em { font-style: normal; color: #ffd98a; }
    #pc-menu .m-foot { padding: 8px 18px 12px; text-align: center; font-size: 0.82rem; color: #cfe0d6; border-top: 2px dashed rgba(244,240,222,0.35); margin: 0 18px; min-height: 2.6em; flex: none; }
    #pc-menu .m-foot.ok { color: #ffd98a; font-size: 0.92rem; }
    #pc-menu .m-foot.no { color: #f2a79a; font-size: 0.92rem; }
    #pc-notebook .wb-own + .wb-own { margin-top: 8px; }
    /* Harry's price board: everything he sells, hung on a slatted wall like the one behind him. */
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) { position: fixed; inset: 0; z-index: 60; display: none; align-items: center; justify-content: center; padding: 14px; background: rgba(12,8,6,0.55); }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction).open { display: flex; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-board { position: relative; width: min(860px, 100%); max-height: calc(100dvh - 28px); display: flex; flex-direction: column; box-sizing: border-box; color: #f6ead2;
      background: repeating-linear-gradient(180deg, #6b4427 0 30px, #4b2d18 30px 33px, #7a5030 33px 34px); border: 12px solid #3a2213; border-radius: 6px;
      box-shadow: 0 0 0 3px #1d100a, inset 0 0 30px rgba(0,0,0,0.5), 0 18px 50px rgba(0,0,0,0.55); font: 0.86rem/1.35 Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-head { flex: none; margin: 10px 52px 6px; padding: 8px 14px; text-align: center; background: #8f2a1f; border: 3px solid #e9c26b; border-radius: 4px; box-shadow: 0 3px 0 rgba(0,0,0,0.4); }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-head b { display: block; font: 800 1.3rem Rockwell, "Rockwell Nova", "Roboto Slab", Georgia, serif; letter-spacing: 0.06em; color: #ffe2a0; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-head span { font-size: 0.84rem; color: #ffeccc; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-close { position: absolute; top: 6px; right: 6px; width: 40px; height: 40px; background: none; border: 0; color: #f6ead2; font-size: 1.6rem; line-height: 1; cursor: pointer; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-list { min-height: 0; overflow-y: auto; padding: 4px 16px 10px; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) h3 { margin: 10px 0 6px; font: 800 0.95rem Rockwell, "Rockwell Nova", "Roboto Slab", Georgia, serif; letter-spacing: 0.04em; color: #ffd98a; text-shadow: 0 1px 0 #1d100a; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-item { display: flex; align-items: center; gap: 10px; box-sizing: border-box; min-width: 0; width: 100%; padding: 7px 9px; font: inherit; color: inherit; text-align: left;
      background: rgba(28,16,9,0.78); border: 1px solid #1d100a; border-left: 4px solid var(--rar, #409cff); border-radius: 5px; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) button.g-item { cursor: pointer; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) button.g-item:hover { background: rgba(58,34,18,0.92); border-color: #e9c26b; border-left-color: var(--rar, #409cff); }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) button:focus-visible { outline: 2px solid #ffd98a; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) button.g-item[aria-disabled="true"] { cursor: default; background: rgba(28,16,9,0.6); border-color: #1d100a; border-left-color: var(--rar, #409cff); }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) button.g-item[aria-disabled="true"] > * { opacity: 0.5; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-item.got { background: rgba(40,58,34,0.88); }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-item img { flex: none; width: 48px; height: 48px; image-rendering: pixelated; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-what { flex: 1; min-width: 0; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-what b { display: block; line-height: 1.2; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-what span { display: block; font-size: 0.76rem; color: #d9c6a4; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-what .rl { color: var(--rar, #409cff); font-weight: 700; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-price { flex: none; display: inline-flex; align-items: center; gap: 4px; font-weight: 800; color: #ffd98a; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-use { flex: none; padding: 7px 10px; font: 700 0.78rem Inter, sans-serif; color: #1f2a16; background: #cfe3a6; border: 1px solid #1d100a; border-radius: 5px; cursor: pointer; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-use.on { color: #f6ead2; background: #4b5f3a; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-use[aria-disabled="true"] { opacity: 0.5; cursor: default; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-does { flex: none; display: flex; flex-direction: column; gap: 5px; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-does .g-use { width: 100%; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-sell { display: inline-flex; align-items: center; justify-content: center; gap: 4px; color: #2b1a08; background: #f0c869; white-space: nowrap; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-sell.sure { color: #fff3dc; background: #a8321f; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-board.busy button { cursor: progress; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-foot { flex: none; min-height: 2.6em; margin: 0 16px; padding: 8px 0 10px; text-align: center; border-top: 2px solid rgba(29,16,10,0.7); }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-foot.ok { color: #ffd98a; font-size: 0.94rem; }
    :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-foot.no { color: #ffb7a8; font-size: 0.94rem; }
    @media (max-width: 820px) { :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
    @media (max-width: 560px) { :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-grid { grid-template-columns: 1fr; } :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-board { border-width: 8px; } :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-use { padding: 11px 14px; } :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-head { margin: 8px 46px 4px; } :is(#pc-guns, #pc-cars, #pc-grocer, #pc-auction) .g-head b { font-size: 1.05rem; } }
    /* Dave's: the same board on fresh asphalt, with a yellow line round it. */
    #pc-cars .g-board { background: repeating-linear-gradient(180deg, #3b4048 0 58px, #363b43 58px 60px); border-color: #20242a; box-shadow: 0 0 0 3px #14171b, inset 0 0 0 3px #f2c33c, inset 0 0 40px rgba(0,0,0,0.45), 0 18px 50px rgba(0,0,0,0.55); }
    #pc-cars .g-head { background: #1f6f8f; border-color: #f2c33c; }
    #pc-cars h3 { color: #f8d568; }
    #pc-cars .g-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    #pc-cars .g-item { background: rgba(20,23,28,0.8); border-color: #14171b; border-left-color: #f2c33c; }
    #pc-cars button.g-item:hover { background: rgba(38,58,70,0.94); border-color: #f2c33c; }
    #pc-cars .g-item.got { background: rgba(30,66,62,0.9); }
    #pc-cars .g-item img { width: 84px; height: 50px; }
    #pc-cars .g-what span { color: #cfd6dd; }
    @media (max-width: 640px) { #pc-cars .g-grid { grid-template-columns: 1fr; } }
    /* Gwen's: painted green, under a striped awning. */
    #pc-grocer .g-board { background: repeating-linear-gradient(180deg, #41603f 0 34px, #375236 34px 36px); border-color: #6b4427; box-shadow: 0 0 0 3px #1d120a, inset 0 0 40px rgba(0,0,0,0.35), 0 18px 50px rgba(0,0,0,0.55); }
    #pc-grocer .g-head { color: #4a2417; background: repeating-linear-gradient(90deg, #f7efdc 0 26px, #e9b8a6 26px 52px); border-color: #a83e30; }
    #pc-grocer .g-head b { color: #7c2418; }
    #pc-grocer .g-head span { color: #4a2417; font-weight: 600; }
    #pc-grocer h3 { color: #f6dc9a; }
    #pc-grocer .g-item { background: rgba(22,34,21,0.8); border-color: #17240f; border-left-color: #e9b44c; }
    #pc-grocer button.g-item:hover { background: rgba(48,74,44,0.95); border-color: #e9b44c; }
    #pc-grocer .g-item img { width: 40px; height: 40px; }
    #pc-grocer .g-what span { color: #d3dfc4; }
    #pc-grocer .g-own { flex: none; margin: 0 16px; padding: 8px 0; border-top: 2px solid rgba(23,36,15,0.7); max-height: 26%; overflow-y: auto; }
    #pc-grocer .g-own:empty { display: none; }
    #pc-grocer .wb-own { justify-content: center; }
    #pc-grocer .wb-own button { color: #f6dc9a; background: rgba(246,220,154,0.12); border: 1px solid rgba(246,220,154,0.5); }
    #pc-grocer .wb-own button:hover { background: rgba(246,220,154,0.26); }
    /* Abe's: plum velvet and gold. */
    #pc-auction .g-board { background: repeating-linear-gradient(90deg, #4a1f3a 0 46px, #431b34 46px 92px); border-color: #5b3a22; box-shadow: 0 0 0 3px #1d0c14, inset 0 0 0 2px #d8ab4c, inset 0 0 40px rgba(0,0,0,0.4), 0 18px 50px rgba(0,0,0,0.55); }
    #pc-auction .g-head { background: #2c1022; border-color: #d8ab4c; }
    #pc-auction .g-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    #pc-auction .g-item { flex-wrap: wrap; background: rgba(26,10,20,0.8); border-color: #1d0c14; border-left-color: var(--rar, #409cff); }
    #pc-auction .g-item img { width: 44px; height: 44px; }
    #pc-auction button.g-item:hover { background: rgba(84,38,66,0.95); border-color: #d8ab4c; border-left-color: var(--rar, #409cff); }
    #pc-auction .g-what span { color: #dcc6d2; }
    #pc-auction .g-what .g-price { display: inline-flex; font-size: 0.95rem; color: #ffd98a; }
    #pc-auction .g-item.on { outline: 2px solid #ffd98a; }
    #pc-auction .a-tabs { flex: none; display: flex; flex-wrap: wrap; justify-content: center; gap: 6px; margin: 2px 16px 6px; }
    #pc-auction .a-tabs button, #pc-auction .a-chips button { min-height: 34px; padding: 6px 12px; font: 700 0.84rem Inter, sans-serif; color: #f6ead2; background: rgba(26,10,20,0.6); border: 1px solid #8a6a3a; border-radius: 6px; cursor: pointer; }
    #pc-auction .a-tabs button[aria-selected="true"], #pc-auction .a-chips button[aria-pressed="true"] { color: #2c1022; background: #ffd98a; border-color: #ffd98a; }
    #pc-auction .a-bid { flex: 1 1 100%; display: flex; align-items: center; justify-content: flex-end; gap: 6px; font-size: 0.8rem; }
    #pc-auction .a-bid .a-how { flex: 1; min-width: 0; color: #ffd98a; }
    #pc-auction input, #pc-auction select { box-sizing: border-box; min-height: 36px; padding: 5px 8px; font: 600 0.94rem Inter, sans-serif; color: #2c1022; background: #fff6dc; border: 1px solid #1d0c14; border-radius: 5px; }
    #pc-auction input { width: 92px; }
    #pc-auction .a-form { display: grid; gap: 10px; margin: 10px 0 4px; padding: 12px; background: rgba(26,10,20,0.72); border: 1px solid #8a6a3a; border-radius: 6px; }
    #pc-auction .a-row { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
    #pc-auction .a-row > label { flex: 0 0 128px; font-weight: 700; color: #ffd98a; }
    #pc-auction .a-chips { display: flex; flex-wrap: wrap; gap: 6px; }
    #pc-auction .a-sum { color: #f3e2ea; }
    #pc-auction .a-go { justify-self: start; min-height: 40px; padding: 8px 18px; font: 800 0.95rem Inter, sans-serif; color: #2b1a08; background: #f0c869; border: 1px solid #1d0c14; border-radius: 6px; cursor: pointer; }
    #pc-auction .a-note { margin: 8px 2px; color: #dcc6d2; }
    @media (max-width: 640px) { #pc-auction .g-grid { grid-template-columns: 1fr; } #pc-auction .a-row > label { flex-basis: 100%; } #pc-auction input, #pc-auction select { font-size: 16px; min-height: 40px; } }
    /* The bank's board: brass on green, like the front of its counter. */
    #pc-bank { position: fixed; inset: 0; z-index: 60; display: none; align-items: center; justify-content: center; padding: 14px; background: rgba(10,14,12,0.55); }
    #pc-bank.open { display: flex; }
    #pc-bank .b-board { position: relative; width: min(640px, 100%); max-height: calc(100dvh - 28px); display: flex; flex-direction: column; box-sizing: border-box; color: #f3ecd8;
      background: #17402f; border: 10px solid #5b3a22; border-radius: 6px; box-shadow: 0 0 0 3px #1d120a, inset 0 0 0 2px #d8ab4c, 0 18px 50px rgba(0,0,0,0.55);
      font: 0.9rem/1.4 Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; }
    #pc-bank .b-head { flex: none; padding: 14px 52px 10px; text-align: center; }
    #pc-bank .b-head b { display: block; font: 800 1.35rem Rockwell, "Rockwell Nova", "Roboto Slab", Georgia, serif; letter-spacing: 0.08em; color: #f2cf7a; }
    #pc-bank .b-head span { color: #d9e6d6; }
    #pc-bank .b-close { position: absolute; top: 6px; right: 6px; width: 40px; height: 40px; background: none; border: 0; color: #f3ecd8; font-size: 1.6rem; line-height: 1; cursor: pointer; }
    #pc-bank .b-body { min-height: 0; overflow-y: auto; padding: 2px 16px 8px; }
    #pc-bank .b-two { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
    #pc-bank .b-card { display: flex; flex-direction: column; box-sizing: border-box; min-width: 0; padding: 12px 14px 14px; color: #2c2417; background: #f6edd3; border: 1px solid #0d2a1e; border-radius: 4px; }
    #pc-bank h3 { margin: 0; font: 800 0.95rem Rockwell, "Rockwell Nova", "Roboto Slab", Georgia, serif; color: #17402f; }
    #pc-bank .b-sum { margin: 2px 0; font: 800 1.7rem/1.2 Rockwell, "Rockwell Nova", "Roboto Slab", Georgia, serif; font-variant-numeric: tabular-nums; }
    #pc-bank .b-sum small { font-size: 0.85rem; font-weight: 700; }
    #pc-bank .b-why { flex: 1; margin: 0 0 10px; font-size: 0.82rem; color: #5d5038; }
    #pc-bank .b-why.late { color: #a3271a; font-weight: 700; }
    #pc-bank input { box-sizing: border-box; width: 100%; height: 40px; padding: 0 10px; font: 700 1rem Inter, sans-serif; color: #2c2417; background: #fffaf0; border: 1px solid #a28f63; border-radius: 4px; }
    #pc-bank .b-btns { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; margin-top: 6px; }
    #pc-bank .b-btns button { min-height: 40px; padding: 6px 8px; font: 700 0.84rem Inter, sans-serif; color: #fdf6e0; background: #1f5a41; border: 1px solid #0d2a1e; border-radius: 4px; cursor: pointer; }
    #pc-bank .b-btns button:hover { background: #2a7254; }
    #pc-bank .b-btns button.alt { color: #2c2417; background: #e5cf96; }
    #pc-bank .b-btns button.alt:hover { background: #efdcaa; }
    #pc-bank .b-btns button.wide { grid-column: 1 / -1; }
    #pc-bank .b-btns button[aria-disabled="true"] { opacity: 0.45; cursor: default; }
    #pc-bank button:focus-visible, #pc-bank input:focus-visible { outline: 2px solid #f2cf7a; outline-offset: 1px; }
    #pc-bank .b-book { margin-top: 12px; padding: 10px 14px; color: #2c2417; background: #f6edd3; border: 1px solid #0d2a1e; border-radius: 4px; }
    #pc-bank .b-book table { width: 100%; border-collapse: collapse; font-size: 0.84rem; }
    #pc-bank .b-book td { padding: 3px 0; border-top: 1px solid #ddcfa6; }
    #pc-bank .b-book td:last-child { text-align: right; font-weight: 700; font-variant-numeric: tabular-nums; }
    #pc-bank .b-book tr:first-child td { border-top: 0; }
    #pc-bank .b-board.busy button { cursor: progress; }
    #pc-bank .b-foot { flex: none; min-height: 2.8em; margin: 0 16px; padding: 8px 0 10px; text-align: center; }
    #pc-bank .b-foot.ok { color: #f2cf7a; }
    #pc-bank .b-foot.no { color: #ffb7a8; }
    @media (max-width: 560px) { #pc-bank .b-two { grid-template-columns: 1fr; } #pc-bank .b-board { border-width: 7px; } #pc-bank .b-body { padding: 2px 10px 8px; } #pc-bank .b-head { padding: 10px 46px 8px; } #pc-bank .b-sum { font-size: 1.45rem; } }
    /* The casinos' games: gold on burgundy, with a green felt table in the middle. */
    #pc-casino { position: fixed; inset: 0; z-index: 60; display: none; align-items: center; justify-content: center; padding: 14px; background: rgba(14,6,10,0.55); }
    #pc-casino.open { display: flex; }
    #pc-casino .c-board { position: relative; width: min(720px, 100%); max-height: calc(100dvh - 28px); display: flex; flex-direction: column; box-sizing: border-box; color: #fbeccb;
      background: #5a1626; border: 10px solid #c9973a; border-radius: 6px; box-shadow: 0 0 0 3px #2b0a12, inset 0 0 0 2px #2b0a12, 0 18px 50px rgba(0,0,0,0.55); font: 0.88rem/1.4 Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; }
    #pc-casino .c-head { flex: none; padding: 12px 52px 8px; text-align: center; }
    #pc-casino .c-head b { display: block; font: 800 1.35rem Rockwell, "Rockwell Nova", "Roboto Slab", Georgia, serif; letter-spacing: 0.07em; color: #ffd873; }
    #pc-casino .c-close { position: absolute; top: 6px; right: 6px; width: 40px; height: 40px; background: none; border: 0; color: #fbeccb; font-size: 1.6rem; line-height: 1; cursor: pointer; }
    #pc-casino button { font-family: inherit; cursor: pointer; }
    #pc-casino button:focus-visible, #pc-casino input:focus-visible { outline: 2px solid #ffd873; outline-offset: 1px; }
    #pc-casino .c-tabs { flex: none; display: flex; gap: 4px; padding: 0 14px; overflow-x: auto; scrollbar-width: none; }
    #pc-casino .c-tabs button { flex: 1 0 auto; min-height: 38px; padding: 6px 10px; font-size: 0.82rem; font-weight: 700; color: #f3d9a4; background: #3d0d19; border: 1px solid #2b0a12; border-bottom: 0; border-radius: 6px 6px 0 0; }
    #pc-casino .c-tabs button[aria-pressed="true"] { color: #fff6df; background: #14533a; }
    #pc-casino .c-body { min-height: 0; overflow-y: auto; margin: 0 14px; padding: 14px; background: #14533a; border: 1px solid #2b0a12; border-radius: 0 0 6px 6px; }
    #pc-casino .c-stage { display: flex; align-items: center; justify-content: center; gap: 22px; min-height: 112px; margin-bottom: 12px; }
    #pc-casino .c-came { font-size: 1.15rem; font-weight: 800; font-variant-numeric: tabular-nums; color: #cfe3d4; white-space: nowrap; }
    #pc-casino .c-came.up { color: #ffd873; }
    #pc-casino .c-reels { display: flex; gap: 6px; padding: 10px; background: #c9973a; border: 2px solid #2b0a12; border-radius: 8px; }
    #pc-casino .c-reel { display: grid; place-items: center; width: 76px; height: 76px; background: #fdf6e3; border: 2px solid #2b0a12; border-radius: 4px; }
    #pc-casino .c-pocket { display: grid; place-items: center; width: 92px; height: 92px; font-size: 2.2rem; font-weight: 800; color: #fff; background: #0d3a28; border: 6px solid #c9973a; border-radius: 50%; font-variant-numeric: tabular-nums; }
    #pc-casino .red { --pk: #b5202c; } #pc-casino .black { --pk: #1d1d20; } #pc-casino .green { --pk: #1d8a4e; }
    #pc-casino .c-pocket.red, #pc-casino .c-pocket.black, #pc-casino .c-pocket.green { background: var(--pk); }
    #pc-casino .c-throws { display: flex; flex-wrap: wrap; align-items: center; justify-content: center; gap: 8px 14px; }
    #pc-casino .c-throws > span { display: inline-flex; align-items: center; gap: 5px; }
    #pc-casino .c-throws em { min-width: 1.3em; font-style: normal; font-weight: 800; }
    #pc-casino .c-die { display: grid; grid-template: repeat(3, 1fr) / repeat(3, 1fr); width: 42px; height: 42px; padding: 6px; box-sizing: border-box; background: #fdf6e3; border: 1px solid #2b0a12; border-radius: 7px; }
    #pc-casino .c-die i { place-self: center; width: 7px; height: 7px; background: #7d1424; border-radius: 50%; }
    #pc-casino .d1 i { grid-area: 2 / 2; }
    #pc-casino .d2 i:nth-child(1), #pc-casino .d3 i:nth-child(1), #pc-casino .d4 i:nth-child(1), #pc-casino .d5 i:nth-child(1), #pc-casino .d6 i:nth-child(1) { grid-area: 1 / 1; }
    #pc-casino .d2 i:nth-child(2), #pc-casino .d3 i:nth-child(2), #pc-casino .d4 i:nth-child(2), #pc-casino .d5 i:nth-child(2), #pc-casino .d6 i:nth-child(2) { grid-area: 3 / 3; }
    #pc-casino .d3 i:nth-child(3), #pc-casino .d5 i:nth-child(5) { grid-area: 2 / 2; }
    #pc-casino .d4 i:nth-child(3), #pc-casino .d5 i:nth-child(3), #pc-casino .d6 i:nth-child(3) { grid-area: 1 / 3; }
    #pc-casino .d4 i:nth-child(4), #pc-casino .d5 i:nth-child(4), #pc-casino .d6 i:nth-child(4) { grid-area: 3 / 1; }
    #pc-casino .d6 i:nth-child(5) { grid-area: 2 / 1; } #pc-casino .d6 i:nth-child(6) { grid-area: 2 / 3; }
    #pc-casino .c-wheel { position: relative; width: 132px; height: 132px; }
    #pc-casino .c-wheel .disc { position: absolute; inset: 0; border: 5px solid #c9973a; border-radius: 50%; }
    #pc-casino .c-wheel::after { content: ""; position: absolute; left: 50%; top: -5px; transform: translateX(-50%); border: 9px solid transparent; border-top: 16px solid #fff6df; }
    #pc-casino .c-wheel b { position: absolute; inset: 40px; display: grid; place-items: center; font-size: 0.95rem; color: #fff6df; background: #3d0d19; border: 3px solid #c9973a; border-radius: 50%; }
    #pc-casino .c-felt { max-width: 46em; text-align: center; color: #e3f0e2; }
    #pc-casino .c-hand { display: flex; align-items: center; gap: 12px; margin: 4px 0; text-align: left; }
    #pc-casino .c-hand > span { flex: none; width: 116px; font-weight: 700; overflow-wrap: anywhere; }
    #pc-casino .c-hand > div { display: flex; flex-wrap: wrap; gap: 5px; }
    #pc-casino .c-card { display: flex; flex-direction: column; align-items: center; justify-content: center; width: 42px; height: 58px; line-height: 1.05; color: #1d1d20; background: #fffaf0; border: 1px solid #2b0a12; border-radius: 5px; }
    #pc-casino .c-card b { font-size: 1.05rem; } #pc-casino .c-card i { font-style: normal; font-size: 1.25rem; }
    #pc-casino .c-card.red { color: #b5202c; }
    #pc-casino .c-card.back { background: repeating-linear-gradient(45deg, #7d1424 0 5px, #9c2a3a 5px 10px); border: 3px solid #fffaf0; box-shadow: 0 0 0 1px #2b0a12; box-sizing: border-box; }
    #pc-casino .c-sides { display: grid; grid-template-columns: repeat(6, 1fr); gap: 5px; margin-bottom: 5px; }
    #pc-casino .c-sides.three { grid-template-columns: repeat(3, 1fr); } #pc-casino .c-sides.two { grid-template-columns: repeat(2, 1fr); } #pc-casino .c-sides.wheel { grid-template-columns: repeat(4, 1fr); }
    #pc-casino #c-picks button { min-height: 38px; padding: 4px 6px; font-size: 0.85rem; font-weight: 700; color: #fff6df; background: var(--pk, #0d3a28); border: 1px solid rgba(255,246,223,0.35); border-radius: 4px; }
    #pc-casino #c-picks button small { display: block; font-weight: 500; font-size: 0.76rem; color: #d3e4d2; }
    #pc-casino #c-picks button i { display: inline-block; width: 11px; height: 11px; margin-right: 6px; border: 1px solid #2b0a12; border-radius: 50%; }
    #pc-casino #c-picks button:hover { border-color: #ffd873; }
    #pc-casino #c-picks button[aria-pressed="true"] { border-color: #ffd873; box-shadow: 0 0 0 2px #ffd873; }
    #pc-casino .c-nums { display: flex; gap: 4px; }
    #pc-casino .c-nums .z { display: grid; gap: 4px; width: 44px; }
    #pc-casino .c-nums .n { flex: 1; display: grid; grid-template-columns: repeat(12, 1fr); gap: 4px; }
    #pc-casino #c-picks .c-nums button { min-height: 32px; padding: 2px 0; font-variant-numeric: tabular-nums; }
    #pc-casino .c-stake { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-top: 12px; }
    #pc-casino .c-stake label { font-weight: 700; }
    #pc-casino input { box-sizing: border-box; width: 118px; height: 42px; padding: 0 10px; font: 700 1.05rem Inter, sans-serif; color: #2c1a10; background: #fffaf0; border: 1px solid #2b0a12; border-radius: 4px; }
    #pc-casino .c-money { display: flex; }
    #pc-casino .c-money button { display: inline-flex; align-items: center; gap: 5px; min-height: 42px; padding: 4px 11px; font-weight: 700; color: #e3f0e2; background: #0d3a28; border: 1px solid #2b0a12; }
    #pc-casino .c-money button:first-child { border-radius: 4px 0 0 4px; } #pc-casino .c-money button:last-child { border-radius: 0 4px 4px 0; border-left: 0; }
    #pc-casino .c-money button[aria-pressed="true"] { color: #2c1a10; background: #f3dca6; }
    #pc-casino .c-chips { display: flex; flex-wrap: wrap; gap: 5px; }
    #pc-casino .c-chips button { min-width: 46px; height: 42px; padding: 0 5px; font-weight: 800; color: #fff6df; background: #7d1424; border: 3px dashed #f3dca6; border-radius: 21px; }
    #pc-casino .c-go { flex: 1 1 100%; display: flex; gap: 8px; }
    #pc-casino .c-go button { flex: 1; min-height: 46px; padding: 6px 10px; font-size: 0.95rem; font-weight: 800; color: #fff6df; background: #7d1424; border: 1px solid #2b0a12; border-radius: 5px; }
    #pc-casino .c-go button.main { color: #2c1a10; background: #ffd05c; }
    #pc-casino .c-go button:hover { filter: brightness(1.08); }
    #pc-casino button[aria-disabled="true"] { opacity: 0.5; cursor: default; filter: none !important; }
    #pc-casino .c-stake.dealt > :not(.c-go) { display: none; }
    #pc-casino .c-odds { margin-top: 12px; font-size: 0.82rem; color: #d3e4d2; }
    #pc-casino .c-pays { display: flex; flex-wrap: wrap; gap: 3px 16px; margin-bottom: 4px; }
    #pc-casino .c-pays span { display: inline-flex; align-items: center; gap: 5px; }
    #pc-casino .c-odds .edge { color: #fff6df; }
    #pc-casino .c-home { margin-top: 8px; padding: 8px 12px; font-weight: 700; color: #fff6df; background: #0d3a28; border: 1px solid rgba(255,246,223,0.35); border-radius: 5px; }
    #pc-casino .c-board.busy button { cursor: progress; }
    #pc-casino .c-foot { flex: none; min-height: 3.2em; margin: 0 16px; padding: 8px 0 10px; text-align: center; box-sizing: content-box; }
    #pc-casino .c-foot.ok { color: #ffd873; } #pc-casino .c-foot.no { color: #ffc0b3; }
    @media (max-width: 560px) { #pc-casino { padding: 6px; } #pc-casino .c-board { border-width: 6px; max-height: calc(100dvh - 12px); } #pc-casino .c-head { padding: 8px 46px 6px; } #pc-casino .c-head b { font-size: 1.05rem; } #pc-casino .c-tabs { padding: 0 6px; } #pc-casino .c-body { margin: 0 6px; padding: 10px; }
      #pc-casino .c-stage { min-height: 92px; gap: 14px; } #pc-casino .c-reel { width: 64px; height: 64px; } #pc-casino .c-sides { grid-template-columns: repeat(3, 1fr); } #pc-casino .c-sides.wheel { grid-template-columns: repeat(3, 1fr); } #pc-casino .c-nums .n { grid-template-columns: repeat(6, 1fr); } #pc-casino .c-hand > span { width: 84px; } #pc-casino .c-card { width: 36px; height: 50px; } }
    @media (max-width: 640px) { #pc-menu .m-list { columns: 1; } #pc-menu .m-board { border-width: 9px; } #pc-menu .m-drink { padding: 6px 5px; } .wb-own button { padding: 8px 12px; } }
    #pc-hud {
      position: fixed; top: 10px; left: 50%; transform: translateX(-50%); z-index: 45;
      display: none; align-items: center; gap: 12px; padding: 6px 8px 6px 10px;
      background: rgba(32, 33, 37, 0.92); border: 1px solid #525660; border-radius: 12px;
      box-shadow: 0 6px 20px rgba(0,0,0,0.45); color: #fafafa;
      font-family: Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    }
    #pc-hud.on { display: flex; }
    #pc-hud .who { display: flex; align-items: center; gap: 8px; background: none; border: 0; color: inherit; cursor: pointer; padding: 0; font: inherit; }
    #pc-hud .face.pic { width: 46px; height: 46px; position: relative; overflow: hidden; background: #17181b !important; border: 2px solid #61666f; box-sizing: border-box; }
    #pc-hud .face.pic img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; image-rendering: pixelated; }
    #pc-hud .ibtn.on { background: #3a3f4a; border-color: #b8bfcc; }
    #pc-hud button.face { position: relative; padding: 0; cursor: pointer; font: 800 0.95rem Inter, sans-serif; color: #1b1c1f; }
    #pc-hud .face .cam { position: absolute; inset: 0; display: grid; place-items: center; color: #f6e7c8;
      background: rgba(30, 12, 5, 0.55); opacity: 0; transition: opacity 120ms ease; border-radius: inherit; }
    #pc-hud .face:hover .cam, #pc-hud .face.snapping .cam { opacity: 1; }
    #pc-hud .face.snapping .cam svg { animation: pcSnap 0.7s ease infinite; }
    @keyframes pcSnap { 50% { transform: scale(0.85); } }
    #pc-hud .face.flash::after { content: ""; position: absolute; inset: 0; background: #fff; animation: pcFlash 0.45s ease-out forwards; border-radius: inherit; }
    @keyframes pcFlash { from { opacity: 0.95; } to { opacity: 0; } }
    #pc-hud .face { width: 30px; height: 30px; border-radius: 8px; display: grid; place-items: center; font-weight: 800; font-size: 0.95rem; color: #1b1c1f; }
    #pc-hud .nm { font-weight: 700; font-size: 0.85rem; line-height: 1.1; text-align: left; max-width: 140px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    #pc-hud .lv { font-size: 0.7rem; color: #c2c6ce; text-align: left; }
    #pc-hud .xp { display: flex; flex-direction: column; gap: 3px; min-width: 150px; }
    #pc-hud .xp .bar { height: 7px; border-radius: 4px; background: #17181b; border: 1px solid #454852; overflow: hidden; }
    #pc-hud .xp .bar i { display: block; height: 100%; background: linear-gradient(90deg, #6fd06a, #b6f06a); transition: width 400ms ease; }
    #pc-hud .xp .t { font-size: 0.68rem; color: #c2c6ce; white-space: nowrap; }
    #pc-hud .cur { display: flex; align-items: center; gap: 5px; font-weight: 700; font-size: 0.85rem; font-variant-numeric: tabular-nums; }
    #pc-hud .sep { width: 1px; align-self: stretch; background: #454852; }
    #pc-hud .nb-btn { background: #2a2c30; border: 1px solid #61666f; border-radius: 9px; padding: 3px 5px; cursor: pointer; display: grid; place-items: center; }
    #pc-hud .nb-btn:hover { background: #383b41; border-color: #8a8f9a; transform: translateY(-1px); }
    .pc-choose { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
    .pc-choice { text-align: left; padding: 14px; border-radius: 10px; border: 1px solid #525660; background: #1f2125; color: #fafafa; cursor: pointer; font: inherit; }
    .pc-choice:hover { border-color: #9aa0ab; background: #26282d; }
    .pc-choice b { display: block; font-size: 0.95rem; margin-bottom: 4px; }
    .pc-choice span { font-size: 0.76rem; color: #aab0ba; line-height: 1.4; }
    .pc-skip { background: none; border: 0; color: #9aa0ab; font: inherit; font-size: 0.76rem; cursor: pointer; text-decoration: underline; margin: 4px auto 0; display: block; }
    .pc-play-row { display: flex; align-items: center; gap: 10px; padding: 10px 12px; border: 1px solid #454852; border-radius: 10px; background: #1f2125; }
    .pc-play-row .nm { font-weight: 700; font-size: 0.88rem; }
    .pc-play-row .sub { font-size: 0.72rem; color: #aab0ba; }
    .pc-play-row .grow { flex: 1; min-width: 0; }
    .pc-play-row.yours { border-color: #7d8696; }
    .pc-tag { font-size: 0.62rem; font-weight: 700; color: #1b1c1f; background: #e8d27a; border-radius: 4px; padding: 1px 5px; margin-left: 6px; }

    /* The notebook: lined paper, a red margin, a spiral down the side and divider tabs. */
    #pc-notebook { position: fixed; inset: 0; z-index: 61; display: none; align-items: center; justify-content: center;
      background: rgba(24, 25, 28, 0.6); backdrop-filter: blur(4px); padding: 16px; }
    #pc-notebook.open { display: flex; }
    #pc-notebook .book { position: relative; width: min(640px, 100%); height: min(620px, calc(100vh - 40px)); display: flex;
      background: #6b4422; border-radius: 10px 14px 14px 10px; padding: 10px 10px 10px 26px;
      box-shadow: 0 24px 60px rgba(0,0,0,0.6), inset 0 0 0 2px #4a2d15; }
    #pc-notebook .book.wide { width: min(1040px, calc(100% - 50px)); height: min(760px, calc(100vh - 40px)); }
    #pc-notebook .rings { position: absolute; left: 8px; top: 26px; bottom: 26px; display: flex; flex-direction: column; justify-content: space-between; z-index: 2; }
    #pc-notebook .rings i { display: block; width: 26px; height: 9px; border-radius: 5px; background: linear-gradient(#e6e8ec, #8d929b); box-shadow: 0 1px 0 #2b2d31; }
    #pc-notebook .paper { position: relative; flex: 1; min-width: 0; display: flex; flex-direction: column; border-radius: 4px 8px 8px 4px;
      background-color: #f6efd9; color: #2b2a26;
      background-image: linear-gradient(90deg, transparent 46px, #e0867c 46px, #e0867c 48px, transparent 48px),
        repeating-linear-gradient(#f6efd9 0, #f6efd9 27px, #c8d4e6 27px, #c8d4e6 28px);
      font-family: "Segoe Print", "Bradley Hand", "Marker Felt", Inter, sans-serif; }
    #pc-notebook .tabs { position: absolute; right: -40px; top: 34px; display: flex; flex-direction: column; gap: 6px; z-index: 1; }
    #pc-notebook .tab { width: 44px; height: 84px; border: 0; border-radius: 0 8px 8px 0; cursor: pointer; writing-mode: vertical-rl;
      font: 700 0.74rem Inter, sans-serif; color: #2b2a26; padding: 0; box-shadow: 2px 2px 0 rgba(0,0,0,0.25); opacity: 0.82; }
    #pc-notebook .tab.on { opacity: 1; transform: translateX(4px); }
    #pc-notebook .tab[data-tab=inventory] { background: #f2c94c; }
    #pc-notebook .tab[data-tab=stats] { background: #8fd18a; }
    #pc-notebook .tab[data-tab=quests] { background: #8cc2f0; }
    #pc-notebook .tab[data-tab=map] { background: #e8a0c8; }
    #pc-notebook .head { display: flex; align-items: center; gap: 10px; padding: 14px 16px 6px 60px; }
    #pc-notebook .head h2 { margin: 0; font-size: 1.3rem; flex: 1; }
    #pc-notebook .head .close { border: 0; background: none; font-size: 1.5rem; cursor: pointer; color: #6b6458; line-height: 1; }
    #pc-notebook .body { flex: 1; overflow-y: auto; padding: 4px 22px 22px 60px; line-height: 28px; font-size: 0.95rem; }
    #pc-notebook .sec { font-weight: 700; font-size: 1.02rem; margin-top: 14px; color: #3a3326; }
    #pc-notebook .line { display: flex; justify-content: space-between; gap: 12px; border-bottom: 0; }
    #pc-notebook .line .k { color: #5c564b; text-transform: capitalize; }
    #pc-notebook .line .v { font-weight: 700; text-align: right; }
    #pc-notebook .muted { color: #8a8273; }
    #pc-notebook .pips { display: inline-flex; gap: 2px; vertical-align: middle; }
    #pc-notebook .pips i { width: 7px; height: 12px; background: #d9cfb6; border-radius: 1px; }
    #pc-notebook .pips i.f { background: #4f8f4a; }
    #pc-notebook .quest { display: flex; gap: 10px; align-items: flex-start; padding: 2px 0; }
    #pc-notebook .box { flex: 0 0 auto; width: 18px; height: 18px; margin-top: 5px; border: 2px solid #3a3326; border-radius: 3px; display: grid; place-items: center; font: 800 14px Inter, sans-serif; color: #2f7d32; }
    #pc-notebook .quest.done .t { text-decoration: line-through; color: #8a8273; }
    #pc-notebook .quest .t { font-weight: 700; }
    #pc-notebook .quest .d { font-size: 0.86rem; color: #5c564b; line-height: 22px; }
    #pc-notebook .quest .r { font-size: 0.76rem; color: #6b6458; line-height: 20px; display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
    #pc-notebook .qbar { display: inline-block; width: 90px; height: 7px; border: 1px solid #3a3326; border-radius: 3px; vertical-align: middle; overflow: hidden; }
    #pc-notebook .qbar i { display: block; height: 100%; background: #4f8f4a; }
    #pc-notebook .item { display: flex; justify-content: space-between; gap: 10px; }
    #pc-notebook .rar { font: 700 0.62rem Inter, sans-serif; text-transform: uppercase; padding: 1px 5px; border-radius: 3px; margin-right: 6px; color: #fff; }
    #pc-notebook .rar.common { background: #409cff; } #pc-notebook .rar.uncommon { background: #38da72; color: #0a2414; }
    #pc-notebook .rar.epic { background: #ba55ff; } #pc-notebook .rar.legendary { background: #ffe830; color: #1b1808; }
    #pc-notebook .purse { display: flex; gap: 22px; margin-top: 8px; }
    #pc-notebook .purse span { display: inline-flex; align-items: center; gap: 6px; }
    #pc-notebook .slots { display: grid; gap: 6px; margin: 6px 0 4px; }
    #pc-notebook .slots.gear { grid-template-columns: repeat(8, 56px); }
    #pc-notebook .slots.pack { grid-template-columns: repeat(5, 56px); }
    #pc-notebook .slot { position: relative; width: 56px; height: 56px; box-sizing: border-box; border-radius: 6px;
      background: linear-gradient(#8a6a48, #6e5236); border: 2px solid #4a3522;
      box-shadow: inset 0 3px 6px rgba(0,0,0,0.45), inset 0 -1px 0 rgba(255,235,200,0.18), 0 1px 0 rgba(255,255,255,0.5);
      display: flex; align-items: center; justify-content: center; line-height: 1; }
    #pc-notebook .slot.empty { opacity: 0.78; }
    #pc-notebook .slot.full { cursor: default; outline: none; }
    #pc-notebook .slot.full:hover, #pc-notebook .slot.full:focus { border-color: #f2d27a; }
    #pc-notebook .slot.common { box-shadow: inset 0 0 10px #409cff, 0 0 0 1px #2f7ad9; }
    #pc-notebook .slot.uncommon { box-shadow: inset 0 0 10px #38da72, 0 0 0 1px #259e50; }
    #pc-notebook .slot.epic { box-shadow: inset 0 0 10px #ba55ff, 0 0 0 1px #8a36d0; }
    #pc-notebook .slot.legendary { box-shadow: inset 0 0 12px #ffe830, 0 0 0 1px #d4b010; }
    #pc-notebook .slot img { width: 40px; height: 40px; image-rendering: pixelated; filter: drop-shadow(1px 2px 0 rgba(0,0,0,0.4)); }
    #pc-notebook .slot .ph { font: 700 1.2rem Inter, sans-serif; color: #f6efd9; }
    #pc-notebook .slot .qty { position: absolute; right: 3px; bottom: 2px; font: 800 0.72rem Inter, sans-serif; color: #fff;
      text-shadow: 1px 1px 0 #000, -1px 1px 0 #000, 1px -1px 0 #000, -1px -1px 0 #000; }
    #pc-notebook .slot .lbl { position: absolute; left: 0; right: 0; bottom: -15px; text-align: center; font: 600 0.6rem Inter, sans-serif; color: #5c564b; white-space: nowrap; }
    #pc-notebook .slot.empty .lbl { bottom: -15px; }
    #pc-notebook .slots.gear { margin-bottom: 20px; }
    #pc-notebook .slot .tip { display: none; position: absolute; left: 50%; bottom: calc(100% + 8px); transform: translateX(-50%); z-index: 5;
      min-width: 150px; max-width: 220px; background: #2b241b; color: #f6efd9; border: 1px solid #f2d27a; border-radius: 6px; padding: 7px 9px;
      font: 0.78rem/1.35 Inter, sans-serif; text-align: left; box-shadow: 0 4px 10px rgba(0,0,0,0.4); pointer-events: none; }
    #pc-notebook .slot .tip b { display: block; font-size: 0.85rem; margin-bottom: 2px; }
    #pc-notebook .slot .tip .tq { color: #d9c9a6; margin-left: 4px; }
    #pc-notebook .slot .tip .td { display: block; color: #d9c9a6; margin-top: 3px; }
    #pc-notebook .slot.full:hover .tip, #pc-notebook .slot.full:focus .tip { display: block; }
    #pc-notebook .slots.gear .tip { bottom: auto; top: calc(100% + 18px); }
    @media (max-width: 560px) {
      #pc-notebook .slots.gear, #pc-notebook .slots.pack { grid-template-columns: repeat(4, 56px); }
      #pc-notebook .slots.gear { row-gap: 20px; }
    }
    #pc-hud .chip { display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 10px; border-radius: 8px; cursor: pointer;
      font: 700 0.74rem Inter, sans-serif; border: 1px solid; white-space: nowrap; }
    #pc-hud .chip .dot { width: 8px; height: 8px; border-radius: 50%; }
    #pc-hud .chip.off { background: #3a2224; border-color: #a5484a; color: #ffd6d2; }
    #pc-hud .chip.off .dot { background: #ff5a4f; box-shadow: 0 0 0 3px rgba(255, 90, 79, 0.25); animation: pcPulse 1.6s ease infinite; }
    #pc-hud .chip.on { background: #1f3324; border-color: #4f8f4a; color: #cdf3c8; }
    #pc-hud .chip.on .dot { background: #6fd06a; }
    @keyframes pcPulse { 50% { box-shadow: 0 0 0 6px rgba(255, 90, 79, 0); } }
    #pc-hud .ibtn { width: 38px; height: 38px; background: #2a2c30; border: 1px solid #61666f; border-radius: 9px; cursor: pointer;
      display: grid; place-items: center; color: #e6e8ec; padding: 0; }
    #pc-hud .ibtn:hover { background: #383b41; border-color: #8a8f9a; transform: translateY(-1px); }
    #pc-hud .ibtn svg { display: block; }
    #pc-hud-pop { position: fixed; top: 68px; left: 50%; transform: translateX(-50%); z-index: 46; width: min(480px, calc(100vw - 24px));
      display: none; background: #2a2c30; border: 1px solid #a5484a; border-radius: 12px; padding: 14px 16px 12px; color: #fafafa;
      box-shadow: 0 18px 50px rgba(0,0,0,0.6); font-family: Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; }
    #pc-hud-pop.open { display: block; }
    #pc-hud-pop::before { content: ""; position: absolute; top: -7px; left: var(--arrow, 50%); width: 12px; height: 12px; background: #2a2c30;
      border-left: 1px solid #a5484a; border-top: 1px solid #a5484a; transform: translateX(-50%) rotate(45deg); }
    #pc-hud-pop h3 { margin: 0 0 6px; font-size: 0.95rem; display: flex; align-items: center; gap: 8px; }
    #pc-hud-pop h3 .dot { width: 9px; height: 9px; border-radius: 50%; background: #ff5a4f; }
    #pc-hud-pop .pc-note { font-size: 0.8rem; line-height: 1.45; color: #d4d7dd; margin: 6px 0; }
    #pc-hud-pop .at-copy-box { max-height: 110px; overflow: auto; font-size: 0.72rem; }
    #pc-notebook .body.map { padding: 0 14px 14px 60px; overflow: hidden; display: flex; }
    #pc-notebook .body.map iframe { flex: 1; width: 100%; border: 2px solid #3a3326; border-radius: 6px; background: #1c1d20; }

    /* The start screen: a page of its own, in front of everything. */
    #pc-start { position: fixed; inset: 0; z-index: 80; display: none; align-items: center; justify-content: center; overflow-y: auto;
      background: #101113; color: #fafafa; font-family: Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; padding: 24px; }
    #pc-start.open { display: flex; }
    #pc-start .bg { position: fixed; inset: -20px; background-size: cover; background-position: center; image-rendering: pixelated;
      filter: blur(3px) saturate(0.9) brightness(0.42); transform: scale(1.04); }
    #pc-start .shade { position: fixed; inset: 0; background: radial-gradient(ellipse at center, rgba(16,17,19,0.35) 0%, rgba(16,17,19,0.88) 75%); }
    #pc-start .wrap { position: relative; width: min(560px, 100%); display: flex; flex-direction: column; align-items: center; gap: 18px; margin: auto; }
    #pc-start .logo { text-align: center; }
    #pc-start .logo h1 { margin: 0; font-size: 3rem; letter-spacing: 0.02em; font-weight: 900; color: #f6efd9;
      text-shadow: 0 3px 0 #6b4422, 0 6px 0 #3b2414, 0 14px 30px rgba(0,0,0,0.6); }
    #pc-start .logo div { margin-top: 10px; color: #c9c2ad; font-size: 0.92rem; }
    #pc-start .panel { width: 100%; background: rgba(32, 33, 37, 0.94); border: 1px solid #525660; border-radius: 14px; padding: 20px;
      box-shadow: 0 24px 64px rgba(0,0,0,0.6); display: flex; flex-direction: column; gap: 12px; }
    #pc-start .panel h2 { margin: 0; font-size: 1.1rem; }
    #pc-start .big { display: flex; align-items: center; gap: 14px; width: 100%; text-align: left; padding: 14px 16px; border-radius: 11px;
      border: 1px solid #525660; background: #1f2125; color: #fafafa; cursor: pointer; font: inherit; }
    #pc-start .big:hover { border-color: #9aa0ab; background: #26282d; transform: translateY(-1px); }
    #pc-start .big.primary { background: #f6efd9; color: #2b2a26; border-color: #f6efd9; }
    #pc-start .big.primary:hover { background: #fff8e4; }
    #pc-start .big b { display: block; font-size: 1rem; }
    #pc-start .big span.s { display: block; font-size: 0.78rem; opacity: 0.75; margin-top: 2px; }
    #pc-start .big .ic { width: 42px; height: 42px; border-radius: 10px; display: grid; place-items: center; font-weight: 900; font-size: 1.2rem; flex: 0 0 auto; background: #33363d; color: #fafafa; }
    #pc-start .big.primary .ic { color: #1b1c1f; }
    #pc-start .races { display: grid; grid-template-columns: repeat(4, 1fr); gap: 8px; }
    #pc-start .race { padding: 10px 6px; border-radius: 9px; border: 1px solid #454852; background: #1f2125; color: #fafafa; cursor: pointer; font: 700 0.84rem Inter, sans-serif; }
    #pc-start .race i { display: block; width: 26px; height: 26px; border-radius: 7px; margin: 0 auto 6px; }
    #pc-start .race.on { border-color: #f6efd9; background: #2c2e33; box-shadow: 0 0 0 2px rgba(246,239,217,0.25); }
    #pc-start .row { display: flex; gap: 10px; justify-content: space-between; align-items: center; }
    #pc-start .foot { display: flex; gap: 10px; justify-content: flex-end; margin-top: 4px; }
    #pc-start .watch { background: none; border: 0; color: #a9a394; font: inherit; font-size: 0.8rem; cursor: pointer; text-decoration: underline; }
    #pc-start .world { font-size: 0.74rem; color: #8f8a7c; text-align: center; }
    #pc-start .list { display: flex; flex-direction: column; gap: 8px; max-height: 46vh; overflow-y: auto; }
    /* ── The bar, redwood country: rough-sawn redwood planks, iron nails, carved lettering. ── */
    #pc-hud {
      color: #f6e7c8;
      background-color: #6e321d;
      background-image:
        repeating-linear-gradient(90deg, rgba(0,0,0,0) 0 37px, rgba(40,14,6,0.35) 37px 38px, rgba(0,0,0,0) 38px 91px, rgba(40,14,6,0.25) 91px 92px),
        repeating-linear-gradient(0deg, rgba(255,214,170,0.05) 0 2px, rgba(0,0,0,0) 2px 5px, rgba(30,10,4,0.10) 5px 6px, rgba(0,0,0,0) 6px 9px),
        linear-gradient(180deg, #8a4527 0%, #74361f 45%, #5c2915 100%);
      border: 2px solid #2e140a;
      border-radius: 9px;
      box-shadow: inset 0 1px 0 rgba(255, 205, 160, 0.28), inset 0 -2px 0 rgba(30, 10, 4, 0.45),
        0 0 0 1px rgba(255, 220, 180, 0.08), 0 8px 22px rgba(0, 0, 0, 0.55);
      padding: 6px 14px 6px 16px;
    }
    #pc-hud::before, #pc-hud::after {
      content: ""; position: absolute; top: 50%; width: 6px; height: 6px; margin-top: -3px; border-radius: 50%;
      background: radial-gradient(circle at 35% 35%, #d9d2c4, #6d665c 60%, #2b2622);
      box-shadow: 0 1px 0 rgba(255, 220, 180, 0.2);
    }
    #pc-hud::before { left: 5px; }
    #pc-hud::after { right: 5px; }
    #pc-hud .nm { font-family: Georgia, "Iowan Old Style", "Palatino Linotype", serif; font-size: 0.95rem; color: #fbecc8;
      text-shadow: 0 1px 0 #2e140a, 0 -1px 0 rgba(255, 210, 160, 0.15); letter-spacing: 0.01em; }
    #pc-hud .lv { color: #e3c79a; font-family: Georgia, "Iowan Old Style", serif; font-style: italic; }
    #pc-hud .xp .bar { height: 8px; background: #2a1209; border: 1px solid #1c0b04; border-radius: 4px;
      box-shadow: inset 0 1px 2px rgba(0,0,0,0.6), 0 1px 0 rgba(255, 210, 160, 0.15); }
    #pc-hud .xp .bar i { background: linear-gradient(180deg, #a9c66a 0%, #6f9441 55%, #4f7030 100%); }
    #pc-hud .xp .t { color: #e3c79a; }
    #pc-hud .cur { color: #fbecc8; text-shadow: 0 1px 0 #2e140a; }
    #pc-hud .sep { width: 2px; background: linear-gradient(180deg, rgba(30,10,4,0), rgba(30,10,4,0.75), rgba(30,10,4,0)); box-shadow: 1px 0 0 rgba(255, 210, 160, 0.12); }
    #pc-hud .face.pic { border: 2px solid #2e140a !important; box-shadow: 0 0 0 1px #b07a4a, inset 0 0 0 1px rgba(0,0,0,0.4); border-radius: 6px; }
    #pc-hud .face:not(.pic) { border: 2px solid #2e140a; box-shadow: 0 0 0 1px #b07a4a; }
    #pc-hud .ibtn, #pc-hud .nb-btn {
      color: #fbecc8; border: 1px solid #2e140a; border-radius: 7px;
      background: linear-gradient(180deg, #a3603a 0%, #8a4b2b 55%, #723c21 100%);
      box-shadow: inset 0 1px 0 rgba(255, 215, 170, 0.35), inset 0 -2px 0 rgba(30, 10, 4, 0.35), 0 2px 0 #2e140a;
    }
    #pc-hud .ibtn:hover, #pc-hud .nb-btn:hover { background: linear-gradient(180deg, #b56d43 0%, #9a5532 55%, #7f4426 100%); border-color: #2e140a; }
    #pc-hud .ibtn:active, #pc-hud .nb-btn:active { transform: translateY(1px); box-shadow: inset 0 1px 3px rgba(30,10,4,0.6); }
    #pc-hud .ibtn.on { background: linear-gradient(180deg, #5c7a36 0%, #4a6629 100%); border-color: #1f2c10; }
    #pc-hud .chip { font-family: Georgia, "Iowan Old Style", serif; font-weight: 700; letter-spacing: 0.01em; border-radius: 7px;
      box-shadow: inset 0 1px 0 rgba(255, 215, 170, 0.2), 0 2px 0 #2e140a; }
    #pc-hud .chip.off { background: linear-gradient(180deg, #8f2e1c, #6e2012); border-color: #2e0e06; color: #ffe3c8; }
    #pc-hud .chip.off .dot { background: #ffb347; box-shadow: 0 0 0 3px rgba(255, 179, 71, 0.25); }
    #pc-hud .chip.on { background: linear-gradient(180deg, #56742f, #415a22); border-color: #1f2c10; color: #eaf5d2; }
    #pc-hud .chip.on .dot { background: #c8f07a; }
    #pc-hud-pop { background: #3b1f12; border: 2px solid #2e140a; color: #f6e7c8;
      box-shadow: inset 0 1px 0 rgba(255, 210, 160, 0.15), 0 18px 50px rgba(0,0,0,0.6); }
    #pc-hud-pop::before { background: #3b1f12; border-left: 2px solid #2e140a; border-top: 2px solid #2e140a; }
    #pc-hud-pop h3 { font-family: Georgia, "Iowan Old Style", serif; color: #fbecc8; }
    #pc-hud-pop h3 .dot { background: #ffb347; }
    #pc-hud-pop .pc-note { color: #e8d6b4; }
    #pc-hud-pop .at-copy-box { background: #24110a; border-color: #5a2e19; color: #f6e7c8; }
    #pc-hud-pop .at-btn-sec { background: linear-gradient(180deg, #a3603a, #7a4123); color: #fbecc8; border: 1px solid #2e140a;
      box-shadow: inset 0 1px 0 rgba(255, 215, 170, 0.3), 0 2px 0 #2e140a; font-family: Georgia, "Iowan Old Style", serif; font-weight: 700; }
    #pc-hud-pop .at-btn-sec:hover { background: linear-gradient(180deg, #b56d43, #8a4b2b); }
    /* Centred, and narrow enough to clear the World Chat window in the top-left corner. */
    #pc-hud { left: 50%; gap: 6px; }
    #pc-hud .xp { min-width: 100px; }
    #pc-hud .ibtn { width: 36px; height: 36px; }
    #pc-hud .nm { max-width: 120px; }
    #pc-hud .cur { gap: 4px; }
    #pc-hud-pop { top: 74px; }
    #pc-hud .ibtn.min { width: 22px; margin-left: -2px; }
    #pc-hud .who > span:last-child { min-width: 0; }
    #pc-hud .lv { white-space: nowrap; }
    /* The bar tucked away: a redwood pull-tab hanging from the top edge. */
    #pc-hud-tab { position: fixed; top: 0; left: 50%; transform: translateX(-50%); z-index: 45; display: none;
      align-items: center; gap: 7px; padding: 5px 12px 6px; cursor: pointer; border: 2px solid #2e140a; border-top: 0;
      border-radius: 0 0 9px 9px; color: #fbecc8;
      background: linear-gradient(180deg, #8a4527 0%, #74361f 45%, #5c2915 100%);
      box-shadow: inset 0 1px 0 rgba(255,205,160,0.28), inset 0 -2px 0 rgba(30,10,4,0.45), 0 6px 16px rgba(0,0,0,0.5);
      font: 700 0.8rem Georgia, "Iowan Old Style", serif; }
    #pc-hud-tab.on { display: inline-flex; }
    #pc-hud-tab:hover { background: linear-gradient(180deg, #9a5532 0%, #7f4426 55%, #66301a 100%); padding-top: 8px; }
    #pc-hud-tab .lv { font-weight: 400; font-style: italic; color: #e3c79a; }
    #pc-hud-tab .dot { width: 8px; height: 8px; border-radius: 50%; }
    #pc-hud-tab .dot.on { background: #c8f07a; }
    #pc-hud-tab .dot.off { background: #ffb347; }
    /* The quest being followed: a small redwood board in the top-right corner. */
    /* The town clock: a small redwood board in the corner. */
    #pc-clock { position: fixed; top: 12px; right: 14px; z-index: 44; display: flex; align-items: center; gap: 9px; box-sizing: border-box;
      padding: 6px 12px 6px 9px; border: 2px solid #2e140a; border-radius: 9px; pointer-events: none; background-color: #6e321d;
      background-image: linear-gradient(180deg, #8a4527 0%, #74361f 45%, #5c2915 100%);
      box-shadow: inset 0 1px 0 rgba(255,205,160,0.28), inset 0 -2px 0 rgba(30,10,4,0.45), 0 6px 18px rgba(0,0,0,0.5); }
    #pc-clock .sky { width: 30px; height: 30px; border-radius: 6px; border: 2px solid #2e140a; display: grid; place-items: center; }
    #pc-clock .tm { font: 700 1.05rem/1.1 Georgia, "Iowan Old Style", serif; color: #fbecc8; text-shadow: 0 1px 0 #2e140a; font-variant-numeric: tabular-nums; white-space: nowrap; }
    #pc-clock .dy { font: italic 0.74rem/1.2 Georgia, "Iowan Old Style", serif; color: #e3c79a; }
    @media (max-width: 1240px) { #pc-clock { top: auto; bottom: 12px; right: 12px; } }
    #pc-quest { position: fixed; top: 70px; right: 14px; z-index: 46; width: 230px; display: none; box-sizing: border-box;
      color: #f6e7c8; padding: 8px 12px 10px; border: 2px solid #2e140a; border-radius: 9px;
      background-color: #6e321d;
      background-image: repeating-linear-gradient(0deg, rgba(255,214,170,0.05) 0 2px, rgba(0,0,0,0) 2px 5px, rgba(30,10,4,0.10) 5px 6px, rgba(0,0,0,0) 6px 9px),
        linear-gradient(180deg, #8a4527 0%, #74361f 45%, #5c2915 100%);
      box-shadow: inset 0 1px 0 rgba(255,205,160,0.28), inset 0 -2px 0 rgba(30,10,4,0.45), 0 8px 22px rgba(0,0,0,0.55);
      font: 0.8rem/1.35 Inter, sans-serif; }
    #pc-quest.on { display: block; animation: pcq-in 0.25s ease-out; }
    @keyframes pcq-in { from { transform: translateY(-6px); opacity: 0; } to { transform: none; opacity: 1; } }
    #pc-quest .qh { display: flex; align-items: center; gap: 6px; }
    #pc-quest .qh .lbl { flex: 1; font: italic 0.74rem Georgia, "Iowan Old Style", serif; color: #e3c79a; letter-spacing: 0.04em; }
    #pc-quest .qh svg { animation: pcq-bob 1.6s ease-in-out infinite; }
    @keyframes pcq-bob { 50% { transform: translateY(-2px); } }
    #pc-quest #q-stop { border: 0; background: none; color: #e3c79a; font-size: 1.15rem; line-height: 1; cursor: pointer; padding: 0 2px; }
    #pc-quest #q-stop:hover { color: #fff; }
    #pc-quest .qt { display: block; border: 0; background: none; padding: 0; margin: 3px 0 1px; cursor: pointer; text-align: left;
      font: 700 1rem Georgia, "Iowan Old Style", serif; color: #fbecc8; text-shadow: 0 1px 0 #2e140a; }
    #pc-quest .qt:hover { text-decoration: underline; }
    #pc-quest .qd { color: #ecd9b6; font-size: 0.78rem; }
    #pc-quest .qp { display: flex; align-items: center; gap: 8px; margin-top: 6px; font-size: 0.72rem; color: #e3c79a; }
    #pc-quest .qp .bar { flex: 1; height: 7px; background: #2a1209; border: 1px solid #1c0b04; border-radius: 4px; overflow: hidden; }
    #pc-quest .qp .bar i { display: block; height: 100%; background: linear-gradient(180deg, #a9c66a, #4f7030); }
    #pc-quest .qf { display: flex; align-items: center; gap: 8px; margin-top: 7px; }
    #pc-quest .qf .where { flex: 1; font-size: 0.74rem; color: #f2c94c; }
    #pc-quest #q-find { cursor: pointer; color: #fbecc8; border: 1px solid #2e140a; border-radius: 6px; padding: 3px 9px;
      font: 700 0.74rem Georgia, "Iowan Old Style", serif;
      background: linear-gradient(180deg, #a3603a 0%, #8a4b2b 55%, #723c21 100%);
      box-shadow: inset 0 1px 0 rgba(255,215,170,0.35), 0 2px 0 #2e140a; }
    #pc-quest #q-find:hover { background: linear-gradient(180deg, #b56d43 0%, #9a5532 55%, #7f4426 100%); }
    #pc-notebook .quest .qmain { flex: 1; }
    #pc-notebook .quest .follow { flex: none; align-self: center; cursor: pointer; border: 1px solid #8a7a5c; border-radius: 6px; padding: 3px 10px;
      background: #fffaf0; color: #4a3a22; font: 700 0.72rem Inter, sans-serif; box-shadow: 0 1px 0 rgba(0,0,0,0.15); white-space: nowrap; }
    #pc-notebook .quest .follow:hover { background: #fff1c9; border-color: #b08a3a; }
    #pc-notebook .quest .follow.on { background: #f2c94c; border-color: #8a6410; color: #3a2a08; display: inline-flex; align-items: center; gap: 4px; }
    #pc-notebook .quest.following { background: rgba(242, 201, 76, 0.18); border-radius: 6px; margin: 0 -6px; padding: 2px 6px; }
    .pc-toast { position: fixed; left: 50%; top: 64px; transform: translateX(-50%); z-index: 70; background: #f6efd9; color: #2b2a26;
      border: 2px solid #6b4422; border-radius: 10px; padding: 10px 16px; font: 600 0.85rem Inter, sans-serif; box-shadow: 0 10px 30px rgba(0,0,0,0.5);
      animation: pcToast 4.2s ease forwards; pointer-events: none; }
    @keyframes pcToast { 0% { opacity: 0; transform: translate(-50%, -8px); } 8%, 85% { opacity: 1; transform: translate(-50%, 0); } 100% { opacity: 0; } }
    @media (max-width: 640px) {
      #pc-hud {
        max-width: calc(100vw - 16px);
        overflow-x: auto;
        gap: 8px;
        padding: 5px 7px;
      }
      #pc-notebook .book,
      #pc-notebook .book.wide {
        width: calc(100vw - 16px);
        height: min(86dvh, 620px);
      }
    }
  `;
  document.head.appendChild(nbStyle);

  const clock = document.createElement("div");
  clock.id = "pc-clock";
  clock.innerHTML = `<span class="sky"></span><span><div class="tm"></div><div class="dy"></div></span>`;
  document.body.appendChild(clock);
  const dots = (rows, color) => `<svg viewBox="0 0 11 11" width="22" height="22" shape-rendering="crispEdges" aria-hidden="true" fill="${color}">${rows
    .flatMap((row, y) => [...row].map((c, x) => (c === "#" ? `<rect x="${x}" y="${y}" width="1" height="1"/>` : ""))).join("")}</svg>`;
  const SUN = dots(["     #     ", " #   #   # ", "           ", "    ###    ", "   #####   ", "## ##### ##", "   #####   ", "    ###    ", "           ", " #   #   # ", "     #     "], "#ffd34d");
  const LOW_SUN = dots(["           ", "     #     ", " #   #   # ", "  #     #  ", "    ###    ", "   #####   ", "  #######  ", "  #######  ", "###########", "           ", "  #######  "], "#ffb04a");
  const MOON = dots(["    ###  # ", "   ##      ", "  ##       ", "  ##     # ", " ###       ", " ###       ", " ####      ", "  ####   # ", "  ######## ", "   ######  ", "     ###   "], "#f4ecc6");
  const DAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
  let skyShown = "";
  function renderClock() {
    const m = townMinute();
    const h = Math.floor(m / 60);
    clock.querySelector(".tm").textContent = `${((h + 11) % 12) + 1}:${String(m % 60).padStart(2, "0")} ${h < 12 ? "AM" : "PM"}`;
    clock.querySelector(".dy").textContent = DAYS[Math.floor(window.__wbNowMs() / TOWN_DAY_MS) % 7];
    const [name, icon, back] = m >= 1200 || m < 330 ? ["night", MOON, "#1c2450"]
      : m >= 1080 || m < 420 ? ["low", LOW_SUN, "#7a4a7c"] : ["day", SUN, "#5fb0e6"];
    if (name !== skyShown) {
      skyShown = name;
      const sky = clock.querySelector(".sky");
      sky.innerHTML = icon;
      sky.style.background = back;
    }
  }
  renderClock();
  setInterval(renderClock, 250);

  const hud = document.createElement("div");
  hud.id = "pc-hud";
  document.body.appendChild(hud);
  const hudTab = document.createElement("button");
  hudTab.id = "pc-hud-tab";
  hudTab.setAttribute("aria-label", "Show the bar");
  document.body.appendChild(hudTab);
  for (const ev of ["keydown", "keyup", "keypress", "wheel", "pointerdown", "mousedown", "click"]) {
    hudTab.addEventListener(ev, (e) => e.stopPropagation());
  }
  for (const ev of ["touchstart", "touchmove", "touchend"]) {
    hudTab.addEventListener(ev, (e) => e.stopPropagation(), { passive: true });
  }
  hudTab.addEventListener("click", () => setHudMin(false));
  const menuEl = document.createElement("div");
  menuEl.id = "pc-menu";
  menuEl.setAttribute("role", "dialog");
  menuEl.setAttribute("aria-modal", "true");
  menuEl.setAttribute("aria-label", "Larry's menu");
  document.body.appendChild(menuEl);
  const gunsEl = document.createElement("div");
  gunsEl.id = "pc-guns";
  document.body.appendChild(gunsEl);
  const carsEl = document.createElement("div");
  carsEl.id = "pc-cars";
  document.body.appendChild(carsEl);
  const grocerEl = document.createElement("div");
  grocerEl.id = "pc-grocer";
  document.body.appendChild(grocerEl);
  const auctionEl = document.createElement("div");
  auctionEl.id = "pc-auction";
  document.body.appendChild(auctionEl);
  const bankEl = document.createElement("div");
  bankEl.id = "pc-bank";
  document.body.appendChild(bankEl);
  const casinoEl = document.createElement("div");
  casinoEl.id = "pc-casino";
  document.body.appendChild(casinoEl);
  const notebook = document.createElement("div");
  notebook.id = "pc-notebook";
  notebook.setAttribute("role", "dialog");
  notebook.setAttribute("aria-modal", "true");
  document.body.appendChild(notebook);
  for (const el of [hud, menuEl, gunsEl, carsEl, grocerEl, auctionEl, bankEl, casinoEl, notebook]) {
    for (const ev of ["keydown", "keyup", "keypress", "wheel", "pointerdown", "mousedown", "click"]) {
      el.addEventListener(ev, (e) => e.stopPropagation());
    }
    for (const ev of ["touchstart", "touchmove", "touchend"]) {
      el.addEventListener(ev, (e) => e.stopPropagation(), { passive: true });
    }
  }

  const RACE_COLOR = { Human: "#e8c27a", Elf: "#9fe0a0", Dwarf: "#e0a070", Orc: "#a8c860" };
  const sheetUrl = (a) => `${apiBase}/api/worlds/${encodeURIComponent(a.world)}/my-characters/${encodeURIComponent(a.id)}`;

  function setActive(c, world) {
    active = c ? { id: c.id, name: c.name, world: world || getCurrentServerId() } : null;
    try {
      if (active) localStorage.setItem(ACTIVE_KEY, JSON.stringify(active));
      else localStorage.removeItem(ACTIVE_KEY);
    } catch {}
    activeSheet = c && c.level != null ? c : null;
    questsSeen = null;
    portraitBroken = "";
    renderHud();
    sendLock();
    refreshActive();
  }

  // ── The quest being followed: a card under the bar's right end, and the marker in the world ──
  const questCard = document.createElement("div");
  questCard.id = "pc-quest";
  document.body.appendChild(questCard);
  for (const ev of ["keydown", "keyup", "keypress", "wheel", "pointerdown", "mousedown", "click"]) {
    questCard.addEventListener(ev, (e) => e.stopPropagation());
  }
  for (const ev of ["touchstart", "touchmove", "touchend"]) {
    questCard.addEventListener(ev, (e) => e.stopPropagation(), { passive: true });
  }
  questCard.addEventListener("click", (e) => {
    const t = e.target.closest && e.target.closest("button");
    if (!t) return;
    if (t.id === "q-find") window.__wbQuestFocus = true;
    else if (t.id === "q-stop") trackQuest(null);
    else if (t.id === "q-open") openNotebook("quests");
  });

  function followedQuest() {
    const c = activeSheet;
    if (!active || watching || !c || !c.active_quest) return null;
    return (c.quests || []).find((q) => q.id === c.active_quest && !q.done) || null;
  }

  // Tells the game what to mark: the character's head, and the quest's spot when the
  // character's own town is the world on screen.
  function syncQuestWorld() {
    const q = followedQuest();
    if (!q) { window.__wbQuest = null; return; }
    const here = (window.__wbCurrentServerId || getCurrentServerId() || "").toLowerCase();
    const home = String(active.world || "").toLowerCase();
    const t = here === home ? q.target : null;
    window.__wbQuest = { who: activeSheet.name, tx: t ? Number(t.x) : null, ty: t ? Number(t.y) : null, top: t ? Number(t.top ?? t.y) : null };
  }

  function renderQuestCard() {
    syncQuestWorld();
    const q = followedQuest();
    const show = !!q && !document.getElementById("pc-start")?.classList.contains("open");
    questCard.classList.toggle("on", show);
    if (!show) { questCard.__key = ""; return; }
    const here = (window.__wbCurrentServerId || getCurrentServerId() || "").toLowerCase();
    const away = here !== String(active.world || "").toLowerCase();
    const key = JSON.stringify([q.id, q.have, q.need, q.target && q.target.name, away]);
    if (questCard.__key === key) return;
    questCard.__key = key;
    const pct = Math.round((100 * (q.have || 0)) / Math.max(1, q.need || 1));
    const where = away ? "Back in town" : q.target ? escapeHtml(q.target.name) : "";
    questCard.innerHTML = `
      <div class="qh">${ICON_PIN(16)}<span class="lbl">Following</span><button id="q-stop" title="Stop following">×</button></div>
      <button id="q-open" class="qt" title="Open your quests">${escapeHtml(q.title)}</button>
      <div class="qd">${escapeHtml(q.detail)}</div>
      <div class="qp"><span class="bar"><i style="width:${pct}%"></i></span><span>${fmt(q.have)} / ${fmt(q.need)}</span></div>
      ${q.target || away ? `<div class="qf"><span class="where">${where}</span>${away ? "" : `<button id="q-find">Find it</button>`}</div>` : ""}`;
  }
  setInterval(renderQuestCard, 1000);

  async function trackQuest(id) {
    if (!active) return;
    try {
      const res = await fetch(`${sheetUrl(active)}/quest`, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ quest: id }),
      });
      if (!res.ok) throw new Error((await res.text()) || "Couldn't follow that quest");
      if (activeSheet) activeSheet = { ...activeSheet, active_quest: id };
      renderQuestCard();
      if (notebook.classList.contains("open")) renderNotebook();
      if (id) {
        const q = followedQuest();
        closeNotebook();
        if (q && q.target) window.__wbQuestFocus = true;
        toast(`Following: ${q ? q.title : "quest"}`);
      }
      refreshActive();
    } catch (e) {
      toast(String(e.message || e));
    }
  }

  const hudPop = document.createElement("div");
  hudPop.id = "pc-hud-pop";
  document.body.appendChild(hudPop);
  for (const ev of ["keydown", "keyup", "keypress", "wheel", "pointerdown", "mousedown", "click"]) {
    hudPop.addEventListener(ev, (e) => e.stopPropagation());
  }
  for (const ev of ["touchstart", "touchmove", "touchend"]) {
    hudPop.addEventListener(ev, (e) => e.stopPropagation(), { passive: true });
  }
  const popShownFor = new Set();

  function setHudMin(v) {
    hudMin = !!v;
    try { localStorage.setItem("wb-hud-min", hudMin ? "1" : "0"); } catch {}
    if (hudMin) closeConnectPop();
    hud.__key = "";
    renderHud();
  }

  function renderHudTab(c, online) {
    const key = JSON.stringify([c.name, c.level, online]);
    if (hudTab.__key !== key) {
      hudTab.__key = key;
      hudTab.innerHTML = `<span class="dot ${online ? "on" : "off"}"></span><span class="nm">${escapeHtml(c.name)}</span><span class="lv">Lv ${fmt(c.level)}</span>${ICON_CHEVRON_DOWN}`;
      hudTab.title = "Show the bar";
    }
    hudTab.classList.add("on");
  }

  function renderHud() {
    renderQuestCard();
    if (!active || watching) { hud.classList.remove("on"); hudTab.classList.remove("on"); closeConnectPop(); return; }
    if (hudMin) {
      const c0 = activeSheet || { name: active.name, level: 1 };
      hud.classList.remove("on");
      renderHudTab(c0, !!(activeSheet && activeSheet.ai_online));
      return;
    }
    hudTab.classList.remove("on");
    const c = activeSheet || { name: active.name, race: "", level: 1, level_progress: 0, level_needs: 100, gold: 0, gems: 0 };
    const pct = Math.round((100 * (c.level_progress || 0)) / Math.max(1, c.level_needs || 100));
    const left = Math.max(0, (c.level_needs || 100) - (c.level_progress || 0));
    const online = !!(activeSheet && activeSheet.ai_online);
    const known = !!activeSheet;
    // Redraw only when something the bar shows has changed, so a click on it is never lost.
    const key = JSON.stringify([c.name, c.race, c.level, c.level_progress, c.level_needs, c.experience, c.gold, c.gems, known, online, c.portrait_at || "", portraitBroken, chatOpen, drunkWord(c), lockOn]);
    if (hud.__key === key && hud.classList.contains("on")) return;
    hud.__key = key;
    hud.innerHTML = `
      <span class="who">
        ${known && portraitBroken !== portraitUrl(c)
          ? `<button class="face pic" id="hud-face" title="Retake ${escapeHtml(c.name)}'s snapshot"><img alt="${escapeHtml(c.name)}" src="${escapeHtml(portraitUrl(c))}"><span class="cam">${ICON_CAMERA}</span></button>`
          : `<button class="face" id="hud-face" title="Take ${escapeHtml(c.name)}'s snapshot" style="background:${RACE_COLOR[c.race] || "#c2c6ce"}">${escapeHtml((c.name || "?").charAt(0).toUpperCase())}<span class="cam">${ICON_CAMERA}</span></button>`}
        <span><div class="nm">${escapeHtml(c.name)}</div><div class="lv">Level ${fmt(c.level)}${c.race ? ` · ${escapeHtml(c.race)}` : ""}${drunkWord(c) ? ` · <b style="color:#ffb347">${escapeHtml(drunkWord(c))}</b>` : ""}</div></span>
      </span>
      <div class="xp" title="${fmt(c.experience)} experience in all, ${fmt(left)} to level ${fmt((c.level || 1) + 1)}">
        <div class="bar"><i style="width:${pct}%"></i></div>
        <div class="t">${fmt(c.level_progress)} / ${fmt(c.level_needs)} XP</div>
      </div>
      <span class="sep"></span>
      <span class="cur" title="Coins">${ICON_COIN(22)} ${fmt(c.gold)}</span>
      <span class="cur" title="Gems">${ICON_GEM(22)} ${fmt(c.gems)}</span>
      <span class="sep"></span>
      ${known ? (online
        ? `<button class="chip on" id="hud-status" title="An AI is playing ${escapeHtml(c.name)}"><span class="dot"></span>AI connected</button>`
        : `<button class="chip off" id="hud-status" title="How to connect an AI"><span class="dot"></span>Not connected</button>`) : ""}
      <button class="nb-btn" id="hud-nb" title="Notebook: inventory, stats, quests and map" aria-label="Open notebook">${ICON_NOTEBOOK(30)}</button>
      <button class="ibtn ${chatOpen ? "on" : ""}" id="hud-chat" title="${chatOpen ? "Close" : "Open"} the world chat" aria-label="World chat" aria-pressed="${chatOpen}">${ICON_WORLD_CHAT}</button>
      <button class="ibtn" id="hud-talk" title="Talk to ${escapeHtml(c.name)}" aria-label="Talk">${ICON_TALK}</button>
      <button class="ibtn ${lockOn ? "on" : ""}" id="hud-lock" title="${lockOn ? `The camera goes with ${escapeHtml(c.name)} when they move (click to stop)` : `Keep the camera on ${escapeHtml(c.name)} when they move`}" aria-label="Lock the camera onto ${escapeHtml(c.name)}" aria-pressed="${lockOn}">${ICON_LOCK(lockOn)}</button>
      <button class="ibtn" id="hud-exit" title="Exit to the main screen" aria-label="Exit to the main screen">${ICON_EXIT}</button>
      <button class="ibtn min" id="hud-min" title="Hide the bar" aria-label="Hide the bar">${ICON_CHEVRON_UP}</button>`;
    hud.classList.add("on");
    hud.querySelector("#hud-min").addEventListener("click", () => setHudMin(true));
    hud.querySelector("#hud-nb").addEventListener("click", () => { closeConnectPop(); openNotebook(); });
    hud.querySelector("#hud-talk").addEventListener("click", () => {
      closeConnectPop();
      if (activeSheet) openTalk(activeSheet);
    });
    hud.querySelector("#hud-lock").addEventListener("click", () => setLock(!lockOn));
    hud.querySelector("#hud-exit").addEventListener("click", () => exitToStart());
    hud.querySelector("#hud-face").addEventListener("click", () => retakeSnapshot());
    const pic = hud.querySelector("#hud-face img");
    if (pic) pic.addEventListener("error", () => {
      // Not in the world to be pictured yet: show the initial until a snapshot can be taken.
      portraitBroken = pic.getAttribute("src");
      hud.__key = "";
      renderHud();
    }, { once: true });
    hud.querySelector("#hud-chat").addEventListener("click", () => {
      chatOpen = !chatOpen;
      try { localStorage.setItem("wb-chat-open", chatOpen ? "1" : "0"); } catch {}
      sendChat(chatOpen);
      renderHud();
    });
    hud.querySelector("#hud-status")?.addEventListener("click", () => {
      if (online) { if (activeSheet) openTalk(activeSheet); return; }
      if (hudPop.classList.contains("open")) closeConnectPop(); else openConnectPop();
    });
    if (hudPop.classList.contains("open")) {
      if (online) closeConnectPop(); else placeConnectPop();
    }
  }

  // ── The Loggers Bar: how drunk they are, and Larry's menu ──
  // How it shows by their name: nothing until they're tipsy.
  function drunkWord(c) {
    const s = c && c.bar && c.bar.state;
    return s === "tipsy drunk" ? "Tipsy drunk" : s === "drunk" ? "Drunk" : s === "passed out" ? "Passed out" : "";
  }
  // The world on screen goes to the one they're in: somewhere else on the map, or back to town.
  const onScreen = () => window.__wbCurrentServerId || getCurrentServerId() || "";
  function goWhereTheyAre(at) {
    if (!at || !at.world || !active || onScreen() === at.world || townOf(onScreen()) !== active.world) return false;
    if (at.away) { try { localStorage.setItem(`wb_way_home:${at.world}`, active.world); } catch {} }
    return !!(window.__wbGoToWorld && window.__wbGoToWorld(at.world, at.away ? `${at.place || "Out of town"} (${active.world})` : at.world));
  }
  // Once the world they're in is on screen, the camera goes to them there.
  const lookAt = (name, world, wait) => setTimeout(() => (window.__wbFocusUnitQueue = window.__wbFocusUnitQueue || []).push(`${name}@at:${world}`), wait || 0);
  // The lock (the button in the bar): the camera goes along with the character you play as whenever
  // they move, in and out of doors and on into the next place on the map. While they stand still, and
  // with it off, it's left where it's put.
  const LOCK_KEY = "wb-camera-lock";
  let lockOn = true;
  try { lockOn = localStorage.getItem(LOCK_KEY) !== "0"; } catch {}
  const sendLock = () => (window.__wbFocusUnitQueue = window.__wbFocusUnitQueue || []).push(lockOn && active && !watching ? `${active.name}@lock` : "@unlock");
  function setLock(on) {
    lockOn = on;
    try { localStorage.setItem(LOCK_KEY, on ? "1" : "0"); } catch {}
    sendLock();
    if (on && active) {
      const at = (activeSheet && activeSheet.at) || { world: active.world };
      goWhereTheyAre(at);
      lookAt(active.name, at.world);
    }
    renderHud();
    toast(on ? `The camera stays with ${active ? active.name : "them"} when they move` : "The camera stays where you put it");
  }
  // After anything they've been asked to do: how they stand now. Nothing moves the camera but the
  // lock, or having teleported them.
  function barChanged(who, got) {
    if (!got.bar || !active || active.id !== who.id) return;
    if (activeSheet && activeSheet.id === who.id) {
      for (const k of ["bar", "shop", "bank", "casino", "cars", "grocer", "auction", "at"]) if (got[k]) activeSheet[k] = got[k];
      if (typeof got.gold === "number") activeSheet.gold = got.gold;
      if (typeof got.gems === "number") activeSheet.gems = got.gems;
    }
    if (got.teleported && got.at) {
      goWhereTheyAre(got.at);
      // (The game waits to hear that they're there.)
      lookAt(who.name, got.at.world, 400);
    }
    renderHud();
    refreshActive();
  }

  // The board on the counter, up close. The game opens it when it's clicked or tapped, and so does
  // asking for the menu in the talk window, or the character's AI (SHOW_MENU). Clicking a drink on
  // it buys it for the character you play as, into their inventory.
  let menuDrinks = null, menuAt = 0, menuTypedAt = 0, menuBusy = false;
  const menuAskedSeen = {};
  // Their AI put the board up: once for each time it does.
  function menuAsked(id, at) {
    if (!at || menuAskedSeen[id] === at) return;
    menuAskedSeen[id] = at;
    if (Date.now() - menuTypedAt < 45000) { menuTypedAt = 0; return; }
    openBarMenu();
  }
  // Who a drink off the board is for: the character you play as, if this browser may buy for them.
  function menuBuyer() {
    if (!active || watching) return null;
    let token = null;
    try { token = localStorage.getItem(tokenKey(active.id)); } catch {}
    return token ? { id: active.id, name: active.name, token, at: sheetUrl(active) } : null;
  }
  async function openBarMenu() {
    if (menuEl.classList.contains("open")) return;
    closeGunShop();
    closeCars();
    closeGrocer();
    closeAuction();
    closeBank();
    closeCasino();
    const who = menuBuyer();
    menuEl.innerHTML = `<div class="m-board" role="dialog" aria-label="The Loggers Bar menu"><button class="m-close" aria-label="Close the menu">&times;</button>
      <div class="m-head"><b>The Loggers Bar</b><span id="m-purse">Larry's menu, in coins</span></div>
      <div class="m-list" tabindex="0">One moment...</div>
      <div class="m-own"></div>
      <div class="m-foot" role="status"></div></div>`;
    menuEl.classList.add("open");
    menuAt = Date.now();
    menuEl.querySelector(".m-close").addEventListener("click", closeBarMenu);
    menuEl.querySelector(".m-close").focus();
    menuEl.querySelector(".m-foot").textContent = who
      ? `Click a drink to buy it. It goes in ${who.name}'s inventory, to drink whenever you like.`
      : active && !watching
        ? `Only the browser ${active.name} was made in can buy drinks for them.`
        : "To buy a drink, play as a character first.";
    const list = menuEl.querySelector(".m-list");
    try {
      if (!menuDrinks) {
        const res = await fetch(`${apiBase}/api/bar-menu`);
        if (!res.ok) throw new Error("no menu");
        menuDrinks = (await res.json()).menu || [];
      }
      const kinds = [...new Set(menuDrinks.map((d) => d.kind))];
      const row = (d) => {
        const inner = `${drinkIcon(d)}<span>${escapeHtml(d.name)}</span><i></i><em>${fmt(d.price)}</em>`;
        const name = escapeHtml(d.name), note = escapeHtml(d.note);
        if (!who) return `<div class="m-row"><div class="m-drink" title="${note}">${inner}</div></div>`;
        return `<div class="m-row"><button class="m-drink" data-buy="${name}" data-price="${d.price}" title="${note}" aria-label="Buy ${name}, ${fmt(d.price)} coins">${inner}</button></div>`;
      };
      list.innerHTML = kinds.map((k) => `<div class="m-kind"><h3>${escapeHtml(k)}</h3>${menuDrinks.filter((d) => d.kind === k).map(row).join("")}</div>`).join("");
      paintMenu();
    } catch {
      list.textContent = "Can't make out the menu just now. Try again in a moment.";
    }
  }
  const drinkIcon = (d) => (d && /^data:image\/png;base64,[A-Za-z0-9+/=]+$/.test(d.icon || "") ? `<img src="${d.icon}" alt="">` : "");
  // The drinks in their inventory, each a button that has them drink one.
  function ownDrinks(c) {
    const has = (c && c.bar && c.bar.carrying) || [];
    if (!has.length || !menuBuyer()) return "";
    const pic = (name) => drinkIcon([...(menuDrinks || []), ...((c.inventory && c.inventory.pack) || [])].find((d) => d.name === name && d.icon));
    return `<div class="wb-own"><span>In the inventory:</span>${has.map((d) => `<button data-drink="${escapeHtml(d.name)}" aria-disabled="${!!c.bar.passed_out}">${pic(d.name)}Drink ${escapeHtml(d.name)}${d.qty > 1 ? ` (${fmt(d.qty)})` : ""}</button>`).join("")}</div>`;
  }
  // What they have to spend, which drinks that will still buy, and the ones they've got.
  function paintMenu() {
    if (!menuEl.classList.contains("open") || !menuBuyer() || !activeSheet || activeSheet.id !== active.id) return;
    const gold = Number(activeSheet.gold || 0);
    const out = !!(activeSheet.bar && activeSheet.bar.passed_out);
    menuEl.querySelector("#m-purse").textContent = `${activeSheet.name} has ${fmt(gold)} coin${gold === 1 ? "" : "s"}`;
    const own = menuEl.querySelector(".m-own"), html = ownDrinks(activeSheet);
    if (own.__html !== html) {
      const at = own.contains(document.activeElement) ? document.activeElement.dataset.drink : null;
      own.innerHTML = own.__html = html;
      const same = at && [...own.querySelectorAll("button")].find((b) => b.dataset.drink === at);
      if (same) same.focus(); else if (at) menuEl.querySelector(".m-close").focus();
    }
    menuEl.querySelectorAll("[data-buy]").forEach((b) => b.setAttribute("aria-disabled", String(out || Number(b.dataset.price) > gold)));
  }
  function menuSays(text, how) {
    const foot = menuEl.querySelector(".m-foot");
    if (foot) { foot.className = `m-foot ${how || ""}`; foot.textContent = text; }
  }
  // "20:14" the way the town clock shows it.
  const clock12 = (t) => {
    const [h, m] = String(t).split(":");
    return `${Number(h) % 12 || 12}:${m} ${Number(h) < 12 ? "AM" : "PM"}`;
  };
  // Buys the drink on this button, or has them drink it: from the board or the notebook, and
  // `says` is where to put what came of it.
  async function doDrink(btn, says) {
    const who = menuBuyer();
    if (!who || menuBusy) return;
    const mine = activeSheet && activeSheet.id === who.id ? activeSheet : null;
    const bar = (mine && mine.bar) || {};
    if (btn.getAttribute("aria-disabled") === "true") {
      says(bar.passed_out ? `${who.name} has passed out${bar.wakes_at ? ` and wakes at ${clock12(bar.wakes_at)}` : ""}.` : `${who.name} doesn't have enough coins for that.`, "no");
      return;
    }
    const board = menuEl.querySelector(".m-board");
    menuBusy = true;
    if (board) board.classList.add("busy");
    try {
      const res = await fetch(`${who.at}/bar`, {
        method: "POST",
        headers: { "Content-Type": "application/json", Authorization: `Bearer ${who.token}` },
        body: JSON.stringify(btn.dataset.buy ? { do: "buy", drink: btn.dataset.buy } : { do: "drink", drink: btn.dataset.drink }),
      });
      if (!res.ok) { says((await res.text()).slice(0, 200) || "That didn't work just now.", "no"); return; }
      const got = await res.json();
      barChanged(who, got);
      paintMenu();
      if (notebook.classList.contains("open")) renderNotebook();
      says(got.text, "ok");
    } catch {
      says("Can't reach the game. Try again in a moment.", "no");
    } finally {
      menuBusy = false;
      if (board) board.classList.remove("busy");
    }
  }
  function closeBarMenu() { menuEl.classList.remove("open"); }
  // (Not on the tail of the very tap that opened it.)
  menuEl.addEventListener("click", (e) => {
    if (Date.now() - menuAt <= 400) return;
    if (e.target === menuEl) { closeBarMenu(); return; }
    const b = e.target.closest("[data-buy], [data-drink]");
    if (b) doDrink(b, menuSays);
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && menuEl.classList.contains("open")) { e.stopPropagation(); closeBarMenu(); }
  }, true);
  window.__wbOpenBarMenu = openBarMenu;

  // ── The Gun Shop: Harry's price board ──
  // It opens the way the bar's does: clicked in the shop, asked for in the talk window, or put up
  // by the character's AI (SHOW_GUN_SHOP). Clicking something buys it into the inventory; what they
  // have already can be held or worn, put away again, or sold back.
  let gunStock = null, gunsAt = 0, gunsTypedAt = 0;
  const gunsAskedSeen = {};
  const RARITY_COLOR = { common: "#409cff", uncommon: "#38da72", epic: "#ba55ff", legendary: "#ffe830" };
  function gunsAsked(id, at) {
    if (!at || gunsAskedSeen[id] === at) return;
    gunsAskedSeen[id] = at;
    if (Date.now() - gunsTypedAt < 45000) { gunsTypedAt = 0; return; }
    openGunShop();
  }
  const useWord = (g) => (g.slot === "hand" ? (g.on ? "Put away" : "Hold") : g.slot === "shield" ? (g.on ? "Put away" : "Carry") : g.on ? "Take off" : "Wear");
  const useBtn = (g, out, cls, inner) => `<button class="${cls}" data-gear="${g.on ? "unequip" : "equip"}" data-item="${escapeHtml(g.name)}" aria-disabled="${out}" aria-label="${useWord(g)} ${escapeHtml(g.name)}">${inner}</button>`;
  async function openGunShop() {
    if (gunsEl.classList.contains("open")) return;
    closeCars();
    closeGrocer();
    closeAuction();
    closeBarMenu();
    closeBank();
    closeCasino();
    const who = menuBuyer();
    gunsEl.innerHTML = `<div class="g-board" role="dialog" aria-modal="true" aria-label="The Gun Shop's price board"><button class="g-close" aria-label="Close the price board">&times;</button>
      <div class="g-head"><b>HILLBILLY HARRY GUNS</b><span id="g-purse">Weapons and armour, in coins</span></div>
      <div class="g-list" tabindex="0">One moment...</div>
      <div class="g-foot" role="status"></div></div>`;
    gunsEl.classList.add("open");
    gunsAt = Date.now();
    gunsEl.querySelector(".g-close").addEventListener("click", closeGunShop);
    gunsEl.querySelector(".g-close").focus();
    gunsEl.querySelector(".g-foot").textContent = who
      ? `Click something to buy it. It goes in ${who.name}'s inventory, to hold, wear or sell back for half.`
      : active && !watching
        ? `Only the browser ${active.name} was made in can buy things for them.`
        : "To buy something, play as a character first.";
    const list = gunsEl.querySelector(".g-list");
    try {
      if (!gunStock) {
        const res = await fetch(`${apiBase}/api/gun-shop`);
        if (!res.ok) throw new Error("no stock");
        gunStock = (await res.json()).stock || [];
      }
      list.__html = "";
      paintGuns();
    } catch {
      list.textContent = "Can't make out the prices just now. Try again in a moment.";
    }
  }
  // Everything for sale, with what they can still afford and what they've got already.
  function paintGuns() {
    if (!gunsEl.classList.contains("open") || !gunStock) return;
    const who = menuBuyer();
    const c = who && activeSheet && activeSheet.id === who.id ? activeSheet : null;
    const gold = Number((c && c.gold) || 0);
    const out = !!(c && c.bar && c.bar.passed_out);
    const own = (c && c.shop && c.shop.owned) || [];
    if (c) {
      const bits = [`${c.name} has ${fmt(gold)} coin${gold === 1 ? "" : "s"}`];
      if (c.shop && c.shop.weapon_attack) bits.push(`+${fmt(c.shop.weapon_attack)} attack in hand`);
      if (c.shop && c.shop.armour_pct) bits.push(`+${fmt(c.shop.armour_pct)}% defence worn`);
      gunsEl.querySelector("#g-purse").textContent = bits.join(" · ");
    }
    const card = (g) => {
      const has = own.find((o) => o.name === g.name);
      const name = escapeHtml(g.name), rar = `style="--rar:${RARITY_COLOR[g.rarity] || RARITY_COLOR.common}"`;
      const what = `${drinkIcon(g)}<span class="g-what"><b>${name}</b><span>${escapeHtml(g.does)} · <span class="rl" style="display:inline">${escapeHtml(g.rarity_label)}</span></span></span>`;
      if (has) return `<div class="g-item got" ${rar} title="${escapeHtml(g.note)}">${what}<span class="g-does">${useBtn(has, out, `g-use${has.on ? " on" : ""}`, useWord(has))}<button class="g-use g-sell" data-gear="sell" data-item="${name}" data-for="${Number(has.sells_for)}" aria-disabled="${out}" aria-label="Sell ${name} for ${fmt(has.sells_for)} coins">Sell ${ICON_COIN(13)}${fmt(has.sells_for)}</button></span></div>`;
      const price = `<span class="g-price">${ICON_COIN(16)}${fmt(g.price)}</span>`;
      if (!c) return `<div class="g-item" ${rar} title="${escapeHtml(g.note)}">${what}${price}</div>`;
      return `<button class="g-item" ${rar} data-gear="buy" data-item="${name}" aria-disabled="${out || g.price > gold}" title="${escapeHtml(g.note)}" aria-label="Buy ${name}, ${escapeHtml(g.does)}, ${fmt(g.price)} coins">${what}${price}</button>`;
    };
    const list = gunsEl.querySelector(".g-list");
    const key = JSON.stringify([!!c, gold, out, own]);
    if (list.__html === key) return;
    list.__html = key;
    const at = list.contains(document.activeElement) ? document.activeElement.dataset.item : null, top = list.scrollTop;
    list.innerHTML = [...new Set(gunStock.map((g) => g.kind))]
      .map((k) => `<h3>${escapeHtml(k)}</h3><div class="g-grid">${gunStock.filter((g) => g.kind === k).map(card).join("")}</div>`).join("");
    list.scrollTop = top;
    const same = at && [...list.querySelectorAll("button")].find((b) => b.dataset.item === at);
    if (at && !same) gunsEl.querySelector(".g-close").focus();
    if (same) same.focus({ preventScroll: true });
  }
  function gunsSay(text, how) {
    const foot = gunsEl.querySelector(".g-foot");
    if (foot) { foot.className = `g-foot ${how || ""}`; foot.textContent = text; }
  }
  // The weapons and armour in their inventory, each a button to use it or put it away.
  function ownGear(c) {
    const has = (c && c.shop && c.shop.owned) || [];
    if (!has.length || !menuBuyer()) return "";
    const inv = c.inventory || {};
    const pic = (name) => drinkIcon([...(gunStock || []), ...(inv.pack || []), ...(inv.gear || [])].find((d) => d && d.icon && (d.name === name || String(d.name).endsWith(` ${name}`))));
    return `<div class="wb-own"><span>Weapons and armour:</span>${has.map((g) => useBtn(g, !!(c.bar && c.bar.passed_out), "", `${pic(g.name)}${useWord(g)} ${escapeHtml(g.name)}`)).join("")}</div>`;
  }
  // Buys, holds, wears or puts away what this button is for: from the board or the notebook.
  async function doGear(btn, says) {
    const who = menuBuyer();
    if (!who || menuBusy) return;
    const bar = (activeSheet && activeSheet.id === who.id && activeSheet.bar) || {};
    if (btn.getAttribute("aria-disabled") === "true") {
      says(bar.passed_out ? `${who.name} has passed out${bar.wakes_at ? ` and wakes at ${clock12(bar.wakes_at)}` : ""}.` : `${who.name} doesn't have enough coins for that.`, "no");
      return;
    }
    // Selling takes a second click, as what Harry gives is half what he'll want for it again.
    if (btn.dataset.gear === "sell" && !btn.classList.contains("sure")) {
      btn.classList.add("sure");
      btn.textContent = "Sure?";
      says(`Harry gives ${fmt(btn.dataset.for)} coins for the ${btn.dataset.item}. Click again to sell it.`);
      setTimeout(() => {
        if (!btn.isConnected || !btn.classList.contains("sure")) return;
        btn.classList.remove("sure");
        btn.innerHTML = `Sell ${ICON_COIN(13)}${fmt(btn.dataset.for)}`;
      }, 5000);
      return;
    }
    const board = gunsEl.querySelector(".g-board");
    menuBusy = true;
    if (board) board.classList.add("busy");
    try {
      const res = await fetch(`${who.at}/shop`, {
        method: "POST",
        headers: { "Content-Type": "application/json", Authorization: `Bearer ${who.token}` },
        body: JSON.stringify({ do: btn.dataset.gear, item: btn.dataset.item }),
      });
      if (!res.ok) { says((await res.text()).slice(0, 200) || "That didn't work just now.", "no"); return; }
      const got = await res.json();
      barChanged(who, got);
      paintGuns();
      if (notebook.classList.contains("open")) renderNotebook();
      says(got.text, "ok");
    } catch {
      says("Can't reach the game. Try again in a moment.", "no");
    } finally {
      menuBusy = false;
      if (board) board.classList.remove("busy");
    }
  }
  function closeGunShop() { gunsEl.classList.remove("open"); }
  gunsEl.addEventListener("click", (e) => {
    if (Date.now() - gunsAt <= 400) return;
    if (e.target === gunsEl) { closeGunShop(); return; }
    const b = e.target.closest("[data-gear]");
    if (b) doGear(b, gunsSay);
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && gunsEl.classList.contains("open")) { e.stopPropagation(); closeGunShop(); }
  }, true);
  window.__wbOpenGunShop = openGunShop;

  // ── The Car Dealership: Dave's price board ──
  // The same again: clicked in the showroom, asked for in the talk window, or put up by the
  // character's AI (SHOW_CARS). A car that's bought stays at the dealership until it's driven.
  let carStock = null, carsAt = 0, carsTypedAt = 0;
  const carsAskedSeen = {};
  function carsAsked(id, at) {
    if (!at || carsAskedSeen[id] === at) return;
    carsAskedSeen[id] = at;
    if (Date.now() - carsTypedAt < 45000) { carsTypedAt = 0; return; }
    openCars();
  }
  const driveBtn = (o, off, cls, inner) => `<button class="${cls}" data-car="${o.out ? "park" : "drive"}" data-item="${escapeHtml(o.name)}" aria-disabled="${off}" aria-label="${o.out ? "Park" : "Drive"} the ${escapeHtml(o.name)}">${inner}</button>`;
  async function openCars() {
    if (carsEl.classList.contains("open")) return;
    closeBarMenu();
    closeGunShop();
    closeGrocer();
    closeAuction();
    closeBank();
    closeCasino();
    const who = menuBuyer();
    carsEl.innerHTML = `<div class="g-board" role="dialog" aria-modal="true" aria-label="The Car Dealership's price board"><button class="g-close" aria-label="Close the price board">&times;</button>
      <div class="g-head"><b>DAVE'S CARS</b><span id="k-purse">Cars and trucks, in coins</span></div>
      <div class="g-list" tabindex="0">One moment...</div>
      <div class="g-foot" role="status"></div></div>`;
    carsEl.classList.add("open");
    carsAt = Date.now();
    carsEl.querySelector(".g-close").addEventListener("click", closeCars);
    carsEl.querySelector(".g-close").focus();
    carsEl.querySelector(".g-foot").textContent = who
      ? `Click a car to buy it for ${who.name}. It's kept here at the dealership, ready to drive.`
      : active && !watching
        ? `Only the browser ${active.name} was made in can buy things for them.`
        : "To buy a car, play as a character first.";
    const list = carsEl.querySelector(".g-list");
    try {
      if (!carStock) {
        const res = await fetch(`${apiBase}/api/cars`);
        if (!res.ok) throw new Error("no stock");
        carStock = (await res.json()).stock || [];
      }
      list.__html = "";
      paintCars();
    } catch {
      list.textContent = "Can't make out the prices just now. Try again in a moment.";
    }
  }
  function paintCars() {
    if (!carsEl.classList.contains("open") || !carStock) return;
    const who = menuBuyer();
    const c = who && activeSheet && activeSheet.id === who.id ? activeSheet : null;
    const gold = Number((c && c.gold) || 0), out = !!(c && c.bar && c.bar.passed_out);
    const own = (c && c.cars && c.cars.owned) || [];
    if (c) carsEl.querySelector("#k-purse").textContent = `${c.name} has ${fmt(gold)} coin${gold === 1 ? "" : "s"}${own.length ? ` · ${own.length} car${own.length === 1 ? "" : "s"}` : ""}`;
    const card = (g) => {
      const has = own.find((o) => o.name === g.name), name = escapeHtml(g.name);
      const what = `${drinkIcon(g)}<span class="g-what"><b>${name}</b><span>${escapeHtml(g.does)}</span></span>`;
      if (has) return `<div class="g-item got" title="${escapeHtml(g.note)}">${what}<span class="g-does">${driveBtn(has, out, `g-use${has.out ? " on" : ""}`, has.out ? "Park" : "Drive")}<button class="g-use g-sell" data-car="sell" data-item="${name}" data-for="${Number(has.sells_for)}" aria-disabled="${out}" aria-label="Sell the ${name} for ${fmt(has.sells_for)} coins">Sell ${ICON_COIN(13)}${fmt(has.sells_for)}</button></span></div>`;
      const price = `<span class="g-price">${ICON_COIN(16)}${fmt(g.price)}</span>`;
      if (!c) return `<div class="g-item" title="${escapeHtml(g.note)}">${what}${price}</div>`;
      return `<button class="g-item" data-car="buy" data-item="${name}" aria-disabled="${out || g.price > gold}" title="${escapeHtml(g.note)}" aria-label="Buy the ${name}, ${escapeHtml(g.does)}, ${fmt(g.price)} coins">${what}${price}</button>`;
    };
    const list = carsEl.querySelector(".g-list");
    const key = JSON.stringify([!!c, gold, out, own]);
    if (list.__html === key) return;
    list.__html = key;
    const at = list.contains(document.activeElement) ? document.activeElement.dataset.item : null, top = list.scrollTop;
    list.innerHTML = [...new Set(carStock.map((g) => g.kind))]
      .map((k) => `<h3>${escapeHtml(k)}</h3><div class="g-grid">${carStock.filter((g) => g.kind === k).map(card).join("")}</div>`).join("");
    list.scrollTop = top;
    const same = at && [...list.querySelectorAll("button")].find((b) => b.dataset.item === at);
    if (at) (same || carsEl.querySelector(".g-close")).focus({ preventScroll: true });
  }
  function carsSay(text, how) {
    const foot = carsEl.querySelector(".g-foot");
    if (foot) { foot.className = `g-foot ${how || ""}`; foot.textContent = text; }
  }
  // The cars they have, in the notebook: each a button to take it out or put it back.
  function ownCars(c) {
    const has = (c && c.cars && c.cars.owned) || [];
    if (!has.length || !menuBuyer()) return "";
    return `<div class="wb-own"><span>Cars, kept at the Car Dealership:</span>${has.map((o) => driveBtn(o, !!(c.bar && c.bar.passed_out), "", `${o.out ? "Park" : "Drive"} ${escapeHtml(o.name)}`)).join("")}</div>`;
  }
  async function doCar(btn, says) {
    const who = menuBuyer();
    if (!who || menuBusy) return;
    const bar = (activeSheet && activeSheet.id === who.id && activeSheet.bar) || {}, what = btn.dataset.car, item = btn.dataset.item;
    if (btn.getAttribute("aria-disabled") === "true") {
      says(bar.passed_out ? `${who.name} has passed out${bar.wakes_at ? ` and wakes at ${clock12(bar.wakes_at)}` : ""}.` : `${who.name} doesn't have enough coins for that.`, "no");
      return;
    }
    // (As at the gun shop, selling takes a second click.)
    if (what === "sell" && !btn.classList.contains("sure")) {
      btn.classList.add("sure");
      btn.textContent = "Sure?";
      says(`Dave gives ${fmt(btn.dataset.for)} coins for the ${item}. Click again to sell it.`);
      setTimeout(() => {
        if (!btn.isConnected || !btn.classList.contains("sure")) return;
        btn.classList.remove("sure");
        btn.innerHTML = `Sell ${ICON_COIN(13)}${fmt(btn.dataset.for)}`;
      }, 5000);
      return;
    }
    const board = carsEl.querySelector(".g-board");
    menuBusy = true;
    if (board) board.classList.add("busy");
    try {
      const res = await fetch(`${who.at}/car`, {
        method: "POST",
        headers: { "Content-Type": "application/json", Authorization: `Bearer ${who.token}` },
        body: JSON.stringify({ do: what, item, to: "" }),
      });
      if (!res.ok) { says((await res.text()).slice(0, 200) || "That didn't work just now.", "no"); return; }
      const got = await res.json();
      barChanged(who, got);
      paintCars();
      // (Out of the way of the drive.)
      if (what === "drive") { closeCars(); closeNotebook(); toast(got.text); return; }
      if (notebook.classList.contains("open")) renderNotebook();
      says(got.text, "ok");
    } catch {
      says("Can't reach the game. Try again in a moment.", "no");
    } finally {
      menuBusy = false;
      if (board) board.classList.remove("busy");
    }
  }
  function closeCars() { carsEl.classList.remove("open"); }
  carsEl.addEventListener("click", (e) => {
    if (Date.now() - carsAt <= 400) return;
    if (e.target === carsEl) { closeCars(); return; }
    const b = e.target.closest("[data-car]");
    if (b) doCar(b, carsSay);
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && carsEl.classList.contains("open")) { e.stopPropagation(); closeCars(); }
  }, true);
  window.__wbOpenCars = openCars;

  // ── The General Store: Gwen's price list ──
  // The same again: clicked in the store (the list on the counter, or the shelves), asked for in the
  // talk window, or put up by the character's AI (SHOW_GROCERIES). Food goes in the inventory.
  let grocerStock = null, grocerAt = 0, grocerTypedAt = 0;
  const grocerAskedSeen = {};
  function grocerAsked(id, at) {
    if (!at || grocerAskedSeen[id] === at) return;
    grocerAskedSeen[id] = at;
    if (Date.now() - grocerTypedAt < 45000) { grocerTypedAt = 0; return; }
    openGrocer();
  }
  async function openGrocer() {
    if (grocerEl.classList.contains("open")) return;
    closeBarMenu();
    closeGunShop();
    closeCars();
    closeAuction();
    closeBank();
    closeCasino();
    const who = menuBuyer();
    grocerEl.innerHTML = `<div class="g-board" role="dialog" aria-modal="true" aria-label="The General Store's price list"><button class="g-close" aria-label="Close the price list">&times;</button>
      <div class="g-head"><b>GWEN'S GROCERIES</b><span id="f-purse">Fresh food, in coins</span></div>
      <div class="g-list" tabindex="0">One moment...</div>
      <div class="g-own"></div>
      <div class="g-foot" role="status"></div></div>`;
    grocerEl.classList.add("open");
    grocerAt = Date.now();
    grocerEl.querySelector(".g-close").addEventListener("click", closeGrocer);
    grocerEl.querySelector(".g-close").focus();
    grocerEl.querySelector(".g-foot").textContent = who
      ? `Click something to buy it. It goes in ${who.name}'s inventory, to eat whenever you like.`
      : active && !watching
        ? `Only the browser ${active.name} was made in can buy things for them.`
        : "To buy something, play as a character first.";
    const list = grocerEl.querySelector(".g-list");
    try {
      if (!grocerStock) {
        const res = await fetch(`${apiBase}/api/groceries`);
        if (!res.ok) throw new Error("no stock");
        grocerStock = (await res.json()).stock || [];
      }
      list.__html = "";
      paintGrocer();
    } catch {
      list.textContent = "Can't make out the prices just now. Try again in a moment.";
    }
  }
  // The food in their inventory, each a button that has them eat one.
  function ownFood(c) {
    const has = (c && c.grocer && c.grocer.carrying) || [];
    if (!has.length || !menuBuyer()) return "";
    const pic = (name) => drinkIcon([...(grocerStock || []), ...((c.inventory && c.inventory.pack) || [])].find((d) => d.name === name && d.icon));
    return `<div class="wb-own"><span>In the inventory:</span>${has.map((d) => `<button data-food="eat" data-item="${escapeHtml(d.name)}" aria-disabled="${!!(c.bar && c.bar.passed_out)}">${pic(d.name)}${d.drunk ? "Drink" : "Eat"} ${escapeHtml(d.name)}${d.qty > 1 ? ` (${fmt(d.qty)})` : ""}</button>`).join("")}</div>`;
  }
  function paintGrocer() {
    if (!grocerEl.classList.contains("open") || !grocerStock) return;
    const who = menuBuyer();
    const c = who && activeSheet && activeSheet.id === who.id ? activeSheet : null;
    const gold = Number((c && c.gold) || 0), out = !!(c && c.bar && c.bar.passed_out), f = (c && c.grocer) || {};
    if (c) grocerEl.querySelector("#f-purse").textContent = `${c.name} has ${fmt(gold)} coin${gold === 1 ? "" : "s"}${f.full_health ? ` · health ${fmt(f.health)} of ${fmt(f.full_health)}` : ""}`;
    const own = grocerEl.querySelector(".g-own"), html = ownFood(c);
    if (own.__html !== html) {
      const at = own.contains(document.activeElement) ? document.activeElement.dataset.item : null;
      own.innerHTML = own.__html = html;
      if (at) ([...own.querySelectorAll("button")].find((b) => b.dataset.item === at) || grocerEl.querySelector(".g-close")).focus();
    }
    const list = grocerEl.querySelector(".g-list"), key = JSON.stringify([!!c, gold, out]);
    if (list.__html === key) return;
    list.__html = key;
    const card = (g) => {
      const name = escapeHtml(g.name), does = `+${fmt(g.heals)} health`;
      const inner = `${drinkIcon(g)}<span class="g-what"><b>${name}</b><span>${does}</span></span><span class="g-price">${ICON_COIN(16)}${fmt(g.price)}</span>`;
      if (!c) return `<div class="g-item" title="${escapeHtml(g.note)}">${inner}</div>`;
      return `<button class="g-item" data-food="buy" data-item="${name}" aria-disabled="${out || g.price > gold}" title="${escapeHtml(g.note)}" aria-label="Buy ${name}, ${does}, ${fmt(g.price)} coins">${inner}</button>`;
    };
    const at = list.contains(document.activeElement) ? document.activeElement.dataset.item : null, top = list.scrollTop;
    list.innerHTML = [...new Set(grocerStock.map((g) => g.kind))]
      .map((k) => `<h3>${escapeHtml(k)}</h3><div class="g-grid">${grocerStock.filter((g) => g.kind === k).map(card).join("")}</div>`).join("");
    list.scrollTop = top;
    const same = at && [...list.querySelectorAll("button")].find((b) => b.dataset.item === at);
    if (at) (same || grocerEl.querySelector(".g-close")).focus({ preventScroll: true });
  }
  function grocerSays(text, how) {
    const foot = grocerEl.querySelector(".g-foot");
    if (foot) { foot.className = `g-foot ${how || ""}`; foot.textContent = text; }
  }
  // Buys a thing to eat, or eats one: from the list or the notebook.
  async function doFood(btn, says) {
    const who = menuBuyer();
    if (!who || menuBusy) return;
    if (btn.getAttribute("aria-disabled") === "true") {
      const bar = (activeSheet && activeSheet.id === who.id && activeSheet.bar) || {};
      says(bar.passed_out ? `${who.name} has passed out${bar.wakes_at ? ` and wakes at ${clock12(bar.wakes_at)}` : ""}.` : `${who.name} doesn't have enough coins for that.`, "no");
      return;
    }
    await atTheShop(who, "grocer", { do: btn.dataset.food, item: btn.dataset.item, qty: 1 }, grocerEl, says);
  }
  // Asks the game for something at the store or the Auction House, and says what came of it.
  async function atTheShop(who, where, body, el, says) {
    const board = el.querySelector(".g-board");
    menuBusy = true;
    if (board) board.classList.add("busy");
    try {
      const res = await fetch(`${who.at}/${where}`, {
        method: "POST",
        headers: { "Content-Type": "application/json", Authorization: `Bearer ${who.token}` },
        body: JSON.stringify(body),
      });
      if (!res.ok) { says((await res.text()).slice(0, 240) || "That didn't work just now.", "no"); return null; }
      const got = await res.json();
      barChanged(who, got);
      paintGrocer();
      if (notebook.classList.contains("open")) renderNotebook();
      says(got.text, "ok");
      return got;
    } catch {
      says("Can't reach the game. Try again in a moment.", "no");
      return null;
    } finally {
      menuBusy = false;
      if (board) board.classList.remove("busy");
    }
  }
  function closeGrocer() { grocerEl.classList.remove("open"); }
  grocerEl.addEventListener("click", (e) => {
    if (Date.now() - grocerAt <= 400) return;
    if (e.target === grocerEl) { closeGrocer(); return; }
    const b = e.target.closest("[data-food]");
    if (b) doFood(b, grocerSays);
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && grocerEl.classList.contains("open")) { e.stopPropagation(); closeGrocer(); }
  }, true);
  window.__wbOpenGrocer = openGrocer;

  // ── The Auction House: Auctioneer Abe's board ──
  // Three pages: what's up, with a box to bid in; putting something of theirs up (what, how many,
  // what the bidding starts at, and for how long); and what's theirs. It's clicked in the Auction
  // House, asked for in the talk window, or put up by the character's AI (SHOW_AUCTION).
  let house = null, houseOff = 0, auctionAt = 0, auctionTypedAt = 0, auctionTab = "up", auctionPick = 0, auctionTimer = 0;
  let auctionForm = { qty: 1, start: "", long: 1, unit: 3600 };
  const bidsTyped = {}, auctionAskedSeen = {}, auctionWordSeen = {}, journeyWordSeen = {};
  function auctionAsked(id, at) {
    if (!at || auctionAskedSeen[id] === at) return;
    auctionAskedSeen[id] = at;
    if (Date.now() - auctionTypedAt < 45000) { auctionTypedAt = 0; return; }
    openAuction({});
  }
  // They've got where they were going, or done what they went for (it's in the talk window as well).
  function journeyWord(c) {
    const w = c.journey_word;
    if (!w || journeyWordSeen[c.id] === w.at) return;
    journeyWordSeen[c.id] = w.at;
    if (Date.now() - w.at < 60000 && w.text) toast(w.text);
  }
  // Something of theirs has sold, or they've won or been outbid (it's in the talk window as well).
  function auctionWord(c) {
    const w = c.auction_word;
    if (!w || auctionWordSeen[c.id] === w.at) return;
    auctionWordSeen[c.id] = w.at;
    if (Date.now() - w.at < 60000) toast(`Auction House: ${w.text}`);
  }
  const UNITS = [[60, "minutes"], [3600, "hours"], [86400, "days"]];
  const CHIPS = [[5, 60, "5 min"], [30, 60, "30 min"], [1, 3600, "1 hour"], [6, 3600, "6 hours"], [1, 86400, "1 day"], [7, 86400, "7 days"]];
  function lasting(secs) {
    const s = Math.max(0, Math.round(secs));
    const parts = [[Math.floor(s / 86400), "day"], [Math.floor((s % 86400) / 3600), "hour"], [Math.floor((s % 3600) / 60), "minute"], [s % 60, "second"]];
    return parts.filter(([n]) => n > 0).slice(0, 2).map(([n, w]) => `${n} ${w}${n === 1 ? "" : "s"}`).join(" ") || "a moment";
  }
  const houseNow = () => (Date.now() + houseOff) / 1000;
  const coins = (n) => `${fmt(n)} coin${Number(n) === 1 ? "" : "s"}`;
  const houseFee = (n) => Math.ceil((Number(n) * ((house && house.fee_percent) || 15)) / 100);
  async function openAuction(ask) {
    const sell = ask && typeof ask.sell === "string" ? ask : null;
    if (sell) {
      auctionTab = "sell";
      const has = ((activeSheet && activeSheet.auction && activeSheet.auction.to_sell) || []), want = sell.sell.toLowerCase().split(" ").filter(Boolean);
      const it = want.length ? has.find((h) => want.every((w) => h.name.toLowerCase().includes(w.replace(/s$/, "")))) : null;
      auctionPick = it ? it.id : 0;
      const unit = sell.secs ? [...UNITS].reverse().find(([u]) => sell.secs % u === 0) : null;
      auctionForm = { qty: it ? Math.min(sell.qty || it.qty, it.qty) : 1, start: sell.start || (it ? firstPrice(it) : ""), long: unit ? sell.secs / unit[0] : 1, unit: unit ? unit[0] : 3600 };
    } else if (!auctionEl.classList.contains("open")) auctionTab = "up";
    if (auctionEl.classList.contains("open")) { paintAuction(true); return; }
    closeBarMenu();
    closeGunShop();
    closeCars();
    closeGrocer();
    closeBank();
    closeCasino();
    const who = menuBuyer();
    auctionEl.innerHTML = `<div class="g-board" role="dialog" aria-modal="true" aria-label="The Auction House"><button class="g-close" aria-label="Close the auction board">&times;</button>
      <div class="g-head"><b>THE AUCTION HOUSE</b><span id="a-purse">The house keeps 15% of every sale</span></div>
      <div class="a-tabs" role="tablist"></div>
      <div class="g-list" tabindex="0">One moment...</div>
      <div class="g-foot" role="status"></div></div>`;
    auctionEl.classList.add("open");
    auctionAt = Date.now();
    auctionEl.querySelector(".g-close").addEventListener("click", closeAuction);
    auctionEl.querySelector(".g-close").focus();
    auctionEl.querySelector(".g-foot").textContent = who
      ? "Bids are paid when they're made, and come straight back if somebody goes higher."
      : active && !watching
        ? `Only the browser ${active.name} was made in can bid for them.`
        : "To bid or sell, play as a character first.";
    auctionTimer = setInterval(auctionTick, 1000);
    await loadAuction();
  }
  let auctionLoads = 0;
  async function loadAuction() {
    const n = ++auctionLoads;
    try {
      const who = menuBuyer();
      const res = await fetch(`${apiBase}/api/worlds/${encodeURIComponent(who ? active.world : townOf(onScreen()))}/auction${who ? `?for=${encodeURIComponent(who.id)}` : ""}`);
      if (!res.ok) throw new Error("no board");
      const got = await res.json();
      if (n !== auctionLoads) return;
      house = got;
      houseOff = house.now * 1000 - Date.now();
      paintAuction();
    } catch {
      const list = auctionEl.querySelector(".g-list");
      if (list && !list.__html) list.textContent = "Can't make out the board just now. Try again in a moment.";
    }
  }
  // The clocks on the lots go down by the second; the board's looked at again every few.
  let auctionTicks = 0;
  function auctionTick() {
    auctionEl.querySelectorAll("[data-ends]").forEach((el) => { el.textContent = lasting(Number(el.dataset.ends) - houseNow()); });
    if (++auctionTicks % 4 === 0 && !menuBusy) loadAuction();
  }
  const firstPrice = (it) => Math.max(2, Math.floor((it.worth || 20) / 2));
  function paintAuction(anew) {
    if (!auctionEl.classList.contains("open") || !house) return;
    const who = menuBuyer();
    const c = who && activeSheet && activeSheet.id === who.id ? activeSheet : null;
    const gold = Number((c && c.gold) || 0), out = !!(c && c.bar && c.bar.passed_out);
    const lots = (house.lots || []).filter((l) => l.ends > houseNow()), has = (c && c.auction && c.auction.to_sell) || [];
    const mine = lots.filter((l) => l.yours), winning = lots.filter((l) => l.winning);
    if (!c && auctionTab !== "up") auctionTab = "up";
    if (c) auctionEl.querySelector("#a-purse").textContent = `${c.name} has ${coins(gold)} · the house keeps ${house.fee_percent}% of every sale`;
    const tabs = [["up", `Up for auction (${lots.length})`], ...(c ? [["sell", "Sell something"], ["mine", `Yours (${mine.length + winning.length})`]] : [])];
    const tabsHtml = tabs.map(([k, w]) => `<button role="tab" data-atab="${k}" aria-selected="${auctionTab === k}">${w}</button>`).join("");
    const tabsEl = auctionEl.querySelector(".a-tabs");
    if (tabsEl.__html !== tabsHtml) {
      const at = tabsEl.contains(document.activeElement) ? document.activeElement.dataset.atab : null;
      tabsEl.innerHTML = tabsEl.__html = tabsHtml;
      if (at) tabsEl.querySelector(`[data-atab="${at}"]`)?.focus();
    }
    const list = auctionEl.querySelector(".g-list");
    const key = JSON.stringify([auctionTab, !!c, gold, out, lots.map((l) => [l.id, l.top, l.bids, l.bidder]), auctionTab === "sell" ? [has.map((h) => [h.id, h.qty]), auctionPick] : 0, (house.sold || []).length, ((house.sold || [])[0] || {}).what]);
    if (!anew && list.__html === key) return;
    list.__html = key;
    const focus = list.contains(document.activeElement) ? document.activeElement.id || (document.activeElement.dataset.pick && `pick${document.activeElement.dataset.pick}`) : "", top = list.scrollTop;
    list.innerHTML = auctionTab === "sell" ? sellPage(has, out) : auctionTab === "mine" ? minePage(mine, winning, out) : upPage(lots, c, gold, out);
    list.scrollTop = top;
    if (focus) (document.getElementById(focus) || auctionEl.querySelector(".g-close")).focus({ preventScroll: true });
    if (auctionTab === "sell") sellSum();
  }
  const rarOf = (it) => `style="--rar:${RARITY_COLOR[it.rarity] || RARITY_COLOR.common}"`;
  function lotCard(l, tail) {
    const price = l.bids ? `${l.bids} bid${l.bids === 1 ? "" : "s"}, top ${escapeHtml(l.bidder)}` : "starting bid";
    return `<div class="g-item" ${rarOf(l)} title="${escapeHtml(l.description || "")}">${drinkIcon(l)}<span class="g-what"><b>${escapeHtml(l.what)}</b><span>from ${escapeHtml(l.seller)} · <span class="rl" style="display:inline">${escapeHtml(l.rarity_label)}</span></span><span><b style="display:inline" data-ends="${Number(l.ends)}">${lasting(l.ends - houseNow())}</b> left</span></span>
      <span class="g-what" style="flex:0 1 auto;text-align:right"><span class="g-price">${ICON_COIN(16)}${fmt(l.bids ? l.top : l.start)}</span><span>${price}</span></span>${tail}</div>`;
  }
  function upPage(lots, c, gold, out) {
    const tail = (l) => {
      if (!c) return "";
      if (l.yours) return `<span class="a-bid"><span class="a-how">${escapeHtml(c.name)}'s own</span></span>`;
      const typed = Number(bidsTyped[l.id]) >= l.next ? Number(bidsTyped[l.id]) : l.next;
      return `<span class="a-bid"><span class="a-how">${l.winning ? "You have the top bid" : `Next bid: ${fmt(l.next)} or more`}</span><input id="bid${Number(l.id)}" data-lot="${Number(l.id)}" type="number" inputmode="numeric" min="${Number(l.next)}" step="1" value="${typed}" aria-label="How many coins to bid on the ${escapeHtml(l.what)}"><button class="g-use g-sell" data-bid="${Number(l.id)}" aria-disabled="${out || l.next - (l.winning ? l.top : 0) > gold}" aria-label="Bid on the ${escapeHtml(l.what)}">${l.winning ? "Raise" : "Bid"}</button></span>`;
    };
    const sold = (house.sold || []).slice(0, 6);
    return (lots.length ? `<div class="g-grid">${lots.map((l) => lotCard(l, tail(l))).join("")}</div>` : `<div class="a-note">Nothing's up just now. ${c ? "Put something up yourself, or look in again soon." : "Look in again soon."}</div>`)
      + (sold.length ? `<h3>Lately sold</h3><div class="a-note">${sold.map((s) => `${escapeHtml(s.what)}, ${escapeHtml(s.seller)} to ${escapeHtml(s.buyer)}, ${coins(s.price)}`).join("<br>")}</div>` : "");
  }
  function minePage(mine, winning, out) {
    const down = (l) => (l.bids ? `<span class="a-bid"><span class="a-how">You'd get ${coins(l.top - houseFee(l.top))} after the fee</span></span>` : `<span class="a-bid"><span class="a-how">No bids yet</span><button class="g-use" data-down="${Number(l.id)}" aria-disabled="${out}" aria-label="Take the ${escapeHtml(l.what)} down">Take it down</button></span>`);
    return `<h3>You're selling</h3>${mine.length ? `<div class="g-grid">${mine.map((l) => lotCard(l, down(l))).join("")}</div>` : `<div class="a-note">Nothing up at the moment.</div>`}
      <h3>You have the top bid on</h3>${winning.length ? `<div class="g-grid">${winning.map((l) => lotCard(l, "")).join("")}</div>` : `<div class="a-note">Nothing just now.</div>`}`;
  }
  function sellPage(has, out) {
    if (!has.length) return `<div class="a-note">There's nothing in the inventory to sell. Harry, Gwen and Larry all sell things that can be auctioned, and so can anything your AI makes.</div>`;
    const it = has.find((h) => h.id === auctionPick), f = auctionForm;
    const pick = has.map((h) => `<button class="g-item${h.id === auctionPick ? " on" : ""}" id="pick${Number(h.id)}" ${rarOf(h)} data-pick="${Number(h.id)}" aria-pressed="${h.id === auctionPick}">${drinkIcon(h)}<span class="g-what"><b>${escapeHtml(h.name)}${h.qty > 1 ? ` (${fmt(h.qty)})` : ""}</b><span>${h.worth ? `Worth about ${coins(h.worth)}${h.qty > 1 ? " each" : ""}` : "One of a kind"}</span></span></button>`).join("");
    const form = !it ? "" : `<div class="a-form">
      ${it.qty > 1 ? `<div class="a-row"><label for="a-qty">How many</label><input id="a-qty" type="number" inputmode="numeric" min="1" max="${Number(it.qty)}" step="1" value="${Number(f.qty) || 1}"><span>of ${fmt(it.qty)}</span></div>` : ""}
      <div class="a-row"><label for="a-start">Bidding starts at</label><input id="a-start" type="number" inputmode="numeric" min="2" step="1" value="${Number(f.start) || ""}"><span>coins</span></div>
      <div class="a-row"><label for="a-long">Up for</label><input id="a-long" type="number" inputmode="numeric" min="1" step="1" value="${Number(f.long) || ""}"><select id="a-unit" aria-label="Minutes, hours or days">${UNITS.map(([u, w]) => `<option value="${u}"${u === Number(f.unit) ? " selected" : ""}>${w}</option>`).join("")}</select>
        <span class="a-chips">${CHIPS.map(([n, u, w]) => `<button data-long="${n}" data-unit="${u}" aria-pressed="false">${w}</button>`).join("")}</span></div>
      <div class="a-sum"></div>
      <button class="a-go" id="a-go" aria-disabled="${out}">Put it up for auction</button></div>`;
    return `<h3>What are you selling?</h3><div class="g-grid">${pick}</div>${form}`;
  }
  // What it all comes to, kept up with what's typed.
  function sellSum() {
    const sum = auctionEl.querySelector(".a-sum"), f = auctionForm;
    if (!sum) return;
    const secs = Number(f.long) * Number(f.unit), start = Number(f.start);
    auctionEl.querySelectorAll("[data-long]").forEach((b) => b.setAttribute("aria-pressed", String(Number(b.dataset.long) * Number(b.dataset.unit) === secs)));
    const it = ((activeSheet && activeSheet.auction && activeSheet.auction.to_sell) || []).find((h) => h.id === auctionPick);
    const when = secs >= 60 && secs <= 7 * 86400 ? `It's up until ${new Date(Date.now() + secs * 1000).toLocaleString([], { weekday: "short", hour: "numeric", minute: "2-digit" })}.` : "It can be up for anything from 1 minute to 7 days.";
    const fee = start >= 2 ? ` If it sells for ${coins(start)}, the house keeps ${fmt(houseFee(start))} (${(house && house.fee_percent) || 15}%) and you get ${fmt(start - houseFee(start))}. No sale, no fee.` : " Bidding has to start at 2 coins or more.";
    sum.textContent = when + fee + (it && !it.worth ? " It's one of a kind, so only other players will bid on it." : "");
  }
  function auctionSays(text, how) {
    const foot = auctionEl.querySelector(".g-foot");
    if (foot) { foot.className = `g-foot ${how || ""}`; foot.textContent = text; }
  }
  async function doAuction(body, off) {
    const who = menuBuyer();
    if (!who || menuBusy) return false;
    if (off) {
      const bar = (activeSheet && activeSheet.id === who.id && activeSheet.bar) || {};
      auctionSays(bar.passed_out ? `${who.name} has passed out${bar.wakes_at ? ` and wakes at ${clock12(bar.wakes_at)}` : ""}.` : `${who.name} doesn't have enough coins for that.`, "no");
      return false;
    }
    const got = await atTheShop(who, "auction", body, auctionEl, auctionSays);
    await loadAuction();
    return !!got;
  }
  function closeAuction() { auctionEl.classList.remove("open"); clearInterval(auctionTimer); }
  auctionEl.addEventListener("input", (e) => {
    const el = e.target;
    if (el.dataset.lot) bidsTyped[el.dataset.lot] = el.value;
    const k = { "a-qty": "qty", "a-start": "start", "a-long": "long", "a-unit": "unit" }[el.id];
    if (k) { auctionForm[k] = el.value; sellSum(); }
  });
  auctionEl.addEventListener("click", async (e) => {
    if (Date.now() - auctionAt <= 400) return;
    if (e.target === auctionEl) { closeAuction(); return; }
    const b = e.target.closest("button");
    if (!b) return;
    const off = b.getAttribute("aria-disabled") === "true", d = b.dataset;
    if (d.atab) { auctionTab = d.atab; paintAuction(); }
    else if (d.pick) {
      auctionPick = Number(d.pick);
      const it = ((activeSheet.auction && activeSheet.auction.to_sell) || []).find((h) => h.id === auctionPick);
      auctionForm = { ...auctionForm, qty: 1, start: it ? firstPrice(it) : "" };
      paintAuction();
      auctionEl.querySelector(".a-form")?.scrollIntoView({ block: "nearest" });
    } else if (d.long) {
      Object.assign(auctionForm, { long: Number(d.long), unit: Number(d.unit) });
      auctionEl.querySelector("#a-long").value = d.long;
      auctionEl.querySelector("#a-unit").value = d.unit;
      sellSum();
    } else if (d.bid) {
      const amount = Number(auctionEl.querySelector(`#bid${d.bid}`).value);
      if (!(amount > 0) || amount % 1) { auctionSays("Say how many coins to bid.", "no"); return; }
      if (await doAuction({ do: "bid", item: d.bid, amount }, off)) delete bidsTyped[d.bid];
    } else if (d.down) doAuction({ do: "cancel", item: d.down }, off);
    else if (b.id === "a-go") {
      const f = auctionForm, secs = Math.round(Number(f.long) * Number(f.unit)), start = Number(f.start), qty = Number(f.qty) || 1;
      if (!(start >= 2) || start % 1) { auctionSays("Bidding has to start at 2 coins or more.", "no"); return; }
      if (!(secs >= 60 && secs <= 7 * 86400)) { auctionSays("It can be up for anything from 1 minute to 7 days.", "no"); return; }
      if (await doAuction({ do: "list", item: String(auctionPick), qty, start, secs }, off)) { auctionPick = 0; auctionTab = "mine"; paintAuction(); }
    }
  });
  auctionEl.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && e.target.dataset && e.target.dataset.lot) auctionEl.querySelector(`[data-bid="${e.target.dataset.lot}"]`)?.click();
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && auctionEl.classList.contains("open")) { e.stopPropagation(); closeAuction(); }
  }, true);
  window.__wbOpenAuction = () => openAuction({});

  // ── The bank: Banker Bill's board ──
  // It opens the way the others do: clicked on the counter (or the vault), asked for in the talk
  // window, or put up by the character's AI (SHOW_BANK). Savings on one side and a loan on the
  // other, each with a box for how many coins, and the passbook underneath.
  let bankAt = 0, bankTypedAt = 0;
  const bankAskedSeen = {};
  function bankAsked(id, at) {
    if (!at || bankAskedSeen[id] === at) return;
    bankAskedSeen[id] = at;
    if (Date.now() - bankTypedAt < 45000) { bankTypedAt = 0; return; }
    openBank();
  }
  // "12 coins", "1 coin", "12.35 coins".
  function money(n) {
    const v = Number(n || 0);
    return `${v % 1 ? v.toFixed(2) : fmt(v)} coin${v === 1 ? "" : "s"}`;
  }
  // What it offers everybody, for when there's no character to show it for.
  const BANK_TERMS = { open: false, savings: 0, savings_pct: 3, earns_up_to: 500, owed: 0, to_clear: 0, limit: 50, most_lent: 250, loan_pct: 5, loan_days: 7, day_minutes: 24, book: [] };
  function openBank() {
    if (bankEl.classList.contains("open")) return;
    closeBarMenu();
    closeGunShop();
    closeCars();
    closeGrocer();
    closeAuction();
    closeCasino();
    const who = menuBuyer();
    const box = (id, label) => (who ? `<input id="${id}" type="number" inputmode="numeric" min="1" step="1" placeholder="How many coins?" aria-label="${label}">` : "");
    bankEl.innerHTML = `<div class="b-board" role="dialog" aria-modal="true" aria-label="Pioneer Bank"><button class="b-close" aria-label="Close the bank's board">&times;</button>
      <div class="b-head"><b>PIONEER BANK</b><span id="b-purse">Savings and loans</span></div>
      <div class="b-body">
        <div class="b-two">
          <section class="b-card"><h3>Savings</h3><div class="b-sum" id="b-saved"></div><p class="b-why" id="b-saved-why"></p>${box("b-in", "Coins to put in or take out")}<div class="b-btns" id="b-in-btns"></div></section>
          <section class="b-card"><h3>Loan</h3><div class="b-sum" id="b-owed"></div><p class="b-why" id="b-owed-why"></p>${box("b-loan", "Coins to borrow or pay back")}<div class="b-btns" id="b-loan-btns"></div></section>
        </div>
        <section class="b-book" id="b-book" hidden></section>
      </div>
      <div class="b-foot" role="status"></div></div>`;
    bankEl.classList.add("open");
    bankAt = Date.now();
    bankEl.querySelector(".b-close").addEventListener("click", closeBank);
    bankEl.querySelector(".b-close").focus();
    bankSays(who ? "Say how many coins, then what to do with them. Banker Bill sees to the rest."
      : active && !watching ? `Only the browser ${active.name} was made in can bank for them.` : "To open an account, play as a character first.");
    bankEl.querySelector("#b-in")?.addEventListener("keydown", (e) => { if (e.key === "Enter") doBank(bankEl.querySelector('[data-bank="deposit"]')); });
    bankEl.querySelector("#b-loan")?.addEventListener("keydown", (e) => { if (e.key === "Enter") doBank(bankEl.querySelector('#b-loan-btns button')); });
    paintBank();
  }
  function paintBank() {
    if (!bankEl.classList.contains("open")) return;
    const who = menuBuyer();
    const c = who && activeSheet && activeSheet.id === who.id ? activeSheet : null;
    const b = (c && c.bank) || BANK_TERMS;
    const gold = Number((c && c.gold) || 0);
    const out = !!(c && c.bar && c.bar.passed_out);
    const put = (id, html) => { const el = bankEl.querySelector(id); if (el.__html !== html) el.innerHTML = el.__html = html; return el; };
    const sum = (n) => { const v = Number(n || 0); return `${v % 1 ? v.toFixed(2) : fmt(v)} <small>coin${v === 1 ? "" : "s"}</small>`; };
    if (c) put("#b-purse", `${escapeHtml(c.name)} has ${money(gold)} in hand`);
    put("#b-saved", b.open ? sum(b.savings) : "No account yet");
    put("#b-saved-why", `Earns ${b.savings_pct}% a town day (${b.day_minutes} minutes) on up to ${fmt(b.earns_up_to)} coins.${b.open ? "" : " Opening one is free."}`);
    put("#b-owed", b.owed ? `${sum(b.owed)} <small>owed</small>` : `Up to ${fmt(b.limit)} <small>coins</small>`);
    put("#b-owed-why", b.overdue
      ? "Overdue! Bill takes it out of anything put in savings, and will lend less next time."
      : b.owed
        ? `Due ${escapeHtml(b.due)}. ${b.loan_pct}% of the loan is added each town day until it's paid.`
        : `${b.loan_pct}% is added each town day, and it's due in ${b.loan_days}. Pay on time and the limit goes up, to ${fmt(b.most_lent)}.`)
      .classList.toggle("late", !!b.overdue);
    if (!c) return;
    const btn = (what, label, off, cls = "", amount = "") => `<button data-bank="${what}" ${amount ? `data-amount="${amount}"` : ""} class="${cls}" aria-disabled="${!!(out || off)}">${label}</button>`;
    // (Painted again without losing the place of whoever's going through them by keyboard.)
    const at = bankEl.contains(document.activeElement) ? document.activeElement.textContent : "";
    put("#b-in-btns", btn("deposit", "Put in", gold < 1) + btn("withdraw", "Take out", b.savings < 1)
      + (b.open ? btn("deposit", "Put in all", gold < 1, "alt", "all") + btn("withdraw", "Take out all", b.savings < 1, "alt", "all") : btn("open", "Just open an account", false, "alt wide")));
    put("#b-loan-btns", b.owed
      ? btn("repay", "Pay back", gold < 1) + btn("repay", gold >= b.to_clear ? `Pay it all (${fmt(b.to_clear)})` : "Pay what I can", gold < 1, "alt", "all")
      : btn("borrow", "Borrow", false, "wide"));
    if (at && document.activeElement === document.body) ([...bankEl.querySelectorAll("button")].find((x) => x.textContent === at) || bankEl.querySelector(".b-close")).focus({ preventScroll: true });
    const rows = (b.book || []).slice(0, 8);
    put("#b-book", `<h3>Passbook</h3><table>${rows.map((e) => `<tr><td>${escapeHtml(e.what)}</td><td>${e.change ? `${e.change > 0 ? "+" : "\u2212"}${money(Math.abs(e.change))}` : ""}</td></tr>`).join("")}</table>`).hidden = !rows.length;
  }
  function bankSays(text, how) {
    const foot = bankEl.querySelector(".b-foot");
    if (foot) { foot.className = `b-foot ${how || ""}`; foot.textContent = text; }
  }
  async function doBank(btn) {
    const who = menuBuyer();
    if (!who || !btn || menuBusy) return;
    const c = (activeSheet && activeSheet.id === who.id && activeSheet) || {};
    const bar = c.bar || {}, what = btn.dataset.bank;
    if (btn.getAttribute("aria-disabled") === "true") {
      bankSays(bar.passed_out ? `${who.name} has passed out${bar.wakes_at ? ` and wakes at ${clock12(bar.wakes_at)}` : ""}.`
        : what === "withdraw" ? `${who.name} has no coins in the bank to take out.` : `${who.name} has no coins in hand.`, "no");
      return;
    }
    const box = bankEl.querySelector(what === "borrow" || what === "repay" ? "#b-loan" : "#b-in");
    let amount = btn.dataset.amount || null;
    if (!amount && what !== "open") {
      amount = Number(box.value);
      if (!Number.isInteger(amount) || amount < 1) { bankSays("Type how many coins first, as a whole number.", "no"); box.focus(); return; }
    }
    const board = bankEl.querySelector(".b-board");
    menuBusy = true;
    board.classList.add("busy");
    try {
      const res = await fetch(`${who.at}/bank`, {
        method: "POST",
        headers: { "Content-Type": "application/json", Authorization: `Bearer ${who.token}` },
        body: JSON.stringify({ do: what, amount }),
      });
      if (!res.ok) { bankSays((await res.text()).slice(0, 200) || "That didn't work just now.", "no"); return; }
      const got = await res.json();
      box.value = "";
      barChanged(who, got);
      paintBank();
      if (notebook.classList.contains("open")) renderNotebook();
      bankSays(got.text, "ok");
    } catch {
      bankSays("Can't reach the game. Try again in a moment.", "no");
    } finally {
      menuBusy = false;
      board.classList.remove("busy");
    }
  }
  function closeBank() { bankEl.classList.remove("open"); }
  bankEl.addEventListener("click", (e) => {
    if (Date.now() - bankAt <= 400) return;
    if (e.target === bankEl) { closeBank(); return; }
    const b = e.target.closest("[data-bank]");
    if (b) doBank(b);
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && bankEl.classList.contains("open")) { e.stopPropagation(); closeBank(); }
  }, true);
  window.__wbOpenBank = openBank;

  // ── Lucky Bend's casinos: the games ──
  // It opens the way the others do: clicked on a machine, a table or the cage, asked for in the talk
  // window, or put up by the character's AI (SHOW_CASINO). One game at a time, picked along the top;
  // coins or gems go on it, and what comes up is dealt by the game itself, never by this page. A bet
  // made from town takes the character to Lucky Bend first, and the page goes along.
  let casinoGames = null, casinoAt = 0, casinoTypedAt = 0, casinoTab = "slots", casinoBusy = false, casinoGems = false;
  const casinoOn = { roulette: "red", craps: "pass", wheel: "1" };
  const casinoAskedSeen = {};
  function casinoAsked(id, at) {
    if (!at || casinoAskedSeen[id] === at) return;
    casinoAskedSeen[id] = at;
    if (Date.now() - casinoTypedAt < 45000) { casinoTypedAt = 0; return; }
    openCasino();
  }
  const REEL_ART = {
    bear: [["..bb....bb..", ".bttb..bttb.", ".btbbbbbbtb.", "..bbbbbbbb..", ".bbbbbbbbbb.", ".bbkbbbbkbb.", ".bbbbttbbbb.", ".bbbtkktbbb.", ".bbbttttbbb.", "..bbbttbbb..", "...bbbbbb...", "............"], { b: "#d9971e", t: "#f7d689", k: "#3a2208" }],
    seven: [["............", ".rrrrrrrrrr.", ".rwwwwwwwrr.", ".rrrrrrrrrr.", ".rr....rrr..", "......rrr...", ".....rrr....", "....rrr.....", "....rrr.....", "...rrr......", "...rrr......", "............"], { r: "#d42c2c", w: "#ff8d7a" }],
    bell: [["............", ".....yy.....", "....yyyy....", "...ywyyyy...", "...ywyyyy...", "...ywyyyy...", "...ywyyyy...", "..yywyyyyy..", ".yyyyyyyyyy.", ".oooooooooo.", ".....oo.....", "............"], { y: "#f2c12e", w: "#fff0a8", o: "#a8720c" }],
    clover: [["............", "...gg..gg...", "..gggggggg..", "..ggggggggg.", "...ggllgg...", ".ggggllgggg.", ".gggggggggg.", ".ggg.gg.ggg.", "..g..dd..g..", ".....dd.....", "......dd....", "............"], { g: "#35a24a", l: "#7edb82", d: "#1f6b30" }],
    plum: [["......g.....", ".....gg.....", "...ppgpp....", "..pppppppp..", ".pplpppppp..", ".plppppppp..", ".plpppppppp.", ".pppppppppp.", "..pppppppp..", "..pppppppp..", "....pppp....", "............"], { p: "#7a3fb0", l: "#c79bf0", g: "#3f8f45" }],
    cherry: [["......ggg...", ".....g.gg...", "....g..g....", "...g...g....", "..g....g....", ".rrr..rrr...", "rrwrrrrwrr..", "rwrrrrwrrr..", "rrrrrrrrrr..", ".rrr..rrr...", "............", "............"], { r: "#c8202f", w: "#ff9d9d", g: "#3b8a3f" }],
    blank: [["............", "............", "............", "............", "............", "..kkkkkkkk..", "..kkkkkkkk..", "............", "............", "............", "............", "............"], { k: "#b9ab8c" }],
  };
  const reelIcon = (name, s) => pix(REEL_ART[name][0], REEL_ART[name][1], s);
  const suits = ["\u2660", "\u2665", "\u2666", "\u2663"], ranks = ["2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A"];
  const cardHtml = (c) => (c === null ? `<span class="c-card back" role="img" aria-label="Face down"></span>`
    : `<span class="c-card ${c / 13 >= 1 && c / 13 < 3 ? "red" : ""}"><b>${ranks[c % 13]}</b><i>${suits[Math.floor(c / 13)]}</i></span>`);
  const cardsHtml = (label, cards) => `<div class="c-hand"><span>${label}</span><div>${cards.map(cardHtml).join("")}</div></div>`;
  function cardTotal(cards) {
    let sum = 0, ace = false;
    for (const c of cards) { const r = c % 13; if (r === 12) { ace = true; sum += 1; } else sum += Math.min(10, r + 2); }
    return ace && sum + 10 <= 21 ? sum + 10 : sum;
  }
  const REDS = [1, 3, 5, 7, 9, 12, 14, 16, 18, 19, 21, 23, 25, 27, 30, 32, 34, 36];
  const pocketName = (n) => (n === 37 ? "00" : String(n));
  const pocketColor = (n) => (n === 0 || n === 37 ? "green" : REDS.includes(n) ? "red" : "black");
  const dieHtml = (n) => `<span class="c-die d${n}" role="img" aria-label="${n}">${"<i></i>".repeat(n)}</span>`;
  // The prize wheel's 54 places, its seven sorts spread round it.
  const WHEEL_COLORS = ["#e9d9ae", "#3f7fb5", "#3a9a57", "#8a4bb0", "#c2571f", "#f0b429", "#c8202f"];
  function wheelPlaces() {
    const w = casinoGames.wheel, all = w.reduce((n, x) => n + x.places, 0), owed = w.map(() => 0), out = [];
    for (let i = 0; i < all; i++) {
      w.forEach((x, k) => { owed[k] += x.places; });
      const k = owed.indexOf(Math.max(...owed));
      owed[k] -= all;
      out.push(k);
    }
    return out;
  }
  const cash = (n, gems) => `${fmt(n)} ${gems ? "gem" : "coin"}${Number(n) === 1 ? "" : "s"}`;
  const calm = () => window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  async function openCasino(game) {
    if (casinoEl.classList.contains("open")) { if (game && !casinoBusy) pickCasino(game); return; }
    closeBarMenu();
    closeGunShop();
    closeCars();
    closeGrocer();
    closeAuction();
    closeBank();
    const who = menuBuyer();
    casinoEl.innerHTML = `<div class="c-board" role="dialog" aria-modal="true" aria-label="The casinos at Lucky Bend"><button class="c-close" aria-label="Close the games">&times;</button>
      <div class="c-head"><b>LUCKY BEND CASINOS</b><span id="c-purse">Coins and gems</span></div>
      <div class="c-tabs" id="c-tabs"></div>
      <div class="c-body" id="c-body">One moment...</div>
      <div class="c-foot" role="status"></div></div>`;
    casinoEl.classList.add("open");
    casinoAt = Date.now();
    casinoEl.querySelector(".c-close").addEventListener("click", closeCasino);
    casinoEl.querySelector(".c-close").focus();
    casinoSays(who ? "Pick a game, and how much to put on it."
      : active && !watching ? `Only the browser ${active.name} was made in can bet for them.` : "To play, play as a character first.");
    try {
      if (!casinoGames) {
        const res = await fetch(`${apiBase}/api/casino`);
        if (!res.ok) throw new Error("no games");
        casinoGames = await res.json();
      }
      const hand = casinoSheet() && (casinoSheet().casino || {}).hand;
      pickCasino(game === "" ? "cage" : game || (hand ? hand.game : casinoTab));
    } catch {
      casinoEl.querySelector("#c-body").textContent = "Can't see the tables just now. Try again in a moment.";
    }
  }
  const casinoSheet = () => { const who = menuBuyer(); return who && activeSheet && activeSheet.id === who.id ? activeSheet : null; };
  function pickCasino(tab) {
    if (!casinoGames) return;
    casinoTab = tab === "cage" || casinoGames.games.some((g) => g.key === tab) ? tab : "slots";
    const who = menuBuyer();
    casinoEl.querySelector("#c-tabs").innerHTML = [...casinoGames.games.map((g) => [g.key, g.name]), ["cage", "Cashier"]]
      .map(([k, n]) => `<button data-tab="${k}" aria-pressed="${k === casinoTab}">${escapeHtml(n)}</button>`).join("");
    const stake = casinoTab === "cage"
      ? `<div class="c-stake"><label for="c-amount">Gems</label><input id="c-amount" type="number" inputmode="numeric" min="1" step="1" value="1"><div class="c-go" id="c-go"></div></div>`
      : `<div class="c-stake"><label for="c-amount">Bet</label><input id="c-amount" type="number" inputmode="numeric" min="1" step="1" value="1">
          <div class="c-money" role="group" aria-label="What to bet with"><button data-money="coins">${ICON_COIN(18)} Coins</button><button data-money="gems">${ICON_GEM(18)} Gems</button></div>
          <div class="c-chips" id="c-chips"></div><div class="c-go" id="c-go"></div></div>`;
    casinoEl.querySelector("#c-body").innerHTML = `<div class="c-stage" id="c-stage"></div><div id="c-picks"></div>${who ? stake : ""}<div class="c-odds" id="c-odds"></div>`;
    casinoEl.querySelector("#c-amount")?.addEventListener("input", paintCasino);
    casinoEl.querySelector("#c-amount")?.addEventListener("keydown", (e) => { if (e.key === "Enter") doCasino(casinoEl.querySelector("#c-go [data-play]")); });
    paintCasino();
    casinoEl.querySelector("#c-body").scrollTop = 0;
    if (casinoEl.querySelector("#c-tabs [aria-pressed=true]").scrollIntoView) casinoEl.querySelector("#c-tabs [aria-pressed=true]").scrollIntoView({ block: "nearest", inline: "center" });
  }

  // What's come up at this game: the hand being played, or the last thing that came of it.
  function casinoStage(tab, c) {
    const k = (c && c.casino) || {};
    const hand = k.hand && k.hand.game === tab ? k.hand : null, last = !hand && k.last && k.last.game === tab ? k.last : null;
    const came = last ? `<div class="c-came ${last.back > last.bet ? "up" : ""}">${last.back > last.bet ? `+${cash(last.back - last.bet, last.gems)}` : last.back === last.bet ? "Even" : `\u2212${cash(last.bet - last.back, last.gems)}`}</div>` : "";
    if (tab === "slots") {
      const reels = last ? last.shown : [0, 0, 0];
      return `<div class="c-reels">${reels.map((r) => `<span class="c-reel" role="img" aria-label="${casinoGames.reel[r].name}">${reelIcon(casinoGames.reel[r].name, 60)}</span>`).join("")}</div>${came}`;
    }
    if (tab === "roulette") {
      const n = last ? last.shown[0] : null;
      return `<div class="c-pocket ${n === null ? "" : pocketColor(n)}">${n === null ? "?" : pocketName(n)}</div>${came}`;
    }
    if (tab === "craps") {
      const d = last ? last.shown : [3, 4], throws = [];
      for (let i = 0; i + 1 < d.length; i += 2) throws.push([d[i], d[i + 1]]);
      const shown = throws.length > 6 ? [throws[0], null, ...throws.slice(-4)] : throws;
      return `<div class="c-throws">${shown.map((t) => (t ? `<span>${dieHtml(t[0])}${dieHtml(t[1])}${last ? `<em>${t[0] + t[1]}</em>` : ""}</span>` : `<span class="more">...</span>`)).join("")}</div>${came}`;
    }
    if (tab === "wheel") {
      const places = wheelPlaces(), n = places.length, deg = 360 / n;
      const spot = last ? places.indexOf(last.shown[0]) : 0;
      const cone = places.map((w, i) => `${WHEEL_COLORS[w]} ${i * deg}deg ${(i + 1) * deg}deg`).join(",");
      const at = last ? casinoGames.wheel[last.shown[0]].name : "";
      return `<div class="c-wheel"><div class="disc" style="background:conic-gradient(${cone});transform:rotate(${-(spot + 0.5) * deg}deg)"></div><b>${at ? escapeHtml(at === "bear" || at === "star" ? at.toUpperCase() : at) : ""}</b></div>${came}`;
    }
    if (tab === "blackjack") {
      const h = hand || last;
      if (!h) return `<div class="c-felt">Get closer to 21 than the dealer without going over. The dealer draws on 16, and on a 17 with an ace counted as eleven. A blackjack pays 6 to 5.</div>`;
      const yours = hand ? h.yours : h.shown, theirs = hand ? [...h.dealers, null] : h.dealers;
      return `<div class="c-felt">${cardsHtml(`Dealer (${hand ? `shows ${cardTotal(h.dealers)}` : cardTotal(h.dealers)})`, theirs)}${cardsHtml(`${escapeHtml(c.name)} (${cardTotal(yours)})`, yours)}</div>${came}`;
    }
    if (tab === "poker") {
      const h = hand || last;
      if (!h) return `<div class="c-felt">Three cards each. See yours, then play them for as much again, or fold. The dealer needs a queen or better. A straight, three of a kind or a straight flush pays extra.</div>`;
      const yours = hand ? h.yours : h.shown, theirs = hand || !h.dealers.length ? [null, null, null] : h.dealers;
      return `<div class="c-felt">${cardsHtml("Dealer", theirs)}${cardsHtml(escapeHtml(c.name), yours)}</div>${came}`;
    }
    return `<div class="c-felt">The cashier at the Golden Bear gives ${cash(casinoGames.gem_fetches)} for each gem. Gems can't be bought.</div>`;
  }
  const BET_WORDS = {
    red: "Red", black: "Black", odd: "Odd", even: "Even", low: "1 to 18", high: "19 to 36", "first dozen": "1 to 12", "second dozen": "13 to 24", "third dozen": "25 to 36",
    pass: "Pass line", "don't pass": "Don't pass", field: "Field", "any seven": "Any seven", bear: "Bear", star: "Star",
  };
  const PAYS = { pass: "Pays 1 to 1", "don't pass": "Pays 1 to 1", field: "Pays 1 to 1, or 2 to 1 on a 2 or 12", "any seven": "Pays 4 to 1" };
  function casinoPicks(tab) {
    const on = casinoOn[tab];
    const b = (v, label, cls = "", sub = "") => `<button data-on="${escapeHtml(v)}" class="${cls}" aria-pressed="${v === on}">${escapeHtml(label)}${sub ? `<small>${sub}</small>` : ""}</button>`;
    if (tab === "roulette") {
      const nums = Array.from({ length: 36 }, (_, i) => b(String(i + 1), String(i + 1), pocketColor(i + 1))).join("");
      return `<div class="c-sides">${["red", "black", "odd", "even", "low", "high"].map((v) => b(v, BET_WORDS[v], v === "red" || v === "black" ? v : "")).join("")}</div>
        <div class="c-sides three">${["first dozen", "second dozen", "third dozen"].map((v) => b(v, BET_WORDS[v])).join("")}</div>
        <div class="c-nums"><div class="z">${b("0", "0", "green")}${b("00", "00", "green")}</div><div class="n">${nums}</div></div>`;
    }
    if (tab === "craps") return `<div class="c-sides two">${casinoGames.craps.map((v) => b(v, BET_WORDS[v], "", PAYS[v])).join("")}</div>`;
    if (tab === "wheel") return `<div class="c-sides wheel">${casinoGames.wheel.map((w, i) => `<button data-on="${escapeHtml(w.name)}" aria-pressed="${w.name === on}"><i style="background:${WHEEL_COLORS[i]}"></i>${escapeHtml(BET_WORDS[w.name] || w.name)}<small>pays ${w.pays} to 1</small></button>`).join("")}</div>`;
    return "";
  }
  function casinoOdds(tab) {
    if (tab === "cage") return "Gems can go on any game, the same as coins.";
    const g = casinoGames.games.find((x) => x.key === tab);
    const best = tab === "craps" || tab === "wheel" ? " on the best bet there is" : tab === "blackjack" || tab === "poker" ? " from somebody who never plays a hand wrong" : "";
    const pays = tab === "slots"
      ? `<div class="c-pays">${casinoGames.reel.filter((r) => r.pays).sort((a, z) => z.pays - a.pays).map((r) => `<span>${reelIcon(r.name, 20)} x3 pays ${fmt(r.pays)}</span>`).join("")}<span>${reelIcon("cherry", 20)} first pays ${casinoGames.cherries[0]}, first two ${casinoGames.cherries[1]}</span></div>`
      : tab === "roulette" ? `<div>Halves pay 1 to 1, dozens 2 to 1, a number 35 to 1. On 0 and 00 the halves and dozens all lose.</div>`
      : tab === "craps" ? `<div>Pass wins on a first throw of 7 or 11, loses on 2, 3 or 12, and on anything else wins if that's thrown again before a 7. Don't pass is the other way round, but a 12 only gives the bet back.</div>` : "";
    return `${pays}<div class="edge">At the ${escapeHtml(g.house)}. The house keeps ${g.edge}% of what's bet${best}, over time.</div>`;
  }
  function paintCasino() {
    if (!casinoEl.classList.contains("open") || !casinoGames || casinoBusy) return;
    const c = casinoSheet(), tab = casinoTab, k = (c && c.casino) || {};
    const put = (id, html) => { const el = casinoEl.querySelector(id); if (el && el.__html !== html) { const at = el.contains(document.activeElement) ? document.activeElement.getAttribute("data-k") || document.activeElement.textContent : null; el.innerHTML = el.__html = html; if (at) [...el.querySelectorAll("button")].find((b) => (b.getAttribute("data-k") || b.textContent) === at)?.focus({ preventScroll: true }); } return el; };
    const gold = Number((c && c.gold) || 0), gems = Number((c && c.gems) || 0), out = !!(c && c.bar && c.bar.passed_out);
    if (c) put("#c-purse", `${escapeHtml(c.name)} has ${cash(gold)} and ${cash(gems, true)}`);
    put("#c-stage", casinoStage(tab, c));
    put("#c-picks", casinoPicks(tab));
    const up = k.up || {}, tally = [["coins", false], ["gems", true]].filter(([w]) => up[w]).map(([w, g]) => `${up[w] > 0 ? "up" : "down"} ${cash(Math.abs(up[w]), g)}`).join(" and ");
    put("#c-odds", casinoOdds(tab) + (k.rounds ? `<div class="tally">${fmt(k.rounds)} round${k.rounds === 1 ? "" : "s"} played so far${tally ? `, ${tally}` : ", and even"}.</div>` : "")
      + (c && c.at && c.at.away ? `<button class="c-home" data-k="home" data-do="home">Send ${escapeHtml(c.name)} back to town</button>` : ""));
    const box = casinoEl.querySelector("#c-amount");
    if (!c || !box) return;
    const n = Number(box.value) || 0, word = (x) => cash(x, casinoGems);
    const btn = (key, attrs, label, off, cls = "") => `<button data-k="${key}" ${attrs} class="${cls}" aria-disabled="${!!(out || off)}">${label}</button>`;
    if (tab === "cage") {
      put("#c-go", btn("sell", `data-play data-do="sell_gems"`, n > 0 ? `Sell for ${cash(n * casinoGames.gem_fetches)}` : "Sell", n > gems, "main"));
      return;
    }
    const hand = k.hand && k.hand.game === tab ? k.hand : null, has = casinoGems ? gems : gold;
    casinoEl.querySelectorAll("[data-money]").forEach((b) => b.setAttribute("aria-pressed", String((b.dataset.money === "gems") === casinoGems)));
    casinoEl.querySelector(".c-stake").classList.toggle("dealt", !!hand);
    // As many as they like: the chips go up with what they have.
    const chips = [1, 5, 25, 100, 1000, 10000, 100000, 1000000].filter((x) => x <= Math.max(100, has)).slice(-4);
    const chipWord = (x) => (x >= 1000000 ? `${x / 1000000}M` : x >= 1000 ? `${x / 1000}K` : x);
    put("#c-chips", chips.map((x) => `<button data-chip="${x}" aria-label="${fmt(x)}">${chipWord(x)}</button>`).join("") + (has > 0 ? `<button data-chip="${has}" aria-label="All ${fmt(has)}">All</button>` : ""));
    if (hand) {
      const mine = hand.gems ? gems : gold, more = cash(hand.bet, hand.gems);
      put("#c-go", tab === "poker"
        ? btn("play", `data-play data-do="play"`, `Play for ${more} more`, mine < hand.bet, "main") + btn("fold", `data-do="fold"`, "Fold")
        : btn("hit", `data-play data-do="hit"`, "Hit", false, "main") + btn("stand", `data-do="stand"`, "Stand", false, "main") + (hand.yours.length === 2 ? btn("double", `data-do="double"`, `Double (${more} more)`, mine < hand.bet) : ""));
      return;
    }
    const verb = { slots: "Pull the lever", roulette: "Spin", blackjack: "Deal", craps: "Roll", wheel: "Spin", poker: "Deal" }[tab];
    put("#c-go", btn("bet", `data-play data-do="bet"`, `${verb}${n > 0 ? ` for ${word(n)}` : ""}`, n > has, "main"));
  }
  function casinoSays(text, how) {
    const foot = casinoEl.querySelector(".c-foot");
    if (foot) { foot.className = `c-foot ${how || ""}`; foot.textContent = text; }
  }
  // Turning reels, tumbling dice and the like, until what came up is known.
  function casinoRolls(tab) {
    const stage = casinoEl.querySelector("#c-stage");
    if (calm()) return () => {};
    const any = (n) => Math.floor(Math.random() * n);
    stage.querySelector(".c-came")?.remove();
    stage.classList.add("rolling");
    const disc = stage.querySelector(".disc");
    let turn = 0;
    const t = setInterval(() => {
      if (tab === "slots") stage.querySelectorAll(".c-reel").forEach((r) => { r.innerHTML = reelIcon(casinoGames.reel[any(7)].name, 60); });
      else if (tab === "roulette") { const n = any(38), p = stage.querySelector(".c-pocket"); p.textContent = pocketName(n); p.className = `c-pocket ${pocketColor(n)}`; }
      else if (tab === "craps") stage.querySelector(".c-throws").innerHTML = `<span>${dieHtml(1 + any(6))}${dieHtml(1 + any(6))}</span>`;
      else if (disc) { disc.style.transform = `rotate(${(turn += 47)}deg)`; stage.querySelector("b").textContent = ""; }
    }, 80);
    return () => { clearInterval(t); stage.classList.remove("rolling"); stage.__html = ""; };
  }
  async function doCasino(btn) {
    const who = menuBuyer();
    if (!who || !btn || menuBusy || casinoBusy) return;
    const c = casinoSheet() || {}, bar = c.bar || {}, what = btn.dataset.do, tab = casinoTab;
    const amount = Number(casinoEl.querySelector("#c-amount")?.value), wants = ["bet", "sell_gems"].includes(what);
    if (wants && (!Number.isInteger(amount) || amount < 1)) {
      casinoSays(tab === "cage" ? "Say how many gems, as a whole number." : "Say how much to bet, as a whole number.", "no");
      casinoEl.querySelector("#c-amount").focus();
      return;
    }
    if (btn.getAttribute("aria-disabled") === "true") {
      casinoSays(bar.passed_out ? `${who.name} has passed out${bar.wakes_at ? ` and wakes at ${clock12(bar.wakes_at)}` : ""}.`
        : what === "sell_gems" ? `${who.name} only has ${cash(c.gems, true)}.`
          : what === "bet" && casinoGems && !c.gems ? `${who.name} has no gems.`
            : `${who.name} doesn't have enough for that.`, "no");
      return;
    }
    const board = casinoEl.querySelector(".c-board");
    casinoBusy = menuBusy = true;
    board.classList.add("busy");
    casinoSays("", "");
    const rolls = what === "bet" && casinoEl.querySelector("#c-stage .c-reels, #c-stage .c-pocket, #c-stage .c-throws, #c-stage .c-wheel") ? casinoRolls(tab) : null;
    let said = "Can't reach the game. Try again in a moment.", how = "no", got = null;
    try {
      const [res] = await Promise.all([
        fetch(`${who.at}/casino`, {
          method: "POST",
          headers: { "Content-Type": "application/json", Authorization: `Bearer ${who.token}` },
          body: JSON.stringify({ do: what, game: tab === "cage" ? "" : tab, on: casinoOn[tab] || "", amount: wants ? amount : null, gems: casinoGems }),
        }),
        rolls ? new Promise((r) => setTimeout(r, 900)) : null,
      ]);
      if (res.ok) { got = await res.json(); said = got.text; how = "ok"; }
      else said = (await res.text()).slice(0, 200) || "That didn't work just now.";
    } catch {}
    if (rolls) rolls();
    casinoBusy = menuBusy = false;
    board.classList.remove("busy");
    if (got) barChanged(who, got);
    paintCasino();
    if (notebook.classList.contains("open")) renderNotebook();
    casinoSays(said, how);
    if (what === "home" && got) closeCasino();
  }
  function closeCasino() { casinoEl.classList.remove("open"); }
  casinoEl.addEventListener("click", (e) => {
    if (Date.now() - casinoAt <= 400) return;
    if (e.target === casinoEl) { closeCasino(); return; }
    const b = e.target.closest("button");
    if (!b || casinoBusy) return;
    if (b.dataset.tab) { pickCasino(b.dataset.tab); casinoSays(""); }
    else if (b.dataset.on) { casinoOn[casinoTab] = b.dataset.on; paintCasino(); }
    else if (b.dataset.money) {
      casinoGems = b.dataset.money === "gems";
      casinoEl.querySelector("#c-amount").value = 1;
      paintCasino();
    }
    else if (b.dataset.chip) { casinoEl.querySelector("#c-amount").value = b.dataset.chip; paintCasino(); }
    else if (b.dataset.do) doCasino(b);
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && casinoEl.classList.contains("open")) { e.stopPropagation(); closeCasino(); }
  }, true);
  window.__wbOpenCasino = openCasino;

  // The pop-up under the bar: this character has no AI, and here's how to connect one.
  function placeConnectPop() {
    const chip = hud.querySelector("#hud-status");
    if (!chip) return;
    const r = chip.getBoundingClientRect();
    const w = hudPop.offsetWidth || 480;
    const leftPx = Math.max(12, Math.min(window.innerWidth - w - 12, r.left + r.width / 2 - w / 2));
    hudPop.style.left = `${leftPx}px`;
    hudPop.style.transform = "none";
    hudPop.style.setProperty("--arrow", `${r.left + r.width / 2 - leftPx}px`);
  }
  function openConnectPop() {
    if (!active || !activeSheet || hudMin) return;
    const c = activeSheet;
    let token = null;
    try { token = localStorage.getItem(tokenKey(c.id)); } catch {}
    hudPop.innerHTML = `
      <h3><span class="dot"></span>${escapeHtml(c.name)} isn't connected to an AI</h3>
      <div class="pc-note">Until an AI is connected, ${escapeHtml(c.name)} stands still: they won't walk or talk.</div>
      ${token ? connectHtml(token, c) : `<div class="pc-note">The token that lets an AI play ${escapeHtml(c.name)} was saved in the browser that created them, so it isn't here. Open the game in that browser to connect one, or go back to the main screen and create a new character here.</div>`}
      <div class="at-btn-row"><button class="at-btn-sec" id="pop-close">Got it</button></div>`;
    hudPop.classList.add("open");
    wireCopy(hudPop);
    hudPop.querySelector("#pop-close").addEventListener("click", closeConnectPop);
    placeConnectPop();
  }
  function closeConnectPop() { hudPop.classList.remove("open"); }
  window.addEventListener("resize", () => { if (hudPop.classList.contains("open")) placeConnectPop(); });

  function toast(text) {
    const t = document.createElement("div");
    t.className = "pc-toast";
    t.textContent = text;
    document.body.appendChild(t);
    setTimeout(() => t.remove(), 4400);
  }

  // The picture in the bar is a snapshot saved with the character: taken the first time it's
  // needed, then the same until you retake it (click it). Its address carries when it was taken,
  // so a retake shows at once and nothing else ever changes it.
  const portraitUrl = (c) => STANDALONE ? ((c && c.portrait_url) || "data:,") :
    `${apiBase}/api/worlds/${encodeURIComponent(active.world)}/my-characters/${encodeURIComponent(active.id)}/portrait.png?v=${encodeURIComponent((c && c.portrait_at) || "first")}`;
  let portraitBroken = "";
  let snapping = false;

  async function retakeSnapshot() {
    if (!active || snapping) return;
    snapping = true;
    const face = hud.querySelector(".face");
    face?.classList.add("snapping");
    try {
      const res = await fetch(`${apiBase}/api/worlds/${encodeURIComponent(active.world)}/my-characters/${encodeURIComponent(active.id)}/portrait.png`, { method: "POST" });
      if (!res.ok) throw new Error((await res.text()) || "Couldn't take the snapshot");
      const { portrait_at } = await res.json();
      if (activeSheet) activeSheet.portrait_at = portrait_at;
      portraitBroken = "";
      hud.__key = "";
      renderHud();
      const fresh = hud.querySelector(".face");
      fresh?.classList.add("flash");
      setTimeout(() => fresh?.classList.remove("flash"), 500);
    } catch (e) {
      toast(String(e.message || e));
    } finally {
      snapping = false;
      hud.querySelector(".face")?.classList.remove("snapping");
    }
  }

  async function refreshActive() {
    const asked = active;
    if (!asked) return;
    try {
      const res = await fetch(sheetUrl(asked));
      if (active !== asked) return;
      if (res.status === 404) { setActive(null); return; }
      if (!res.ok) return;
      const c = (await res.json()).character;
      const nowDone = new Set((c.quests || []).filter((q) => q.done).map((q) => q.id));
      if (questsSeen) {
        for (const q of c.quests || []) {
          if (q.done && !questsSeen.has(q.id)) {
            const r = q.reward || {};
            const bits = [r.xp ? `+${r.xp} XP` : "", r.coins ? `+${r.coins} coins` : "", r.gems ? `+${r.gems} gems` : ""].filter(Boolean).join(", ");
            toast(`Quest complete: ${q.title}${bits ? ` (${bits})` : ""}`);
          }
        }
        if (activeSheet && c.level > activeSheet.level) toast(`Level up! ${c.name} is now level ${c.level}`);
      }
      questsSeen = nowDone;
      if (casinoBusy) return; // (nothing given away while the reels are still turning)
      const changed = JSON.stringify(c) !== JSON.stringify(activeSheet);
      const wasAt = activeSheet && activeSheet.at;
      activeSheet = c;
      // They've gone on into the next place on the map: along with them, if they're the one being watched.
      if (!watching && lockOn && c.at && wasAt && wasAt.world !== c.at.world && onScreen() === wasAt.world && goWhereTheyAre(c.at)) lookAt(c.name, c.at.world);
      if (!watching) { casinoAsked(c.id, c.casino_asked); menuAsked(c.id, c.menu_asked); gunsAsked(c.id, c.shop_asked); carsAsked(c.id, c.cars_asked); grocerAsked(c.id, c.grocer_asked); auctionAsked(c.id, c.auction_asked); auctionWord(c); journeyWord(c); bankAsked(c.id, c.bank_asked); mapAsked(c.id, c.map_asked); }
      if (!changed) return;
      paintMenu();
      paintGuns();
      paintCars();
      paintGrocer();
      paintAuction();
      paintBank();
      paintCasino();
      renderHud();
      if (!c.ai_online && !watching && !popShownFor.has(c.id) && !startEl.classList.contains("open")) {
        popShownFor.add(c.id);
        openConnectPop();
      }
      if (notebook.classList.contains("open")) renderNotebook();
    } catch {}
  }
  // (Oftener while they're on the way somewhere, so as to keep up with them.)
  let sinceRefresh = 0;
  setInterval(() => {
    sinceRefresh += 1;
    if (!active || document.visibilityState === "hidden" || sinceRefresh < (activeSheet && activeSheet.on_the_way ? 1 : 5)) return;
    sinceRefresh = 0;
    refreshActive();
  }, 1000);

  // ── The notebook ──
  function openNotebook(tab) {
    if (!active || watching) { exitToStart(); return; }
    if (tab) notebookTab = tab;
    notebook.classList.add("open");
    renderNotebook();
    refreshActive();
  }
  function closeNotebook() { notebook.classList.remove("open"); }
  notebook.addEventListener("click", (e) => {
    if (e.target === notebook) { closeNotebook(); return; }
    const b = e.target.closest && e.target.closest("[data-track]");
    if (b) trackQuest(b.getAttribute("data-track") || null);
    const d = e.target.closest && e.target.closest("[data-drink]");
    if (d) doDrink(d, (text) => toast(text));
    const g = e.target.closest && e.target.closest("[data-gear]");
    if (g) doGear(g, (text) => toast(text));
    const k = e.target.closest && e.target.closest("[data-car]");
    if (k) doCar(k, (text) => toast(text));
    const f = e.target.closest && e.target.closest("[data-food]");
    if (f) doFood(f, (text) => toast(text));
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && notebook.classList.contains("open")) closeNotebook();
  }, true);

  const line = (k, v) => `<div class="line"><span class="k">${escapeHtml(k)}</span><span class="v">${v}</span></div>`;

  const GEAR_LABELS = { weapon: "Weapon", tool: "Tool", head: "Head", armor: "Armour", offhand: "Off hand", utility: "Utility", consumable: "Food" };
  const PACK_SLOTS = 20; // 5 x 4, grows a row at a time when more is carried

  function invSlot(it, label) {
    if (!it || !it.name) {
      return `<div class="slot empty">${label ? `<span class="lbl">${escapeHtml(label)}</span>` : ""}</div>`;
    }
    const rarity = ["common", "uncommon", "epic", "legendary"].includes(it.rarity) ? it.rarity : "";
    const qty = Number(it.qty) > 1 ? `<span class="qty">${fmt(it.qty)}</span>` : "";
    const icon = /^data:image\/png;base64,[A-Za-z0-9+/=]+$/.test(it.icon || "")
      ? `<img src="${it.icon}" alt="">`
      : `<span class="ph">${escapeHtml(String(it.name).charAt(0).toUpperCase())}</span>`;
    const tipBits = [`<b>${escapeHtml(it.name)}</b>`];
    if (it.rarity_label) tipBits.push(`<span class="rar ${rarity || "common"}">${escapeHtml(it.rarity_label)}</span>`);
    if (Number(it.qty) > 1) tipBits.push(`<span class="tq">x${fmt(it.qty)}</span>`);
    const desc = it.description ? `<span class="td">${escapeHtml(String(it.description).slice(0, 140))}</span>` : "";
    return `<div class="slot full ${rarity}" tabindex="0" aria-label="${escapeHtml(it.name)}">
      ${icon}${qty}${label ? `<span class="lbl">${escapeHtml(label)}</span>` : ""}
      <span class="tip">${tipBits.join(" ")}${desc}</span></div>`;
  }

  function inventoryPage(c) {
    const inv = c.inventory;
    let out = `<div class="purse"><span>${ICON_COIN(18)} <b>${fmt(c.gold)}</b> coins</span><span>${ICON_GEM(18)} <b>${fmt(c.gems)}</b> gems</span></div>`;
    if (!inv) {
      out += `<div class="sec">Pack</div><div class="slots pack">${Array.from({ length: PACK_SLOTS }, () => invSlot(null)).join("")}</div>`;
      return out + `<div class="muted">${escapeHtml(c.name)} isn't in the world right now, so there's nothing to look through.</div>`;
    }
    const gear = inv.gear || Object.entries(inv.equipped || {}).map(([slot, name]) => (name ? { slot, name } : { slot }));
    const all = inv.pack || [];
    const inHand = all.find((it) => it.held);
    const heldInGear = gear.some((g) => g && g.from_held);
    const hand = inHand && !heldInGear ? { ...inHand, held: false } : null;
    out += `<div class="sec">Worn and held</div><div class="slots gear">${invSlot(hand, "Hand")}${gear.map((g) => invSlot(g, GEAR_LABELS[g.slot] || g.slot)).join("")}</div>`;
    const pack = all.filter((it) => it !== inHand && !it.worn);
    const n = Math.max(PACK_SLOTS, Math.ceil(pack.length / 5) * 5);
    const cells = [];
    for (let i = 0; i < n; i++) cells.push(invSlot(pack[i]));
    out += `<div class="sec">Pack <span class="muted">${fmt(pack.length)} / ${fmt(n)}</span></div><div class="slots pack">${cells.join("")}</div>`;
    out += ownGear(c) + ownDrinks(c).replace("In the inventory:", "Drinks:") + ownFood(c).replace("In the inventory:", "Groceries:") + ownCars(c);
    if (!pack.length) out += `<div class="muted">Nothing carried yet. Wood, stone and things you're given land here.</div>`;
    return out;
  }

  function statsPage(c) {
    const left = Math.max(0, (c.level_needs || 100) - (c.level_progress || 0));
    let out = `<div class="sec">${escapeHtml(c.name)}</div>
      ${line("Race", escapeHtml(c.race))}
      ${line("Level", fmt(c.level))}
      ${line("Experience", `${fmt(c.experience)} <span class="muted">(${fmt(left)} to level ${fmt(c.level + 1)})</span>`)}`;
    out += `<div class="sec">Attributes</div>`;
    for (const [k, v] of Object.entries(c.attributes || {})) {
      const n = Math.max(0, Math.min(20, Number(v) || 0));
      const pips = Array.from({ length: 20 }, (_, i) => `<i class="${i < n ? "f" : ""}"></i>`).join("");
      out += line(k, `<span class="pips">${pips}</span> ${escapeHtml(v)}`);
    }
    const st = c.stats;
    out += `<div class="sec">In the world</div>`;
    if (c.bank && (c.bank.open || c.bank.owed)) out += line("At the bank", `${money(c.bank.savings)}${c.bank.owed ? ` <span class="muted">(owes ${money(c.bank.owed)}, due ${escapeHtml(c.bank.due)})</span>` : ""}`);
    if (c.casino && c.casino.rounds) out += line("At the casinos", `${fmt(c.casino.rounds)} round${c.casino.rounds === 1 ? "" : "s"} <span class="muted">(${[["coins", false], ["gems", true]].filter(([w]) => c.casino.up[w]).map(([w, g]) => `${c.casino.up[w] > 0 ? "up" : "down"} ${cash(Math.abs(c.casino.up[w]), g)}`).join(", ") || "even"})</span>`);
    if (c.bar && c.bar.drinks) out += line("Drinking", `${escapeHtml(c.bar.state)} <span class="muted">(${fmt(c.bar.drinks)} drink${c.bar.drinks === 1 ? "" : "s"})</span>`);
    if (st) {
      out += line("Health", `${fmt(st.hp)} / ${fmt(st.max_hp)}`) + line("Attack", escapeHtml(st.attack)) +
        line("Defence", `${escapeHtml(st.defence_pct)}%`) + line("Speed", escapeHtml(st.speed)) +
        line("Fights won", fmt(st.kills)) + line("Age", fmt(st.age)) + line("Traits", escapeHtml(st.traits || "none"));
    } else {
      out += `<div class="muted">Not in the world right now.</div>`;
    }
    if (c.bio) out += `<div class="sec">About</div><div>${escapeHtml(c.bio)}</div>`;
    return out;
  }

  function questsPage(c) {
    const qs = c.quests || [];
    if (!qs.length) return `<div class="muted" style="margin-top:6px">No quests.</div>`;
    const open = qs.filter((q) => !q.done), done = qs.filter((q) => q.done);
    const one = (q) => {
      const r = q.reward || {};
      const pct = Math.round((100 * (q.have || 0)) / Math.max(1, q.need || 1));
      const reward = [
        r.xp ? `+${fmt(r.xp)} XP` : "",
        r.coins ? `${ICON_COIN(15)} ${fmt(r.coins)}` : "",
        r.gems ? `${ICON_GEM(15)} ${fmt(r.gems)}` : "",
      ].filter(Boolean).join(" &nbsp; ");
      const on = !q.done && c.active_quest === q.id;
      const follow = q.done ? "" : on
        ? `<button class="follow on" data-track="" title="Stop following this quest">${ICON_PIN(13)} Following</button>`
        : `<button class="follow" data-track="${escapeHtml(q.id)}" title="Follow this quest in the world">Follow</button>`;
      return `<div class="quest ${q.done ? "done" : ""}${on ? " following" : ""}">
        <span class="box">${q.done ? "✓" : ""}</span>
        <div class="qmain"><div class="t">${escapeHtml(q.title)}</div><div class="d">${escapeHtml(q.detail)}</div>
          <div class="r">${q.done ? "Done" : `<span class="qbar"><i style="width:${pct}%"></i></span> ${fmt(q.have)} / ${fmt(q.need)}`}<span>${reward}</span></div></div>
        ${follow}
      </div>`;
    };
    let out = `<div class="sec">To do (${open.length})</div>`;
    out += open.length ? open.map(one).join("") : `<div class="muted">Every quest is done. More are on the way.</div>`;
    if (done.length) out += `<div class="sec">Done (${done.length})</div>` + done.map(one).join("");
    if (open.length && !c.active_quest) out = `<div class="muted" style="margin-top:6px">Pick a quest to follow and it's marked in the world.</div>` + out;
    if (!c.ai_connected) out += `<div class="muted" style="margin-top:10px">Your character only moves when an AI is connected to it: use the "Not connected" button on the bar to connect one.</div>`;
    return out;
  }

  function mapPage() {
    const world = window.__wbCurrentServerId || getCurrentServerId() || "";
    const base = location.pathname.includes("/worldbox-rs/") ? "/worldbox-rs/" : "/";
    const src = `${base}map.html?embed=1&world=${encodeURIComponent(world)}${SAFE_API_PARAM ? `&api=${encodeURIComponent(SAFE_API_PARAM)}` : STANDALONE ? "&standalone" : ""}`;
    return `<iframe title="Map" src="${escapeHtml(src)}"></iframe>`;
  }
  // Their AI put the map up: once for each time it does.
  let mapTypedAt = 0, travelBusy = false;
  const mapAskedSeen = {};
  function mapAsked(id, at) {
    if (!at || mapAskedSeen[id] === at) return;
    mapAskedSeen[id] = at;
    if (Date.now() - mapTypedAt < 45000) { mapTypedAt = 0; return; }
    if (active && active.id === id) openNotebook("map");
  }
  // For the map page: who's there to be sent somewhere, where they are, and sending them.
  window.__wbTraveller = () => {
    const who = menuBuyer();
    if (!who) return null;
    const c = activeSheet && activeSheet.id === who.id ? activeSheet : null;
    // (The best they have, unless they're out in one.)
    const cars = (c && c.cars) || {}, best = (cars.owned || []).reduce((a, b) => (!a || b.sells_for > a.sells_for ? b : a), null);
    return { name: who.name, world: c && c.at ? c.at.world : active.world, town: active.world, car: cars.driving || (best && best.name) || null };
  };
  window.__wbTravelTo = async (to, place, car, teleport) => {
    const who = menuBuyer();
    if (!who || travelBusy) return;
    travelBusy = true;
    closeNotebook();
    try {
      const res = await fetch(`${who.at}/${car ? "car" : "travel"}`, {
        method: "POST",
        headers: { "Content-Type": "application/json", Authorization: `Bearer ${who.token}` },
        body: JSON.stringify(car ? { do: "drive", item: car, to } : { to, teleport: !!teleport }),
      });
      if (!res.ok) { toast((await res.text()).slice(0, 200) || "They couldn't go just now."); return; }
      const got = await res.json();
      barChanged(who, got);
      toast(got.text);
    } catch {
      toast("Can't reach the game. Try again in a moment.");
    } finally {
      travelBusy = false;
    }
  };
  const NB_PAGES = { inventory: ["Inventory", inventoryPage], stats: ["Stats", statsPage], quests: ["Quests", questsPage], map: ["Map", mapPage] };
  window.__wbCloseNotebook = () => closeNotebook();

  // The notebook's cover, rings and tabs are built once; after that only the page is redrawn,
  // and only when what's on it changes, so a click on a tab is never lost to a refresh.
  function buildNotebook() {
    notebook.innerHTML = `
      <div class="book">
        <div class="rings">${"<i></i>".repeat(12)}</div>
        <div class="paper">
          <div class="head"><h2></h2><button class="close" aria-label="Close notebook">&times;</button></div>
          <div class="body"></div>
        </div>
        <div class="tabs">
          ${Object.entries(NB_PAGES).map(([k, [t]]) => `<button class="tab" data-tab="${k}">${t}</button>`).join("")}
        </div>
      </div>`;
    notebook.querySelector(".close").addEventListener("click", closeNotebook);
    notebook.querySelectorAll(".tab").forEach((b) => b.addEventListener("click", () => {
      notebookTab = b.getAttribute("data-tab");
      renderNotebook();
      notebook.querySelector(".body").scrollTop = 0;
    }));
  }

  function renderNotebook() {
    if (!notebook.querySelector(".book")) buildNotebook();
    const c = activeSheet;
    const [title, page] = NB_PAGES[notebookTab] || NB_PAGES.inventory;
    notebook.querySelector("h2").textContent = title;
    notebook.querySelectorAll(".tab").forEach((b) => b.classList.toggle("on", b.getAttribute("data-tab") === notebookTab));
    const html = c || notebookTab === "map" ? page(c) : `<div class="muted">Opening ${escapeHtml(active ? active.name : "")}'s notebook...</div>`;
    const body = notebook.querySelector(".body");
    body.classList.toggle("map", notebookTab === "map");
    notebook.querySelector(".book").classList.toggle("wide", notebookTab === "map");
    // The coin drawings carry fresh gradient ids each time; leave them out of the "did anything
    // change?" test, or the page would redraw on every refresh and hover labels would flicker.
    const same = html.replace(/\bc\d+([rf])\b/g, "c$1");
    if (body.__html !== same) {
      body.innerHTML = html;
      body.__html = same;
    }
  }

  // ── The start screen: a page of its own, in front of the game, to make or load a character ──
  const startEl = document.createElement("div");
  startEl.id = "pc-start";
  document.body.appendChild(startEl);
  for (const ev of ["keydown", "keyup", "keypress", "wheel", "pointerdown", "mousedown", "click"]) {
    startEl.addEventListener(ev, (e) => e.stopPropagation());
  }
  for (const ev of ["touchstart", "touchmove", "touchend"]) {
    startEl.addEventListener(ev, (e) => e.stopPropagation(), { passive: true });
  }
  let startRace = "Human";

  // The town behind the start screen: its map picture, dimmed and blurred.
  function townOf(id) {
    const join = id.lastIndexOf("__");
    if (join <= 0) return id;
    return localStorage.getItem(`wb_way_home:${id}`) || id.slice(0, join);
  }
  function startShell(inner) {
    const world = getCurrentServerId() || "";
    const town = townOf(world);
    const bgUrl = STANDALONE
      ? ((window.__wbLocalMaps || {})[town] || "")
      : `${apiBase}/api/worlds/${encodeURIComponent(town)}/map.png`;
    startEl.innerHTML = `
      <div class="bg"></div>
      <div class="shade"></div>
      <div class="wrap">
        <div class="logo"><h1>WorldBox</h1><div>A small town in the Northern California redwoods</div></div>
        <div class="panel">${inner}</div>
        ${world ? `<div class="world">World: ${escapeHtml(world)}</div>` : ""}
      </div>`;
    const bgEl = startEl.querySelector(".bg");
    if (bgEl && bgUrl && /^(https?:|data:image\/png;base64,)/.test(bgUrl)) {
      bgEl.style.backgroundImage = `url(${JSON.stringify(bgUrl)})`;
    }
    startEl.classList.add("open");
  }

  function exitToStart() {
    closeNotebook();
    closeConnectPop();
    closePc();
    try { closeTalk(); } catch {}
    showStartMenu();
    renderQuestCard();
  }
  async function enterGame(watch) {
    watching = !!watch;
    startEl.classList.remove("open");
    // Watching: the chat is up. Playing: it's opened and closed from the bar.
    sendChat(watching || !active ? true : chatOpen);
    renderHud();
    sendLock();
    canvas()?.focus?.();
    if (watching || !active) return;
    await refreshActive();
    // (Left somewhere else on the map: that's where they are.)
    if (activeSheet && activeSheet.at && activeSheet.at.away && onScreen() === active.world && goWhereTheyAre(activeSheet.at)) lookAt(activeSheet.name, activeSheet.at.world);
    if (activeSheet && !activeSheet.ai_online && !popShownFor.has(activeSheet.id)) {
      popShownFor.add(activeSheet.id);
      openConnectPop();
    }
  }
  const canvas = () => document.getElementById("bevy-canvas");

  const isDesktopApp = () => Boolean(window.__wbIsDesktop || window.__TAURI_INTERNALS__);
  const invokeDesktop = (cmd, args) => {
    const fn = window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke;
    return typeof fn === "function" ? fn(cmd, args || {}) : Promise.resolve(null);
  };
  if (isDesktopApp()) {
    window.addEventListener("keydown", (e) => {
      if (e.repeat) return;
      const t = e.target;
      const isEditable = Boolean(
        t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable)
      );
      const isF11 = e.key === "F11" && !e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey;
      const isAltEnter = e.key === "Enter" && e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey && !isEditable;
      if (isF11 || isAltEnter) {
        e.preventDefault();
        e.stopPropagation();
        invokeDesktop("toggle_fullscreen").catch(() => {});
      }
    }, true);
  }

  function showStartMenu() {
    const cont = active
      ? `<button class="big primary" id="st-continue"><span class="ic" style="background:${RACE_COLOR[activeSheet?.race] || "#e8c27a"}">${escapeHtml(active.name.charAt(0).toUpperCase())}</span>
           <span><b>Continue as ${escapeHtml(active.name)}</b><span class="s">${activeSheet ? `Level ${fmt(activeSheet.level)} ${escapeHtml(activeSheet.race)} · ${fmt(activeSheet.gold)} coins · ${fmt(activeSheet.gems)} gems` : "Pick up where you left off"}</span></span></button>`
      : "";
    const desktopBtns = isDesktopApp()
      ? `<button class="watch" id="st-fullscreen">Fullscreen (F11)</button><button class="watch" id="st-quit">Quit to desktop</button>`
      : "";
    startShell(`
      ${cont}
      <button class="big" id="st-new"><span class="ic">+</span><span><b>Create a character</b><span class="s">Name them, pick a race and give them a story.</span></span></button>
      <button class="big" id="st-load"><span class="ic">&#8635;</span><span><b>Load a character</b><span class="s">Play as someone you made before.</span></span></button>
      <div class="row" style="justify-content:center;gap:18px;flex-wrap:wrap"><button class="watch" id="st-watch">Just watch the town</button>${desktopBtns}</div>`);
    startEl.querySelector("#st-continue")?.addEventListener("click", () => enterGame());
    startEl.querySelector("#st-new").addEventListener("click", showStartCreate);
    startEl.querySelector("#st-load").addEventListener("click", showStartLoad);
    startEl.querySelector("#st-watch").addEventListener("click", () => enterGame(true));
    startEl.querySelector("#st-fullscreen")?.addEventListener("click", () => invokeDesktop("toggle_fullscreen").catch(() => {}));
    startEl.querySelector("#st-quit")?.addEventListener("click", () => invokeDesktop("quit_app").catch(() => {}));
  }

  // Characters live in the town, wherever round it you happen to be.
  const townPcApi = () => `${apiBase}/api/worlds/${encodeURIComponent(townOf(getCurrentServerId()))}/my-characters`;

  function showStartCreate() {
    const races = ["Human", "Elf", "Dwarf", "Orc"].map((r) => `
      <button class="race ${r === startRace ? "on" : ""}" data-race="${r}"><i style="background:${RACE_COLOR[r]}"></i>${r}</button>`).join("");
    startShell(`
      <h2>Create a character</h2>
      <div><label class="pc-label" for="st-name">Name</label><input id="st-name" class="pc-input" maxlength="32" placeholder="e.g. Juniper Hale" autocomplete="off"></div>
      <div><span class="pc-label">Race</span><div class="races">${races}</div></div>
      <div><label class="pc-label" for="st-bio">Bio (optional)</label><textarea id="st-bio" class="pc-text" maxlength="240" placeholder="Who they are, where they're from"></textarea></div>
      <div><label class="pc-label" for="st-pers">Personality (optional)</label><textarea id="st-pers" class="pc-text" maxlength="240" placeholder="How they talk and act"></textarea></div>
      <div class="pc-err" id="st-err"></div>
      <div class="foot"><button class="at-btn-sec" id="st-back">Back</button><button class="at-btn" id="st-create">Create and play</button></div>`);
    const nameEl = startEl.querySelector("#st-name");
    nameEl.focus();
    startEl.querySelectorAll("[data-race]").forEach((b) => b.addEventListener("click", () => {
      startRace = b.getAttribute("data-race");
      startEl.querySelectorAll("[data-race]").forEach((x) => x.classList.toggle("on", x === b));
    }));
    startEl.querySelector("#st-back").addEventListener("click", showStartMenu);
    const go = async () => {
      const err = startEl.querySelector("#st-err");
      const btn = startEl.querySelector("#st-create");
      const name = nameEl.value.trim();
      if (!name) { err.textContent = "Give your character a name."; return; }
      if (!getCurrentServerId()) { err.textContent = "The world is still loading. Try again in a moment."; return; }
      btn.disabled = true; btn.textContent = "Creating...";
      try {
        const res = await fetch(townPcApi(), {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            name,
            race: startRace,
            bio: startEl.querySelector("#st-bio").value.trim(),
            personality: startEl.querySelector("#st-pers").value.trim(),
          }),
        });
        if (!res.ok) throw new Error((await res.text()) || `Error ${res.status}`);
        const data = await res.json();
        try { localStorage.setItem(tokenKey(data.character.id), data.token); } catch {}
        setActive(data.character, townOf(getCurrentServerId()));
        enterGame();
      } catch (e) {
        err.textContent = String(e.message || e);
        btn.disabled = false; btn.textContent = "Create and play";
      }
    };
    startEl.querySelector("#st-create").addEventListener("click", go);
    nameEl.addEventListener("keydown", (e) => { if (e.key === "Enter") go(); });
  }

  async function showStartLoad() {
    startShell(`<h2>Load a character</h2><div class="pc-note">Loading...</div>`);
    let list = [];
    try {
      const res = await fetch(townPcApi());
      if (res.ok) list = (await res.json()).characters || [];
    } catch {}
    const yours = (id) => { try { return !!localStorage.getItem(tokenKey(id)); } catch { return false; } };
    list.sort((a, b) => Number(yours(b.id)) - Number(yours(a.id)));
    const rows = list.map((c) => `
      <div class="pc-play-row ${yours(c.id) ? "yours" : ""}">
        <span class="face" style="width:34px;height:34px;border-radius:8px;display:grid;place-items:center;font-weight:800;color:#1b1c1f;background:${RACE_COLOR[c.race] || "#c2c6ce"}">${escapeHtml(c.name.charAt(0).toUpperCase())}</span>
        <span class="grow"><div class="nm">${escapeHtml(c.name)}${yours(c.id) ? `<span class="pc-tag">Yours</span>` : ""}</div>
          <div class="sub">${escapeHtml(c.race)} · Level ${fmt(c.level)} · ${fmt(c.gold)} coins · ${fmt(c.gems)} gems</div></span>
        <button class="at-btn" data-play="${escapeHtml(c.id)}">Play</button>
      </div>`).join("");
    startShell(`
      <h2>Load a character</h2>
      ${rows ? `<div class="list">${rows}</div>` : `<div class="pc-note">No characters in this world yet. Create one to get started.</div>`}
      <div class="foot"><button class="at-btn-sec" id="st-back">Back</button><button class="at-btn" id="st-make">Create a character</button></div>`);
    startEl.querySelector("#st-back").addEventListener("click", showStartMenu);
    startEl.querySelector("#st-make").addEventListener("click", showStartCreate);
    startEl.querySelectorAll("[data-play]").forEach((b) => b.addEventListener("click", () => {
      const c = list.find((x) => x.id === b.getAttribute("data-play"));
      if (!c) return;
      setActive(c, townOf(getCurrentServerId()));
      enterGame();
      toast(`Playing as ${c.name}`);
    }));
  }

  // On a game run on your own computer there is always someone ready to play: whoever you last
  // played, else one already in the town, else Rowan, made the first time.
  async function readyCharacter() {
    if (!/^http:\/\/(localhost|127\.0\.0\.1|\[::1\])(:\d+)?$/.test(apiBase)) return;
    const town = townOf(getCurrentServerId());
    const res = await fetch(townPcApi());
    if (!res.ok) return;
    const list = (await res.json()).characters || [];
    if (active && active.world === town && list.some((c) => c.id === active.id)) return;
    const mine = (c) => { try { return !!localStorage.getItem(tokenKey(c.id)); } catch { return false; } };
    let pick = list.find(mine) || list[0];
    if (!pick) {
      const made = await fetch(townPcApi(), {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          name: "Rowan",
          race: "Human",
          bio: "New in town, good with their hands, and fond of long walks under the redwoods.",
          personality: "Friendly, curious and calm. Asks good questions.",
        }),
      });
      if (!made.ok) return;
      const data = await made.json();
      try { localStorage.setItem(tokenKey(data.character.id), data.token); } catch {}
      pick = data.character;
    }
    setActive(pick, town);
  }

  // Show the start screen as soon as we know which world we're in.
  if (!params.has("nochooser")) {
    const waitForWorld = setInterval(() => {
      const creator = document.getElementById("world-creator");
      const creating = creator && !creator.classList.contains("hidden");
      if (creating || !getCurrentServerId()) return;
      clearInterval(waitForWorld);
      const patience = new Promise((done) => setTimeout(done, 8000));
      Promise.race([readyCharacter().catch(() => {}), patience]).then(() => {
        if (!startEl.classList.contains("open")) showStartMenu();
      });
    }, 200);
  }
  renderHud();
  sendLock();
  refreshActive();

  try {
    const was = JSON.parse(localStorage.getItem("wb-talk-open") || "null");
    if (was && was.id) setTimeout(() => openTalk(was), 1500);
  } catch {}
})();
