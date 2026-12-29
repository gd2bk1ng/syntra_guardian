#!/usr/bin/env node
/**
 * Test-only Firefox + physical CTAP2 authenticator acceptance for the isolated
 * Passki 0.5.1 candidate. This is not a relying-party service.
 */
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { access, mkdtemp, readFile, rm } from "node:fs/promises";
import { constants } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "node:http";

const ORIGIN = "http://localhost:8765";
const HOST = "127.0.0.1";
const PORT = 8765;
const MAX_BODY_BYTES = 2 * 1024 * 1024;
const HARNESS_BIN = process.env.HARNESS_BIN;
const FIREFOX_BIN = process.env.FIREFOX_BIN || "firefox-esr";
const HERE = dirname(fileURLToPath(import.meta.url));

if (!HARNESS_BIN) {
  throw new Error("HARNESS_BIN must point to the test-only Rust bridge binary");
}
await access(HARNESS_BIN, constants.X_OK);

const pageHtml = await readFile(join(HERE, "physical-firefox.html"), "utf8");
const pageJs = await readFile(join(HERE, "physical-firefox.js"), "utf8");

const bridge = spawn(HARNESS_BIN, [], {
  stdio: ["pipe", "pipe", "inherit"],
});

let bridgeExitCode = null;
let bridgeExited = false;
bridge.once("error", (error) => {
  process.stderr.write("Candidate bridge failed to start: " + error.message + "\n");
  bridgeExited = true;
  if (pendingBridgeResponse) {
    pendingBridgeResponse.reject(error);
    pendingBridgeResponse = null;
  }
});
bridge.once("exit", (code) => {
  bridgeExitCode = code;
  bridgeExited = true;
  if (pendingBridgeResponse) {
    pendingBridgeResponse.reject(new Error("candidate bridge exited with code " + code));
    pendingBridgeResponse = null;
  }
});

const bridgeLines = createInterface({ input: bridge.stdout });
let pendingBridgeResponse = null;
bridgeLines.on("line", (line) => {
  const pending = pendingBridgeResponse;
  pendingBridgeResponse = null;
  if (!pending) {
    process.stderr.write("Unexpected candidate bridge output was discarded.\n");
    return;
  }
  try {
    pending.resolve(JSON.parse(line));
  } catch {
    pending.reject(new Error("candidate bridge returned invalid JSON"));
  }
});

let bridgeQueue = Promise.resolve();

function rpc(command) {
  const operation = bridgeQueue.then(() => new Promise((resolve, reject) => {
    if (bridgeExited || bridgeExitCode !== null || bridge.stdin.destroyed) {
      reject(new Error("candidate bridge is not running"));
      return;
    }
    if (pendingBridgeResponse) {
      reject(new Error("candidate bridge already has a pending response"));
      return;
    }
    const pending = { resolve, reject };
    pendingBridgeResponse = pending;
    bridge.stdin.write(JSON.stringify(command) + "\n", (error) => {
      if (error && pendingBridgeResponse === pending) {
        pendingBridgeResponse = null;
        pending.reject(error);
      }
    });
  }));
  bridgeQueue = operation.catch(() => undefined);
  return operation;
}

function sendJson(response, status, value) {
  response.writeHead(status, {
    "content-type": "application/json; charset=utf-8",
    "cache-control": "no-store",
    "x-content-type-options": "nosniff",
    "content-security-policy": "default-src 'none'; frame-ancestors 'none'",
  });
  response.end(JSON.stringify(value));
}

async function readJson(request) {
  const chunks = [];
  let total = 0;
  for await (const chunk of request) {
    total += chunk.length;
    if (total > MAX_BODY_BYTES) {
      throw new Error("request body exceeds the 2 MiB test limit");
    }
    chunks.push(chunk);
  }
  let value;
  try {
    value = JSON.parse(Buffer.concat(chunks).toString("utf8"));
  } catch {
    throw new Error("request body is not valid JSON");
  }
  if (value === null || typeof value !== "object" || Array.isArray(value)) {
    throw new Error("request body must be a JSON object");
  }
  return value;
}

function validCeremonyId(value) {
  return typeof value === "string" && /^[0-9a-f]{64}$/.test(value);
}

function validBrowserCredential(value) {
  return value !== null &&
    typeof value === "object" &&
    !Array.isArray(value) &&
    value.type === "public-key" &&
    typeof value.id === "string" &&
    typeof value.rawId === "string" &&
    value.response !== null &&
    typeof value.response === "object" &&
    typeof value.response.clientDataJSON === "string";
}

async function route(request, response) {
  const url = new URL(request.url || "/", ORIGIN);

  if (request.method === "GET" && url.pathname === "/") {
    response.writeHead(200, {
      "content-type": "text/html; charset=utf-8",
      "cache-control": "no-store",
      "x-content-type-options": "nosniff",
      "content-security-policy": "default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
      "referrer-policy": "no-referrer",
    });
    response.end(pageHtml);
    return;
  }

  if (request.method === "GET" && url.pathname === "/app.js") {
    response.writeHead(200, {
      "content-type": "text/javascript; charset=utf-8",
      "cache-control": "no-store",
      "x-content-type-options": "nosniff",
      "content-security-policy": "default-src 'none'",
    });
    response.end(pageJs);
    return;
  }

  if (request.method === "GET" && url.pathname === "/api/health") {
    sendJson(response, bridgeExited ? 503 : 200, {
      ok: !bridgeExited,
      error: bridgeExited ? "candidate bridge has exited" : undefined,
    });
    return;
  }

  if (request.method !== "POST") {
    sendJson(response, 405, { ok: false, error: "method not allowed" });
    return;
  }

  if (request.headers.host !== "localhost:" + PORT ||
      request.headers.origin !== ORIGIN) {
    sendJson(response, 403, { ok: false, error: "unexpected local origin" });
    return;
  }

  let body;
  try {
    body = await readJson(request);
  } catch (error) {
    sendJson(response, 400, { ok: false, error: error.message });
    return;
  }

  try {
    switch (url.pathname) {
      case "/api/start-registration": {
        const result = await rpc({ op: "start_registration" });
        sendJson(response, result.ok ? 200 : 400, result);
        return;
      }
      case "/api/finish-registration": {
        if (!validCeremonyId(body.ceremony_id) ||
            !validBrowserCredential(body.response) ||
            typeof body.response.response.attestationObject !== "string") {
          sendJson(response, 400, { ok: false, error: "invalid registration response" });
          return;
        }
        const result = await rpc({
          op: "finish_registration",
          ceremony_id: body.ceremony_id,
          response: body.response,
        });
        sendJson(response, result.ok ? 200 : 400, result);
        return;
      }
      case "/api/cancel-registration": {
        if (!validCeremonyId(body.ceremony_id)) {
          sendJson(response, 400, { ok: false, error: "invalid registration ceremony ID" });
          return;
        }
        const result = await rpc({
          op: "cancel_registration",
          ceremony_id: body.ceremony_id,
        });
        sendJson(response, result.ok ? 200 : 400, result);
        return;
      }
      case "/api/start-authentication-pair": {
        const first = await rpc({ op: "start_authentication" });
        if (!first.ok) {
          sendJson(response, 400, first);
          return;
        }
        const second = await rpc({ op: "start_authentication" });
        if (!second.ok) {
          await rpc({
            op: "cancel_authentication",
            ceremony_id: first.ceremony_id,
          });
          sendJson(response, 400, second);
          return;
        }
        sendJson(response, 200, { ok: true, first, second });
        return;
      }
      case "/api/finish-authentication-pair": {
        if (!validCeremonyId(body.first_ceremony_id) ||
            !validCeremonyId(body.second_ceremony_id) ||
            !validBrowserCredential(body.response) ||
            typeof body.response.response.authenticatorData !== "string" ||
            typeof body.response.response.signature !== "string") {
          sendJson(response, 400, { ok: false, error: "invalid authentication response" });
          return;
        }

        const wrongChallenge = await rpc({
          op: "finish_authentication",
          ceremony_id: body.second_ceremony_id,
          response: body.response,
        });

        if (wrongChallenge.ok || wrongChallenge.error !== "VerificationFailed") {
          await rpc({
            op: "cancel_authentication",
            ceremony_id: body.first_ceremony_id,
          }).catch(() => undefined);
          sendJson(response, 400, {
            ok: false,
            error: "provider did not reject the assertion for the unrelated challenge",
            wrong_challenge_result: wrongChallenge,
          });
          return;
        }

        const authentication = await rpc({
          op: "finish_authentication",
          ceremony_id: body.first_ceremony_id,
          response: body.response,
        });

        if (!authentication.ok) {
          sendJson(response, 400, {
            ok: false,
            error: "provider rejected the assertion for its matching challenge",
            authentication,
          });
          return;
        }

        const replay = await rpc({
          op: "replay_authentication",
          ceremony_id: body.first_ceremony_id,
          response: body.response,
        });

        if (replay.ok || replay.error !== "CeremonyNotFoundOrExpired") {
          sendJson(response, 400, {
            ok: false,
            error: "provider did not reject replay after successful authentication",
            replay,
          });
          return;
        }

        sendJson(response, 200, {
          ok: true,
          wrong_challenge_rejected: true,
          authentication,
          replay_rejected: true,
        });
        return;
      }
      case "/api/cancel-authentication-pair": {
        if (!validCeremonyId(body.first_ceremony_id) ||
            !validCeremonyId(body.second_ceremony_id)) {
          sendJson(response, 400, { ok: false, error: "invalid authentication ceremony IDs" });
          return;
        }
        const first = await rpc({
          op: "cancel_authentication",
          ceremony_id: body.first_ceremony_id,
        });
        const second = await rpc({
          op: "cancel_authentication",
          ceremony_id: body.second_ceremony_id,
        });
        sendJson(response, 200, { ok: true, first, second });
        return;
      }
      default:
        sendJson(response, 404, { ok: false, error: "unknown local test route" });
    }
  } catch (error) {
    sendJson(response, 500, { ok: false, error: error.message });
  }
}

const server = createServer((request, response) => {
  void route(request, response).catch((error) => {
    if (!response.headersSent) {
      sendJson(response, 500, { ok: false, error: error.message });
    } else {
      response.destroy();
    }
  });
});

const profile = await mkdtemp(join(tmpdir(), "syntrakey-firefox-physical-"));
let firefox = null;
let shuttingDown = false;

try {
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(PORT, HOST, resolve);
  });
} catch (error) {
  await stopChild(bridge);
  await rm(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  throw error;
}

function stopChild(child) {
  if (!child || child.closed) {
    return Promise.resolve();
  }
  return new Promise((resolve) => {
    child.once("close", resolve);
    if (child.exitCode === null && child.signalCode === null) {
      child.kill("SIGTERM");
    }
    const timer = setTimeout(() => {
      if (child.exitCode === null && child.signalCode === null) {
        child.kill("SIGKILL");
      }
    }, 5000);
    timer.unref();
  });
}

async function shutdown() {
  if (shuttingDown) return;
  shuttingDown = true;
  server.close();
  await stopChild(firefox);
  if (bridge.exitCode === null && !bridge.killed) {
    bridge.stdin.end();
    bridge.kill("SIGTERM");
    await stopChild(bridge);
  }
  await rm(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}

process.once("SIGINT", () => { void shutdown(); });
process.once("SIGTERM", () => { void shutdown(); });

process.stdout.write("SyntraKey Passki 0.5.1 physical Firefox acceptance server is ready.\n");
process.stdout.write("Origin: " + ORIGIN + "\n");
process.stdout.write("Passki candidate credential state is memory-only.\n");
process.stdout.write("Firefox uses a temporary isolated profile: " + profile + "\n");

firefox = spawn(FIREFOX_BIN, [
  "--no-remote",
  "--profile",
  profile,
  ORIGIN + "/",
], {
  stdio: "ignore",
});

firefox.once("error", (error) => {
  process.stderr.write("Firefox could not be started: " + error.message + "\n");
  process.stderr.write("Open " + ORIGIN + "/ manually in Firefox ESR.\n");
});

firefox.once("exit", (code) => {
  if (!shuttingDown) {
    process.stderr.write("Firefox exited with code " + code + ". The test server remains available.\n");
  }
});
