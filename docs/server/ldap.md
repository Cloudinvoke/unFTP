---
title: LDAP authentication and account settings
---

LDAP can check passwords, supply account settings, or do both. Select
`--auth-type ldap` for authentication and `--usr-ldap` for account settings.
Use one directory through explicit reuse, or configure a directory for each role.

## One directory for both roles

Before starting, have your directory endpoint, search base, and read-only reader
credentials ready. Obtain its CA certificate if it uses a private CA, and FTP
server certificates for the client connection. The example assumes these files
and `/srv/ftp` already exist; omit `--auth-ldap-ca-file` when system roots suffice.

```sh
export UNFTP_AUTH_LDAP_BIND_PASSWORD_FILE=/run/secrets/ldap-reader-password
unftp \
  --auth-type ldap \
  --auth-ldap-url ldaps://ldap.example.org \
  --auth-ldap-base-dn 'ou=people,dc=example,dc=org' \
  --auth-ldap-bind-dn 'cn=ftp-reader,dc=example,dc=org' \
  --auth-ldap-ca-file directory-ca.pem \
  --auth-ldap-eligibility-filter '(&(objectClass=person)(description=ftp-enabled))' \
  --usr-ldap --usr-ldap-use-auth-settings \
  --usr-ldap-root-attribute homeDirectory \
  --root-dir /srv/ftp \
  --ftps-certs-file server.pem --ftps-key-file server.key \
  --ftps-required-on-control-channel all --ftps-required-on-data-channel all
```

Reuse applies the authentication directory’s settings and shares its limit on
concurrent operations. It requires **both** `--auth-type ldap` and `--usr-ldap`.

All explicit user-directory settings conflict with reuse, whether supplied on
the command line or through environment variables, even when equal to defaults.
For example, unset `UNFTP_USR_LDAP_URL` before selecting reuse. unFTP does not
ignore overrides or merge individual fields. `--usr-ldap-root-attribute` remains
valid because it controls storage mapping, not directory configuration.

Authentication searches with the service account, requires exactly one eligible
entry, then binds separately with the user's password. Empty user passwords
are rejected.

## Account lookup and storage roots

LDAP account settings use unFTP's default file-operation permissions. Without
`--usr-ldap-root-attribute`, all eligible users **share the configured storage
root**; LDAP does not automatically isolate users into separate directories.

Root mapping is optional, but once selected, its attribute becomes mandatory
for every account. `alice` or `/alice` means `alice` within the backend root
(for example `/srv/ftp/alice`), not an absolute host filesystem path. Empty,
missing, binary, multivalued, parent-traversing, Windows-style, and malformed
values reject login. This avoids interpreting an OS home as an FTP storage
path. Use JSON or HTTP settings if directory homes do not match your storage
layout or you need per-user permissions.

Each role's eligibility filter restricts which entries can authenticate or
supply account settings. Both steps must succeed. There is no universal LDAP
enabled-account attribute: configure filters for your directory. Direct
`memberOf` filters depend on its schema; nested and AD primary groups are not
resolved automatically. OpenLDAP tests do not prove full Active Directory
policy compatibility.

## Separate LDAP directories

```sh
export UNFTP_AUTH_LDAP_BIND_PASSWORD_FILE=/run/secrets/auth-reader-password
export UNFTP_USR_LDAP_BIND_PASSWORD_FILE=/run/secrets/account-reader-password
unftp \
  --auth-type ldap \
  --auth-ldap-url ldaps://identity.example.org \
  --auth-ldap-base-dn 'ou=staff,dc=identity,dc=org' \
  --auth-ldap-bind-dn 'cn=auth-reader,dc=identity,dc=org' \
  --auth-ldap-username-attribute sAMAccountName \
  --auth-ldap-eligibility-filter '(&(objectClass=person)(description=ftp-enabled))' \
  --auth-ldap-ca-file identity-ca.pem \
  --usr-ldap \
  --usr-ldap-url ldaps://accounts.example.org \
  --usr-ldap-base-dn 'ou=ftp,dc=accounts,dc=org' \
  --usr-ldap-bind-dn 'cn=account-reader,dc=accounts,dc=org' \
  --usr-ldap-username-attribute uid \
  --usr-ldap-eligibility-filter '(&(objectClass=person)(description=storage-enabled))' \
  --usr-ldap-ca-file accounts-ca.pem \
  --usr-ldap-root-attribute homeDirectory \
  --root-dir /srv/ftp \
  --ftps-certs-file server.pem --ftps-key-file server.key \
  --ftps-required-on-control-channel all --ftps-required-on-data-channel all
```

Without reuse, lookup requires its own URL, search base, and service credentials
or explicit anonymous search. Each directory has independent trust, search
policy, deadlines, entry limits, and concurrency budget, even if both URLs are
the same. Incomplete lookup configuration fails startup rather than borrowing
values from authentication.

### Matching usernames between directories

In this example, authentication returns the canonical `sAMAccountName` value,
and the account-settings directory searches its `uid` attribute for that value.
It receives the username returned by the authenticator, which may differ from
the spelling submitted by the FTP client.
Different attribute names are supported, but their values must identify the
same user. unFTP does not strip domains, translate aliases, change case, or
perform other implicit identity transformations between providers.

## Pair LDAP settings with another authenticator

LDAP can supply account settings when another method checks passwords. Create
`credentials.json` using the [JSON authentication and account settings](/server/jsonfile)
guide, then configure LDAP independently:

```sh
export UNFTP_USR_LDAP_BIND_PASSWORD_FILE=/run/secrets/account-reader-password
unftp \
  --auth-type json --auth-json-path credentials.json \
  --usr-ldap \
  --usr-ldap-url ldaps://accounts.example.org \
  --usr-ldap-base-dn 'ou=ftp,dc=accounts,dc=org' \
  --usr-ldap-bind-dn 'cn=account-reader,dc=accounts,dc=org' \
  --usr-ldap-ca-file accounts-ca.pem \
  --usr-ldap-root-attribute homeDirectory \
  --root-dir /srv/ftp \
  --ftps-certs-file server.pem --ftps-key-file server.key \
  --ftps-required-on-control-channel all --ftps-required-on-data-channel all
```

This pairing needs `auth_jsonfile,usr_ldap`; it does not need `auth_ldap`. Reuse
is invalid with a non-LDAP authenticator. LDAP account settings cannot be
selected alongside JSON or HTTP account settings.

## Connection settings and credentials

Use `ldap://` for mandatory StartTLS or `ldaps://` for immediate TLS; neither
falls back to plaintext. Each directory trusts system roots by default. Add
private CAs with its `*-ca-file` option, or combine that with its
`*-no-system-roots` flag to trust only the supplied CA. LDAP TLS protects the
directory hop; configure FTPS to protect FTP credentials and data too.

For each independent directory, supply a bind DN and exactly one password
source, or explicitly enable its `*-anonymous-search` flag. Password sources
are the password option/environment variable or a UTF-8 password file. File
and direct sources conflict, including when selected through environment
variables. Anonymous search conflicts with both sources and the bind DN.

Prefer a mounted Docker/Kubernetes secret file or environment variable over
command-line passwords visible in process listings. Files are read once at
startup; one trailing LF or CRLF is removed, and other whitespace is preserved.
Unreadable, empty, or invalid UTF-8 files fail startup. Restart after rotating
the file. Help hides password environment values; errors omit raw LDAP
diagnostics and credentials.

## Options and environment variables

`unftp --help` groups authentication-directory, user-directory, and advanced
settings. Every setting below has **both** prefixes: for example,
`--auth-ldap-url` / `UNFTP_AUTH_LDAP_URL` and
`--usr-ldap-url` / `UNFTP_USR_LDAP_URL`. Form environment names by uppercasing,
replacing hyphens with underscores, and adding `UNFTP_`.

| Suffix after `--auth-ldap-` or `--usr-ldap-` | Purpose / default |
| --- | --- |
| `url` | Required host URL; `ldap://` or `ldaps://` |
| `base-dn` | Required search base DN |
| `bind-dn` | Service account DN; requires exactly one password source |
| `bind-password` | Service password; prefer environment or file |
| `bind-password-file` | UTF-8 password file read at startup; conflicts with direct password |
| `anonymous-search` | Explicitly search without a service account; off by default |
| `username-attribute` | Authentication: canonical username; lookup: attribute matched to the principal; `uid` |
| `eligibility-filter` | Only matching entries authenticate/supply settings; `(objectClass=person)` |
| `search-scope` | `base`, `one-level`, or `subtree` (default) |
| `ca-file` | Additional PEM CA certificates |
| `no-system-roots` | Trust only the supplied CA file; off by default |
| `connect-timeout` | Connection/TLS timeout in seconds; `5` |
| `operation-timeout` | Whole operation including queuing in seconds; `15` |
| `max-concurrent-operations` | Per-directory operation budget; `32`; shared only on explicit reuse |
| `max-entry-bytes` | Accepted entry data bytes; `65536` (not a wire-frame allocation limit) |

`--usr-ldap`, `--usr-ldap-use-auth-settings`, and
`--usr-ldap-root-attribute` use `UNFTP_USR_LDAP`,
`UNFTP_USR_LDAP_USE_AUTH_SETTINGS`, and `UNFTP_USR_LDAP_ROOT_ATTRIBUTE`.
Set boolean environment switches to `true` to enable them. Reuse is off by
default. Root mapping has no default.

Explicit directory settings without their corresponding role are rejected.

## Optional builds

The `auth_ldap` and `usr_ldap` features are independent and enabled in default,
GNU, MUSL, and Docker builds. For a selective build, run one of these commands:

```sh
# LDAP authentication only
cargo build --no-default-features --features auth_ldap
# JSON authentication with LDAP account settings
cargo build --no-default-features --features auth_jsonfile,usr_ldap
# Both LDAP roles
cargo build --no-default-features --features auth_ldap,usr_ldap
```

Builds without `auth_ldap` reject LDAP authentication and reuse; builds without
`usr_ldap` reject LDAP account settings and reuse. The Tokio/Rustls client needs
no dynamically linked libldap or SASL library. See
[selective compiling](https://github.com/Cloudinvoke/unFTP#selective-compiling)
for other build choices. Directory/client interoperability checks are described
in the [integration-test guide](https://github.com/Cloudinvoke/unFTP/blob/master/tests/e2e/README.md).

## Next steps

With LDAP configured, use [Account settings over HTTP](/server/http-usr) for
finer-grained permissions, or set up [logging](/server/logging) to troubleshoot logins.
