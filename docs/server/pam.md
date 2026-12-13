---
title: PAM Authentication
---

PAM authentication lets the host's configured PAM service validate FTP
credentials and account eligibility. It requires the `auth_pam` Rust feature
on supported Unix platforms; the provided GNU build includes it. PAM is not
part of the default feature set.

Configure an appropriate PAM service on the host, then select its name:

```sh
unftp --auth-type pam --auth-pam-service unftp --root-dir /srv/ftp
```

`--auth-pam-service` (or `UNFTP_AUTH_PAM_SERVICE`) identifies the host service.
On Linux this normally corresponds to a policy under `/etc/pam.d/`; use your
operating system's PAM administration guidance to provision that policy.
Building this backend requires the platform's PAM development libraries.

PAM performs authentication and account checks. It does not open an operating
system login session, change the server process's user or group, or provide
unFTP storage roots and file permissions. Storage access still uses the server
process and its configured backend.

For local account settings, add `--usr-json-path user-settings.json`. Without
an explicit source, authenticated users receive the default account settings.
The [PAM backend documentation](https://docs.rs/unftp-auth-pam/latest/unftp_auth_pam/)
has library-level details.

Next, configure [account settings](/server/jsonconfig#choose-where-account-settings-come-from)
for storage roots and permissions, then protect client connections with
[FTPS](/server/ftps).
