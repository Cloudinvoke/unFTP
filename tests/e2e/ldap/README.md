# LDAP interoperability fixture

These OpenLDAP fixture files originated in unftp-auth-ldap v0.1.0 (Apache-2.0).
They live here so CI and contributors can test the unFTP binary from a standalone
checkout, without depending on a developer's sibling directory or a mutable
external checkout.

`make test-ldap` builds this digest-pinned Alpine image, generates private test
certificates inside it, seeds two isolated directories with public disposable test accounts, and publishes
LDAP/LDAPS on dynamically assigned loopback ports. It removes the container and
copied CA file even on a test failure. No generated keys are checked in.

The Rust scenarios cover the actual server with lftp over mandatory FTPS:
explicitly reused LDAP credentials/details, fully independent directories,
LDAP credentials with JSON account settings,
and JSON credentials with LDAP account settings. Each capability is also built
and exercised independently so feature unification cannot hide missing guards.

The ordinary e2e fixture and test helper own FTP listeners and client deadlines;
this fixture owns only directory service data and transport. These tests prove
OpenLDAP behavior, not full Active Directory account-policy compatibility.

The `LDAP_ROLE=lookup` image uses `lookup.ldif`, a separate suffix, reader and
password, and its own CA. `ftpIdentity` is a test-only case-exact attribute so
only the canonical principal `Alice` can find the account, not FTP input `ALICE`.
The authentication directory uses `cn`, a different filter and base. Separate
roots and failure cases for cross-wired settings make implicit reuse observable.
