---
title: unFTP Up
---

This page explains how to start unFTP with basic configuration, including command-line arguments, environment variables, and default settings.

Arguments can be given to unFTP either via the command line or via environment variables. To show a list of available
program arguments type the following:

```sh
unftp --help
```

To run passwordless unFTP with everything set to the defaults:

```sh
unftp --auth-type anonymous
```

{% info Note %}
The `--auth-type` switch is required, but will be omitted in many other examples for brevity.
Choose the appropriate authentication type for your use case—do not use anonymous unless explicitly intended.
{% end %}

This will start unFTP:

- with a filesystem back-end rooted at your OS temporary directory.
- the FTP control channel bound to `0.0.0.0:2121` and the data channel range set to `0.0.0.0` ports `49152`..`65535`
- authentication being anonymous i.e. clients can specify any username and password

The FTP `HELP` command replies with `Welcome to unFTP, for help go to https://unftp.rs` by default.
Set a single-line reply with `--help-text "Contact support for help"` or `UNFTP_HELP_TEXT`.
For a reply with multiple lines, put one line per reply line in a UTF-8 file and pass
`--help-text-file /path/to/help.txt` or set `UNFTP_HELP_TEXT_FILE`. The two settings are mutually exclusive.

Now serving data from your computer's temporary directory is not very useful so lets point it to a different directory
by using the `--root-dir` argument. In addition, lets limit the data port range a bit:

```sh
unftp \
  -v \
  --root-dir=/home/unftp/data \
  --bind-address=0.0.0.0:2121 \
  --passive-ports=50000-51000
```

By default, clients use passive mode, where the client opens each data connection
to the server. Set `--active-passive-mode=active-and-passive` to also let clients
request active mode, where the server opens the data connection to the client.
Use `active-only` to require active mode. The environment variable is
`UNFTP_ACTIVE_PASSIVE_MODE`, and its default is `passive-only`.

Now that we've covered starting unFTP, you may want to configure [Authentication and account settings](/server/jsonconfig), [logging](/server/logging), or [cloud storage](/server/cloud-storage).
