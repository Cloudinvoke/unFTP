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
| lftp | Plain and protected FTP file operations, resumed uploads and downloads, CCC with clear data, and both session reuse policies with protected data after CCC |
| Python ftplib | Plain and protected FTP commands, TLS upload shutdown, replies after CCC, JSON authentication under each control and data TLS policy, and HTTP user-detail lookup with a separate credential authenticator |
| GNU wget | Plain and protected downloads and resume, plaintext data over FTPS, and required reuse with TLS 1.2 |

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
