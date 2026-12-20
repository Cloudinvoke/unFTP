---
title: Installation
---

This page covers the various ways to install unFTP, including precompiled binaries, package repositories, building from source, and Docker images.

## Binaries

[Precompiled binaries for unFTP are available](https://github.com/Cloudinvoke/unFTP/releases) for these targets:

- `unftp_x86_64-unknown-linux-gnu` - Linux x86_64, dynamically linked with PAM support.
- `unftp_x86_64-unknown-linux-musl` - Linux x86_64, statically linked without PAM support.
- `unftp_aarch64-unknown-linux-musl` - Linux ARM64, statically linked without PAM support.
- `unftp_x86_64-apple-darwin` - macOS Intel.
- `unftp_aarch64-apple-darwin` - macOS Apple silicon.
- `unftp_x86_64-pc-windows-msvc.exe` - Windows x86_64.

Check the assets for the release you are using; older releases do not include the Linux ARM64 binary.

### To install with Curl:

Linux (static, no PAM):

```sh
curl -L https://github.com/Cloudinvoke/unFTP/releases/download/v0.19.0/unftp_x86_64-unknown-linux-musl \
  | sudo tee /usr/local/bin/unftp > /dev/null && sudo chmod +x /usr/local/bin/unftp
```

Linux (dynamic with PAM support):

```sh
curl -L https://github.com/Cloudinvoke/unFTP/releases/download/v0.19.0/unftp_x86_64-unknown-linux-gnu \
  | sudo tee /usr/local/bin/unftp > /dev/null && sudo chmod +x /usr/local/bin/unftp
```

macOS Intel:

```sh
curl -L https://github.com/Cloudinvoke/unFTP/releases/download/v0.19.0/unftp_x86_64-apple-darwin \
  | sudo tee /usr/local/bin/unftp > /dev/null && sudo chmod +x /usr/local/bin/unftp
```

macOS ARM:

```sh
curl -L https://github.com/Cloudinvoke/unFTP/releases/download/v0.19.0/unftp_aarch64-apple-darwin \
  | sudo tee /usr/local/bin/unftp > /dev/null && sudo chmod +x /usr/local/bin/unftp
```

### To install using package repositories

#### AUR

```sh
yay -S unftp
```

#### FreeBSD Ports

```sh
pkg install ftp/unftp
```

#### Nixpkgs

```sh
nix-shell -p uradvd
```

## From Source

You'll need [Rust](https://rust-lang.org) 1.95 (including `cargo`) or higher to build unFTP.
The default OpenDAL storage dependencies require this minimum; CI checks both
default and all-feature builds with Rust 1.95. Then:

```sh
cargo install --locked unftp
```

The `--locked` option uses the dependency versions verified by the minimum-Rust CI check.

Find unftp in `~/.cargo/bin/unftp`. You may want to add `~/.cargo/bin` to your PATH if you haven't done so. The
above
merely creates the binary there, it won't start it as a service at the moment.

### Compile with extra SITE commands

Additional SITE commands are optional Cargo features and are disabled by default.
You can enable either command independently or build with both:

| Feature | Command | Extension crate |
|---------|---------|-----------------|
| `site_hash` | `SITE HASH` computes file checksums. | [unftp-site-hash](https://crates.io/crates/unftp-site-hash) |
| `site_mime_type` | `SITE MIME-TYPE` identifies a file's MIME type. | [unftp-site-mime-type](https://crates.io/crates/unftp-site-mime-type) |

From the root of an unFTP source checkout, compile a release binary with both commands:

```sh
cargo build --release --features site_hash,site_mime_type
```

The binary is written to `target/release/unftp` (`target/release/unftp.exe` on Windows).
To enable just one command, pass only its feature name, for example:

```sh
cargo build --release --features site_hash
```

These builds retain the default authentication and storage features. The selected
SITE commands are registered automatically; no additional server configuration is needed.
After starting the binary and logging in with an FTP client, try:

```text
SITE HASH /example.txt
SITE MIME-TYPE /example.txt
```

Use an existing file path accessible to your FTP user. For command usage, send
`HELP SITE HASH` or `HELP SITE MIME-TYPE` from your client's FTP command interface.

## Docker Images

See [the Docker section](/server/docker)

Now that we've covered installation, let's proceed to [starting unFTP](/server/starting).
