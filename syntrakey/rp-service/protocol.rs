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

#[derive(Debug, Clone, Copy)]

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
    version: u16,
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


pub(crate) fn decode_request(payload: &[u8]) -> Result<WireRequest, serde_json::Error> { serde_json::from_slice(payload) }
pub(crate) fn encode_response(response: &WireResponse) -> Result<Vec<u8>, serde_json::Error> { serde_json::to_vec(response) }
