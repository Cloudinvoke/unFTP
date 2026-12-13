//! Infra contains infrastructure specific implementations of things in the [`domain`](crate::domain)
//! module.
#[cfg(any(feature = "auth_ldap", feature = "usr_ldap"))]
pub mod ldap;
mod pubsub;
pub mod userdetail_default;
pub mod userdetail_json;
mod workload_identity;

pub use pubsub::PubsubEventDispatcher;
