//! Process-local SyntraKey challenge lifecycle primitive.
//!
//! This crate is intentionally storage-backend agnostic and process-local. It
//! is not restart-safe, multi-process, or an authorization transaction store.
//!
//! This module is deliberately not connected to the WebAuthn ingress, CLI,
//! grant issuance, or any authorization path. It provides a bounded,
//! independently testable Slice B state primitive only. Its guarantees end
//! when this process exits; it is not restart-safe or multi-process storage.
//!
//! The caller must verify the WebAuthn assertion before calling \`consume\`.
//! The consume operation serializes access to this challenge map only; it
//! does not serialize credential revocation or trusted-UTC expiry checks.
//! Durable authorization-event consumption and grant
//! issuance remain a separate future transaction boundary.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use ring::digest::{SHA256, digest};
use ring::rand::{SecureRandom, SystemRandom};

/// WebAuthn challenge length in bytes.
pub const CHALLENGE_BYTES: usize = 32;
const MAX_LIFETIME: Duration = Duration::from_secs(120);
// Absolute ceilings prevent operator configuration from disabling memory bounds.
const MAX_TOTAL_CHALLENGES: usize = 4_096;
const MAX_PER_PRINCIPAL: usize = 256;
const MAX_PER_REQUEST: usize = 1;
const MAX_PER_HOST: usize = 1_024;
const MAX_BINDING_ID_BYTES: usize = 128;
const MAX_RP_ID_BYTES: usize = 253;
const MAX_ORIGIN_BYTES: usize = 512;

/// Purpose is part of the immutable challenge binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChallengePurpose {
    Registration,
    Authentication,
}

/// Exact server-side context to which one challenge is bound.
///
/// The document digest is the digest of the already validated canonical
/// authorization document. This type does not validate that document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChallengeBinding {
    pub session_id: String,
    pub request_id: String,
    pub principal_id: String,
    pub host_id: String,
    pub coordinator_audience: String,
    pub purpose: ChallengePurpose,
    /// SHA-256 digest of the WebAuthn credential ID for assertions; absent at registration.
    pub credential_id_digest: Option<[u8; 32]>,
    pub trust_epoch: u64,
    pub document_digest: [u8; 32],
    pub rp_id: String,
    pub origin: String,
}

impl ChallengeBinding {
    fn is_valid(&self) -> bool {
        bounded_field(&self.session_id, MAX_BINDING_ID_BYTES)
            && bounded_field(&self.request_id, MAX_BINDING_ID_BYTES)
            && bounded_field(&self.principal_id, MAX_BINDING_ID_BYTES)
            && bounded_field(&self.host_id, MAX_BINDING_ID_BYTES)
            && bounded_field(&self.coordinator_audience, MAX_BINDING_ID_BYTES)
            && bounded_field(&self.rp_id, MAX_RP_ID_BYTES)
            && bounded_field(&self.origin, MAX_ORIGIN_BYTES)
            && matches!(
                (self.purpose, self.credential_id_digest),
                (ChallengePurpose::Registration, None)
                    | (ChallengePurpose::Authentication, Some(_))
            )
            && self.trust_epoch > 0
    }
}

fn bounded_field(value: &str, maximum_bytes: usize) -> bool {
    !value.is_empty()
        && value.len() <= maximum_bytes
        && !value.bytes().any(|byte| byte.is_ascii_control())
}

/// Explicit capacity ceilings. Values are policy inputs, not hidden defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChallengeLimits {
    pub total: usize,
    pub per_principal: usize,
    pub per_request: usize,
    pub per_host: usize,
}

impl ChallengeLimits {
    fn is_valid(self) -> bool {
        self.total > 0
            && self.total <= MAX_TOTAL_CHALLENGES
            && self.per_principal > 0
            && self.per_principal <= MAX_PER_PRINCIPAL
            && self.per_request > 0
            && self.per_request <= MAX_PER_REQUEST
            && self.per_host > 0
            && self.per_host <= MAX_PER_HOST
    }
}

/// Monotonic time source. UTC document expiry is checked separately by the
/// authorization coordinator and must never be inferred from this clock.
pub trait MonotonicClock: Send + Sync {
    fn now(&self) -> Instant;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SystemMonotonicClock;

impl MonotonicClock for SystemMonotonicClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChallengeError {
    InvalidConfiguration,
    InvalidBinding,
    RandomUnavailable,
    CapacityExceeded,
    EntropyCollision,
    MalformedChallenge,
    NotFoundOrConsumed,
    Expired,
    BindingMismatch,
    Unavailable,
}

#[derive(Debug)]
struct Entry {
    binding: ChallengeBinding,
    deadline: Instant,
}

/// A newly issued WebAuthn challenge. The challenge bytes are returned to the
/// caller once; only their SHA-256 digest is retained in the process-local map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuedChallenge {
    pub bytes: [u8; CHALLENGE_BYTES],
}

/// Bounded, single-process challenge state.
///
/// A mutex makes checking the binding, checking expiry, and consuming the
/// record one atomic operation relative to other users of this instance.
pub struct ChallengeStore<C: MonotonicClock> {
    clock: C,
    lifetime: Duration,
    limits: ChallengeLimits,
    entries: Mutex<HashMap<[u8; 32], Entry>>,
}

impl<C: MonotonicClock> ChallengeStore<C> {
    pub fn new(
        clock: C,
        lifetime: Duration,
        limits: ChallengeLimits,
    ) -> Result<Self, ChallengeError> {
        if lifetime.is_zero() || lifetime > MAX_LIFETIME || !limits.is_valid() {
            return Err(ChallengeError::InvalidConfiguration);
        }

        Ok(Self {
            clock,
            lifetime,
            limits,
            entries: Mutex::new(HashMap::new()),
        })
    }

    /// Issue a challenge with 256 bits from the operating-system CSPRNG.
    pub fn issue(
        &self,
        binding: ChallengeBinding,
    ) -> Result<IssuedChallenge, ChallengeError> {
        if !binding.is_valid() {
            return Err(ChallengeError::InvalidBinding);
        }

        let rng = SystemRandom::new();
        let mut entries = self
            .entries
            .lock()
            .map_err(|_| ChallengeError::Unavailable)?;
        Self::remove_expired(&mut entries, self.clock.now());

        if Self::at_capacity(&entries, &binding, self.limits) {
            return Err(ChallengeError::CapacityExceeded);
        }

        // A digest collision is astronomically unlikely; still handle it as
        // an explicit failure rather than overwriting another live record.
        for _ in 0..4 {
            let mut bytes = [0_u8; CHALLENGE_BYTES];
            rng.fill(&mut bytes)
                .map_err(|_| ChallengeError::RandomUnavailable)?;
            let key = challenge_key(&bytes);
            if let std::collections::hash_map::Entry::Vacant(slot) = entries.entry(key) {
                slot.insert(Entry {
                    binding,
                    deadline: self.clock.now() + self.lifetime,
                });
                return Ok(IssuedChallenge { bytes });
            }
        }

        Err(ChallengeError::EntropyCollision)
    }

    /// Bind a challenge generated by the WebAuthn RP library to SyntraKey context.
    ///
    /// The caller must pass the exact decoded challenge bytes returned in the
    /// library's creation/request options. This method never generates or
    /// modifies a challenge; it stores only the digest and full server-side
    /// binding so the verifier and one-time state consume the same value.
    pub fn bind_library_challenge(
        &self,
        challenge: &[u8],
        binding: ChallengeBinding,
    ) -> Result<(), ChallengeError> {
        if challenge.len() != CHALLENGE_BYTES {
            return Err(ChallengeError::MalformedChallenge);
        }
        if !binding.is_valid() {
            return Err(ChallengeError::InvalidBinding);
        }

        let bytes: [u8; CHALLENGE_BYTES] = challenge
            .try_into()
            .map_err(|_| ChallengeError::MalformedChallenge)?;
        let key = challenge_key(&bytes);
        let mut entries = self
            .entries
            .lock()
            .map_err(|_| ChallengeError::Unavailable)?;
        Self::remove_expired(&mut entries, self.clock.now());

        if entries.contains_key(&key) {
            return Err(ChallengeError::EntropyCollision);
        }
        if Self::at_capacity(&entries, &binding, self.limits) {
            return Err(ChallengeError::CapacityExceeded);
        }

        entries.insert(
            key,
            Entry {
                binding,
                deadline: self.clock.now() + self.lifetime,
            },
        );
        Ok(())
    }

    /// Atomically validate the exact binding and consume a live challenge.
    ///
    /// The WebAuthn verifier must call this only after signature, origin,
    /// RP-ID, UP/UV, principal, and document checks have succeeded.
    pub fn consume(
        &self,
        challenge: &[u8],
        expected: &ChallengeBinding,
    ) -> Result<(), ChallengeError> {
        if challenge.len() != CHALLENGE_BYTES || !expected.is_valid() {
            return Err(ChallengeError::MalformedChallenge);
        }

        let bytes: [u8; CHALLENGE_BYTES] = challenge
            .try_into()
            .map_err(|_| ChallengeError::MalformedChallenge)?;
        let key = challenge_key(&bytes);
        let mut entries = self
            .entries
            .lock()
            .map_err(|_| ChallengeError::Unavailable)?;

        let Some(entry) = entries.get(&key) else {
            return Err(ChallengeError::NotFoundOrConsumed);
        };

        if self.clock.now() >= entry.deadline {
            entries.remove(&key);
            return Err(ChallengeError::Expired);
        }

        if entry.binding != *expected {
            return Err(ChallengeError::BindingMismatch);
        }

        entries.remove(&key);
        Ok(())
    }

    /// Invalidate every challenge for a principal that has been revoked.
    pub fn invalidate_principal(&self, principal_id: &str) -> Result<usize, ChallengeError> {
        self.remove_matching(|entry| entry.binding.principal_id == principal_id)
    }

    /// Invalidate every challenge bound to a credential that has been revoked.
    pub fn invalidate_credential(
        &self,
        credential_id_digest: [u8; 32],
    ) -> Result<usize, ChallengeError> {
        self.remove_matching(|entry| {
            entry.binding.credential_id_digest == Some(credential_id_digest)
        })
    }

    /// Invalidate every challenge created in a replaced approval session.
    pub fn invalidate_session(&self, session_id: &str) -> Result<usize, ChallengeError> {
        self.remove_matching(|entry| entry.binding.session_id == session_id)
    }

    /// Invalidate every challenge for a request whose scope has changed.
    pub fn invalidate_request(&self, request_id: &str) -> Result<usize, ChallengeError> {
        self.remove_matching(|entry| entry.binding.request_id == request_id)
    }

    /// Invalidate challenges for a host when its trust epoch changes.
    pub fn invalidate_host_epoch(
        &self,
        host_id: &str,
        current_epoch: u64,
    ) -> Result<usize, ChallengeError> {
        self.remove_matching(|entry| {
            entry.binding.host_id == host_id && entry.binding.trust_epoch != current_epoch
        })
    }

    /// Remove expired entries and return the number removed.
    pub fn reap_expired(&self) -> Result<usize, ChallengeError> {
        let mut entries = self
            .entries
            .lock()
            .map_err(|_| ChallengeError::Unavailable)?;
        Ok(Self::remove_expired(&mut entries, self.clock.now()))
    }

    fn remove_matching(
        &self,
        mut predicate: impl FnMut(&Entry) -> bool,
    ) -> Result<usize, ChallengeError> {
        let mut entries = self
            .entries
            .lock()
            .map_err(|_| ChallengeError::Unavailable)?;
        let before = entries.len();
        entries.retain(|_, entry| !predicate(entry));
        Ok(before - entries.len())
    }

    fn remove_expired(entries: &mut HashMap<[u8; 32], Entry>, now: Instant) -> usize {
        let before = entries.len();
        entries.retain(|_, entry| now < entry.deadline);
        before - entries.len()
    }

    fn at_capacity(
        entries: &HashMap<[u8; 32], Entry>,
        binding: &ChallengeBinding,
        limits: ChallengeLimits,
    ) -> bool {
        entries.len() >= limits.total
            || entries
                .values()
                .filter(|entry| entry.binding.principal_id == binding.principal_id)
                .count()
                >= limits.per_principal
            || entries
                .values()
                .filter(|entry| entry.binding.request_id == binding.request_id)
                .count()
                >= limits.per_request
            || entries
                .values()
                .filter(|entry| entry.binding.host_id == binding.host_id)
                .count()
                >= limits.per_host
    }
}

fn challenge_key(challenge: &[u8; CHALLENGE_BYTES]) -> [u8; 32] {
    digest(&SHA256, challenge)
        .as_ref()
        .try_into()
        .expect("SHA-256 output is exactly 32 bytes")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[derive(Clone)]
    struct FakeClock {
        now: Arc<Mutex<Instant>>,
    }

    impl FakeClock {
        fn new() -> Self {
            Self {
                now: Arc::new(Mutex::new(Instant::now())),
            }
        }

        fn advance(&self, duration: Duration) {
            let mut now = self.now.lock().expect("fake clock lock");
            *now += duration;
        }
    }

    impl MonotonicClock for FakeClock {
        fn now(&self) -> Instant {
            *self.now.lock().expect("fake clock lock")
        }
    }

    fn binding() -> ChallengeBinding {
        ChallengeBinding {
            session_id: "session-1".into(),
            request_id: "request-1".into(),
            principal_id: "maintainer-1".into(),
            host_id: "host-1".into(),
            coordinator_audience: "guardian-local".into(),
            purpose: ChallengePurpose::Authentication,
            credential_id_digest: Some([0xC3; 32]),
            trust_epoch: 7,
            document_digest: [0xA5; 32],
            rp_id: "localhost".into(),
            origin: "http://localhost:8765".into(),
        }
    }

    fn limits() -> ChallengeLimits {
        ChallengeLimits {
            total: 32,
            per_principal: 4,
            per_request: 1,
            per_host: 8,
        }
    }

    fn store(clock: FakeClock) -> ChallengeStore<FakeClock> {
        ChallengeStore::new(clock, Duration::from_secs(120), limits())
            .expect("valid test configuration")
    }

    #[test]
    fn valid_challenge_is_consumed_once() {
        let clock = FakeClock::new();
        let store = store(clock);
        let binding = binding();
        let issued = store.issue(binding.clone()).expect("issue");
        assert_eq!(issued.bytes.len(), CHALLENGE_BYTES);
        assert_eq!(store.consume(&issued.bytes, &binding), Ok(()));
        assert_eq!(
            store.consume(&issued.bytes, &binding),
            Err(ChallengeError::NotFoundOrConsumed)
        );
    }

    #[test]
    fn library_generated_challenge_is_bound_and_consumed_without_replacement() {
        let clock = FakeClock::new();
        let store = store(clock);
        let binding = binding();
        let library_challenge = [0xA5; CHALLENGE_BYTES];

        assert_eq!(
            store.bind_library_challenge(&library_challenge, binding.clone()),
            Ok(())
        );
        assert_eq!(
            store.bind_library_challenge(&library_challenge, binding.clone()),
            Err(ChallengeError::EntropyCollision)
        );
        assert_eq!(store.consume(&library_challenge, &binding), Ok(()));
        assert_eq!(
            store.consume(&library_challenge, &binding),
            Err(ChallengeError::NotFoundOrConsumed)
        );
    }

    #[test]
    fn library_generated_challenge_rejects_wrong_length() {
        let clock = FakeClock::new();
        let store = store(clock);
        assert_eq!(
            store.bind_library_challenge(&[0xA5; CHALLENGE_BYTES - 1], binding()),
            Err(ChallengeError::MalformedChallenge)
        );
    }

    #[test]
    fn wrong_binding_does_not_consume_the_correct_challenge() {
        let clock = FakeClock::new();
        let store = store(clock);
        let binding = binding();
        let issued = store.issue(binding.clone()).expect("issue");
        let mut wrong = binding.clone();
        wrong.purpose = ChallengePurpose::Registration;
        wrong.credential_id_digest = None;
        assert_eq!(
            store.consume(&issued.bytes, &wrong),
            Err(ChallengeError::BindingMismatch)
        );
        let mut wrong_origin = binding.clone();
        wrong_origin.origin = "https://attacker.invalid".into();
        assert_eq!(
            store.consume(&issued.bytes, &wrong_origin),
            Err(ChallengeError::BindingMismatch)
        );
        let mut wrong_digest = binding.clone();
        wrong_digest.document_digest = [0x5A; 32];
        assert_eq!(
            store.consume(&issued.bytes, &wrong_digest),
            Err(ChallengeError::BindingMismatch)
        );
        assert_eq!(store.consume(&issued.bytes, &binding), Ok(()));
    }

    #[test]
    fn challenge_expires_at_the_monotonic_deadline() {
        let clock = FakeClock::new();
        let store = store(clock.clone());
        let binding = binding();
        let issued = store.issue(binding.clone()).expect("issue");
        clock.advance(Duration::from_secs(120));
        assert_eq!(
            store.consume(&issued.bytes, &binding),
            Err(ChallengeError::Expired)
        );
    }

    #[test]
    fn principal_and_credential_revocation_invalidate_challenges() {
        let clock = FakeClock::new();
        let store = store(clock);
        let binding = binding();
        let issued = store.issue(binding.clone()).expect("issue");
        assert_eq!(store.invalidate_credential([0xC3; 32]), Ok(1));
        assert_eq!(
            store.consume(&issued.bytes, &binding),
            Err(ChallengeError::NotFoundOrConsumed)
        );

        let issued = store.issue(binding.clone()).expect("reissue");
        assert_eq!(store.invalidate_principal("maintainer-1"), Ok(1));
        assert_eq!(
            store.consume(&issued.bytes, &binding),
            Err(ChallengeError::NotFoundOrConsumed)
        );
    }

    #[test]
    fn registration_binding_without_a_credential_is_accepted() {
        let clock = FakeClock::new();
        let store = store(clock);
        let mut registration = binding();
        registration.purpose = ChallengePurpose::Registration;
        registration.credential_id_digest = None;
        let issued = store.issue(registration.clone()).expect("issue");
        assert_eq!(store.consume(&issued.bytes, &registration), Ok(()));
    }

    #[test]
    fn registration_binding_rejects_a_credential_reference() {
        let clock = FakeClock::new();
        let store = store(clock);
        let mut registration = binding();
        registration.purpose = ChallengePurpose::Registration;
        assert_eq!(
            store.issue(registration),
            Err(ChallengeError::InvalidBinding)
        );
    }

    #[test]
    fn session_invalidation_removes_its_challenges() {
        let clock = FakeClock::new();
        let store = store(clock);
        let binding = binding();
        let issued = store.issue(binding.clone()).expect("issue");
        assert_eq!(store.invalidate_session("session-1"), Ok(1));
        assert_eq!(
            store.consume(&issued.bytes, &binding),
            Err(ChallengeError::NotFoundOrConsumed)
        );
    }

    #[test]
    fn request_invalidation_removes_only_the_matching_request() {
        let clock = FakeClock::new();
        let store = store(clock);
        let first = binding();
        let mut second = binding();
        second.request_id = "request-2".into();
        let first_challenge = store.issue(first.clone()).expect("first");
        let second_challenge = store.issue(second.clone()).expect("second");
        assert_eq!(store.invalidate_request("request-1"), Ok(1));
        assert_eq!(
            store.consume(&first_challenge.bytes, &first),
            Err(ChallengeError::NotFoundOrConsumed)
        );
        assert_eq!(store.consume(&second_challenge.bytes, &second), Ok(()));
    }

    #[test]
    fn changed_trust_epoch_invalidates_old_host_challenges() {
        let clock = FakeClock::new();
        let store = store(clock);
        let binding = binding();
        let issued = store.issue(binding.clone()).expect("issue");
        assert_eq!(store.invalidate_host_epoch("host-1", 8), Ok(1));
        assert_eq!(
            store.consume(&issued.bytes, &binding),
            Err(ChallengeError::NotFoundOrConsumed)
        );
    }

    #[test]
    fn configured_capacity_limits_are_enforced() {
        let clock = FakeClock::new();
        let store = ChallengeStore::new(
            clock,
            Duration::from_secs(120),
            ChallengeLimits {
                total: 2,
                per_principal: 2,
                per_request: 1,
                per_host: 2,
            },
        )
        .expect("valid limits");
        let first = binding();
        store.issue(first.clone()).expect("first challenge");
        assert_eq!(store.issue(first), Err(ChallengeError::CapacityExceeded));
    }

    #[test]
    fn oversized_or_control_character_bindings_are_rejected() {
        let clock = FakeClock::new();
        let store = store(clock);
        let mut invalid = binding();
        invalid.request_id = "r".repeat(MAX_BINDING_ID_BYTES + 1);
        assert_eq!(store.issue(invalid), Err(ChallengeError::InvalidBinding));

        let mut invalid = binding();
        invalid.origin.push('\n');
        assert_eq!(store.issue(invalid), Err(ChallengeError::InvalidBinding));
    }

    #[test]
    fn principal_and_host_capacity_limits_are_enforced() {
        let clock = FakeClock::new();
        let principal_limited = ChallengeStore::new(
            clock.clone(),
            Duration::from_secs(120),
            ChallengeLimits {
                total: 8,
                per_principal: 1,
                per_request: 1,
                per_host: 8,
            },
        )
        .expect("principal limits");
        let first = binding();
        principal_limited.issue(first.clone()).expect("first");
        let mut second = first.clone();
        second.request_id = "request-2".into();
        assert_eq!(
            principal_limited.issue(second),
            Err(ChallengeError::CapacityExceeded)
        );

        let host_limited = ChallengeStore::new(
            clock,
            Duration::from_secs(120),
            ChallengeLimits {
                total: 8,
                per_principal: 2,
                per_request: 1,
                per_host: 1,
            },
        )
        .expect("host limits");
        let first = binding();
        host_limited.issue(first.clone()).expect("first");
        let mut second = first;
        second.request_id = "request-2".into();
        second.principal_id = "maintainer-2".into();
        assert_eq!(
            host_limited.issue(second),
            Err(ChallengeError::CapacityExceeded)
        );
    }

    #[test]
    fn invalid_lifetime_and_capacity_limits_are_rejected() {
        let clock = FakeClock::new();
        assert!(matches!(
            ChallengeStore::new(clock.clone(), Duration::ZERO, limits()),
            Err(ChallengeError::InvalidConfiguration)
        ));
        assert!(matches!(
            ChallengeStore::new(clock, Duration::from_secs(121), limits()),
            Err(ChallengeError::InvalidConfiguration)
        ));
        let mut invalid_limits = limits();
        invalid_limits.per_host = 0;
        assert!(matches!(
            ChallengeStore::new(FakeClock::new(), Duration::from_secs(120), invalid_limits),
            Err(ChallengeError::InvalidConfiguration)
        ));

        for oversized in [
            ChallengeLimits {
                total: MAX_TOTAL_CHALLENGES + 1,
                per_principal: 1,
                per_request: 1,
                per_host: 1,
            },
            ChallengeLimits {
                total: 1,
                per_principal: MAX_PER_PRINCIPAL + 1,
                per_request: 1,
                per_host: 1,
            },
            ChallengeLimits {
                total: 1,
                per_principal: 1,
                per_request: MAX_PER_REQUEST + 1,
                per_host: 1,
            },
            ChallengeLimits {
                total: 1,
                per_principal: 1,
                per_request: 1,
                per_host: MAX_PER_HOST + 1,
            },
        ] {
            assert!(matches!(
                ChallengeStore::new(FakeClock::new(), Duration::from_secs(120), oversized),
                Err(ChallengeError::InvalidConfiguration)
            ));
        }
    }

    #[test]
    fn concurrent_consumers_have_exactly_one_winner() {
        let clock = FakeClock::new();
        let store = Arc::new(store(clock));
        let binding = binding();
        let issued = store.issue(binding.clone()).expect("issue");
        let mut workers = Vec::new();

        for _ in 0..16 {
            let store = Arc::clone(&store);
            let binding = binding.clone();
            let challenge = issued.bytes;
            workers.push(thread::spawn(move || {
                store.consume(&challenge, &binding).is_ok()
            }));
        }

        let winners = workers
            .into_iter()
            .map(|worker| worker.join().expect("worker"))
            .filter(|won| *won)
            .count();
        assert_eq!(winners, 1);
    }

    #[test]
    fn malformed_challenge_is_rejected_without_state_change() {
        let clock = FakeClock::new();
        let store = store(clock);
        let binding = binding();
        let issued = store.issue(binding.clone()).expect("issue");
        assert_eq!(
            store.consume(&issued.bytes[..31], &binding),
            Err(ChallengeError::MalformedChallenge)
        );
        assert_eq!(store.consume(&issued.bytes, &binding), Ok(()));
    }

    #[test]
    fn expired_entries_are_reaped_before_capacity_checks() {
        let clock = FakeClock::new();
        let store = store(clock.clone());
        let binding = binding();
        store.issue(binding.clone()).expect("first issue");
        clock.advance(Duration::from_secs(120));
        // issue() reaps expired entries before checking the one-per-request
        // capacity, so the same immutable request can be retried only after
        // the old challenge has expired.
        assert!(store.issue(binding).is_ok());
    }

    #[test]
    fn explicit_expiry_reaping_reports_removed_entries() {
        let clock = FakeClock::new();
        let store = store(clock.clone());
        store.issue(binding()).expect("issue");
        clock.advance(Duration::from_secs(120));
        assert_eq!(store.reap_expired(), Ok(1));
        assert_eq!(store.reap_expired(), Ok(0));
    }
}
