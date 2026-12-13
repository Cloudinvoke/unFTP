---
title: Account settings over HTTP
---

unFTP requests account settings when a user logs in. It appends the username to the configured URL and reads the account-settings JSON returned by your service.

For `--usr-http-url http://localhost:8080/users/` and username `alice`, the request is:

```text
GET /users/alice HTTP/1.1
Host: localhost:8080
```

Return a 2xx response containing the same JSON array used for
[JSON account settings](/server/jsonfile#account-settings):

```json
[{"username":"alice","root":"alice","account_enabled":true,"vfs_perms":["none","+get","+list"]}]
```

With `credentials.json` prepared as in the [JSON authentication and account settings](/server/jsonfile)
guide, configure unFTP:

```sh
mkdir -p data/alice
unftp \
  --bind-address 127.0.0.1:2121 --bind-address-http 127.0.0.1:8081 \
  --root-dir ./data \
  --auth-type json --auth-json-path credentials.json \
  --usr-http-url http://localhost:8080/users/
```

This example gives Alice read/list access under `data/alice`. It binds FTP to
loopback and keeps unFTP’s HTTP port (8081) separate from the settings service
(8080). You can use another
authenticator by replacing the authentication options. HTTP account settings
require `usr_rest`, enabled in default builds; see
[selective compiling](https://github.com/Cloudinvoke/unFTP#selective-compiling)
for custom builds.

## Response behavior

The username returned by the authenticator is percent-encoded before being
appended to the URL; include the trailing `/` in your URL prefix. A matching
`username` must be present in the returned array. HTTP 404 means the account is
missing; other non-2xx responses, malformed JSON, and missing usernames fail
login. `"account_enabled": false` rejects login even with valid credentials.

The lookup has five seconds to receive the response and may read up to 1 MiB.
Settings are fetched at each new login. Use HTTPS for remote services and
[FTPS](/server/ftps) for client connections; the HTTP example is for local testing.

## Try it locally

With Go installed, save the response array above as `user-settings.json` and
this server as `main.go`. It serves the file for each requested username;
unFTP selects the matching record.

```go
package main

import (
	"log"
	"net/http"
	"os"
)

func main() {
	http.HandleFunc("/users/", func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodGet {
			http.Error(w, "Method Not Allowed", http.StatusMethodNotAllowed)
			return
		}
		data, err := os.ReadFile("user-settings.json")
		if err != nil {
			http.Error(w, "Cannot read account settings", http.StatusInternalServerError)
			return
		}
		log.Printf("Requested URL: %s", r.URL.Path)
		w.Header().Set("Content-Type", "application/json")
		w.Write(data)
	})
	log.Fatal(http.ListenAndServe("127.0.0.1:8080", nil))
}
```

Start the endpoint:

```sh
go run main.go
```

Save this as `credentials.json`:

```json
[{"username":"alice","password":"local-example-password"}]
```

In another terminal, prepare a file and run the unFTP command above:

```sh
mkdir -p data/alice
printf 'Hello Alice\n' > data/alice/hello-alice.txt
```

Connect from a third terminal, enter `local-example-password`, then run `ls`:

```sh
lftp localhost -p 2121 -u alice
```

The listing includes `hello-alice.txt`, and the Go server logs `/users/alice`.
The example uses an unencrypted local FTP connection; enable FTPS before using
it over a network.

With account settings in place, add [Pub/Sub event notifications](/server/pubsub)
or [anti-brute-force protection](/server/anti-brute).
