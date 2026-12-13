---
title: The Server
---

# unFTP - The FTPS Server Application

[![Docs](https://img.shields.io/badge/docs-unftp.rs-blue)](https://unftp.rs/server)
[![Crate License](https://img.shields.io/crates/l/unftp.svg)](https://crates.io/crates/unftp)
[![Build Status](https://github.com/Cloudinvoke/unFTP/workflows/build/badge.svg?branch=master)](https://github.com/Cloudinvoke/unFTP/actions)
[![Docker Pulls](https://img.shields.io/docker/pulls/cloudinvoke/unftp.svg?maxAge=2592000?style=plastic)](https://hub.docker.com/r/cloudinvoke/unftp/)
[![Follow on Telegram](https://img.shields.io/badge/follow%20on-Telegram-brightgreen.svg)](https://t.me/unftp)
[![Downloads](https://img.shields.io/crates/d/unftp.svg?logo=rust)](https://crates.io/crates/unftp)
[![GitHub Stars](https://img.shields.io/github/stars/Cloudinvoke/unFTP?style=flat)](https://github.com/Cloudinvoke/unFTP/stargazers)
[![Ko-fi](https://img.shields.io/badge/donate-ko--fi-red)](https://ko-fi.com/hannesdejager)

[![Packaging status](https://repology.org/badge/vertical-allrepos/unftp.svg?exclude_unsupported=1)](https://repology.org/project/unftp/versions)

unFTP is a FTP(S) server written in [Rust](https://www.rust-lang.org) and built on top of [libunftp](https://github.com/Cloudinvoke/libunftp) and the [Tokio](https://tokio.rs) asynchronous run-time. It is **un**like your normal FTP server in that it provides:

- Configurable Authentication (e.g. Anonymous, [PAM](https://en.wikipedia.org/wiki/Linux_PAM) or a JSON file).
- Configurable storage back-ends (e.g. [GCS](https://cloud.google.com/storage/) or filesystem)
- An HTTP server with health endpoints for use for example in Kubernetes for readiness and liveness probes.
- Integration with [Prometheus](https://prometheus.io) for monitoring.
- A proxy protocol mode for use behind proxies like HA Proxy and Nginx.
- Structured logging and the ability to ship logs to a Redis instance.

With unFTP, you can present RFC compliant FTP(S) to the outside world while freeing yourself to use modern APIs and 
techniques on the inside of your perimeter.

unFTP is maintained under the [CloudInvoke](https://github.com/Cloudinvoke) project by
[Hannes de Jager](https://github.com/hannesdejager) and
[Rob klein Gunnewiek](https://github.com/robklg).
