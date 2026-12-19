//! Keep both LDAP roles on the same validation rules without implicitly sharing
//! directory policy. Explicit reuse is the only way to share a concurrency budget.

use clap::{Arg, ArgAction, ArgGroup, Command};

pub const USER_DETAILS: &str = "usr-ldap";
pub const ROOT_ATTRIBUTE: &str = "usr-ldap-root-attribute";
pub const USE_AUTH_SETTINGS: &str = "usr-ldap-use-auth-settings";

pub struct DirectoryArgs {
    pub url: &'static str,
    pub base_dn: &'static str,
    pub bind_dn: &'static str,
    pub bind_password: &'static str,
    pub bind_password_file: &'static str,
    pub anonymous_search: &'static str,
    pub username_attribute: &'static str,
    pub eligibility_filter: &'static str,
    pub search_scope: &'static str,
    pub ca_file: &'static str,
    pub no_system_roots: &'static str,
    pub connect_timeout: &'static str,
    pub operation_timeout: &'static str,
    pub max_concurrent_operations: &'static str,
    pub max_entry_bytes: &'static str,
}

impl DirectoryArgs {
    #[cfg(any(feature = "auth_ldap", feature = "usr_ldap"))]
    pub fn settings(&self) -> [&'static str; 15] {
        [
            self.url,
            self.base_dn,
            self.bind_dn,
            self.bind_password,
            self.bind_password_file,
            self.anonymous_search,
            self.username_attribute,
            self.eligibility_filter,
            self.search_scope,
            self.ca_file,
            self.no_system_roots,
            self.connect_timeout,
            self.operation_timeout,
            self.max_concurrent_operations,
            self.max_entry_bytes,
        ]
    }
}

pub const AUTH: DirectoryArgs = DirectoryArgs {
    url: "auth-ldap-url",
    base_dn: "auth-ldap-base-dn",
    bind_dn: "auth-ldap-bind-dn",
    bind_password: "auth-ldap-bind-password",
    bind_password_file: "auth-ldap-bind-password-file",
    anonymous_search: "auth-ldap-anonymous-search",
    username_attribute: "auth-ldap-username-attribute",
    eligibility_filter: "auth-ldap-eligibility-filter",
    search_scope: "auth-ldap-search-scope",
    ca_file: "auth-ldap-ca-file",
    no_system_roots: "auth-ldap-no-system-roots",
    connect_timeout: "auth-ldap-connect-timeout",
    operation_timeout: "auth-ldap-operation-timeout",
    max_concurrent_operations: "auth-ldap-max-concurrent-operations",
    max_entry_bytes: "auth-ldap-max-entry-bytes",
};

pub const USER: DirectoryArgs = DirectoryArgs {
    url: "usr-ldap-url",
    base_dn: "usr-ldap-base-dn",
    bind_dn: "usr-ldap-bind-dn",
    bind_password: "usr-ldap-bind-password",
    bind_password_file: "usr-ldap-bind-password-file",
    anonymous_search: "usr-ldap-anonymous-search",
    username_attribute: "usr-ldap-username-attribute",
    eligibility_filter: "usr-ldap-eligibility-filter",
    search_scope: "usr-ldap-search-scope",
    ca_file: "usr-ldap-ca-file",
    no_system_roots: "usr-ldap-no-system-roots",
    connect_timeout: "usr-ldap-connect-timeout",
    operation_timeout: "usr-ldap-operation-timeout",
    max_concurrent_operations: "usr-ldap-max-concurrent-operations",
    max_entry_bytes: "usr-ldap-max-entry-bytes",
};

fn option(name: &'static str, help: &'static str, heading: &'static str) -> Arg {
    Arg::new(name)
        .long(name)
        .env(format!("UNFTP_{}", name.replace('-', "_").to_uppercase()))
        .help(help)
        .help_heading(heading)
}

fn directory_options(
    cmd: Command,
    names: &DirectoryArgs,
    heading: &'static str,
    password_group: &'static str,
) -> Command {
    let n = names;
    cmd.arg(option(n.url, "LDAP host URL: ldaps:// uses TLS; ldap:// requires StartTLS. No plaintext fallback.", heading))
        .arg(option(n.base_dn, "Search base DN for eligible FTP accounts.", heading))
        .arg(option(n.bind_dn, "Read-only service account DN used for searches.", heading)
            .requires(password_group).conflicts_with(n.anonymous_search))
        .arg(option(n.bind_password, "Service account password; prefer the password-file option or password environment variable.", heading)
            .hide_env_values(true).requires(n.bind_dn).conflicts_with(n.anonymous_search))
        .arg(option(n.bind_password_file, "Read the service password from a UTF-8 file at startup; remove one trailing LF or CRLF.", heading)
            .requires(n.bind_dn).conflicts_with(n.anonymous_search))
        .group(ArgGroup::new(password_group).args([n.bind_password, n.bind_password_file]).multiple(false))
        .arg(option(n.anonymous_search, "Explicitly allow directory searches without a service account.", heading)
            .action(ArgAction::SetTrue))
        .arg(option(n.username_attribute, if n.username_attribute == AUTH.username_attribute { "Username search attribute; its value becomes the canonical principal (default: uid)." } else { "Search attribute matched against the authenticator's canonical principal, without identity conversion (default: uid)." }, heading))
        .arg(option(n.eligibility_filter, "Only matching directory entries may log in or supply account details. Default: (objectClass=person). Configure this to restrict FTP access.", heading))
        .arg(option(n.search_scope, "Directory search scope (default: subtree).", heading)
            .value_parser(["base", "one-level", "subtree"]))
        .arg(option(n.ca_file, "PEM file containing private directory CA certificates.", heading))
        .arg(option(n.no_system_roots, "Trust only the CA file for this directory, excluding system CA roots.", heading)
            .action(ArgAction::SetTrue).requires(n.ca_file))
}

fn advanced_options(cmd: Command, n: &DirectoryArgs) -> Command {
    cmd        .arg(option(n.connect_timeout, "Connection and TLS establishment timeout in seconds (default: 5).", "LDAP advanced settings")
            .value_parser(clap::value_parser!(u64).range(1..)))
        .arg(option(n.operation_timeout, "Whole authentication/lookup deadline in seconds, including queuing (default: 15).", "LDAP advanced settings")
            .value_parser(clap::value_parser!(u64).range(1..)))
        .arg(option(n.max_concurrent_operations, "Concurrent operations for this directory (default: 32). Explicit reuse shares the authentication budget.", "LDAP advanced settings")
            .value_parser(clap::value_parser!(u64).range(1..)))
        .arg(option(n.max_entry_bytes, "Accepted LDAP entry data limit in bytes (default: 65536).", "LDAP advanced settings")
            .value_parser(clap::value_parser!(u64).range(1..)))
}

pub fn commands(cmd: Command) -> Command {
    let cmd = directory_options(
        cmd,
        &AUTH,
        "LDAP authentication directory",
        "auth-ldap-password-source",
    );
    let cmd = directory_options(
        cmd,
        &USER,
        "LDAP user directory",
        "usr-ldap-password-source",
    );
    let cmd = advanced_options(cmd, &AUTH);
    let cmd = advanced_options(cmd, &USER);
    cmd.arg(option(USER_DETAILS, "Look up account details in LDAP independently of authentication. Without root mapping, users receive default permissions and share the configured storage root.", "LDAP user directory")
            .action(ArgAction::SetTrue).conflicts_with_all([super::USR_JSON_PATH, super::USR_HTTP_URL]))
        .arg(option(ROOT_ATTRIBUTE, "Map this LDAP attribute to each user's storage subdirectory. Missing or invalid values reject login. /alice means alice beneath the configured storage root.", "LDAP user directory")
            .requires(USER_DETAILS))
        .arg(option(USE_AUTH_SETTINGS, "Reuse the authentication directory and its concurrency budget. Requires --usr-ldap and --auth-type ldap; conflicts with all user-directory settings except root mapping.", "LDAP user directory").action(ArgAction::SetTrue))
}
