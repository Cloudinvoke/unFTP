---
title: REST authentication
---

Use an HTTP API to check FTP usernames and passwords. Configure the request body and the response that indicates a successful login.

This method requires `auth_rest`, enabled in default builds. Have an API endpoint
ready, then configure unFTP:

```sh
unftp \
  --auth-type rest \
  --auth-rest-method POST \
  --auth-rest-url http://localhost:5000/v1/ftp-auth \
  --auth-rest-body '{"username":"{USER}","password":"{PASS}"}' \
  --auth-rest-selector /status \
  --auth-rest-regex '^"successful"$'
```

For `alice` with password `abc1234`, unFTP sends this POST body:

```json
{"username":"alice","password":"abc1234"}
```

The API should return a JSON response such as:

```json
{"status":"successful"}
```

The `/status` JSON pointer selects the response value. The regex matches its
JSON representation, including the quotes around a string. This example accepts
only `"successful"`; return another value, such as `"denied"`, to reject credentials.
The configured body match determines success, not the HTTP status alone.

Use `{IP}` to include the client’s source IP address in the request.
Use HTTPS for a remote API and [FTPS](/server/ftps) to protect client connections;
the loopback HTTP endpoint above is for local use.

For storage roots and permissions, configure [Account settings over HTTP](/server/http-usr)
or [JSON account settings](/server/jsonfile#account-settings).
