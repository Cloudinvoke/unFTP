---
title: Authentication and account settings
---

<!-- Keep this existing URL so links to the former JSON-only guide still work. -->

unFTP checks who a user is, then loads their account settings. You can use different sources for these two steps—for example, LDAP for passwords and JSON for storage roots and permissions.

The first step uses an authenticator; the second uses a **user-detail provider**,
the technical term for an account-settings source. Both steps must succeed:
a missing or disabled account in the selected source rejects login even with
valid credentials. Usernames in both sources must match the identity returned
by the authenticator.

## Choose how to authenticate

Select the credential method with `--auth-type`.

| Method | Selection | Required Rust feature | Guide |
| --- | --- | --- | --- |
| JSON credentials file | `--auth-type json` | `auth_jsonfile` | [JSON authentication and account settings](/server/jsonfile) |
| HTTP authentication API | `--auth-type rest` | `auth_rest` | [REST authentication](/server/rest) |
| LDAP directory | `--auth-type ldap` | `auth_ldap` | [LDAP authentication and account settings](/server/ldap) |
| Host PAM service | `--auth-type pam` | `auth_pam` on supported Unix builds | [PAM authentication](/server/pam) |
| Anonymous access | `--auth-type anonymous` | Always available | [Starting unFTP](/server/starting) |

Anonymous authentication accepts the supplied username and password without
verifying identity. Select it only when you intend to offer anonymous access.
Use [FTPS](/server/ftps) to protect client credentials and data; encryption of an
HTTP or LDAP backend connection protects a separate network hop.

## Choose where account settings come from

Choose one source independently of `--auth-type`.

| Provider | Selection | Required Rust feature | Guide |
| --- | --- | --- | --- |
| Default account settings | No account-settings option | Always available | Defaults below |
| Local JSON account file | `--usr-json-path` | Always available; does not require `auth_jsonfile` | [JSON account settings](/server/jsonfile#account-settings) |
| HTTP account API | `--usr-http-url` | `usr_rest` | [Account settings over HTTP](/server/http-usr) |
| LDAP account settings | `--usr-ldap` | `usr_ldap` | [LDAP account settings](/server/ldap#account-lookup-and-storage-roots) |

With no explicit provider, an authenticated account is enabled, has all unFTP
file-operation permissions, and has no additional per-user root restriction.
The configured storage backend root, the server process's access, and backend
capabilities still bound what the session can do. Authentication can impose its
own restrictions independently of these defaults.

JSON and HTTP account settings support enabled status, a root within the storage
backend, and file-operation permissions. LDAP lookup enforces the configured
eligibility filter and can explicitly map a directory attribute to a storage
root; it does not automatically translate directory groups into unFTP file
permissions. Each method's guide describes its policy and defaults.

## Combine methods

- **JSON for both steps:** use separate files or a combined file, selecting it
  with both `--auth-json-path` and `--usr-json-path`.
- **LDAP passwords with HTTP settings:** keep directory credentials and manage
  FTP-specific roots and permissions through an API.
- **JSON passwords with LDAP settings:** use local credentials and directory-managed
  account eligibility or storage roots.

Account settings apply to each new session. JSON files are loaded at startup;
restart after changing them. HTTP and LDAP settings are fetched at login.
Changing a source does not alter existing sessions.

## Build availability

The feature names above are build-time choices, not runtime flags. Default builds
include JSON, REST, and LDAP authentication and HTTP/LDAP account settings. PAM
needs `auth_pam`. Check `unftp --help` or see
[selective compiling](https://github.com/Cloudinvoke/unFTP#selective-compiling).

With an authentication method chosen, follow its setup guide above, then
configure [FTPS](/server/ftps) to protect client connections.
