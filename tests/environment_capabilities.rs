//! Each invocation has a clean environment; no test mutates the test runner's
//! process environment. Run with minimal, individual, and combined features.
use std::process::{Command, Output};

fn run(settings: &[(&str, &str)], args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_unftp"));
    if cfg!(feature = "tokio_console") {
        command.args(["--bind-address-tokio-console", "127.0.0.1:0"]);
    }
    command
        .env_clear()
        .envs(settings.iter().copied())
        .args(args)
        .output()
        .unwrap()
}

fn check(name: &str, available: bool, requirement: &str) {
    for value in ["", "false", "true", "secret-do-not-print"] {
        let output = run(&[(name, value)], &["--version"]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.success(), available, "{name}: {stderr}");
        assert!(!stderr.contains("secret-do-not-print"), "{name}: {stderr}");
        if !available {
            assert!(stderr.contains(name), "{name}: {stderr}");
            assert!(stderr.contains(requirement), "{name}: {stderr}");
            // A malformed listener address would fail later in startup. The
            // capability diagnostic must win before any service is initialized.
            let output = run(&[(name, value), ("UNFTP_BIND_ADDRESS", "invalid")], &[]);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(!output.status.success());
            assert!(stderr.contains("Unavailable environment configuration"));
            assert!(!stderr.contains("secret-do-not-print"));
            assert!(output.stdout.is_empty());
        }
    }
}

#[test]
fn optional_environment_bindings() {
    for (names, available, requirement) in [
        (
            &["UNFTP_AUTH_JSON_PATH"][..],
            cfg!(feature = "auth_jsonfile"),
            "auth_jsonfile",
        ),
        (
            &["UNFTP_AUTH_PAM_SERVICE"][..],
            cfg!(all(feature = "auth_pam", unix)),
            "auth_pam on Unix",
        ),
        (
            &[
                "UNFTP_AUTH_REST_URL",
                "UNFTP_AUTH_REST_METHOD",
                "UNFTP_AUTH_REST_BODY",
                "UNFTP_AUTH_REST_SELECTOR",
                "UNFTP_AUTH_REST_REGEX",
            ][..],
            cfg!(feature = "auth_rest"),
            "auth_rest",
        ),
        (
            &[
                "UNFTP_SBE_GCS_BASE_URL",
                "UNFTP_SBE_GCS_BUCKET",
                "UNFTP_SBE_GCS_KEY_FILE",
                "UNFTP_SBE_GCS_ROOT",
                "UNFTP_SBE_GCS_SERVICE_ACCOUNT",
            ][..],
            cfg!(feature = "sbe_gcs"),
            "sbe_gcs",
        ),
        (
            &[
                "UNFTP_SBE_OPENDAL_AZBLOB_ROOT",
                "UNFTP_SBE_OPENDAL_AZBLOB_CONTAINER",
                "UNFTP_SBE_OPENDAL_AZBLOB_ENDPOINT",
                "UNFTP_SBE_OPENDAL_AZBLOB_ACCOUNT_NAME",
                "UNFTP_SBE_OPENDAL_AZBLOB_ACCOUNT_KEY",
                "UNFTP_SBE_OPENDAL_AZBLOB_SAS_TOKEN",
                "UNFTP_SBE_OPENDAL_AZBLOB_BATCH_MAX_OPERATIONS",
            ][..],
            cfg!(feature = "sbe_azblob"),
            "sbe_azblob",
        ),
        (
            &["UNFTP_ISO_FILE"][..],
            cfg!(feature = "sbe_iso"),
            "sbe_iso",
        ),
        (
            &["UNFTP_BIND_ADDRESS_TOKIO_CONSOLE"][..],
            cfg!(feature = "tokio_console"),
            "tokio_console",
        ),
    ] {
        for name in names {
            check(name, available, requirement);
        }
    }
    check("UNFTP_USR_HTTP_URL", cfg!(feature = "usr_rest"), "usr_rest");
    for (prefix, available, requirement) in [
        ("AUTH", cfg!(feature = "auth_ldap"), "auth_ldap"),
        ("USR", cfg!(feature = "usr_ldap"), "usr_ldap"),
    ] {
        for suffix in [
            "URL",
            "BASE_DN",
            "BIND_DN",
            "BIND_PASSWORD",
            "BIND_PASSWORD_FILE",
            "ANONYMOUS_SEARCH",
            "USERNAME_ATTRIBUTE",
            "ELIGIBILITY_FILTER",
            "SEARCH_SCOPE",
            "CA_FILE",
            "NO_SYSTEM_ROOTS",
            "CONNECT_TIMEOUT",
            "OPERATION_TIMEOUT",
            "MAX_CONCURRENT_OPERATIONS",
            "MAX_ENTRY_BYTES",
        ] {
            check(
                &format!("UNFTP_{prefix}_LDAP_{suffix}"),
                available,
                requirement,
            );
        }
    }
    check("UNFTP_USR_LDAP", cfg!(feature = "usr_ldap"), "usr_ldap");
    check(
        "UNFTP_USR_LDAP_ROOT_ATTRIBUTE",
        cfg!(feature = "usr_ldap"),
        "usr_ldap",
    );
    check(
        "UNFTP_USR_LDAP_USE_AUTH_SETTINGS",
        cfg!(all(feature = "auth_ldap", feature = "usr_ldap")),
        "auth_ldap and usr_ldap",
    );
}

#[test]
fn supported_environment_can_start_a_listener() {
    use std::io::{BufRead, BufReader};
    use std::net::{TcpListener, TcpStream};
    use std::time::{Duration, Instant};

    struct Server(std::process::Child);
    impl Drop for Server {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let reservation = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = reservation.local_addr().unwrap();
    drop(reservation);
    let mut command = Command::new(env!("CARGO_BIN_EXE_unftp"));
    if cfg!(feature = "tokio_console") {
        command.args(["--bind-address-tokio-console", "127.0.0.1:0"]);
    }
    let server = command
        .env_clear()
        .env("UNFTP_AUTH_TYPE", "anonymous")
        .env("UNFTP_BIND_ADDRESS", address.to_string())
        .env("UNFTP_BIND_ADDRESS_HTTP", "127.0.0.1:0")
        .env("UNFTP_UNRELATED", "ignored")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut server = Server(server);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(stream) = TcpStream::connect(address) {
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut reply = String::new();
            BufReader::new(stream).read_line(&mut reply).unwrap();
            assert!(reply.starts_with("220"), "{reply}");
            break;
        }
        assert!(
            server.0.try_wait().unwrap().is_none(),
            "server exited early"
        );
        assert!(Instant::now() < deadline, "listener did not start");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn unrelated_and_always_registered_settings_are_not_capability_errors() {
    assert!(run(&[("UNFTP_UNRELATED", "anything")], &["--version"])
        .status
        .success());
    for (name, value, expected) in [
        ("UNFTP_AUTH_TYPE", "missing", "unknown auth type: missing"),
        (
            "UNFTP_SBE_TYPE",
            "missing",
            "unknown storage back-end type missing",
        ),
    ] {
        let output = run(
            &[("UNFTP_AUTH_TYPE", "anonymous"), (name, value)],
            &[
                "--bind-address",
                "127.0.0.1:0",
                "--bind-address-http",
                "127.0.0.1:0",
            ],
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success());
        assert!(stderr.contains(expected), "{stderr}");
        assert!(!stderr.contains("Unavailable environment configuration"));
    }
    #[cfg(not(feature = "usr_rest"))]
    {
        let output = run(
            &[("UNFTP_AUTH_TYPE", "anonymous")],
            &[
                "--usr-http-url",
                "http://localhost",
                "--bind-address",
                "127.0.0.1:0",
                "--bind-address-http",
                "127.0.0.1:0",
            ],
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success());
        assert!(
            stderr.contains("HTTP user details require a build with the usr_rest feature"),
            "{stderr}"
        );
    }
}

#[test]
#[cfg(feature = "usr_ldap")]
fn environment_alone_selects_ldap_account_policy() {
    let output = run(
        &[("UNFTP_AUTH_TYPE", "anonymous"), ("UNFTP_USR_LDAP", "true")],
        &[
            "--bind-address",
            "127.0.0.1:0",
            "--bind-address-http",
            "127.0.0.1:0",
        ],
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(
        stderr.contains("--usr-ldap-url is required for LDAP"),
        "{stderr}"
    );
}

#[test]
#[cfg(all(feature = "auth_ldap", feature = "usr_ldap"))]
fn explicit_false_remains_an_ldap_override() {
    let output = run(
        &[
            ("UNFTP_AUTH_TYPE", "ldap"),
            ("UNFTP_USR_LDAP", "true"),
            ("UNFTP_USR_LDAP_USE_AUTH_SETTINGS", "true"),
            ("UNFTP_USR_LDAP_ANONYMOUS_SEARCH", "false"),
        ],
        &[
            "--bind-address",
            "127.0.0.1:0",
            "--bind-address-http",
            "127.0.0.1:0",
        ],
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(
        stderr.contains("--usr-ldap-anonymous-search conflicts with --usr-ldap-use-auth-settings"),
        "{stderr}"
    );
}
