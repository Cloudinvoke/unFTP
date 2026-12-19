# unFTP

[![Docs](https://img.shields.io/badge/docs-unftp.rs-blue)](https://unftp.rs/server)
[![Crate License](https://img.shields.io/crates/l/unftp.svg)](https://crates.io/crates/unftp)
[![Build Status](https://github.com/Cloudinvoke/unFTP/workflows/build/badge.svg?branch=master)](https://github.com/Cloudinvoke/unFTP/actions)
[![Docker Pulls](https://img.shields.io/docker/pulls/cloudinvoke/unftp.svg?maxAge=2592000?style=plastic)](https://hub.docker.com/r/cloudinvoke/unftp/)
[![Follow on Telegram](https://img.shields.io/badge/follow%20on-Telegram-brightgreen.svg)](https://t.me/unftp)
[![Downloads](https://img.shields.io/crates/d/unftp.svg?logo=rust)](https://crates.io/crates/unftp)
[![GitHub Stars](https://img.shields.io/github/stars/Cloudinvoke/unFTP?style=flat)](https://github.com/Cloudinvoke/unFTP/stargazers)
[![Ko-fi](https://img.shields.io/badge/donate-ko--fi-red)](https://ko-fi.com/hannesdejager)

[![Packaging status](https://repology.org/badge/vertical-allrepos/unftp.svg?exclude_unsupported=1)](https://repology.org/project/unftp/versions)

When you need to FTP, but don't want to.

![logo](logo.png)

[**Website**](https://unftp.rs) | [**Docs**](https://unftp.rs/server) | [**libunftp**](https://github.com/Cloudinvoke/libunftp)

unFTP is an FTP(S) server written in [Rust](https://www.rust-lang.org) and built on top
of [libunftp](https://github.com/Cloudinvoke/libunftp) and the [Tokio](https://tokio.rs) asynchronous run-time. It is **un**like your normal FTP server in that it provides:

- Configurable Authentication (e.g. Anonymous, [PAM](https://en.wikipedia.org/wiki/Linux_PAM), a JSON file or HTTP).
- Configurable storage back-ends (e.g. [GCS](https://cloud.google.com/storage/) or filesystem)
- Configurable notifications (e.g. events over [Google Pub/Sub](https://cloud.google.com/pubsub/docs/overview))
- An HTTP server with health endpoints for use for example in Kubernetes for readiness and liveness probes.
- Integration with [Prometheus](https://prometheus.io) for monitoring.
- A proxy protocol mode for use behind proxies like HA Proxy and Nginx.
- Structured logging and the ability to ship logs to [Google Cloud Logging](https://cloud.google.com/logging) or a Redis
  instance.

With unFTP, you can present RFC compliant FTP(S) to the outside world while freeing yourself to use modern APIs and
techniques on the inside of your perimeter.

unFTP is maintained under the [CloudInvoke](https://github.com/Cloudinvoke) project by
[Hannes de Jager](https://github.com/hannesdejager) and
[Rob klein Gunnewiek](https://github.com/robklg).

## Installation and Usage

User documentation are available on our website [unftp.rs](https://unftp.rs)

## Provided Docker Images

The project contains templated Dockerfiles . To get a list of available commands to create them, run:

```sh
make help
```

We offer 3 different options for building an unFTP docker image:

- `scratch`: builds the binary in [rust:slim](https://hub.docker.com/_/rust) and deploys in a `FROM scratch` image. The
  unFTP binary is statically linked using [musl libc](https://www.musl-libc.org/).
- `alpine` (default): builds in [rust:slim](https://hub.docker.com/_/rust) and deploy in alpine. This image is built
  with musl instead of a full-blown libc. The unFTP binary is statically linked
  using [musl libc](https://www.musl-libc.org/).
- `alpine-debug`: same images as `alpine` but using the debug build of unftp and adds tools
  like [lftp](https://lftp.yar.ru/) and [CurlFtpFS](http://curlftpfs.sourceforge.net/) while also running as root.

To build the alpine docker image:

```sh
make docker-image-alpine
```

Starting with v0.16.0, pre-made images will be published to
[Docker Hub](https://hub.docker.com/r/cloudinvoke/unftp/tags) as `cloudinvoke/unftp`
and to GitHub Container Registry as `ghcr.io/cloudinvoke/unftp`.
Older images remain available from the former
[Docker Hub repository](https://hub.docker.com/r/bolcom/unftp/tags).
See [the Docker section on the unftp.rs website](https://unftp.rs/server/docker).

## Selective compiling

The unFTP `Cargo.toml` file lists features that allow enabling or disabling storage backends, authenticators, and user-detail providers.

These are the default ones: "auth_ldap", "usr_ldap", "auth_rest", "usr_rest", "sbe_gcs", "auth_jsonfile", "sbe_opendal".

The binary called `unftp_x86_64-unknown-linux-gnu` that we provide via the unFTP GitHub releases also enables
`auth_pam`.

### 📦 Storage Back-end Extensions

| Feature       | Description                                                                                                            |
|---------------|------------------------------------------------------------------------------------------------------------------------|
| `sbe_azblob`  | Enables Azure Blob Storage support via [`unftp-sbe-opendal`](https://crates.io/crates/unftp-sbe-opendal).              |
| `sbe_gcs`     | Enables Google Cloud Storage support via [`unftp-sbe-gcs`](https://crates.io/crates/unftp-sbe-gcs).                    |
| `sbe_iso`     | Enables serving ISO 9660 images as FTP storage backends via [`unftp-sbe-iso`](https://crates.io/crates/unftp-sbe-iso). |
| `sbe_opendal` | Enables generic cloud storage support using [`unftp-sbe-opendal`](https://crates.io/crates/unftp-sbe-opendal).         |

### 🔐 Authentication Back-end Extensions

| Feature | Description |
| --- | --- |
| `auth_ldap` | LDAP credential authentication via [`unftp-auth-ldap`](https://crates.io/crates/unftp-auth-ldap). See [configuration](docs/server/ldap.md). |
| `auth_jsonfile` | Authentication from a local JSON file via [`unftp-auth-jsonfile`](https://crates.io/crates/unftp-auth-jsonfile). |
| `auth_pam` | PAM authentication using [`unftp-auth-pam`](https://crates.io/crates/unftp-auth-pam). |
| `auth_rest` | HTTP credential authentication using [`unftp-auth-rest`](https://crates.io/crates/unftp-auth-rest). |

### 👤 User-detail Providers

[Authentication and account settings](docs/server/jsonconfig.md) are independent.
User-detail providers supply account settings, such as enabled status, storage
root, and permissions, independently of credential authentication. Select one
provider; without an explicit selection, unFTP uses default account settings.

| Provider | Required Cargo feature | Selection |
| --- | --- | --- |
| Default account settings | Always included | Used when no user-detail provider is selected. |
| [Local JSON file](docs/server/jsonfile.md) | Always included; does not require `auth_jsonfile` | `--usr-json-path <PATH>` |
| [HTTP account lookup](docs/server/http-usr.md) via `unftp-auth-rest` | `usr_rest` | `--usr-http-url <URL>` |
| [LDAP account lookup](docs/server/ldap.md) via `unftp-auth-ldap` | `usr_ldap` | `--usr-ldap` with independent directory settings or explicit authentication-setting reuse |

For example, enable `auth_ldap,usr_rest` for LDAP credentials with HTTP account
settings, or `auth_jsonfile,usr_ldap` for JSON-file credentials with LDAP settings.
Both `usr_rest` and `usr_ldap` are default features.

### SITE Command Extensions

These features are disabled by default and can be enabled independently, for example
with `cargo build --features site_hash,site_mime_type`.

| Feature | Description |
|---------|-------------|
| `site_hash` | Enables `SITE HASH` for file checksums via [`unftp-site-hash`](https://crates.io/crates/unftp-site-hash). |
| `site_mime_type` | Enables `SITE MIME-TYPE` via [`unftp-site-mime-type`](https://crates.io/crates/unftp-site-mime-type). |

## Getting help and staying informed

Support is given on a best effort basis. You are welcome to engage us
on [the discussions page](https://github.com/Cloudinvoke/unFTP/discussions)
or create a Github issue.

You can also follow news and talk to us on [Telegram](https://t.me/unftp)

## Updating user documentation

Make your edits in docs/

If you want to preview the docs:

- Install Doctave as explained in the README at https://github.com/Doctave/doctave
- Run `make site-preview`

To publish the documentation, merge your changes, update your local
`master`, and ensure it has no uncommitted tracked changes. Then run
`make site`.
This requires Doctave and permission to push to the `netlify` branch. The
publishing script builds the site, commits the generated files on that
branch, and pushes it; Netlify then deploys unftp.rs.
The script keeps your `master` checkout and its untracked files intact. If it
fails after building, it leaves `site/` for inspection; move or remove that
directory before retrying.

## License

You're free to use, modify and distribute this software under the terms of the Apache-2.0 license.

## See also

- [libunftp](https://github.com/Cloudinvoke/libunftp), the primary crate unFTP server is based on.
- [libunftp back-ends/extensions on crates.io](https://crates.io/search?q=unftp-)
