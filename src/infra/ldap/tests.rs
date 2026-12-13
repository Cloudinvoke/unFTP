use super::*;

fn matches(extra: &[&str]) -> ArgMatches {
    let mut argv = vec!["unftp"];
    argv.extend_from_slice(extra);
    args::clap_app(".").try_get_matches_from(argv).unwrap()
}

fn configured(names: &cli::DirectoryArgs) -> Vec<String> {
    vec![
        format!("--{}=ldaps://localhost", names.url),
        format!("--{}=dc=x", names.base_dn),
        format!("--{}", names.anonymous_search),
    ]
}

fn parse(argv: &[String]) -> ArgMatches {
    matches(&argv.iter().map(String::as_str).collect::<Vec<_>>())
}

#[test]
fn unused_directory_settings_are_rejected_by_role() {
    let empty = directories(&matches(&["--auth-type=anonymous"])).unwrap();
    assert!(empty.authentication.is_none() && empty.user.is_none());
    for option in [
        "--auth-ldap-url=ldaps://localhost",
        "--usr-ldap-url=ldaps://localhost",
        "--usr-ldap-anonymous-search",
    ] {
        let error = directories(&matches(&[option])).unwrap_err();
        assert!(error.contains("requires"), "{error}");
    }
}

#[test]
fn both_password_sources_follow_identical_validation() {
    for n in [&cli::AUTH, &cli::USER] {
        for extra in [
            vec![format!("--{}=file", n.bind_password_file)],
            vec![format!("--{}=cn=reader", n.bind_dn)],
            vec![format!("--{}=secret", n.bind_password)],
            vec![
                format!("--{}=cn=reader", n.bind_dn),
                format!("--{}=secret", n.bind_password),
                format!("--{}=file", n.bind_password_file),
            ],
            vec![
                format!("--{}", n.anonymous_search),
                format!("--{}=cn=reader", n.bind_dn),
                format!("--{}=secret", n.bind_password),
            ],
            vec![format!("--{}=0", n.connect_timeout)],
            vec![format!("--{}=invalid", n.search_scope)],
        ] {
            let mut argv = vec!["unftp".to_owned()];
            argv.extend(extra);
            assert!(args::clap_app(".").try_get_matches_from(argv).is_err());
        }
    }
}

#[test]
fn reuse_requires_both_roles() {
    for argv in [
        vec!["--usr-ldap-use-auth-settings"],
        vec!["--usr-ldap-use-auth-settings", "--usr-ldap"],
        vec!["--usr-ldap-use-auth-settings", "--auth-type=ldap"],
    ] {
        let error = directories(&matches(&argv)).unwrap_err();
        assert!(error.contains("requires"), "{error}");
    }
}

#[cfg(all(feature = "auth_ldap", feature = "usr_ldap"))]
#[test]
fn lookup_never_inherits_authentication_settings_implicitly() {
    let mut argv = configured(&cli::AUTH);
    argv.extend(["--auth-type=ldap".into(), "--usr-ldap".into()]);
    assert!(directories(&parse(&argv))
        .unwrap_err()
        .contains("--usr-ldap-url"));
    argv.push("--usr-ldap-url=ldaps://other-directory".into());
    assert!(directories(&parse(&argv))
        .unwrap_err()
        .contains("--usr-ldap-base-dn"));
    argv.push("--usr-ldap-base-dn=dc=other".into());
    assert!(directories(&parse(&argv))
        .unwrap_err()
        .contains("--usr-ldap-bind-dn"));
}

#[cfg(all(feature = "auth_ldap", feature = "usr_ldap"))]
#[test]
fn explicit_reuse_allows_mapping_but_rejects_every_directory_override() {
    let mut argv = configured(&cli::AUTH);
    argv.extend([
        "--auth-type=ldap".into(),
        "--usr-ldap".into(),
        "--usr-ldap-use-auth-settings".into(),
        "--usr-ldap-root-attribute=homeDirectory".into(),
    ]);
    let m = parse(&argv);
    let dirs = directories(&m).unwrap();
    assert!(user_details(&m, dirs.user.unwrap()).is_ok());
    for (name, value) in override_values() {
        // Supply dependencies too so Clap validation does not mask reuse checks.
        let mut cmd = argv.clone();
        cmd.extend([
            "--usr-ldap-bind-dn=cn=reader".into(),
            "--usr-ldap-bind-password=secret".into(),
            "--usr-ldap-ca-file=unused.pem".into(),
        ]);
        cmd.retain(|arg| !arg.starts_with(&format!("--{name}=")));
        if name == cli::USER.bind_password_file {
            cmd.retain(|arg| !arg.starts_with("--usr-ldap-bind-password="));
        }
        if name == cli::USER.anonymous_search {
            cmd.retain(|arg| !arg.starts_with("--usr-ldap-bind-"));
        }
        if name == cli::USER.anonymous_search || name == cli::USER.no_system_roots {
            cmd.push(format!("--{name}"));
        } else {
            cmd.push(format!("--{name}={value}"));
        }
        let error = directories(&parse(&cmd)).unwrap_err();
        assert!(
            error.contains("conflicts with --usr-ldap-use-auth-settings"),
            "{name}: {error}"
        );
    }
}

#[cfg(all(feature = "auth_ldap", feature = "usr_ldap"))]
fn override_values() -> Vec<(&'static str, &'static str)> {
    vec![
        (cli::USER.url, "ldaps://localhost"),
        (cli::USER.base_dn, "dc=y"),
        (cli::USER.bind_dn, "cn=reader"),
        (cli::USER.bind_password, "secret"),
        (cli::USER.bind_password_file, "unused"),
        (cli::USER.anonymous_search, "false"),
        (cli::USER.username_attribute, "uid"),
        (cli::USER.eligibility_filter, "(objectClass=person)"),
        (cli::USER.search_scope, "base"),
        (cli::USER.ca_file, "unused.pem"),
        (cli::USER.no_system_roots, "false"),
        (cli::USER.connect_timeout, "2"),
        (cli::USER.operation_timeout, "3"),
        (cli::USER.max_concurrent_operations, "1"),
        (cli::USER.max_entry_bytes, "2048"),
    ]
}

#[test]
fn selected_directories_validate_filters_transport_and_credentials() {
    for (names, selection, supported) in [
        (&cli::AUTH, "--auth-type=ldap", cfg!(feature = "auth_ldap")),
        (&cli::USER, "--usr-ldap", cfg!(feature = "usr_ldap")),
    ] {
        let mut argv = configured(names);
        argv.push(selection.into());
        if !supported {
            assert!(directories(&parse(&argv)).unwrap_err().contains("feature"));
            continue;
        }
        let dirs = directories(&parse(&argv)).unwrap();
        assert!(dirs.authentication.is_some() || dirs.user.is_some());
        for (name, value) in [
            (names.url, "http://localhost"),
            (names.eligibility_filter, "(invalid"),
            (names.username_attribute, "uid)(cn=*"),
            (names.ca_file, "/nonexistent/test-ca.pem"),
        ] {
            let mut invalid = argv.clone();
            invalid.retain(|arg| !arg.starts_with(&format!("--{name}=")));
            invalid.push(format!("--{name}={value}"));
            assert!(directories(&parse(&invalid)).is_err(), "{name}");
        }
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("password");
        std::fs::write(&file, "file-secret\r\n").unwrap();
        argv.retain(|arg| !arg.contains("anonymous-search"));
        argv.extend([
            format!("--{}=cn=reader", names.bind_dn),
            format!("--{}={}", names.bind_password_file, file.display()),
        ]);
        let m = parse(&argv);
        assert!(!format!("{:?}", directories(&m).unwrap()).contains("file-secret"));
        std::fs::remove_file(file).unwrap();
        assert!(directories(&m).unwrap_err().contains("password file"));
    }
}

#[test]
fn help_explains_roles_and_defaults() {
    let help = args::clap_app(".").render_long_help().to_string();
    for text in [
        "LDAP authentication directory:",
        "LDAP user directory:",
        "LDAP advanced settings:",
        "share the configured storage root",
        "Missing or invalid values reject login",
        "--usr-ldap-use-auth-settings",
    ] {
        assert!(help.contains(text), "{text}");
    }
}

#[test]
fn password_files_preserve_spaces_and_reject_empty_or_invalid_utf8() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("password");
    let file = path.to_str().unwrap();
    for (content, expected) in [
        ("secret", "secret"),
        (" secret \n", " secret "),
        ("secret\r\n", "secret"),
        ("secret\n\n", "secret\n"),
    ] {
        std::fs::write(&path, content).unwrap();
        assert_eq!(read_bind_password(file).unwrap(), expected);
    }
    for content in [b"".as_slice(), b"\n", b"\r\n", &[0xff]] {
        std::fs::write(&path, content).unwrap();
        assert!(read_bind_password(file).is_err());
    }
}

#[cfg(feature = "usr_ldap")]
#[test]
fn storage_roots_stay_inside_backend_namespace() {
    for invalid in [
        "",
        " ",
        "../bob",
        "/alice/../bob",
        "C:\\Users\\alice",
        "/C:/alice",
        "/alice\\bob",
        "/alice\0",
    ] {
        assert!(storage_root(invalid).is_err(), "{invalid:?}");
    }
    assert_eq!(storage_root("/alice").unwrap(), PathBuf::from("alice"));
    assert_eq!(
        storage_root("customers/alice").unwrap(),
        PathBuf::from("customers/alice")
    );
    assert_eq!(storage_root("/").unwrap(), PathBuf::new());
}

// A stalled StartTLS peer holds the first operation's permit. Reuse must queue
// lookup behind authentication, whereas independently built directories must
// make progress even when both point to the very same endpoint.
#[cfg(all(feature = "auth_ldap", feature = "usr_ldap"))]
#[tokio::test]
async fn reuse_shares_the_live_budget_and_independent_directories_do_not() {
    use tokio::{net::TcpListener, time::timeout};
    use unftp_core::auth::{Authenticator, Credentials, Principal, UserDetailProvider};
    for reuse in [true, false] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ldap://{}", listener.local_addr().unwrap());
        let mut argv = vec!["--auth-type=ldap".into(), "--usr-ldap".into()];
        for names in if reuse {
            vec![&cli::AUTH]
        } else {
            vec![&cli::AUTH, &cli::USER]
        } {
            argv.extend([
                format!("--{}={url}", names.url),
                format!("--{}=dc=x", names.base_dn),
                format!("--{}", names.anonymous_search),
                format!("--{}=1", names.max_concurrent_operations),
                format!("--{}=10", names.operation_timeout),
                format!("--{}=10", names.connect_timeout),
            ]);
        }
        if reuse {
            argv.push("--usr-ldap-use-auth-settings".into());
        }
        let m = parse(&argv);
        let dirs = directories(&m).unwrap();
        let auth = dirs.authentication.unwrap().authenticator();
        let mut first = tokio::spawn(async move {
            auth.authenticate("alice", &Credentials::from("password"))
                .await
        });
        let (_stalled, _) = timeout(Duration::from_secs(3), listener.accept())
            .await
            .unwrap()
            .unwrap();
        let provider = user_details(&m, dirs.user.unwrap()).unwrap();
        let second = tokio::spawn(async move {
            provider
                .provide_user_detail(&Principal {
                    username: "alice".into(),
                })
                .await
        });
        if reuse {
            assert!(
                timeout(Duration::from_millis(250), listener.accept())
                    .await
                    .is_err(),
                "lookup bypassed the shared budget"
            );
            assert!(!second.is_finished());
            first.abort();
            let _ = (&mut first).await;
        }
        let (_lookup, _) = timeout(Duration::from_secs(3), listener.accept())
            .await
            .expect("lookup did not acquire its budget")
            .unwrap();
        second.abort();
        if !reuse {
            first.abort();
        }
    }
}

// Child harnesses isolate environment changes while exercising the real parser.
// Unlike launching the all-feature server, this does not start tokio-console or
// unrelated runtime services before LDAP configuration can be validated.
#[cfg(all(feature = "auth_ldap", feature = "usr_ldap"))]
#[test]
fn reuse_rejects_environment_directory_overrides() {
    use std::process::Command;
    if let Ok(argv) = std::env::var("LDAP_TEST_ARGV") {
        let argv: Vec<String> = serde_json::from_str(&argv).unwrap();
        let error = directories(&parse(&argv)).unwrap_err();
        let suffix = std::env::var("LDAP_TEST_OVERRIDE").unwrap();
        assert!(
            error.contains("conflicts with --usr-ldap-use-auth-settings"),
            "{suffix}: {error}"
        );
        assert!(
            error.contains(&format!(
                "--usr-ldap-{}",
                suffix.to_lowercase().replace('_', "-")
            )),
            "{suffix}: {error}"
        );
        assert!(!error.contains("fixture-secret"));
        return;
    }
    for (suffix, value) in [
        ("URL", "ldaps://localhost"),
        ("BASE_DN", "dc=x"),
        ("BIND_DN", "cn=reader"),
        ("BIND_PASSWORD", "fixture-secret"),
        ("BIND_PASSWORD_FILE", "unused"),
        ("ANONYMOUS_SEARCH", "false"),
        ("USERNAME_ATTRIBUTE", "uid"),
        ("ELIGIBILITY_FILTER", "(objectClass=person)"),
        ("SEARCH_SCOPE", "subtree"),
        ("CA_FILE", "unused.pem"),
        ("NO_SYSTEM_ROOTS", "false"),
        ("CONNECT_TIMEOUT", "5"),
        ("OPERATION_TIMEOUT", "15"),
        ("MAX_CONCURRENT_OPERATIONS", "32"),
        ("MAX_ENTRY_BYTES", "65536"),
    ] {
        let mut argv = vec![
            "--auth-type=ldap",
            "--auth-ldap-url=ldaps://localhost",
            "--auth-ldap-base-dn=dc=x",
            "--auth-ldap-anonymous-search",
            "--usr-ldap",
        ];
        if ["BIND_DN", "BIND_PASSWORD", "BIND_PASSWORD_FILE"].contains(&suffix) {
            if suffix != "BIND_DN" {
                argv.push("--usr-ldap-bind-dn=cn=reader");
            }
            if suffix == "BIND_DN" {
                argv.push("--usr-ldap-bind-password=fixture-secret");
            }
        }
        if suffix == "NO_SYSTEM_ROOTS" {
            argv.push("--usr-ldap-ca-file=unused.pem");
        }
        let mut command = Command::new(std::env::current_exe().unwrap());
        for (key, _) in std::env::vars_os() {
            if key.to_string_lossy().starts_with("UNFTP_") {
                command.env_remove(key);
            }
        }
        let result = command
            .args([
                "--exact",
                "infra::ldap::tests::reuse_rejects_environment_directory_overrides",
                "--nocapture",
            ])
            .env("LDAP_TEST_ARGV", serde_json::to_string(&argv).unwrap())
            .env("LDAP_TEST_OVERRIDE", suffix)
            .env("UNFTP_USR_LDAP_USE_AUTH_SETTINGS", "true")
            .env(format!("UNFTP_USR_LDAP_{suffix}"), value)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{suffix}: {} {}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
    }
}

#[test]
fn construction_errors_identify_role_and_option_without_values() {
    for (names, selection, role, supported) in [
        (
            &cli::AUTH,
            "--auth-type=ldap",
            "LDAP authentication directory",
            cfg!(feature = "auth_ldap"),
        ),
        (
            &cli::USER,
            "--usr-ldap",
            "LDAP user directory",
            cfg!(feature = "usr_ldap"),
        ),
    ] {
        if !supported {
            continue;
        }
        let temp = tempfile::tempdir().unwrap();
        let invalid_pem = temp.path().join("invalid-ca");
        std::fs::write(&invalid_pem, "private-test-value").unwrap();
        for (option, value) in [
            (names.url, "ldaps://reader:private-test-value@localhost"),
            (names.eligibility_filter, "(private-test-value"),
            (names.ca_file, "/nonexistent/private-test-value"),
            (names.ca_file, invalid_pem.to_str().unwrap()),
        ] {
            let mut argv = configured(names);
            argv.push(selection.into());
            argv.retain(|arg| !arg.starts_with(&format!("--{option}=")));
            argv.push(format!("--{option}={value}"));
            let error = directories(&parse(&argv)).unwrap_err();
            assert!(error.starts_with(role), "{error}");
            assert!(error.contains(&format!("--{option}")), "{error}");
            assert!(!error.contains("private-test-value"), "{error}");
        }
        let password_file = temp.path().join("password");
        for content in [None, Some(b"".as_slice()), Some(b"\xff".as_slice())] {
            if let Some(content) = content {
                std::fs::write(&password_file, content).unwrap();
            }
            let argv = vec![
                selection.into(),
                format!("--{}=ldaps://localhost", names.url),
                format!("--{}=dc=x", names.base_dn),
                format!("--{}=cn=reader", names.bind_dn),
                format!("--{}={}", names.bind_password_file, password_file.display()),
            ];
            let error = directories(&parse(&argv)).unwrap_err();
            assert!(error.starts_with(role), "{error}");
            assert!(error.contains(names.bind_password_file), "{error}");
            assert!(!error.contains("cn=reader"), "{error}");
        }
    }
}
