//! Pure, transport-independent SyntraKey RP wire protocol rules.
//!
//! Request decoding, operation policy, response encoding and size limits live
//! here. The Linux service adapter owns framing, I/O and peer identity.

use serde::{Deserialize, Serialize};

pub(crate) const MAX_FRAME_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Channel {
    Agent,
    Approval,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WireRequest {
    pub(crate) version: u16,
    pub(crate) operation: String,
    #[serde(default)]
    pub(crate) agent_correlation_id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct WireResponse {
    pub(crate) version: u16,
    pub(crate) status: String,
    pub(crate) mode: String,
    pub(crate) authorization_enabled: bool,
    pub(crate) backend_id: String,
}

impl WireResponse {
    pub(crate) fn new(status: &'static str, backend_id: &'static str) -> Self {
        Self {
            version: 1,
            status: status.to_owned(),
            mode: "non_authorizing".to_owned(),
            authorization_enabled: false,
            backend_id: backend_id.to_owned(),
        }
    }
}

pub(crate) fn process_request(
    channel: Channel,
    request: WireRequest,
    backend_id: &'static str,
) -> WireResponse {
    if request.version != 1 {
        return WireResponse::new("unsupported_protocol_version", backend_id);
    }
    if request
        .agent_correlation_id
        .as_deref()
        .is_some_and(|value| {
            value.is_empty()
                || value.len() > 128
                || !value.bytes().all(|byte| byte.is_ascii_graphic())
        })
    {
        return WireResponse::new("invalid_request", backend_id);
    }
    match (channel, request.operation.as_str()) {
        (_, "status") => WireResponse::new("ok", backend_id),
        (Channel::Agent, "request_approval") => {
            // Correlation metadata is deliberately discarded. It is never an
            // authorization, idempotency, or lookup identifier.
            WireResponse::new("approval_not_configured", backend_id)
        }
        _ => WireResponse::new("operation_not_supported", backend_id),
    }
}

pub(crate) fn decode_request(payload: &[u8]) -> Result<WireRequest, serde_json::Error> {
    serde_json::from_slice(payload)
}

pub(crate) fn encode_response(response: &WireResponse) -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec(response)
}


#[cfg(test)]
mod tests {
    use super::*;

    fn request(operation: &str) -> WireRequest {
        WireRequest {
            version: 1,
            operation: operation.to_owned(),
            agent_correlation_id: None,
        }
    }

    #[test]
    fn response_wire_encoding_is_stable_and_non_authorizing() {
        let response = WireResponse::new("ok", "test-backend");
        let encoded = encode_response(&response).unwrap();
        assert_eq!(
            encoded,
            br#"{"version":1,"status":"ok","mode":"non_authorizing","authorization_enabled":false,"backend_id":"test-backend"}"#
        );
        assert!(!response.authorization_enabled);
        assert_eq!(response.mode, "non_authorizing");
    }

    #[test]
    fn request_decoder_accepts_omitted_optional_correlation_metadata() {
        let decoded = decode_request(br#"{"version":1,"operation":"status"}"#).unwrap();
        assert_eq!(decoded.version, 1);
        assert_eq!(decoded.operation, "status");
        assert_eq!(decoded.agent_correlation_id, None);
    }

    #[test]
    fn request_decoder_rejects_duplicate_and_unknown_fields() {
        let duplicate = br#"{"version":1,"version":1,"operation":"status"}"#;
        let unknown = br#"{"version":1,"operation":"status","approved":true}"#;
        assert!(decode_request(duplicate).is_err());
        assert!(decode_request(unknown).is_err());
    }

    #[test]
    fn agent_approval_request_remains_non_authorizing() {
        let response = process_request(
            Channel::Agent,
            request("request_approval"),
            "test-backend",
        );
        assert_eq!(response.status, "approval_not_configured");
        assert!(!response.authorization_enabled);
        assert_eq!(response.mode, "non_authorizing");
    }

    #[test]
    fn approval_channel_has_no_confirmation_operation() {
        let response = process_request(
            Channel::Approval,
            request("confirm"),
            "test-backend",
        );
        assert_eq!(response.status, "operation_not_supported");
        assert!(!response.authorization_enabled);
    }

    #[test]
    fn status_is_non_authorizing_on_both_channels() {
        for channel in [Channel::Agent, Channel::Approval] {
            let response = process_request(channel, request("status"), "test-backend");
            assert_eq!(response.status, "ok");
            assert_eq!(response.mode, "non_authorizing");
            assert!(!response.authorization_enabled);
        }
    }

    #[test]
    fn unsupported_version_and_invalid_correlation_fail_closed() {
        let mut unsupported = request("status");
        unsupported.version = 2;
        assert_eq!(
            process_request(Channel::Agent, unsupported, "test-backend").status,
            "unsupported_protocol_version"
        );

        let mut invalid = request("request_approval");
        invalid.agent_correlation_id = Some("bad\nvalue".to_owned());
        assert_eq!(
            process_request(Channel::Agent, invalid, "test-backend").status,
            "invalid_request"
        );
    }

    #[test]
    fn correlation_metadata_is_never_reflected_in_responses() {
        let mut input = request("request_approval");
        input.agent_correlation_id = Some("trace-123".to_owned());
        let response = process_request(Channel::Agent, input, "test-backend");
        let encoded = encode_response(&response).unwrap();
        assert!(!String::from_utf8(encoded).unwrap().contains("trace-123"));
    }
}
