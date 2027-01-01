//! Versioned, bounded storage codec for the webauthn_rp credential state.
//!
//! The codec deliberately stores provider-owned static and dynamic state as
//! opaque byte sections. It does not serialize server-side ceremony state.

use webauthn_rp::{
    AuthenticatedCredential, RegisteredCredential,
    bin::{Decode, Encode},
    request::register::UserHandle16,
    response::{
        AuthTransports, CRED_ID_MAX_LEN, CRED_ID_MIN_LEN, CredentialId,
        register::{CompressedPubKey, DynamicState, StaticState},
    },
};

const MAGIC: &[u8; 4] = b"SKWR";
const VERSION: u8 = 1;
const HEADER_LEN: usize = 35;

/// Maximum total encoded credential-state size.
pub const MAX_CREDENTIAL_STATE_BYTES: usize = 65_536;

/// Maximum static-state payload after reserving the header and maximum ID.
pub const MAX_STATIC_STATE_BYTES: usize =
    MAX_CREDENTIAL_STATE_BYTES - HEADER_LEN - CRED_ID_MAX_LEN;

/// Owned compressed key representation supported by the provider's binary
/// StaticState decoder.
pub type OwnedCompressedPubKey = CompressedPubKey<[u8; 32], [u8; 32], [u8; 48], Vec<u8>>;

/// Immutable registration state in its provider-owned compressed form.
pub type OwnedStaticState = StaticState<OwnedCompressedPubKey>;

/// An authenticated credential assembled from durable provider state.
pub type AuthenticatedCredential16<'cred, 'user> =
    AuthenticatedCredential<'cred, 'user, 16, OwnedCompressedPubKey>;

/// Safe failure categories for the versioned credential-state codec.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialStateError {
    InvalidFormat,
    UnsupportedVersion,
    InvalidCredentialId,
    InvalidTransports,
    InvalidStaticState,
    InvalidDynamicState,
    InvalidCredential,
    TooLarge,
}

/// Raw, already-framed state. This is useful for checking framing separately
/// from provider-specific public-key decoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawCredentialState {
    pub credential_id: Vec<u8>,
    pub transports: u8,
    pub user_handle: [u8; 16],
    pub static_state: Vec<u8>,
    pub dynamic_state: [u8; 7],
}

/// Fully decoded provider state suitable for constructing an
/// AuthenticatedCredential after the response credential ID has been matched.
#[derive(Debug)]
pub struct StoredCredentialState {
    pub credential_id: Vec<u8>,
    pub transports: AuthTransports,
    pub user_handle: UserHandle16,
    pub static_state: OwnedStaticState,
    pub dynamic_state: DynamicState,
}

/// Encode a successfully verified registration result into the bounded
/// versioned envelope. Informational Metadata is intentionally omitted;
/// AuthTransports, user handle, static state, and dynamic state are retained.
pub fn encode_registered_credential(
    credential: RegisteredCredential<'_, 16>,
) -> Result<(Vec<u8>, Vec<u8>), CredentialStateError> {
    let (id, transports, user_handle, static_state, dynamic_state, _metadata) =
        credential.into_parts();
    let credential_id = id
        .encode()
        .expect("CredentialId binary encoding is infallible")
        .to_vec();
    let transports = transports
        .encode()
        .expect("AuthTransports binary encoding is infallible");
    let user_handle = user_handle
        .encode()
        .expect("UserHandle16 binary encoding is infallible");
    let static_state = static_state
        .encode()
        .expect("StaticState binary encoding is infallible");
    let dynamic_state = dynamic_state
        .encode()
        .expect("DynamicState binary encoding is infallible");

    let envelope = encode_raw_credential_state(&RawCredentialState {
        credential_id: credential_id.clone(),
        transports,
        user_handle,
        static_state,
        dynamic_state,
    })?;
    Ok((credential_id, envelope))
}

/// Encode a state update after authentication while retaining the original
/// immutable static-state bytes and registration-derived transport hints.
pub fn encode_updated_credential_state(
    state: &StoredCredentialState,
    dynamic_state: DynamicState,
    static_state_bytes: &[u8],
) -> Result<Vec<u8>, CredentialStateError> {
    let user_handle = state
        .user_handle
        .encode()
        .expect("UserHandle16 binary encoding is infallible");
    let transports = state
        .transports
        .encode()
        .expect("AuthTransports binary encoding is infallible");
    let dynamic_state = dynamic_state
        .encode()
        .expect("DynamicState binary encoding is infallible");
    encode_raw_credential_state(&RawCredentialState {
        credential_id: state.credential_id.clone(),
        transports,
        user_handle,
        static_state: static_state_bytes.to_vec(),
        dynamic_state,
    })
}

/// Construct the candidate's authenticated credential using the ID from the
/// parsed assertion response and the stored user handle/state. Callers must
/// compare the assertion raw ID with the envelope ID before calling this.
pub fn build_authenticated_credential<'cred, 'user>(
    assertion_credential_id: &'cred [u8],
    state: &'user StoredCredentialState,
) -> Result<AuthenticatedCredential16<'cred, 'user>, CredentialStateError> {
    let id = CredentialId::<&[u8]>::decode(assertion_credential_id)
        .map_err(|_| CredentialStateError::InvalidCredentialId)?;
    AuthenticatedCredential::new(
        id,
        &state.user_handle,
        state.static_state.clone(),
        state.dynamic_state,
    )
    .map_err(|_| CredentialStateError::InvalidCredential)
}

/// Encode raw state sections into a deterministic, versioned binary envelope.
pub fn encode_raw_credential_state(
    state: &RawCredentialState,
) -> Result<Vec<u8>, CredentialStateError> {
    if !(CRED_ID_MIN_LEN..=CRED_ID_MAX_LEN).contains(&state.credential_id.len()) {
        return Err(CredentialStateError::InvalidCredentialId);
    }
    if state.static_state.is_empty() || state.static_state.len() > MAX_STATIC_STATE_BYTES {
        return Err(CredentialStateError::TooLarge);
    }
    CredentialId::<Vec<u8>>::decode(state.credential_id.clone())
        .map_err(|_| CredentialStateError::InvalidCredentialId)?;
    AuthTransports::decode(state.transports)
        .map_err(|_| CredentialStateError::InvalidTransports)?;

    let total = HEADER_LEN
        .checked_add(state.credential_id.len())
        .and_then(|size| size.checked_add(state.static_state.len()))
        .ok_or(CredentialStateError::TooLarge)?;
    if total > MAX_CREDENTIAL_STATE_BYTES {
        return Err(CredentialStateError::TooLarge);
    }

    let id_len = u16::try_from(state.credential_id.len())
        .map_err(|_| CredentialStateError::TooLarge)?;
    let static_len = u32::try_from(state.static_state.len())
        .map_err(|_| CredentialStateError::TooLarge)?;

    let mut output = Vec::with_capacity(total);
    output.extend_from_slice(MAGIC);
    output.push(VERSION);
    output.extend_from_slice(&id_len.to_be_bytes());
    output.push(state.transports);
    output.extend_from_slice(&state.user_handle);
    output.extend_from_slice(&static_len.to_be_bytes());
    output.extend_from_slice(&state.dynamic_state);
    output.extend_from_slice(&state.credential_id);
    output.extend_from_slice(&state.static_state);
    Ok(output)
}

/// Parse and validate envelope framing without interpreting provider key bytes.
pub fn parse_raw_credential_state(
    bytes: &[u8],
) -> Result<RawCredentialState, CredentialStateError> {
    if bytes.len() < HEADER_LEN || bytes.len() > MAX_CREDENTIAL_STATE_BYTES {
        return Err(CredentialStateError::InvalidFormat);
    }
    if &bytes[..4] != MAGIC {
        return Err(CredentialStateError::InvalidFormat);
    }
    if bytes[4] != VERSION {
        return Err(CredentialStateError::UnsupportedVersion);
    }

    let id_len = u16::from_be_bytes([bytes[5], bytes[6]]) as usize;
    let transports = bytes[7];
    let mut user_handle = [0_u8; 16];
    user_handle.copy_from_slice(&bytes[8..24]);
    let static_len = u32::from_be_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]) as usize;
    let mut dynamic_state = [0_u8; 7];
    dynamic_state.copy_from_slice(&bytes[28..35]);

    if !(CRED_ID_MIN_LEN..=CRED_ID_MAX_LEN).contains(&id_len)
        || static_len == 0
        || static_len > MAX_STATIC_STATE_BYTES
    {
        return Err(CredentialStateError::InvalidFormat);
    }
    let expected = HEADER_LEN
        .checked_add(id_len)
        .and_then(|size| size.checked_add(static_len))
        .ok_or(CredentialStateError::InvalidFormat)?;
    if expected != bytes.len() {
        return Err(CredentialStateError::InvalidFormat);
    }

    let id_start = HEADER_LEN;
    let id_end = id_start + id_len;
    let credential_id = bytes[id_start..id_end].to_vec();
    CredentialId::<Vec<u8>>::decode(credential_id.clone())
        .map_err(|_| CredentialStateError::InvalidCredentialId)?;
    AuthTransports::decode(transports)
        .map_err(|_| CredentialStateError::InvalidTransports)?;

    Ok(RawCredentialState {
        credential_id,
        transports,
        user_handle,
        static_state: bytes[id_end..].to_vec(),
        dynamic_state,
    })
}

/// Decode provider-owned state after validating the complete envelope.
pub fn decode_credential_state(
    bytes: &[u8],
) -> Result<StoredCredentialState, CredentialStateError> {
    let raw = parse_raw_credential_state(bytes)?;
    let credential_id = raw.credential_id;
    let transports = AuthTransports::decode(raw.transports)
        .map_err(|_| CredentialStateError::InvalidTransports)?;
    let user_handle = UserHandle16::decode(raw.user_handle)
        .expect("UserHandle16 binary decoding is infallible for a fixed-size array");
    let static_state = OwnedStaticState::decode(&raw.static_state)
        .map_err(|_| CredentialStateError::InvalidStaticState)?;
    let dynamic_state = DynamicState::decode(raw.dynamic_state)
        .map_err(|_| CredentialStateError::InvalidDynamicState)?;

    Ok(StoredCredentialState {
        credential_id,
        transports,
        user_handle,
        static_state,
        dynamic_state,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw_state() -> RawCredentialState {
        RawCredentialState {
            credential_id: vec![0x42; 32],
            transports: 0,
            user_handle: [0x31; 16],
            static_state: vec![0xa5; 48],
            dynamic_state: [0x5a; 7],
        }
    }

    #[test]
    fn raw_credential_envelope_round_trips_exact_fields() {
        let expected = raw_state();
        let encoded = encode_raw_credential_state(&expected).unwrap();
        let decoded = parse_raw_credential_state(&encoded).unwrap();
        assert_eq!(decoded, expected);
        assert_eq!(encoded.len(), HEADER_LEN + 32 + 48);
    }

    #[test]
    fn rejects_invalid_magic_version_lengths_and_trailing_bytes() {
        let encoded = encode_raw_credential_state(&raw_state()).unwrap();

        let mut bad_magic = encoded.clone();
        bad_magic[0] ^= 0xff;
        assert_eq!(
            parse_raw_credential_state(&bad_magic),
            Err(CredentialStateError::InvalidFormat)
        );

        let mut bad_version = encoded.clone();
        bad_version[4] = VERSION + 1;
        assert_eq!(
            parse_raw_credential_state(&bad_version),
            Err(CredentialStateError::UnsupportedVersion)
        );

        let mut bad_length = encoded.clone();
        bad_length[5] = 0;
        bad_length[6] = 31;
        assert_eq!(
            parse_raw_credential_state(&bad_length),
            Err(CredentialStateError::InvalidFormat)
        );

        let mut trailing = encoded;
        trailing.push(0);
        assert_eq!(
            parse_raw_credential_state(&trailing),
            Err(CredentialStateError::InvalidFormat)
        );
    }

    #[test]
    fn rejects_oversized_or_invalid_credential_sections() {
        let mut invalid_id = raw_state();
        invalid_id.credential_id.clear();
        assert_eq!(
            encode_raw_credential_state(&invalid_id),
            Err(CredentialStateError::InvalidCredentialId)
        );

        let mut invalid_static = raw_state();
        invalid_static.static_state = vec![0; MAX_STATIC_STATE_BYTES + 1];
        assert_eq!(
            encode_raw_credential_state(&invalid_static),
            Err(CredentialStateError::TooLarge)
        );

        let mut invalid_transport = raw_state();
        invalid_transport.transports = u8::MAX;
        assert_eq!(
            encode_raw_credential_state(&invalid_transport),
            Err(CredentialStateError::InvalidTransports)
        );
    }

    #[test]
    fn typed_decoder_rejects_malformed_provider_static_state() {
        let encoded = encode_raw_credential_state(&raw_state()).unwrap();
        assert_eq!(
            decode_credential_state(&encoded).unwrap_err(),
            CredentialStateError::InvalidStaticState
        );
    }
}
