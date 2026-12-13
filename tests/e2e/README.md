# FTP and FTPS interoperability tests

Run `make test-e2e` from the repository root. The suite builds the unFTP binary
with the JSON-file authenticator and HTTP user-detail lookup, then launches it on loopback with a temporary
filesystem root. It generates short-lived test certificates and starts each
server with fresh state. Ordinary `cargo test` compiles the suite and leaves
the cases ignored.

Install curl with OpenSSL and FTP support, lftp with TLS support, GNU wget with
FTPS support, Python 3 with the standard `ssl` module, and OpenSSL. On Ubuntu:

```sh
sudo apt-get install curl lftp wget python3 openssl
make test-e2e
```

On macOS, Homebrew's curl provides the OpenSSL TLS behavior used by the suite:

```sh
brew install curl lftp wget python openssl@3
UNFTP_E2E_CURL="$(brew --prefix curl)/bin/curl" make test-e2e
```

Choose a specific client or OpenSSL binary with `UNFTP_E2E_CURL`,
`UNFTP_E2E_LFTP`, `UNFTP_E2E_WGET`, `UNFTP_E2E_PYTHON3`, or
`UNFTP_E2E_OPENSSL`. Use an absolute path or an executable on `PATH`.
Run a single scenario by passing its test name:

```sh
cargo test --test e2e curl_ftps_and_ccc -- --ignored --nocapture
```

| Client | What the suite exercises |
| --- | --- |
| curl | Plain FTP operations and download resume, EPSV/PASV and EPRT/PORT, control-only and protected FTPS, both CCC teardown modes, and mTLS with valid, untrusted, and missing client certificates |
| lftp | Independent LDAP directories, explicit reuse, canonical identities, and account roots in `make test-ldap`; plain and protected FTP file operations, resumed uploads and downloads, CCC with clear data, and both session reuse policies with protected data after CCC |
| Python ftplib | Plain and protected FTP commands, TLS upload shutdown, replies after CCC, JSON authentication under each control and data TLS policy, and HTTP user-detail lookup with a separate credential authenticator |
| GNU wget | Plain and protected downloads and resume, plaintext data over FTPS, and required reuse with TLS 1.2 |

LDAP scenarios run with `make test-ldap` (Docker, lftp, OpenSSL, and Python 3
required). The pinned OpenLDAP fixture is included in `tests/e2e/ldap`; no sibling
checkout is needed. It uses two isolated directory containers with distinct CAs, bases,
service accounts/passwords, attributes, and filters on dynamically assigned
loopback ports. The actual unFTP binary requires FTPS and uses both LDAP
StartTLS and LDAPS. lftp verifies login, listings, upload/download bytes, per-user
storage isolation, canonical identities, and FTP 530 rejection for invalid or
ineligible accounts.

The runner exercises three feature configurations: both LDAP roles, `auth_ldap`
alone with JSON account settings, and `usr_ldap` with `auth_jsonfile` credentials.
The lookup-only case deliberately uses a JSON password different from the LDAP
password, proving that lookup does not replace credential authentication. These
cases catch CLI wiring and feature-unification mistakes that library tests cannot.
The combined build exercises explicit reuse and fully independent directories.
Its case-exact `ftpIdentity` lookup must receive canonical `Alice` from the
authenticator rather than FTP input `ALICE`. Substituting the authentication
endpoint, base, bind identity/password, username attribute, or eligibility filter
into the lookup configuration must get FTP 530; success checks the bytes under
its distinct root. This prevents a passing test from masking accidental reuse.
A dedicated Ubuntu LDAP CI job runs `make test-ldap` on each PR and master push;
the ordinary `make test-e2e` suite still needs no LDAP service.

The HTTP user-detail scenario checks that a successful lookup selects the configured storage
root and enforces its permissions. Valid credentials still get FTP 530 when the detail
endpoint disables the account or returns HTTP 404.

The suite also checks `/health`, `/ready`, and the FTP session and byte counters
in `/metrics`. The dedicated Ubuntu CI job prints client versions before
running the suite.

unFTP currently enables TLS 1.2. The wget tests use TLS 1.2 session IDs to
verify required reuse. The optional reuse case also checks FTPS download resume.

For a client-visible change, extend a scenario that exercises it through the
binary and check transferred bytes or the expected FTP reply. Client
invocations time out after 30 seconds. Failure messages include the command,
exit status, output, and server logs.

LDAP's configuration checks also stall a StartTLS connection to verify that
explicit reuse shares authentication's limit on concurrent operations while
independent directories have separate limits, even at the same endpoint.
Child-process tests reject all user-directory environment overrides during
reuse, including explicit defaults and false switches, without exposing secrets.
The runner removes both containers and copied certificates on success or failure;
fixture credentials are public test data.
