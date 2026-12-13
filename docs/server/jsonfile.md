---
title: JSON authentication and account settings
---

Use JSON files for passwords, account settings, or both. Select credentials with
`--auth-type json --auth-json-path`, and account settings with `--usr-json-path`.
For other sources, see [Authentication and account settings](/server/jsonconfig).

## Credentials

JSON credential authentication requires the `auth_jsonfile` Rust feature, which
is enabled in default builds. Create `credentials.json`:

```json
[
  { "username": "alice", "password": "alice-example-password" },
  { "username": "bob", "password": "bob-example-password" }
]
```

Select this authenticator explicitly:

```sh
mkdir -p data
unftp --auth-type json --auth-json-path credentials.json --root-dir ./data
```

The example passwords demonstrate the file format. The authenticator also
supports PBKDF2-HMAC-SHA256 credentials through `pbkdf2_salt`, `pbkdf2_key`, and
`pbkdf2_iter`, instead of `password`. The salt and derived key are base64 encoded.
See the [JSON authenticator documentation](https://docs.rs/unftp-auth-jsonfile/latest/unftp_auth_jsonfile/)
for password-hash generation, source-IP restrictions, and client-certificate
rules. Client-certificate authentication additionally needs the appropriate
[FTPS trust and client-certificate configuration](/server/ftps).

Credential fields such as `password`, `client_cert`, or `allowed_ip_ranges` do
not supply file permissions or a per-user storage root.

## Account settings

Local JSON account lookup is always included, independently of `auth_jsonfile`.
Create `user-settings.json` with the settings for each authenticated username:

```json
[
  {
    "username": "alice",
    "root": "alice",
    "account_enabled": true,
    "vfs_perms": ["all", "-del", "-ren"]
  },
  {
    "username": "bob",
    "root": "bob",
    "account_enabled": false,
    "vfs_perms": ["none", "+put", "+list"]
  }
]
```

Prepare the storage directories:

```sh
mkdir -p data/alice data/bob
```

To use JSON for both roles, configure both options:

```sh
unftp \
  --auth-type json --auth-json-path credentials.json \
  --usr-json-path user-settings.json \
  --root-dir ./data
```

Alice's credentials come from `credentials.json`; her session is rooted at
`data/alice` and can perform all permitted operations except delete and rename.
Bob's login is rejected because his account is disabled, even with a valid
password. An authenticated username missing from `user-settings.json` is also
rejected. Records must match the username established by the authenticator.

You can also use this account file with another authenticator: see
[REST authentication](/server/rest), [LDAP authentication and account settings](/server/ldap),
or [PAM authentication](/server/pam). Replace the credential options and keep
`--usr-json-path user-settings.json`.

### Account fields and defaults

- `username`: the account identity to match; required.
- `root`: the user's root **relative to the configured storage backend root**.
  Without it, there is no additional per-user root restriction. A filesystem
  backend rooted at `./data` with a user root of `alice` exposes `./data/alice`
  as that user's FTP root. Create the directory before login.
- `account_enabled`: whether the account may log in; defaults to `true`.
- `vfs_perms`: file-operation permission changes, applied in order. The starting
  set permits all operations. Use `none` to clear it or `all` to restore it,
  then add or remove individual operations. Omitting this field permits all.
- `name` and `surname`: optional account information, not credentials.

Permission tokens use `+` to add and `-` to remove an operation: `mkdir`, `rmdir`,
`del`, `ren`, `md5`, `get`, `put`, and `list`. For example,
`["none", "+put", "+list"]` permits upload and listing only. Permissions do not
enable a disabled server feature; `md5`, for example, also needs the server's
SITE MD5 support to be enabled. Backend and operating-system restrictions still
apply.

Do not use `allowed_mime_types` as an access-control rule: the current JSON
account-settings reader does not enforce that field.

## One file or two

You may combine credentials and account settings in one JSON array and point
both `--auth-json-path` and `--usr-json-path` at it. Each reader consumes its own
fields. Setting only `--auth-json-path` authenticates users but leaves the
account settings at their defaults; it does not activate settings in that file.

Use separate files when you want to keep credential storage separate from FTP
account settings. An HTTP service can return the same JSON format without
passwords; see [Account settings over HTTP](/server/http-usr).

## Loading and compression

Both files are loaded when unFTP starts; restart the server after changing them.
`--auth-json-path` and `--usr-json-path` accept plain JSON, gzip-compressed JSON,
and gzip plus base64 encoding. Compression can help fit larger configurations
into constrained deployment volumes or configuration resources.

With your accounts configured, set up [FTPS](/server/ftps) to protect connections
and [anti-brute-force protection](/server/anti-brute) to limit repeated login attempts.
