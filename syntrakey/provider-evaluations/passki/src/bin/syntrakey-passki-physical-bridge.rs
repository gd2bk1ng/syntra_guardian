//! Loopback-only, memory-only Firefox/YubiKey acceptance bridge for the
//! isolated Passki provider evaluation. This is not a production RP service.

use std::io::{self, BufRead, Write};

use serde_json::{Value, json};
use syntrakey_provider_eval_passki::PasskiBackend;
use syntrakey_webauthn_backend_api::{
    AuthenticationVerification, BackendError, CeremonyId, RegistrationRequest, UserHandle,
    WebauthnBackend,
};

fn ceremony_id_to_hex(id: CeremonyId) -> String {
    id.0.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn ceremony_id_from_value(value: Option<&Value>) -> Result<CeremonyId, BackendError> {
    let value = value
        .and_then(Value::as_str)
        .ok_or(BackendError::InvalidInput)?;
    if value.len() != 64 {
        return Err(BackendError::InvalidInput);
    }

    let mut bytes = [0_u8; 32];
    for (index, pair) in value.as_bytes().chunks(2).enumerate() {
        if pair.len() != 2 {
            return Err(BackendError::InvalidInput);
        }
        let pair = std::str::from_utf8(pair).map_err(|_| BackendError::InvalidInput)?;
        bytes[index] = u8::from_str_radix(pair, 16).map_err(|_| BackendError::InvalidInput)?;
    }
    Ok(CeremonyId(bytes))
}

fn response_bytes(value: Option<&Value>) -> Result<Vec<u8>, BackendError> {
    serde_json::to_vec(value.ok_or(BackendError::InvalidInput)?)
        .map_err(|_| BackendError::InvalidInput)
}

fn error_value(error: BackendError) -> Value {
    json!({ "ok": false, "error": format!("{error:?}") })
}

fn handle(
    backend: &PasskiBackend,
    credential_state: &mut Option<Vec<u8>>,
    command: Value,
) -> Value {
    let Some(operation) = command.get("op").and_then(Value::as_str) else {
        return error_value(BackendError::InvalidInput);
    };

    match operation {
        "start_registration" => {
            let excluded: Vec<Vec<u8>> = Vec::new();
            let request = RegistrationRequest {
                user_handle: UserHandle([0x42; 16]),
                user_name: "syntrakey-passki-physical-evaluation",
                user_display_name: "SyntraKey Passki Physical Evaluation",
                exclude_credential_ids: &excluded,
            };
            match backend.start_registration(request) {
                Ok(start) => match serde_json::from_slice::<Value>(&start.options_json) {
                    Ok(options) => json!({
                        "ok": true,
                        "options": options,
                        "ceremony_id": ceremony_id_to_hex(start.ceremony_id),
                    }),
                    Err(_) => error_value(BackendError::BackendUnavailable),
                },
                Err(error) => error_value(error),
            }
        }
        "finish_registration" => {
            let ceremony_id = match ceremony_id_from_value(command.get("ceremony_id")) {
                Ok(id) => id,
                Err(error) => return error_value(error),
            };
            let response = match response_bytes(command.get("response")) {
                Ok(bytes) => bytes,
                Err(error) => return error_value(error),
            };
            match backend.finish_registration(ceremony_id, &response) {
                Ok(registered) => {
                    *credential_state = Some(registered.credential_state);
                    json!({
                        "ok": true,
                        "credential_id": "stored-in-memory",
                    })
                }
                Err(error) => error_value(error),
            }
        }
        "cancel_registration" | "cancel_authentication" => {
            let ceremony_id = match ceremony_id_from_value(command.get("ceremony_id")) {
                Ok(id) => id,
                Err(error) => return error_value(error),
            };
            match backend.cancel_ceremony(ceremony_id) {
                Ok(()) => json!({ "ok": true }),
                Err(error) => error_value(error),
            }
        }
        "start_authentication" => {
            let Some(state) = credential_state.as_deref() else {
                return error_value(BackendError::CredentialStateInvalid);
            };
            match backend.start_authentication(state) {
                Ok(start) => match serde_json::from_slice::<Value>(&start.options_json) {
                    Ok(options) => json!({
                        "ok": true,
                        "options": options,
                        "ceremony_id": ceremony_id_to_hex(start.ceremony_id),
                    }),
                    Err(_) => error_value(BackendError::BackendUnavailable),
                },
                Err(error) => error_value(error),
            }
        }
        "finish_authentication" | "replay_authentication" => {
            let ceremony_id = match ceremony_id_from_value(command.get("ceremony_id")) {
                Ok(id) => id,
                Err(error) => return error_value(error),
            };
            let response = match response_bytes(command.get("response")) {
                Ok(bytes) => bytes,
                Err(error) => return error_value(error),
            };
            let Some(state) = credential_state.as_deref() else {
                return error_value(BackendError::CredentialStateInvalid);
            };
            match backend.finish_authentication(ceremony_id, state, &response) {
                Ok(verified) => {
                    if operation == "finish_authentication" {
                        *credential_state = Some(verified.updated_credential_state().to_vec());
                    }
                    json!({
                        "ok": true,
                        "authentication": {
                            "user_verified": verified.user_verified(),
                            "backup_eligible": verified.backup_eligible(),
                            "backup_state": verified.backup_state(),
                            "sign_count": verified.sign_count(),
                        }
                    })
                }
                Err(error) => error_value(error),
            }
        }
        _ => error_value(BackendError::InvalidInput),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let backend = PasskiBackend::new("localhost", "http://localhost:8765")
        .map_err(|_| io::Error::other("Passki candidate backend configuration failed"))?;
    let stdin = io::stdin();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    let mut credential_state = None;

    for line in stdin.lock().lines() {
        let line = line?;
        let response = match serde_json::from_str::<Value>(&line) {
            Ok(command) => handle(&backend, &mut credential_state, command),
            Err(_) => error_value(BackendError::InvalidInput),
        };
        serde_json::to_writer(&mut stdout, &response)?;
        stdout.write_all(b"\n")?;
        stdout.flush()?;
    }

    // The candidate state is process-local and is dropped on process exit.
    Ok(())
}
