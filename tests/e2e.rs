//! Opt-in tests of the compiled unFTP server. Run with `make test-e2e`.

#[path = "e2e/support.rs"]
mod support;

use std::fs;
use support::{Fixture, PAYLOAD, TLS};

#[test]
#[ignore = "requires curl; run make test-e2e"]
fn curl_plain_ftp_and_metrics() {
    let fixture = Fixture::new();
    let server = fixture.start(&[], &[]);
    let http = |path| {
        fixture.run(
            "curl",
            &[
                "--disable",
                "--noproxy",
                "*",
                "--silent",
                "--show-error",
                "--max-time",
                "5",
                "--write-out",
                "%{http_code}",
                &server.http_url(path),
            ],
        )
    };

    let health = http("health");
    health.success();
    assert!(health.stdout.ends_with(b"200"), "{health}");
    http("ready").equals(b"200");
    let metrics = http("metrics");
    metrics.success();
    assert!(metrics.stdout.ends_with(b"200"), "{metrics}");

    fn counter(metrics: &[u8], name: &str) -> u64 {
        String::from_utf8_lossy(metrics)
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(' ')?.parse().ok())
            .unwrap_or_default()
    }

    fs::write(fixture.path().join("upload"), PAYLOAD).unwrap();
    server
        .curl("original", &["--upload-file", "upload"])
        .success();
    let listing = server.curl("", &[]);
    listing.success();
    assert!(
        listing
            .stdout
            .windows(b"original".len())
            .any(|w| w == b"original"),
        "{listing}"
    );
    server
        .curl(
            "renamed",
            &["--quote", "RNFR original", "--quote", "RNTO renamed"],
        )
        .equals(PAYLOAD);

    fs::write(fixture.path().join("download"), &PAYLOAD[..7]).unwrap();
    let resumed = server.curl("renamed", &["--continue-at", "-", "--output", "download"]);
    resumed.success();
    assert!(
        String::from_utf8_lossy(&resumed.stderr).contains("> REST 7"),
        "{resumed}"
    );
    assert_eq!(
        fs::read(fixture.path().join("download")).unwrap(),
        PAYLOAD,
        "{resumed}"
    );

    server
        .curl("payload", &["--quote", "DELE renamed"])
        .equals(PAYLOAD);
    assert!(!fixture.path().join("root/renamed").exists());

    let after = http("metrics");
    after.success();
    assert!(after.stdout.ends_with(b"200"), "{after}");
    for (name, increase) in [
        ("ftp_sessions_count", 1),
        ("ftp_backend_write_bytes", PAYLOAD.len() as u64),
        ("ftp_backend_read_bytes", PAYLOAD.len() as u64),
    ] {
        assert!(
            counter(&after.stdout, name) >= counter(&metrics.stdout, name) + increase,
            "{name}\n{after}"
        );
    }
}

#[test]
#[ignore = "requires curl; run make test-e2e"]
fn curl_active_and_passive_modes() {
    let fixture = Fixture::new();
    let active = ["--ftp-port", "-", "--ftp-method", "nocwd"];
    let passive = ["--disable-epsv"];
    {
        let server = fixture.start(&[], &[]);
        server.curl("payload", &passive).equals(PAYLOAD);
        server.curl("payload", &active).rejected("< 502");
    }
    {
        let server = fixture.start(&["--active-passive-mode", "active-only"], &[]);
        server.curl("payload", &active).equals(PAYLOAD);
        server.curl("payload", &passive).rejected("< 502");
    }
    {
        let server = fixture.start(&[], &[("UNFTP_ACTIVE_PASSIVE_MODE", "active-and-passive")]);
        for (args, command, code) in [
            (vec![], "EPSV", 229),
            (passive.to_vec(), "PASV", 227),
            (active.to_vec(), "EPRT", 200),
            ([&active[..], &["--disable-eprt"]].concat(), "PORT", 200),
        ] {
            let result = server.curl("payload", &args);
            result.equals(PAYLOAD);
            result.assert_reply(command, code);
        }
    }
}

#[test]
#[ignore = "requires OpenSSL curl; run make test-e2e"]
fn curl_ftps_and_ccc() {
    let fixture = Fixture::new();
    fixture.certificates(false);
    let server = fixture.start(TLS, &[]);
    let trust = ["--cacert", "ca.pem"];
    let options = |mode| [&trust[..], &[mode]].concat();

    let protected = [
        &options("--ssl-reqd")[..],
        &["--tlsv1.2", "--tls-max", "1.2"],
    ]
    .concat();
    let listing = server.curl("", &protected);
    listing.success();
    assert!(
        String::from_utf8_lossy(&listing.stdout).contains("payload"),
        "{listing}"
    );
    fs::write(fixture.path().join("upload"), PAYLOAD).unwrap();
    server
        .curl(
            "uploaded",
            &[&protected[..], &["--upload-file", "upload"]].concat(),
        )
        .success();
    server.curl("uploaded", &protected).equals(PAYLOAD);

    for (mode, protection) in [("--ssl-reqd", "P"), ("--ftp-ssl-control", "C")] {
        for ccc in [None, Some("active"), Some("passive")] {
            let mut args = options(mode);
            if let Some(ccc) = ccc {
                args.extend(["--ftp-ssl-ccc", "--ftp-ssl-ccc-mode", ccc]);
            }
            let result = server.curl("payload", &args);
            result.equals(PAYLOAD);
            result.assert_reply(&format!("PROT {protection}"), 200);
            if ccc.is_some() {
                result.assert_reply("CCC", 200);
            }
        }
    }
}

#[test]
#[ignore = "requires lftp and OpenSSL; run make test-e2e"]
fn lftp_ftp_ftps_and_ccc() {
    let fixture = Fixture::new();
    fixture.certificates(false);
    fs::write(fixture.path().join("upload"), PAYLOAD).unwrap();
    fs::write(fixture.path().join("prefix"), &PAYLOAD[..7]).unwrap();
    let operations = "mkdir work; cd work; put prefix -o partial; reput upload -o partial";
    {
        let server = fixture.start(TLS, &[]);
        for tls in [
            "set ftp:ssl-allow no",
            "set ftp:ssl-force yes; set ftp:ssl-protect-data yes; set ftp:ssl-protect-list yes",
            "set ftp:ssl-force yes; set ftp:ssl-use-ccc yes; set ftp:ssl-protect-data no; set ftp:ssl-protect-list no",
        ] {
            fs::write(fixture.path().join("download"), &PAYLOAD[..7]).unwrap();
            let output = server.lftp(&format!(
                "{tls}; {operations}; cls; ls; mv partial renamed; reget renamed -o download; \
                 cat renamed; rm renamed; cd ..; rmdir work"
            ));
            output.success();
            assert!(output.stdout.windows(PAYLOAD.len()).any(|w| w == PAYLOAD), "{output}");
            assert_eq!(fs::read(fixture.path().join("download")).unwrap(), PAYLOAD, "{output}");
            assert!(!fixture.path().join("root/work").exists(), "{output}");
        }

        let output = server.lftp("set ftp:ssl-force yes; set ftp:ssl-use-ccc yes; set ftp:ssl-protect-data yes; get payload -o rejected");
        output.rejected("522 TLS session reuse required");
    }

    let server = fixture.start(TLS, &[("UNFTP_FTPS_SESSION_REUSE", "optional")]);
    let output = server.lftp("set ftp:ssl-force yes; set ftp:ssl-use-ccc yes; set ftp:ssl-protect-data yes; set ftp:ssl-protect-list yes; cls; get payload -o accepted; put upload -o stored");
    output.success();
    assert_eq!(
        fs::read(fixture.path().join("accepted")).unwrap(),
        PAYLOAD,
        "{output}"
    );
    assert_eq!(
        fs::read(fixture.path().join("root/stored")).unwrap(),
        PAYLOAD,
        "{output}"
    );
}

#[test]
#[ignore = "requires Python 3 and OpenSSL; run make test-e2e"]
fn python_ftp_ftps_and_ccc() {
    let fixture = Fixture::new();
    fixture.certificates(false);
    let server = fixture.start(&[TLS, &["--ftps-session-reuse", "optional"]].concat(), &[]);
    server.python("commands", &[]).success();
}

#[cfg(feature = "auth_jsonfile")]
#[test]
#[ignore = "requires Python 3 and OpenSSL; run make test-e2e"]
fn python_json_auth_and_ftps_policy() {
    let fixture = Fixture::new();
    fixture.certificates(false);
    fs::write(
        fixture.path().join("users.json"),
        r#"[{"username":"test","password":"password"},{"username":"anonymous","password":"test"}]"#,
    )
    .unwrap();
    for policy in ["none", "accounts", "all"] {
        let server = fixture.start(
            &[
                TLS,
                &[
                    "--auth-type",
                    "json",
                    "--auth-json-path",
                    "users.json",
                    "--ftps-required-on-control-channel",
                    policy,
                    "--ftps-required-on-data-channel",
                    policy,
                ],
            ]
            .concat(),
            &[],
        );
        server.python("policy", &[policy]).success();
    }
}

#[cfg(all(feature = "auth_jsonfile", feature = "usr_rest"))]
#[tokio::test]
#[ignore = "requires Python 3 and curl; run make test-e2e"]
async fn python_http_user_details() {
    use http_body_util::Full;
    use hyper::{body::Bytes, service::service_fn, Request, Response, StatusCode};
    use hyper_util::rt::TokioIo;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/users/", listener.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            tokio::spawn(async move {
                let service = service_fn(|request: Request<_>| async move {
                    // Matching the encoded path also checks that the original username is
                    // available for selecting a record in unFTP's existing JSON array.
                    let (status, body) = match request.uri().path() {
                        "/users/alice%2Bqa" => (
                            StatusCode::OK,
                            r#"[{"username":"alice+qa","root":"alice","vfs_perms":["-mkdir"]}]"#,
                        ),
                        "/users/disabled" => (
                            StatusCode::OK,
                            r#"[{"username":"disabled","account_enabled":false}]"#,
                        ),
                        _ => (StatusCode::NOT_FOUND, "no such user"),
                    };
                    let mut response =
                        Response::new(Full::new(Bytes::from_static(body.as_bytes())));
                    *response.status_mut() = status;
                    Ok::<_, std::convert::Infallible>(response)
                });
                let _ = hyper::server::conn::http1::Builder::new()
                    .serve_connection(TokioIo::new(socket), service)
                    .await;
            });
        }
    });

    // The JSON authenticator accepts all three credentials. Account lookup independently
    // supplies the storage root and permissions or prevents the session from opening.
    tokio::task::spawn_blocking(move || {
        let fixture = Fixture::new();
        fs::create_dir(fixture.path().join("root/alice")).unwrap();
        fs::write(
            fixture.path().join("root/alice/payload"),
            b"alice's payload",
        )
        .unwrap();
        fs::write(
            fixture.path().join("users.json"),
            r#"[
                {"username":"alice+qa","password":"password"},
                {"username":"disabled","password":"password"},
                {"username":"missing","password":"password"}
            ]"#,
        )
        .unwrap();
        let server = fixture.start(
            &[
                "--auth-type",
                "json",
                "--auth-json-path",
                "users.json",
                "--usr-http-url",
                &url,
            ],
            &[],
        );
        server.python("http-user-details", &[]).success();
    })
    .await
    .unwrap();
}

#[test]
#[ignore = "requires OpenSSL curl; run make test-e2e"]
fn curl_mutual_tls() {
    let fixture = Fixture::new();
    fixture.certificates(true);
    for policy in ["request", "require"] {
        let server = fixture.start(
            &[
                TLS,
                &["--ftps-client-auth", policy, "--ftps-trust-store", "ca.pem"],
            ]
            .concat(),
            &[],
        );
        for identity in [Some("client"), Some("untrusted"), None] {
            let cert;
            let key;
            let mut args = vec!["--ssl-reqd", "--cacert", "ca.pem"];
            if let Some(identity) = identity {
                cert = format!("{identity}.pem");
                key = format!("{identity}.key");
                args.extend(["--cert", &cert, "--key", &key]);
            }
            let result = server.curl("payload", &args);
            if identity == Some("client") || (identity.is_none() && policy == "request") {
                result.equals(PAYLOAD);
            } else {
                result.rejected("alert");
                assert!(result.stdout.is_empty(), "{result}");
            }
        }
    }
}

#[test]
#[ignore = "requires GNU wget and OpenSSL; run make test-e2e"]
fn wget_plain_ftps_and_resume() {
    let fixture = Fixture::new();
    fixture.certificates(false);
    {
        let server = fixture.start(TLS, &[]);
        server.wget("ftp", &["-O", "-"]).equals(PAYLOAD);
        // Wget/OpenSSL can capture the session before TLS 1.3 tickets arrive.
        // Use TLS 1.2 session IDs to exercise required reuse with wget.
        server
            .wget(
                "ftps",
                &[
                    "--ca-certificate=ca.pem",
                    "--secure-protocol=TLSv1_2",
                    "--ftps-resume-ssl",
                    "-O",
                    "-",
                ],
            )
            .equals(PAYLOAD);
        server
            .wget(
                "ftps",
                &[
                    "--ca-certificate=ca.pem",
                    "--ftps-clear-data-connection",
                    "-O",
                    "-",
                ],
            )
            .equals(PAYLOAD);
    }

    let server = fixture.start(&[TLS, &["--ftps-session-reuse", "optional"]].concat(), &[]);
    for (scheme, args) in [
        ("ftp", vec![]),
        ("ftps", vec!["--ca-certificate=ca.pem", "--ftps-resume-ssl"]),
    ] {
        fs::write(fixture.path().join("download"), &PAYLOAD[..7]).unwrap();
        let output = server.wget(
            scheme,
            &[&args[..], &["--continue", "-O", "download"]].concat(),
        );
        output.success();
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("350"),
            "{output}"
        );
        assert_eq!(
            fs::read(fixture.path().join("download")).unwrap(),
            PAYLOAD,
            "{output}"
        );
    }
}

#[test]
#[ignore = "requires curl, lftp, GNU wget and OpenSSL; run make test-e2e"]
fn clients_reject_clear_data_when_ftps_required() {
    let fixture = Fixture::new();
    fixture.certificates(false);
    let server = fixture.start(
        &[TLS, &["--ftps-required-on-data-channel", "all"]].concat(),
        &[],
    );
    server
        .curl("payload", &["--cacert", "ca.pem", "--ftp-ssl-control"])
        .rejected("< 534");
    server
        .wget(
            "ftps",
            &[
                "--ca-certificate=ca.pem",
                "--ftps-clear-data-connection",
                "-O",
                "-",
            ],
        )
        .rejected("534");
    server
        .lftp("set ftp:ssl-force yes; set ftp:ssl-protect-data no; get payload -o rejected")
        .rejected("534");
}

// This separate opt-in scenario needs the seeded OpenLDAP fixture as well as the
// real FTP client. Keep it out of make test-e2e, which needs no directory service.
#[cfg(all(feature = "auth_ldap", feature = "usr_ldap"))]
#[test]
#[ignore = "requires Docker OpenLDAP fixture and lftp; run make test-ldap"]
fn lftp_ldap_authentication_and_roots() {
    let fixture = ldap_fixture();
    for user in ["alice", "bob"] {
        fs::create_dir(fixture.path().join("root").join(user)).unwrap();
        fs::write(
            fixture.path().join("root").join(user).join("payload"),
            format!("private data for {user}\n"),
        )
        .unwrap();
    }
    fs::write(fixture.path().join("upload"), PAYLOAD).unwrap();
    for variable in ["LDAP_TEST_URL", "LDAP_TEST_LDAPS_URL"] {
        let url = std::env::var(variable).expect("run make test-ldap");
        let mut options = ldap_options(&url);
        options.extend([
            "--auth-type",
            "ldap",
            "--usr-ldap",
            "--usr-ldap-use-auth-settings",
            "--usr-ldap-root-attribute",
            "homeDirectory",
        ]);
        let server = fixture.start(
            &options,
            &[("UNFTP_AUTH_LDAP_BIND_PASSWORD", "fixture-reader-password")],
        );
        let client = |user: &str, password: &str, commands: &str| {
            ldap_lftp(&fixture, &server, user, password, commands)
        };
        for user in ["alice", "bob"] {
            let password = format!("{user}-password");
            let transferred = client(user, &password, &format!("cls -1; get payload -o downloaded-{user}; put upload -o stored; get stored -o roundtrip-{user}"));
            transferred.success();
            assert!(
                String::from_utf8_lossy(&transferred.stdout).contains("payload"),
                "{transferred}"
            );
            assert!(
                String::from_utf8_lossy(&transferred.stderr).contains("230 User logged in"),
                "{transferred}"
            );
            assert_eq!(
                fs::read(fixture.path().join(format!("downloaded-{user}"))).unwrap(),
                format!("private data for {user}\n").as_bytes()
            );
            assert_eq!(
                fs::read(fixture.path().join(format!("roundtrip-{user}"))).unwrap(),
                PAYLOAD
            );
            assert_eq!(
                fs::read(fixture.path().join("root").join(user).join("stored")).unwrap(),
                PAYLOAD
            );
            let other = if user == "alice" { "bob" } else { "alice" };
            client(
                user,
                &password,
                &format!("get ../{other}/payload -o escaped"),
            )
            .rejected("550");
        }
        client("ALICE", "alice-password", "get payload -o canonical").success();
        assert_eq!(
            fs::read(fixture.path().join("canonical")).unwrap(),
            b"private data for alice\n"
        );
        for (user, password) in [
            ("alice", "wrong"),
            ("missing", "password"),
            ("disabled", "disabled-password"),
        ] {
            client(user, password, "get payload -o rejected").rejected("530");
        }
    }
}

// Shared transport settings keep all capability combinations on mandatory FTPS
// and verified LDAP TLS. No scenario depends on a sibling source checkout.
#[cfg(any(
    feature = "auth_ldap",
    all(feature = "usr_ldap", feature = "auth_jsonfile")
))]
fn ldap_fixture() -> Fixture {
    let fixture = Fixture::new();
    fixture.certificates(false);
    fs::copy(
        std::env::var("LDAP_TEST_CA").expect("run make test-ldap"),
        fixture.path().join("ldap-ca.pem"),
    )
    .unwrap();
    fixture
}

#[cfg(any(
    feature = "auth_ldap",
    all(feature = "usr_ldap", feature = "auth_jsonfile")
))]
fn ldap_options(url: &str) -> Vec<&str> {
    let mut options = TLS.to_vec();
    options.extend([
        "--auth-ldap-url",
        url,
        "--auth-ldap-base-dn",
        "ou=people,dc=example,dc=org",
        "--auth-ldap-bind-dn",
        "cn=reader,dc=example,dc=org",
        "--auth-ldap-ca-file",
        "ldap-ca.pem",
        "--auth-ldap-no-system-roots",
        "--auth-ldap-eligibility-filter",
        "(&(objectClass=person)(description=ftp-enabled))",
        "--ftps-required-on-control-channel",
        "all",
        "--ftps-required-on-data-channel",
        "all",
    ]);
    options
}

#[cfg(any(
    feature = "auth_ldap",
    all(feature = "usr_ldap", feature = "auth_jsonfile")
))]
fn ldap_lftp(
    fixture: &Fixture,
    server: &support::Server<'_>,
    user: &str,
    password: &str,
    commands: &str,
) -> support::ClientOutput {
    let script = format!(
        "set cmd:fail-exit yes; set net:timeout 5; set net:max-retries 1; set xfer:timeout 8; \
         set xfer:clobber yes; set ssl:ca-file ca.pem; set ftp:ssl-force yes; \
         set ftp:ssl-protect-data yes; open -u {user},{password} ftp://{}; {commands}; bye",
        server.ftp_addr
    );
    fixture.run("lftp", &["--norc", "-d", "-c", &script])
}

#[cfg(feature = "auth_ldap")]
#[test]
#[ignore = "requires Docker OpenLDAP fixture and lftp; run make test-ldap"]
fn lftp_ldap_credentials_with_json_account_policy() {
    let fixture = ldap_fixture();
    fs::create_dir(fixture.path().join("root/alice")).unwrap();
    fs::write(fixture.path().join("root/alice/payload"), PAYLOAD).unwrap();
    fs::write(
        fixture.path().join("users.json"),
        r#"[
        {"username":"alice","root":"alice"},
        {"username":"bob","account_enabled":false}
    ]"#,
    )
    .unwrap();
    // Use a mounted-secret style file here; the other scenarios cover the
    // environment source. A trailing newline must not change the bind password.
    fs::write(
        fixture.path().join("bind-password"),
        "fixture-reader-password\n",
    )
    .unwrap();
    for variable in ["LDAP_TEST_URL", "LDAP_TEST_LDAPS_URL"] {
        let url = std::env::var(variable).expect("run make test-ldap");
        let mut options = ldap_options(&url);
        options.extend([
            "--auth-type",
            "ldap",
            "--usr-json-path",
            "users.json",
            "--auth-ldap-bind-password-file",
            "bind-password",
        ]);
        let server = fixture.start(&options, &[]);
        ldap_lftp(
            &fixture,
            &server,
            "ALICE",
            "alice-password",
            "get payload -o json-policy",
        )
        .success();
        assert_eq!(
            fs::read(fixture.path().join("json-policy")).unwrap(),
            PAYLOAD
        );
        for (user, password) in [("alice", "wrong"), ("bob", "bob-password")] {
            ldap_lftp(&fixture, &server, user, password, "get payload -o denied").rejected("530");
        }
    }
}

#[cfg(all(feature = "usr_ldap", feature = "auth_jsonfile"))]
#[test]
#[ignore = "requires Docker OpenLDAP fixture and lftp; run make test-ldap"]
fn lftp_ldap_details_with_json_credentials() {
    let fixture = ldap_fixture();
    fs::create_dir(fixture.path().join("root/alice")).unwrap();
    fs::write(fixture.path().join("root/alice/payload"), PAYLOAD).unwrap();
    // Deliberately different from the LDAP password: the directory must supply
    // account policy only, never override the chosen credential authenticator.
    fs::write(
        fixture.path().join("credentials.json"),
        r#"[
        {"username":"alice","password":"json-password"},
        {"username":"disabled","password":"json-password"}
    ]"#,
    )
    .unwrap();
    for variable in ["LDAP_TEST_URL", "LDAP_TEST_LDAPS_URL"] {
        let url = std::env::var(variable).expect("run make test-ldap");
        let owned = ldap_options(&url)
            .iter()
            .map(|arg| arg.replace("--auth-ldap-", "--usr-ldap-"))
            .collect::<Vec<_>>();
        let mut options = owned.iter().map(String::as_str).collect::<Vec<_>>();
        options.extend([
            "--auth-type",
            "json",
            "--auth-json-path",
            "credentials.json",
            "--usr-ldap",
            "--usr-ldap-root-attribute",
            "homeDirectory",
        ]);
        let server = fixture.start(
            &options,
            &[("UNFTP_USR_LDAP_BIND_PASSWORD", "fixture-reader-password")],
        );
        ldap_lftp(
            &fixture,
            &server,
            "alice",
            "json-password",
            "get payload -o ldap-policy",
        )
        .success();
        assert_eq!(
            fs::read(fixture.path().join("ldap-policy")).unwrap(),
            PAYLOAD
        );
        ldap_lftp(
            &fixture,
            &server,
            "alice",
            "alice-password",
            "get payload -o denied",
        )
        .rejected("530");
        ldap_lftp(
            &fixture,
            &server,
            "disabled",
            "json-password",
            "get payload -o denied",
        )
        .rejected("530");
    }
}

// Distinct endpoints, trust roots and directory data make accidental auth
// configuration reuse fail. The case-exact identity also requires the canonical
// principal (Alice), not the FTP spelling (ALICE), to reach the detail provider.
#[cfg(all(feature = "auth_ldap", feature = "usr_ldap"))]
#[test]
#[ignore = "requires two Docker OpenLDAP fixtures and lftp; run make test-ldap"]
fn lftp_ldap_independent_directories_and_canonical_identity() {
    let fixture = ldap_fixture();
    fs::copy(
        std::env::var("LDAP_LOOKUP_TEST_CA").unwrap(),
        fixture.path().join("lookup-ca.pem"),
    )
    .unwrap();
    fs::create_dir(fixture.path().join("root/tenant-alice")).unwrap();
    fs::write(fixture.path().join("root/tenant-alice/payload"), PAYLOAD).unwrap();
    fs::create_dir(fixture.path().join("root/alice")).unwrap();
    fs::write(
        fixture.path().join("root/alice/payload"),
        b"wrong directory policy",
    )
    .unwrap();
    for (auth_variable, lookup_variable) in [
        ("LDAP_TEST_URL", "LDAP_LOOKUP_TEST_URL"),
        ("LDAP_TEST_LDAPS_URL", "LDAP_LOOKUP_TEST_LDAPS_URL"),
    ] {
        let auth_url = std::env::var(auth_variable).unwrap();
        let lookup_url = std::env::var(lookup_variable).unwrap();
        let mut options = ldap_options(&auth_url);
        options.extend([
            "--auth-type",
            "ldap",
            "--auth-ldap-username-attribute",
            "cn",
            "--usr-ldap",
            "--usr-ldap-url",
            &lookup_url,
            "--usr-ldap-base-dn",
            "ou=storage,dc=accounts,dc=org",
            "--usr-ldap-bind-dn",
            "cn=lookup-reader,dc=accounts,dc=org",
            "--usr-ldap-ca-file",
            "lookup-ca.pem",
            "--usr-ldap-no-system-roots",
            "--usr-ldap-username-attribute",
            "ftpIdentity",
            "--usr-ldap-eligibility-filter",
            "(description=storage-enabled)",
            "--usr-ldap-search-scope",
            "one-level",
            "--usr-ldap-root-attribute",
            "homeDirectory",
        ]);
        let env = [
            ("UNFTP_AUTH_LDAP_BIND_PASSWORD", "fixture-reader-password"),
            ("UNFTP_USR_LDAP_BIND_PASSWORD", "fixture-lookup-password"),
        ];
        {
            let server = fixture.start(&options, &env);
            ldap_lftp(
                &fixture,
                &server,
                "ALICE",
                "alice-password",
                "get payload -o independent",
            )
            .success();
            assert_eq!(
                fs::read(fixture.path().join("independent")).unwrap(),
                PAYLOAD
            );
            ldap_lftp(&fixture, &server, "ALICE", "wrong", "get payload -o denied").rejected("530");
        }
        // Replacing any lookup field with its authentication counterpart must
        // fail closed; success above cannot be explained by ignored settings.
        for (flag, wrong) in [
            ("--usr-ldap-url", auth_url.as_str()),
            ("--usr-ldap-base-dn", "ou=people,dc=example,dc=org"),
            ("--usr-ldap-bind-dn", "cn=reader,dc=example,dc=org"),
            ("--usr-ldap-username-attribute", "uid"),
            ("--usr-ldap-eligibility-filter", "(description=ftp-enabled)"),
        ] {
            let mut invalid = options.clone();
            let index = invalid.iter().position(|value| *value == flag).unwrap();
            invalid[index + 1] = wrong;
            let server = fixture.start(&invalid, &env);
            ldap_lftp(
                &fixture,
                &server,
                "ALICE",
                "alice-password",
                "get payload -o denied",
            )
            .rejected("530");
        }
        let server = fixture.start(
            &options,
            &[
                ("UNFTP_AUTH_LDAP_BIND_PASSWORD", "fixture-reader-password"),
                ("UNFTP_USR_LDAP_BIND_PASSWORD", "fixture-reader-password"),
            ],
        );
        ldap_lftp(
            &fixture,
            &server,
            "ALICE",
            "alice-password",
            "get payload -o denied",
        )
        .rejected("530");
    }
}
