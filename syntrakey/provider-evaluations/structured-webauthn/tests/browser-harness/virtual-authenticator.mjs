#!/usr/bin/env node
import { spawn } from "node:child_process";
import { once } from "node:events";
import { createServer } from "node:http";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";

const origin = "http://localhost:8765";
const harnessPath = process.env.HARNESS_BIN;
const chromePath = process.env.CHROME_BIN;
if (!harnessPath || !chromePath) throw new Error("HARNESS_BIN and CHROME_BIN are required");
if (typeof WebSocket !== "function") throw new Error("Node.js WebSocket support is required");

const page = "<!doctype html><html><head><meta charset=\"utf-8\"><title>SyntraKey test</title></head>" +
  "<body><button id=\"invoke\" style=\"width:260px;height:80px\">Run WebAuthn ceremony</button></body></html>";
const httpServer = createServer((_request, response) => {
  response.writeHead(200, {
    "content-type": "text/html; charset=utf-8",
    "cache-control": "no-store",
  });
  response.end(page);
});
await new Promise((resolve, reject) => {
  httpServer.once("error", reject);
  httpServer.listen(8765, "127.0.0.1", resolve);
});

const profile = await mkdtemp(join(tmpdir(), "syntrakey-chrome-"));
const chrome = spawn(chromePath, [
  "--headless=new",
  "--no-sandbox",
  "--disable-gpu",
  "--disable-dev-shm-usage",
  "--no-first-run",
  "--no-default-browser-check",
  "--remote-allow-origins=*",
  "--remote-debugging-address=127.0.0.1",
  "--remote-debugging-port=9222",
  "--user-data-dir=" + profile,
  "--host-resolver-rules=MAP localhost 127.0.0.1",
  "about:blank",
], { stdio: ["ignore", "ignore", "inherit"] });

const harness = spawn(harnessPath, [], { stdio: ["pipe", "pipe", "inherit"] });
const harnessLines = createInterface({ input: harness.stdout });
const harnessWaiters = [];
harnessLines.on("line", (line) => {
  const waiter = harnessWaiters.shift();
  if (!waiter) {
    process.stderr.write("Unexpected harness output: " + line + "\n");
    return;
  }
  try { waiter.resolve(JSON.parse(line)); }
  catch (error) { waiter.reject(error); }
});
harness.on("exit", (code) => {
  while (harnessWaiters.length) {
    harnessWaiters.shift().reject(new Error("Harness exited: " + code));
  }
});

function rpc(command) {
  return new Promise((resolve, reject) => {
    harnessWaiters.push({ resolve, reject });
    harness.stdin.write(JSON.stringify(command) + "\n", (error) => {
      if (error) reject(error);
    });
  });
}

let socket;
let nextCommandId = 1;
const cdpWaiters = new Map();
async function connectCdp() {
  let target;
  for (let attempt = 0; attempt < 100; attempt++) {
    if (chrome.exitCode !== null) throw new Error("Chrome exited: " + chrome.exitCode);
    try {
      const response = await fetch("http://127.0.0.1:9222/json/new?about:blank", { method: "PUT" });
      if (response.ok) {
        target = await response.json();
        break;
      }
    } catch { /* Chrome is still starting. */ }
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
  if (!target || !target.webSocketDebuggerUrl) {
    throw new Error("Chrome DevTools endpoint did not become ready");
  }

  socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.addEventListener("open", resolve, { once: true });
    socket.addEventListener("error", reject, { once: true });
  });
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    if (!message.id) return;
    const waiter = cdpWaiters.get(message.id);
    if (!waiter) return;
    cdpWaiters.delete(message.id);
    if (message.error) waiter.reject(new Error(waiter.method + ": " + message.error.message));
    else waiter.resolve(message.result || {});
  });
}

function cdp(method, params = {}) {
  const id = nextCommandId++;
  return new Promise((resolve, reject) => {
    cdpWaiters.set(id, { resolve, reject, method });
    socket.send(JSON.stringify({ id, method, params }));
  });
}

async function evaluate(expression) {
  const result = await cdp("Runtime.evaluate", {
    expression,
    returnByValue: true,
    awaitPromise: true,
  });
  if (result.exceptionDetails) {
    throw new Error(result.exceptionDetails.text || "Browser JavaScript failed");
  }
  return result.result && result.result.value;
}

function base64url(buffer) {
  return Buffer.from(new Uint8Array(buffer)).toString("base64url");
}

async function performWebAuthn(kind, options) {
  const optionsLiteral = JSON.stringify(options);
  const setup = "(() => {" +
    "const publicKey = " + optionsLiteral + ".publicKey;" +
    "const decode = (value) => {" +
    "const normalized = value.replace(/-/g, '+').replace(/_/g, '/');" +
    "const padded = normalized + '='.repeat((4 - normalized.length % 4) % 4);" +
    "const binary = atob(padded);" +
    "return Uint8Array.from(binary, (character) => character.charCodeAt(0));" +
    "};" +
    "publicKey.challenge = decode(publicKey.challenge);" +
    (kind === "create"
      ? "publicKey.user.id = decode(publicKey.user.id);" +
        "(publicKey.excludeCredentials || []).forEach((item) => { item.id = decode(item.id); });"
      : "(publicKey.allowCredentials || []).forEach((item) => { item.id = decode(item.id); });") +
    "window.__webauthnResult = new Promise((resolve) => {" +
    "document.getElementById('invoke').onclick = async () => {" +
    "try {" +
    "const credential = await navigator.credentials." + kind + "({ publicKey });" +
    "const result = { id: credential.id, rawId: null, type: credential.type," +
    "authenticatorAttachment: credential.authenticatorAttachment," +
    "clientExtensionResults: credential.getClientExtensionResults()," +
    "response: { clientDataJSON: null } };" +
    "result.rawId = window.BufferlessBase64Url(credential.rawId);" +
    "result.response.clientDataJSON = window.BufferlessBase64Url(credential.response.clientDataJSON);" +
    (kind === "create"
      ? "result.response.attestationObject = window.BufferlessBase64Url(credential.response.attestationObject);" +
        "result.response.transports = credential.response.getTransports ? credential.response.getTransports() : [];"
      : "result.response.authenticatorData = window.BufferlessBase64Url(credential.response.authenticatorData);" +
        "result.response.signature = window.BufferlessBase64Url(credential.response.signature);" +
        "result.response.userHandle = credential.response.userHandle ? window.BufferlessBase64Url(credential.response.userHandle) : null;") +
    "resolve({ credential: result });" +
    "} catch (error) { resolve({ error: { name: error.name, message: error.message } }); }" +
    "}; });" +
    "return { secure: window.isSecureContext, origin: window.location.origin };" +
    "})()";
  const setupResult = await evaluate(
    "window.BufferlessBase64Url = (buffer) => {" +
    "const bytes = new Uint8Array(buffer); let binary = '';" +
    "for (let i = 0; i < bytes.length; i++) binary += String.fromCharCode(bytes[i]);" +
    "return btoa(binary).replace(/\\+/g, '-').replace(/\\//g, '_').replace(/=+$/g, '');" +
    "};" + setup
  );
  if (!setupResult || !setupResult.secure || setupResult.origin !== origin) {
    throw new Error("Unexpected browser origin state: " + JSON.stringify(setupResult));
  }

  const bounds = await evaluate("(() => {" +
    "const rect = document.getElementById('invoke').getBoundingClientRect();" +
    "return { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 };" +
    "})()");
  await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", x: bounds.x, y: bounds.y });
  await cdp("Input.dispatchMouseEvent", {
    type: "mousePressed", x: bounds.x, y: bounds.y, button: "left", clickCount: 1,
  });
  await cdp("Input.dispatchMouseEvent", {
    type: "mouseReleased", x: bounds.x, y: bounds.y, button: "left", clickCount: 1,
  });

  const result = await evaluate("window.__webauthnResult");
  if (!result) throw new Error("Browser ceremony returned no result");
  return result;
}

function assert(condition, message) {
  if (!condition) throw new Error(message);
}
function assertBackendError(result, expected, message) {
  assert(!result.ok && result.error === expected, message + ": " + JSON.stringify(result));
}
function tamperSignature(response) {
  const copy = structuredClone(response);
  const signature = Buffer.from(copy.response.signature, "base64url");
  assert(signature.length > 0, "authenticator returned an empty signature");
  signature[0] ^= 0xff;
  copy.response.signature = signature.toString("base64url");
  return copy;
}
function tamperAttestation(response) {
  const copy = structuredClone(response);
  const object = Buffer.from(copy.response.attestationObject, "base64url");
  assert(object.length > 0, "authenticator returned an empty attestation object");
  object[0] ^= 0xff;
  copy.response.attestationObject = object.toString("base64url");
  return copy;
}
async function startAndPerformRegistration(operation = "start_registration") {
  const start = await rpc({ op: operation });
  assert(start.ok, "registration start failed: " + JSON.stringify(start));
  const browser = await performWebAuthn("create", start.options);
  assert(browser.credential, "browser registration failed: " + JSON.stringify(browser.error));
  return { start, response: browser.credential };
}
async function startAndPerformAuthentication(operation = "start_authentication") {
  const start = await rpc({ op: operation });
  assert(start.ok, "authentication start failed: " + JSON.stringify(start));
  const browser = await performWebAuthn("get", start.options);
  assert(browser.credential, "browser authentication failed: " + JSON.stringify(browser.error));
  return { start, response: browser.credential };
}

try {
  await connectCdp();
  await cdp("Page.enable");
  await cdp("Runtime.enable");
  await cdp("WebAuthn.enable", { enableUI: false });
  const authenticator = await cdp("WebAuthn.addVirtualAuthenticator", {
    options: {
      protocol: "ctap2",
      transport: "usb",
      hasResidentKey: true,
      hasUserVerification: true,
      isUserVerified: true,
      automaticPresenceSimulation: true,
      defaultBackupEligibility: true,
      defaultBackupState: true,
    },
  });
  const authenticatorId = authenticator.authenticatorId;
  await cdp("Page.navigate", { url: origin });
  await cdp("Page.bringToFront");
  let pageReady = false;
  for (let attempt = 0; attempt < 100; attempt++) {
    try {
      if (await evaluate("document.readyState === 'complete'")) {
        pageReady = true;
        break;
      }
    } catch { /* Initial navigation has not committed yet. */ }
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  assert(pageReady, "browser test page did not load");

  // A genuine attestation response with one byte deliberately corrupted must
  // be rejected. The response itself is generated by Chromium's virtual CTAP2
  // authenticator, not constructed as a JSON fixture.
  const malformed = await startAndPerformRegistration();
  const malformedResult = await rpc({
    op: "finish_registration",
    ceremony_id: malformed.start.ceremony_id,
    response: tamperAttestation(malformed.response),
  });
  assert(!malformedResult.ok, "tampered attestation unexpectedly accepted: " + JSON.stringify(malformedResult));
  await rpc({ op: "cancel_registration", ceremony_id: malformed.start.ceremony_id });

  // A correctly signed registration from the browser's localhost origin must
  // fail when the backend is deliberately configured for https://localhost.
  const wrongOriginRegistration = await startAndPerformRegistration("start_registration_wrong_origin");
  const wrongOriginRegistrationResult = await rpc({
    op: "finish_registration_wrong_origin",
    ceremony_id: wrongOriginRegistration.start.ceremony_id,
    response: wrongOriginRegistration.response,
  });
  assertBackendError(
    wrongOriginRegistrationResult,
    "VerificationFailed",
    "registration accepted an unconfigured origin",
  );

  // The same browser origin is accepted by the correctly configured RP.
  const registration = await startAndPerformRegistration();
  const registered = await rpc({
    op: "finish_registration",
    ceremony_id: registration.start.ceremony_id,
    response: registration.response,
  });
  assert(registered.ok, "valid browser registration failed: " + JSON.stringify(registered));
  const credentialId = Buffer.from(registration.response.rawId, "base64url").toString("base64");

  // A signed authentication from the wrong origin is independently rejected.
  const wrongOriginAuthentication = await startAndPerformAuthentication("start_authentication_wrong_origin");
  const wrongOriginAuthenticationResult = await rpc({
    op: "finish_authentication_wrong_origin",
    ceremony_id: wrongOriginAuthentication.start.ceremony_id,
    response: wrongOriginAuthentication.response,
  });
  assertBackendError(
    wrongOriginAuthenticationResult,
    "VerificationFailed",
    "authentication accepted an unconfigured origin",
  );

  // Tampering with a genuine assertion's signature must fail and consume the
  // ceremony. Replaying the unmodified assertion cannot recover that state.
  const invalidSignature = await startAndPerformAuthentication();
  const invalidSignatureResult = await rpc({
    op: "finish_authentication",
    ceremony_id: invalidSignature.start.ceremony_id,
    response: tamperSignature(invalidSignature.response),
  });
  assertBackendError(invalidSignatureResult, "VerificationFailed", "invalid signature was accepted");
  const replayResult = await rpc({
    op: "replay_authentication",
    ceremony_id: invalidSignature.start.ceremony_id,
    response: invalidSignature.response,
  });
  assertBackendError(replayResult, "CeremonyNotFoundOrExpired", "consumed ceremony was replayable");

  const tamperedState = await rpc({ op: "start_authentication_with_tampered_state" });
  assertBackendError(tamperedState, "CredentialStateInvalid", "tampered credential envelope was accepted");

  // The same genuine assertion must fail against a second, independent
  // challenge, then pass against the exact ceremony that generated it. This
  // isolates challenge binding without editing signed client data.
  const challengeA = await rpc({ op: "start_authentication" });
  const challengeB = await rpc({ op: "start_authentication" });
  assert(challengeA.ok && challengeB.ok, "could not create parallel authentication challenges");
  const challengeResponse = await performWebAuthn("get", challengeA.options);
  assert(challengeResponse.credential, "browser challenge-binding assertion failed");
  const mismatchedChallenge = await rpc({
    op: "finish_authentication",
    ceremony_id: challengeB.ceremony_id,
    response: challengeResponse.credential,
  });
  assertBackendError(mismatchedChallenge, "VerificationFailed", "assertion was accepted for a different challenge");
  const validAuthenticationResult = await rpc({
    op: "finish_authentication",
    ceremony_id: challengeA.ceremony_id,
    response: challengeResponse.credential,
  });
  assert(validAuthenticationResult.ok, "valid assertion failed: " + JSON.stringify(validAuthenticationResult));
  assert(validAuthenticationResult.user_verified === true, "verified result did not preserve UV=true");
  assert(validAuthenticationResult.backup_eligible === true, "authenticator BE flag was not preserved");
  assert(validAuthenticationResult.backup_state === true, "authenticator BS flag was not preserved");
  const firstCounter = validAuthenticationResult.sign_count;
  assert(firstCounter > 0, "virtual authenticator did not increment its counter: " + firstCounter);
  const validReplay = await rpc({
    op: "replay_authentication",
    ceremony_id: challengeA.ceremony_id,
    response: challengeResponse.credential,
  });
  assertBackendError(validReplay, "CeremonyNotFoundOrExpired", "successful ceremony could be replayed");

  // Submit one genuine browser-signed assertion from two synchronized Rust
  // workers against the same pending ceremony. Exactly one may consume it.
  const concurrentFinish = await startAndPerformAuthentication();
  const concurrentFinishResult = await rpc({
    op: "race_finish_authentication",
    ceremony_id: concurrentFinish.start.ceremony_id,
    response: concurrentFinish.response,
  });
  assert(
    concurrentFinishResult.ok &&
      concurrentFinishResult.successes === 1 &&
      concurrentFinishResult.loser_error === "CeremonyNotFoundOrExpired",
    "concurrent finish did not produce exactly one winner: " + JSON.stringify(concurrentFinishResult),
  );

  // Chromium can change BS while preserving BE; the provider must retain it.
  await cdp("WebAuthn.setCredentialProperties", {
    authenticatorId,
    credentialId,
    backupEligibility: true,
    backupState: false,
  });
  const backupTransition = await startAndPerformAuthentication();
  const backupTransitionResult = await rpc({
    op: "finish_authentication",
    ceremony_id: backupTransition.start.ceremony_id,
    response: backupTransition.response,
  });
  assert(backupTransitionResult.ok, "valid backup-state transition failed: " + JSON.stringify(backupTransitionResult));
  assert(backupTransitionResult.backup_eligible === true, "BE unexpectedly changed");
  assert(backupTransitionResult.backup_state === false, "BS=false transition was not preserved");
  assert(backupTransitionResult.sign_count > firstCounter, "signature counter did not increase");

  // Force the authenticator counter behind the RP's stored value. The next
  // genuine, correctly signed assertion must be rejected by fail-closed policy.
  await cdp("WebAuthn.setCredentialProperties", {
    authenticatorId,
    credentialId,
    signCount: 0,
  });
  const regressedCounter = await startAndPerformAuthentication();
  const regressedCounterResult = await rpc({
    op: "finish_authentication",
    ceremony_id: regressedCounter.start.ceremony_id,
    response: regressedCounter.response,
  });
  assertBackendError(regressedCounterResult, "VerificationFailed", "regressed signature counter was accepted");

  // User verification is required. A response produced while UV is disabled
  // must be rejected by the browser or by the server verifier.
  await cdp("WebAuthn.setUserVerified", { authenticatorId, isUserVerified: false });
  const uvStart = await rpc({ op: "start_authentication" });
  assert(uvStart.ok, "UV-negative authentication start failed: " + JSON.stringify(uvStart));
  const uvBrowserResult = await performWebAuthn("get", uvStart.options);
  if (uvBrowserResult.credential) {
    const uvFinish = await rpc({
      op: "finish_authentication",
      ceremony_id: uvStart.ceremony_id,
      response: uvBrowserResult.credential,
    });
    assert(!uvFinish.ok || uvFinish.user_verified === false, "UV=false assertion was reported as UV=true: " + JSON.stringify(uvFinish));
  } else {
    assert(
      uvBrowserResult.error && uvBrowserResult.error.name === "NotAllowedError",
      "UV-negative operation failed unexpectedly: " + JSON.stringify(uvBrowserResult.error),
    );
    await rpc({ op: "cancel_authentication", ceremony_id: uvStart.ceremony_id });
  }

  process.stdout.write(
    "Chromium virtual authenticator conformance: PASS " +
    "(real registration/assertion, malformed attestation, origin, invalid signature, replay, " +
    "credential-state tamper, UV, BE/BS transition, counter regression)\n",
  );
} finally {
  try { await cdp("WebAuthn.disable"); } catch { /* Browser may already have exited. */ }
  if (socket && socket.readyState === WebSocket.OPEN) socket.close();
  harness.stdin.end();
  if (chrome.exitCode === null && chrome.signalCode === null) {
    const exited = once(chrome, "exit");
    chrome.kill("SIGTERM");
    const timeout = new Promise((resolve) => setTimeout(() => resolve(false), 5000));
    const result = await Promise.race([exited.then(() => true), timeout]);
    if (!result && chrome.exitCode === null && chrome.signalCode === null) {
      const forcedExit = once(chrome, "exit");
      chrome.kill("SIGKILL");
      await forcedExit;
    }
  }
  await new Promise((resolve) => httpServer.close(resolve));
  await rm(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
