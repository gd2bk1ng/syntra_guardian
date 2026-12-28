//! Test-only line-oriented bridge for Chromium's virtual WebAuthn authenticator.
//!
//! This binary is enabled only by the browser-harness feature in this
//! unpublished evaluation crate. It is not a server, IPC protocol, or
//! production entry point. It keeps one backend instance alive while the
//! Node/CDP test driver performs real browser WebAuthn ceremonies.

use std::{
    io::{self, BufRead, Write},
    sync::{Arc, Barrier},
    thread,
};

use data_encoding::BASE64URL_NOPAD;
use serde_json::{Value, json};
use syntrakey_webauthn_backend_api::{
    AuthenticationVerification, BackendError, CeremonyId, RegistrationRequest, UserHandle,
    WebauthnBackend,
};

use syntrakey_structured_webauthn_evaluation::StructuredBackend;

const RP_ID: &str = "localhost";
const RP_ORIGIN: &str = "http://localhost:8765";
const WRONG_ORIGIN: &str = "https://localhost";

fn id_to_hex(id: CeremonyId) -> String {
    let mut out = String::with_capacity(64);
    for byte in id.0 {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn id_from_hex(value: &str) -> Result<CeremonyId, String> {
    if value.len() != 64 {
        return Err("invalid ceremony identifier length".to_owned());
    }
    let mut bytes = [0_u8; 32];
    let pairs = value.as_bytes().as_chunks::<2>().0;
    for (index, pair) in pairs.iter().enumerate() {
        let text = std::str::from_utf8(pair).map_err(|_| "invalid ceremony identifier")?;
        bytes[index] = u8::from_str_radix(text, 16).map_err(|_| "invalid ceremony identifier")?;
    }
    Ok(CeremonyId(bytes))
}

fn response_bytes(command: &Value) -> Result<Vec<u8>, String> {
    let browser_credential = command
        .get("response")
        .ok_or_else(|| "missing browser credential object".to_owned())?;
    let browser_response = browser_credential
        .get("response")
        .ok_or_else(|| "missing browser credential response".to_owned())?;
    let authenticator_attachment = browser_credential
        .get("authenticatorAttachment")
        .cloned()
        .unwrap_or(Value::Null);
    let client_extension_results = browser_credential
        .get("clientExtensionResults")
        .cloned()
        .ok_or_else(|| "missing client extension results".to_owned())?;
    let credential_type = browser_credential
        .get("type")
        .cloned()
        .unwrap_or_else(|| Value::String("public-key".to_owned()));
    let client_data_json = browser_response
        .get("clientDataJSON")
        .cloned()
        .ok_or_else(|| "missing client data JSON".to_owned())?;

    // structured-webauthn's *_from_json_custom methods deliberately accept
    // compact, flat response objects. Convert the browser's standard nested
    // PublicKeyCredential shape without decoding, rewriting, or normalizing
    // any signed WebAuthn byte strings.
    let normalized = if let Some(attestation_object) = browser_response.get("attestationObject") {
        let transports = browser_response
            .get("transports")
            .cloned()
            .unwrap_or_else(|| json!([]));
        json!({
            "attestationObject": attestation_object,
            "authenticatorAttachment": authenticator_attachment,
            "clientDataJSON": client_data_json,
            "clientExtensionResults": client_extension_results,
            "transports": transports,
            "type": credential_type,
        })
    } else {
        let authenticator_data = browser_response
            .get("authenticatorData")
            .cloned()
            .ok_or_else(|| "missing authenticator data".to_owned())?;
        let signature = browser_response
            .get("signature")
            .cloned()
            .ok_or_else(|| "missing assertion signature".to_owned())?;
        let credential_id = browser_credential
            .get("rawId")
            .cloned()
            .ok_or_else(|| "missing credential rawId".to_owned())?;
        let user_handle = browser_response
            .get("userHandle")
            .cloned()
            .unwrap_or(Value::Null);
        json!({
            "authenticatorAttachment": authenticator_attachment,
            "authenticatorData": authenticator_data,
            "clientDataJSON": client_data_json,
            "clientExtensionResults": client_extension_results,
            "id": credential_id,
            "signature": signature,
            "type": credential_type,
            "userHandle": user_handle,
        })
    };

    serde_json::to_vec(&normalized).map_err(|_| "response serialization failed".to_owned())
}

fn request() -> RegistrationRequest<'static> {
    RegistrationRequest {
        user_handle: UserHandle([0x71; 16]),
        user_name: "syntrakey-browser-test",
        user_display_name: "SyntraKey Browser Test",
        exclude_credential_ids: &[],
    }
}

fn start_value(options_json: Vec<u8>, ceremony_id: CeremonyId) -> Result<Value, String> {
    let options: Value = serde_json::from_slice(&options_json)
        .map_err(|_| "invalid generated options".to_owned())?;
    Ok(json!({
        "ok": true,
        "ceremony_id": id_to_hex(ceremony_id),
        "options": options,
    }))
}

fn backend_error(error: BackendError) -> Value {
    json!({ "ok": false, "error": format!("{error:?}") })
}

struct Harness {
    backend: StructuredBackend,
    wrong_origin_backend: StructuredBackend,
    credential_state: Option<Vec<u8>>,
}

impl Harness {
    fn new() -> Result<Self, String> {
        Ok(Self {
            backend: StructuredBackend::new(RP_ID, RP_ORIGIN)
                .map_err(|_| "main backend configuration rejected".to_owned())?,
            wrong_origin_backend: StructuredBackend::new(RP_ID, WRONG_ORIGIN)
                .map_err(|_| "alternate-origin backend configuration rejected".to_owned())?,
            credential_state: None,
        })
    }

    fn credential_state(&self) -> Result<&[u8], String> {
        self.credential_state
            .as_deref()
            .ok_or_else(|| "registration has not completed".to_owned())
    }

    fn handle(&mut self, command: Value) -> Value {
        let Some(operation) = command.get("op").and_then(Value::as_str) else {
            return json!({"ok": false, "error": "missing operation"});
        };

        match operation {
            "start_registration" => match self.backend.start_registration(request()) {
                Ok(start) => start_value(start.options_json, start.ceremony_id)
                    .unwrap_or_else(|error| json!({"ok": false, "error": error})),
                Err(error) => backend_error(error),
            },
            "finish_registration" => {
                let ceremony_id = match command
                    .get("ceremony_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "missing ceremony identifier".to_owned())
                    .and_then(id_from_hex)
                {
                    Ok(id) => id,
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                let response = match response_bytes(&command) {
                    Ok(bytes) => bytes,
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                match self.backend.finish_registration(ceremony_id, &response) {
                    Ok(registered) => {
                        self.credential_state = Some(registered.credential_state);
                        json!({
                            "ok": true,
                            "credential_id": BASE64URL_NOPAD.encode(&registered.credential_id),
                        })
                    }
                    Err(error) => backend_error(error),
                }
            }
            "start_registration_wrong_origin" => {
                match self.wrong_origin_backend.start_registration(request()) {
                    Ok(start) => start_value(start.options_json, start.ceremony_id)
                        .unwrap_or_else(|error| json!({"ok": false, "error": error})),
                    Err(error) => backend_error(error),
                }
            }
            "finish_registration_wrong_origin" => {
                let ceremony_id = match command
                    .get("ceremony_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "missing ceremony identifier".to_owned())
                    .and_then(id_from_hex)
                {
                    Ok(id) => id,
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                let response = match response_bytes(&command) {
                    Ok(bytes) => bytes,
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                match self
                    .wrong_origin_backend
                    .finish_registration(ceremony_id, &response)
                {
                    Ok(_) => json!({"ok": false, "error": "origin policy unexpectedly accepted"}),
                    Err(error) => backend_error(error),
                }
            }
            "cancel_registration" => {
                let ceremony_id = match command
                    .get("ceremony_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "missing ceremony identifier".to_owned())
                    .and_then(id_from_hex)
                {
                    Ok(id) => id,
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                match self.backend.cancel_ceremony(ceremony_id) {
                    Ok(()) => json!({"ok": true}),
                    Err(error) => backend_error(error),
                }
            }
            "start_authentication" => {
                let credential_state = match self.credential_state() {
                    Ok(state) => state,
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                match self.backend.start_authentication(credential_state) {
                    Ok(start) => start_value(start.options_json, start.ceremony_id)
                        .unwrap_or_else(|error| json!({"ok": false, "error": error})),
                    Err(error) => backend_error(error),
                }
            }
            "race_finish_authentication" => {
                let ceremony_id = match command
                    .get("ceremony_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "missing ceremony identifier".to_owned())
                    .and_then(id_from_hex)
                {
                    Ok(id) => id,
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                let response = match response_bytes(&command) {
                    Ok(bytes) => bytes,
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                let credential_state = match self.credential_state() {
                    Ok(state) => state.to_vec(),
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                match concurrent_finish(
                    &self.backend,
                    ceremony_id,
                    &credential_state,
                    &response,
                ) {
                    Ok((updated_state, loser_error)) => {
                        self.credential_state = Some(updated_state);
                        json!({
                            "ok": true,
                            "successes": 1,
                            "loser_error": loser_error,
                        })
                    }
                    Err(error) => json!({"ok": false, "error": error}),
                }
            }
            "finish_authentication" => {
                let ceremony_id = match command
                    .get("ceremony_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "missing ceremony identifier".to_owned())
                    .and_then(id_from_hex)
                {
                    Ok(id) => id,
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                let response = match response_bytes(&command) {
                    Ok(bytes) => bytes,
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                let credential_state = match self.credential_state() {
                    Ok(state) => state.to_vec(),
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                match self
                    .backend
                    .finish_authentication(ceremony_id, &credential_state, &response)
                {
                    Ok(verified) => {
                        self.credential_state = Some(verified.updated_credential_state().to_vec());
                        json!({
                            "ok": true,
                            "user_verified": verified.user_verified(),
                            "backup_eligible": verified.backup_eligible(),
                            "backup_state": verified.backup_state(),
                            "sign_count": verified.sign_count(),
                        })
                    }
                    Err(error) => backend_error(error),
                }
            }
            "start_authentication_wrong_origin" => {
                let credential_state = match self.credential_state() {
                    Ok(state) => state,
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                match self
                    .wrong_origin_backend
                    .start_authentication(credential_state)
                {
                    Ok(start) => start_value(start.options_json, start.ceremony_id)
                        .unwrap_or_else(|error| json!({"ok": false, "error": error})),
                    Err(error) => backend_error(error),
                }
            }
            "finish_authentication_wrong_origin" => {
                let ceremony_id = match command
                    .get("ceremony_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "missing ceremony identifier".to_owned())
                    .and_then(id_from_hex)
                {
                    Ok(id) => id,
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                let response = match response_bytes(&command) {
                    Ok(bytes) => bytes,
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                let credential_state = match self.credential_state() {
                    Ok(state) => state,
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                match self.wrong_origin_backend.finish_authentication(
                    ceremony_id,
                    credential_state,
                    &response,
                ) {
                    Ok(_) => json!({"ok": false, "error": "origin policy unexpectedly accepted"}),
                    Err(error) => backend_error(error),
                }
            }
            "replay_authentication" => {
                let ceremony_id = match command
                    .get("ceremony_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "missing ceremony identifier".to_owned())
                    .and_then(id_from_hex)
                {
                    Ok(id) => id,
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                let response = match response_bytes(&command) {
                    Ok(bytes) => bytes,
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                let credential_state = match self.credential_state() {
                    Ok(state) => state.to_vec(),
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                match self
                    .backend
                    .finish_authentication(ceremony_id, &credential_state, &response)
                {
                    Ok(_) => {
                        json!({"ok": false, "error": "replayed ceremony unexpectedly accepted"})
                    }
                    Err(error) => backend_error(error),
                }
            }
            "start_authentication_with_tampered_state" => {
                let mut credential_state = match self.credential_state() {
                    Ok(state) => state.to_vec(),
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                if let Some(first) = credential_state.first_mut() {
                    *first ^= 0xff;
                }
                match self.backend.start_authentication(&credential_state) {
                    Ok(_) => {
                        json!({"ok": false, "error": "tampered credential state unexpectedly accepted"})
                    }
                    Err(error) => backend_error(error),
                }
            }
            "cancel_authentication" => {
                let ceremony_id = match command
                    .get("ceremony_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "missing ceremony identifier".to_owned())
                    .and_then(id_from_hex)
                {
                    Ok(id) => id,
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                match self.backend.cancel_ceremony(ceremony_id) {
                    Ok(()) => json!({"ok": true}),
                    Err(error) => backend_error(error),
                }
            }
            "cancel_authentication_wrong_origin" => {
                let ceremony_id = match command
                    .get("ceremony_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "missing ceremony identifier".to_owned())
                    .and_then(id_from_hex)
                {
                    Ok(id) => id,
                    Err(error) => return json!({"ok": false, "error": error}),
                };
                match self.wrong_origin_backend.cancel_ceremony(ceremony_id) {
                    Ok(()) => json!({"ok": true}),
                    Err(error) => backend_error(error),
                }
            }
            _ => json!({"ok": false, "error": "unknown operation"}),
        }
    }
}

fn concurrent_finish(
    backend: &StructuredBackend,
    ceremony_id: CeremonyId,
    credential_state: &[u8],
    response: &[u8],
) -> Result<(Vec<u8>, String), String> {
    // Release both workers together; the main thread is the third barrier participant.
    let barrier = Arc::new(Barrier::new(3));
    let (first, second) = thread::scope(|scope| {
        let first_barrier = Arc::clone(&barrier);
        let first = scope.spawn(move || {
            first_barrier.wait();
            backend.finish_authentication(ceremony_id, credential_state, response)
        });
        let second_barrier = Arc::clone(&barrier);
        let second = scope.spawn(move || {
            second_barrier.wait();
            backend.finish_authentication(ceremony_id, credential_state, response)
        });
        barrier.wait();
        let first = first.join().map_err(|_| "first finish worker panicked")?;
        let second = second.join().map_err(|_| "second finish worker panicked")?;
        Ok::<_, &str>((first, second))
    })
    .map_err(str::to_owned)?;

    match (first, second) {
        (Ok(winner), Err(BackendError::CeremonyNotFoundOrExpired))
        | (Err(BackendError::CeremonyNotFoundOrExpired), Ok(winner)) => Ok((
            winner.updated_credential_state().to_vec(),
            "CeremonyNotFoundOrExpired".to_owned(),
        )),
        (first, second) => Err(format!(
            "expected exactly one successful finish and one consumed-ceremony rejection; got ({}, {})",
            match first { Ok(_) => "success".to_owned(), Err(error) => format!("{error:?}") },
            match second { Ok(_) => "success".to_owned(), Err(error) => format!("{error:?}") },
        )),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut harness = Harness::new().map_err(io::Error::other)?;
    let stdin = io::stdin();
    let mut stdout = io::BufWriter::new(io::stdout().lock());

    for line in stdin.lock().lines() {
        let response = match line {
            Ok(line) => match serde_json::from_str::<Value>(&line) {
                Ok(command) => harness.handle(command),
                Err(_) => json!({"ok": false, "error": "invalid command JSON"}),
            },
            Err(_) => break,
        };
        serde_json::to_writer(&mut stdout, &response)?;
        stdout.write_all(b"\n")?;
        stdout.flush()?;
    }
    Ok(())
}
