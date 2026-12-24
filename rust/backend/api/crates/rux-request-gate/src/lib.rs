#![forbid(unsafe_code)]

mod abuse;
mod error;
mod hooks;
mod ip;
mod layer;
mod store;

pub use abuse::{
    check, credential_delay_secs, dedup_nx, release_dedup, AbuseLimiterConfig, BlockScope,
    FailureMode, GateDecision, LimiterDecision, CREDENTIAL_DELAY_CAP_SECS, IP_RETRY_CAP_SECS,
};
pub use error::GateError;
pub use hooks::{LimiterHooks, NoHooks};
pub use ip::{
    ClientIpIdentitySource, ClientIpSource, FnIpSource, IdentitySource, InternalServiceId,
    IpSource, RequestIdentity, SubjectIdentitySource, VerifiedSubject,
};
pub use layer::{
    blocked_by_path, canonical_unit_key, scaled_max, BlockInfo, Escalation, PathKey,
    RateLimitLayer, RateLimitLayerBuilder, LOW_SUBJECT_SCORE,
};
pub use store::{BanStatus, BucketSnapshot, InMemoryStore, QualifyingCounts, RateLimitStore};
