#!/usr/bin/env node
/**
 * Live end-to-end API + Playwright browser verification against `striker-slate serve`.
 */
import { createRequire } from "node:module";
import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const playwrightPath = process.env.PLAYWRIGHT_PATH || "/Users/aneeshkrishna/.local/share/dev-toolkit/npm/lib/node_modules/playwright";
const { chromium } = require(playwrightPath);

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, "..");
const BIN = path.join(ROOT, "target", "release", "striker-slate");
const IMG_DIR = path.join(ROOT, "docs", "images");
const PORT = 8791;
const BASE_URL = `http://127.0.0.1:${PORT}`;

async function waitForServer(timeoutMs = 10000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      const res = await fetch(`${BASE_URL}/api/health`);
      if (res.ok) return;
    } catch {}
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error("striker-slate serve did not become healthy within timeout");
}

async function apiJson(method, route, body = null) {
  const res = await fetch(`${BASE_URL}${route}`, {
    method,
    headers: body ? { "Content-Type": "application/json" } : {},
    body: body ? JSON.stringify(body) : undefined,
  });
  if (!res.ok) {
    const txt = await res.text();
    throw new Error(`${method} ${route} -> ${res.status}: ${txt}`);
  }
  return res.json();
}

async function verifyApiFlows() {
  const health = await apiJson("GET", "/api/health");
  const puzzles = await apiJson("GET", "/api/puzzles");
  const firstPuzzleId = puzzles[0]?.id ?? null;

  const modes = [
    ["local-hot-seat", false],
    ["local-hot-seat", true],
    ["private-online-pvp", false],
    ["solo-pve", false],
    ["training-puzzle", false],
    ["bot-vs-bot", false],
  ];

  const created = {};
  for (const [mode, doubles] of modes) {
    const key = `${mode}${doubles ? "-doubles" : ""}`;
    created[key] = await apiJson("POST", "/api/rooms", {
      schema_version: 1,
      mode,
      rules_profile: mode === "training-puzzle" ? "training-puzzle" : "icf-official",
      doubles,
      surface_profile: "tournament-powdered",
      bot_difficulty: "master",
      bot_strategy: "noise-aware-search",
      puzzle_id: mode === "training-puzzle" ? firstPuzzleId : null,
      enable_aim_noise: true,
      seed: 20261222,
    });
  }

  const pvpRoom = created["private-online-pvp"];
  const pvpRoomId = pvpRoom.room_id;
  const activeSeat = pvpRoom.snapshot.active_seat;
  const seatPair = pvpRoom.seat_tokens.find(([s]) => s === activeSeat) || pvpRoom.seat_tokens[0];
  const playerToken = seatPair[1];

  const shotReq = {
    schema_version: 1,
    player_token: playerToken,
    seq: 1,
    seat: activeSeat,
    baseline_s_cm: 0.0,
    aim_angle_rad: 1.57079632679,
    power_speed_cm_s: 310.0,
    claim_queen: false,
  };
  const firstShot = await apiJson("POST", `/api/rooms/${pvpRoomId}/shot`, shotReq);
  const retryShot = await apiJson("POST", `/api/rooms/${pvpRoomId}/shot`, shotReq);
  if (!firstShot.accepted || firstShot.deduplicated || !retryShot.deduplicated) {
    throw new Error("Idempotency verification failed for seq retry");
  }
  if (firstShot.snapshot.state_hash !== retryShot.snapshot.state_hash) {
    throw new Error("Idempotent retry state_hash mismatch");
  }

  const suggest = await apiJson("POST", `/api/rooms/${pvpRoomId}/bot-suggest`, { schema_version: 1 });
  const analysis = await apiJson("GET", `/api/rooms/${pvpRoomId}/analysis`);
  const replayExport = await apiJson("GET", `/api/rooms/${pvpRoomId}/replay`);

  return {
    health_ok: health.ok === true,
    puzzle_count: Array.isArray(puzzles) ? puzzles.length : 0,
    rooms_created: Object.keys(created),
    idempotent_retry_verified: retryShot.deduplicated,
    suggested_family: suggest.family,
    analysis_has_csn: Boolean(analysis.csn_text),
    replay_turns: replayExport.replay?.turns?.length ?? 0,
  };
}

async function verifyPlaywrightUi() {
  fs.mkdirSync(IMG_DIR, { recursive: true });
  const consoleErrors = [];
  const pageErrors = [];
  const failedRequests = [];

  const browser = await chromium.launch({ headless: true });
  try {
    const context = await browser.newContext({ viewport: { width: 1440, height: 960 } });
    const page = await context.newPage();

    page.on("console", (msg) => {
      if (msg.type() === "error") consoleErrors.push(msg.text());
    });
    page.on("pageerror", (err) => pageErrors.push(String(err)));
    page.on("response", (res) => {
      if (res.status() >= 400) failedRequests.push(`${res.status()} ${res.url()}`);
    });

    await page.goto(BASE_URL, { waitUntil: "networkidle" });
    await page.waitForSelector("#carrom-canvas");
    await page.waitForFunction(
      () => (document.getElementById("room-code-badge")?.textContent || "").trim() !== "No Room",
      { timeout: 10000 }
    );

    const initialHash = (await page.locator("#state-hash").innerText()).trim();
    const initialRoom = (await page.locator("#room-code-badge").innerText()).trim();

    await page.click("#suggest-btn");
    await page.waitForFunction(
      () => !(document.getElementById("bot-telemetry")?.textContent || "").includes("No bot analysis"),
      { timeout: 10000 }
    );
    await page.screenshot({ path: path.join(IMG_DIR, "ui_tabletop_arena.png"), fullPage: false });

    await page.click("#shoot-btn");
    await page.waitForFunction(
      () => Number((document.getElementById("turn-num")?.textContent || "0").trim()) >= 1,
      { timeout: 10000 }
    );
    const postShotTurn = Number((await page.locator("#turn-num").innerText()).trim());
    const postShotHash = (await page.locator("#state-hash").innerText()).trim();

    await page.selectOption("#mode-select", "solo-pve");
    await page.click("#new-match-btn");
    await page.waitForFunction(
      (oldRoom) => (document.getElementById("room-code-badge")?.textContent || "").trim() !== oldRoom,
      initialRoom,
      { timeout: 10000 }
    );
    await page.click("#coach-refresh-btn");
    await page.click("#csn-refresh-btn");
    await page.waitForTimeout(450);
    await page.click("#bot-step-btn");
    await page.waitForFunction(
      () => Number((document.getElementById("turn-num")?.textContent || "0").trim()) >= 1,
      { timeout: 10000 }
    );
    await page.screenshot({ path: path.join(IMG_DIR, "ui_coach_and_csn.png"), fullPage: true });

    const canvasBox = await page.locator("#carrom-canvas").boundingBox();
    return {
      initial_room: initialRoom,
      initial_hash: initialHash,
      post_shot_turn: postShotTurn,
      post_shot_hash: postShotHash,
      canvas_size: canvasBox,
      console_errors: consoleErrors,
      page_errors: pageErrors,
      failed_requests: failedRequests,
    };
  } finally {
    await browser.close();
  }
}

async function main() {
  if (!fs.existsSync(BIN)) {
    throw new Error(`Missing release binary at ${BIN}`);
  }
  const server = spawn(BIN, ["serve", "--host", "127.0.0.1", "--port", String(PORT), "--web-dir", "web"], {
    cwd: ROOT,
    stdio: "ignore",
  });

  try {
    await waitForServer();
    const api = await verifyApiFlows();
    const ui = await verifyPlaywrightUi();
    console.log(JSON.stringify({ api, ui }, null, 2));
    if (ui.console_errors.length || ui.page_errors.length || ui.failed_requests.length) {
      process.exitCode = 1;
    }
  } finally {
    server.kill("SIGTERM");
    await new Promise((resolve) => {
      const t = setTimeout(() => {
        server.kill("SIGKILL");
        resolve();
      }, 3000);
      server.once("exit", () => {
        clearTimeout(t);
        resolve();
      });
    });
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
