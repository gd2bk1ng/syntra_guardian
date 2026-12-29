"use strict";

const statusNode = document.getElementById("status");
const resultsNode = document.getElementById("results");
const prepareRegistrationButton = document.getElementById("prepare-registration");
const createRegistrationButton = document.getElementById("create-registration");
const prepareAuthenticationButton = document.getElementById("prepare-authentication");
const authenticateButton = document.getElementById("authenticate");

let pendingRegistration = null;
let pendingAuthentication = null;
let registrationComplete = false;
let hardwareCredentialReturned = false;
let busy = false;

function report(message) {
  statusNode.textContent = message;
}

function addResult(label, value) {
  const item = document.createElement("li");
  item.textContent = label + ": " + value;
  resultsNode.append(item);
}

function setBusy(value) {
  busy = value;
  prepareRegistrationButton.disabled = value || registrationComplete || hardwareCredentialReturned || !!pendingRegistration;
  createRegistrationButton.disabled = value || !pendingRegistration;
  prepareAuthenticationButton.disabled = value || !registrationComplete;
  authenticateButton.disabled = value || !pendingAuthentication;
}

async function api(path, payload) {
  const response = await fetch(path, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(payload || {}),
    cache: "no-store",
  });
  const value = await response.json();
  if (!response.ok || value.ok !== true) {
    throw new Error(value.error || ("Local test server returned HTTP " + response.status));
  }
  return value;
}

function decodeBase64Url(value) {
  if (typeof value !== "string") {
    throw new TypeError("Expected a base64url string");
  }
  const normalized = value.replace(/-/g, "+").replace(/_/g, "/");
  const padded = normalized + "=".repeat((4 - normalized.length % 4) % 4);
  const binary = atob(padded);
  return Uint8Array.from(binary, (character) => character.charCodeAt(0));
}

function encodeBase64Url(value) {
  const bytes = new Uint8Array(value);
  let binary = "";
  for (const byte of bytes) {
    binary += String.fromCharCode(byte);
  }
  return btoa(binary)
    .replace(/\+/g, "-")
    .replace(/\//g, "_")
    .replace(/=+$/g, "");
}

function creationOptions(optionsJson) {
  const publicKey = structuredClone(optionsJson.publicKey);
  publicKey.challenge = decodeBase64Url(publicKey.challenge);
  publicKey.user.id = decodeBase64Url(publicKey.user.id);
  for (const descriptor of publicKey.excludeCredentials || []) {
    descriptor.id = decodeBase64Url(descriptor.id);
  }
  return { publicKey };
}

function requestOptions(optionsJson) {
  const publicKey = structuredClone(optionsJson.publicKey);
  publicKey.challenge = decodeBase64Url(publicKey.challenge);
  for (const descriptor of publicKey.allowCredentials || []) {
    descriptor.id = decodeBase64Url(descriptor.id);
  }
  return { publicKey };
}

function browserCredential(credential, kind) {
  const response = credential.response;
  const result = {
    id: credential.id,
    rawId: encodeBase64Url(credential.rawId),
    type: credential.type,
    authenticatorAttachment: credential.authenticatorAttachment,
    clientExtensionResults: credential.getClientExtensionResults(),
    response: {
      clientDataJSON: encodeBase64Url(response.clientDataJSON),
    },
  };

  if (kind === "create") {
    result.response.attestationObject = encodeBase64Url(response.attestationObject);
    result.response.transports = typeof response.getTransports === "function"
      ? response.getTransports()
      : [];
  } else {
    result.response.authenticatorData = encodeBase64Url(response.authenticatorData);
    result.response.signature = encodeBase64Url(response.signature);
    result.response.userHandle = response.userHandle
      ? encodeBase64Url(response.userHandle)
      : null;
  }
  return result;
}

prepareRegistrationButton.addEventListener("click", async () => {
  if (busy) return;
  setBusy(true);
  report("Requesting a fresh registration challenge from the Passki 0.5.1 provider…");
  try {
    pendingRegistration = await api("/api/start-registration", {});
    report("Registration challenge prepared. Press the next button to invoke Firefox WebAuthn. Keep the YubiKey connected.");
  } catch (error) {
    pendingRegistration = null;
    report("Registration preparation failed: " + error.message);
  } finally {
    setBusy(false);
  }
});

createRegistrationButton.addEventListener("click", async () => {
  if (busy || !pendingRegistration) return;
  const prepared = pendingRegistration;
  setBusy(true);
  report("Firefox is requesting a physical credential. Enter your PIN in the local authenticator prompt if requested, then touch the YubiKey when it flashes.");
  try {
    // This call is made directly from the click handler before any fetch.
    const credential = await navigator.credentials.create(
      creationOptions(prepared.options),
    );
    if (!credential) {
      throw new Error("Firefox returned no credential");
    }
    hardwareCredentialReturned = true;

    const finished = await api("/api/finish-registration", {
      ceremony_id: prepared.ceremony_id,
      response: browserCredential(credential, "create"),
    });

    pendingRegistration = null;
    registrationComplete = true;
    createRegistrationButton.disabled = true;
    addResult("Candidate registration", "verified");
    addResult("Candidate credential ID", finished.credential_id ? "issued (not displayed)" : "not returned");
    report("CANDIDATE REGISTRATION VERIFIED. The provider accepted Firefox's real YubiKey attestation response. Prepare authentication next.");
  } catch (error) {
    if (prepared && prepared.ceremony_id) {
      try {
        await api("/api/cancel-registration", {
          ceremony_id: prepared.ceremony_id,
        });
      } catch {
        // The provider may already have consumed the ceremony.
      }
    }
    pendingRegistration = null;
    if (hardwareCredentialReturned) {
      report("Firefox returned a physical credential, but Passki 0.5.1 provider acceptance failed: " + error.message + ". The YubiKey may now contain that resident credential. Do not retry registration until the key's credential list has been inspected.");
    } else {
      report("Physical registration did not complete: " + error.message + ". No credential was returned to Firefox; you may prepare a fresh attempt.");
    }
  } finally {
    setBusy(false);
  }
});

prepareAuthenticationButton.addEventListener("click", async () => {
  if (busy || !registrationComplete) return;
  setBusy(true);
  report("Preparing two independent candidate authentication challenges…");
  try {
    pendingAuthentication = await api("/api/start-authentication-pair", {});
    report("Two authentication challenges are ready. The next button will ask the YubiKey to sign the first challenge.");
  } catch (error) {
    pendingAuthentication = null;
    report("Authentication preparation failed: " + error.message);
  } finally {
    setBusy(false);
  }
});

authenticateButton.addEventListener("click", async () => {
  if (busy || !pendingAuthentication) return;
  const prepared = pendingAuthentication;
  setBusy(true);
  report("Firefox is requesting an assertion with user verification required. Enter your PIN in the local authenticator prompt if requested, then touch the YubiKey when it flashes.");
  try {
    // Keep the browser request directly in the user click handler.
    const credential = await navigator.credentials.get(
      requestOptions(prepared.first.options),
    );
    if (!credential) {
      throw new Error("Firefox returned no assertion");
    }

    const authenticatorData = new Uint8Array(
      credential.response.authenticatorData,
    );
    if (authenticatorData.length < 37) {
      throw new Error("Authenticator data is truncated");
    }
    const flags = authenticatorData[32];
    const up = (flags & 0x01) !== 0;
    const uv = (flags & 0x04) !== 0;

    const result = await api("/api/finish-authentication-pair", {
      first_ceremony_id: prepared.first.ceremony_id,
      second_ceremony_id: prepared.second.ceremony_id,
      response: browserCredential(credential, "get"),
    });

    pendingAuthentication = null;
    addResult("Authenticator flags", "0x" + flags.toString(16).padStart(2, "0"));
    addResult("User Presence (UP)", up ? "verified bit set" : "FAILED — bit not set");
    addResult("User Verification (UV)", uv ? "verified bit set" : "FAILED — bit not set");
    addResult("Candidate provider UV result", result.authentication.user_verified ? "true" : "false");
    addResult("Signature counter", String(result.authentication.sign_count));
    addResult("Wrong-challenge assertion", result.wrong_challenge_rejected ? "rejected" : "FAILED");
    addResult("Assertion replay", result.replay_rejected ? "rejected" : "FAILED");

    const allPassed = up &&
      uv &&
      result.authentication.user_verified === true &&
      result.wrong_challenge_rejected === true &&
      result.replay_rejected === true;

    if (!allPassed) {
      report("PHYSICAL AUTHENTICATION DID NOT MEET ALL ACCEPTANCE CONDITIONS. Review the results above; this is not a pass.");
      return;
    }

    report("PHYSICAL FIREFOX + YUBIKEY PROVIDER ACCEPTANCE: PASS. Signature verification, UP, UV, challenge binding, and replay rejection all passed.");
  } catch (error) {
    if (prepared) {
      try {
        await api("/api/cancel-authentication-pair", {
          first_ceremony_id: prepared.first.ceremony_id,
          second_ceremony_id: prepared.second.ceremony_id,
        });
      } catch {
        // The provider may already have consumed one or both ceremonies.
      }
    }
    pendingAuthentication = null;
    report("Physical authentication did not complete: " + error.message + ". Prepare fresh challenges to retry.");
  } finally {
    setBusy(false);
  }
});

fetch("/api/health", { cache: "no-store" })
  .then(async (response) => {
    const value = await response.json();
    if (!response.ok || value.ok !== true) {
      throw new Error(value.error || "Candidate bridge is not healthy");
    }
    report("Local test bridge ready. Start by preparing registration.");
  })
  .catch((error) => report("Local test bridge unavailable: " + error.message));
