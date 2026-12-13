//! Adapts reusable LDAP identity lookup to unFTP configuration and its storage-root
//! user model. Directory OS homes must not implicitly become host filesystem paths.

use crate::args::{self, ldap as cli};
#[cfg(feature = "usr_ldap")]
use crate::domain::user::User;
use clap::{parser::ValueSource, ArgMatches};
#[cfg(feature = "usr_ldap")]
use std::path::{Component, Path, PathBuf};
use std::time::Duration;
#[cfg(feature = "usr_ldap")]
use unftp_auth_ldap::LdapUserDetailProvider;
use unftp_auth_ldap::{ConfigurationError, LdapDirectory, SearchScope};
#[cfg(feature = "usr_ldap")]
use unftp_core::auth::UserDetailError;

#[derive(Debug)]
pub struct Directories {
    // Retain both slots so selection validation is identical in partial builds.
    #[cfg_attr(not(feature = "auth_ldap"), allow(dead_code))]
    pub authentication: Option<LdapDirectory>,
    #[cfg_attr(not(feature = "usr_ldap"), allow(dead_code))]
    pub user: Option<LdapDirectory>,
}

fn explicit(m: &ArgMatches, name: &str) -> bool {
    m.value_source(name)
        .is_some_and(|source| source != ValueSource::DefaultValue)
}

pub fn directories(m: &ArgMatches) -> Result<Directories, String> {
    let authenticate = args::str_arg(m, args::AUTH_TYPE) == Some("ldap");
    let details = m.get_flag(cli::USER_DETAILS);
    let reuse = m.get_flag(cli::USE_AUTH_SETTINGS);
    #[cfg(not(feature = "auth_ldap"))]
    if authenticate || reuse {
        return Err("LDAP authentication/reuse requires a build with the auth_ldap feature".into());
    }
    #[cfg(not(feature = "usr_ldap"))]
    if details || reuse {
        return Err("LDAP user details/reuse requires a build with the usr_ldap feature".into());
    }
    if reuse && (!authenticate || !details) {
        return Err(
            "--usr-ldap-use-auth-settings requires both --usr-ldap and --auth-type ldap".into(),
        );
    }
    if reuse {
        let overrides = cli::USER
            .settings()
            .into_iter()
            .filter(|name| explicit(m, name))
            .map(|name| format!("--{name}"))
            .collect::<Vec<_>>();
        if !overrides.is_empty() {
            return Err(format!("{} conflicts with --usr-ldap-use-auth-settings; remove all user-directory overrides", overrides.join(", ")));
        }
    }
    for (names, enabled, selection) in [
        (&cli::AUTH, authenticate, "--auth-type ldap"),
        (&cli::USER, details, "--usr-ldap"),
    ] {
        for name in names.settings() {
            if !enabled && explicit(m, name) {
                return Err(format!("--{name} requires {selection}"));
            }
        }
    }
    if !details && explicit(m, cli::ROOT_ATTRIBUTE) {
        return Err("--usr-ldap-root-attribute requires --usr-ldap".into());
    }
    let authentication = authenticate
        .then(|| build_directory(m, &cli::AUTH))
        .transpose()?;
    let user = if reuse {
        // Clone the actual directory, not its configuration: the crate's Arc
        // carries the semaphore, so authentication and lookup share one budget.
        authentication.clone()
    } else {
        details
            .then(|| build_directory(m, &cli::USER))
            .transpose()?
    };
    Ok(Directories {
        authentication,
        user,
    })
}

fn build_directory(m: &ArgMatches, n: &cli::DirectoryArgs) -> Result<LdapDirectory, String> {
    // Both directories can fail during the same startup. Label every failure at
    // this boundary, including I/O errors that do not originate in the LDAP crate.
    let role = if n.url == cli::AUTH.url {
        "LDAP authentication directory"
    } else {
        "LDAP user directory"
    };
    build_directory_inner(m, n).map_err(|error| format!("{role}: {error}"))
}

fn build_directory_inner(m: &ArgMatches, n: &cli::DirectoryArgs) -> Result<LdapDirectory, String> {
    let required =
        |name| args::str_arg(m, name).ok_or_else(|| format!("--{name} is required for LDAP"));
    let mut builder = LdapDirectory::builder(required(n.url)?, required(n.base_dn)?);
    let password_file = args::str_arg(m, n.bind_password_file)
        .map(|file| {
            read_bind_password(file).map_err(|error| format!("--{}: {error}", n.bind_password_file))
        })
        .transpose()?;
    let password = password_file
        .as_deref()
        .or_else(|| args::str_arg(m, n.bind_password));
    match (
        args::str_arg(m, n.bind_dn),
        password,
        m.get_flag(n.anonymous_search),
    ) {
        (Some(dn), Some(password), false) => builder = builder.service_account(dn, password),
        (None, None, true) => builder = builder.anonymous_search(),
        _ => {
            return Err(format!(
                "configure --{} with --{} or --{}, or explicitly select --{}",
                n.bind_dn, n.bind_password, n.bind_password_file, n.anonymous_search
            ))
        }
    }
    if let Some(attribute) = args::str_arg(m, n.username_attribute) {
        builder = builder.username_attribute(attribute);
    }
    if let Some(filter) = args::str_arg(m, n.eligibility_filter) {
        builder = builder.eligibility_filter(filter);
    }
    if let Some(scope) = args::str_arg(m, n.search_scope) {
        builder = builder.search_scope(match scope {
            "base" => SearchScope::Base,
            "one-level" => SearchScope::OneLevel,
            _ => SearchScope::Subtree,
        });
    }
    if let Some(file) = args::str_arg(m, n.ca_file) {
        let pem = std::fs::read(file)
            .map_err(|e| format!("--{}: could not read LDAP CA file: {e}", n.ca_file))?;
        builder = builder.ca_certificates_pem(pem);
    }
    builder = builder.system_roots(!m.get_flag(n.no_system_roots));
    if let Some(seconds) = m.get_one::<u64>(n.connect_timeout) {
        builder = builder.connect_timeout(Duration::from_secs(*seconds));
    }
    if let Some(seconds) = m.get_one::<u64>(n.operation_timeout) {
        builder = builder.operation_timeout(Duration::from_secs(*seconds));
    }
    if let Some(limit) = m.get_one::<u64>(n.max_concurrent_operations) {
        builder = builder.max_concurrent_operations(
            usize::try_from(*limit)
                .map_err(|_| "LDAP concurrency limit exceeds this platform's range")?,
        );
    }
    if let Some(limit) = m.get_one::<u64>(n.max_entry_bytes) {
        builder = builder.max_entry_bytes(
            usize::try_from(*limit)
                .map_err(|_| "LDAP entry limit exceeds this platform's range")?,
        );
    }
    builder.build().map_err(|error| {
        // ConfigurationError deliberately contains no supplied values. Preserve
        // that contract: identify option names, never passwords, DNs or filters.
        let option = match &error {
            ConfigurationError::InvalidEndpoint => Some(n.url),
            ConfigurationError::InvalidBaseDn => Some(n.base_dn),
            ConfigurationError::InvalidUsernameAttribute => Some(n.username_attribute),
            ConfigurationError::InvalidFilter => Some(n.eligibility_filter),
            ConfigurationError::InvalidCaCertificates | ConfigurationError::NoTrustRoots => {
                Some(n.ca_file)
            }
            ConfigurationError::InvalidLimit { setting } => match *setting {
                "connect_timeout" => Some(n.connect_timeout),
                "operation_timeout" => Some(n.operation_timeout),
                "max_concurrent_operations" => Some(n.max_concurrent_operations),
                "max_entry_bytes" => Some(n.max_entry_bytes),
                _ => None,
            },
            _ => None,
        };
        match option {
            Some(option) => format!("--{option}: {error}"),
            None => error.to_string(),
        }
    })
}

fn read_bind_password(file: &str) -> Result<String, String> {
    // Mounted secrets are read once during startup, before serving connections.
    // Strip only a single line ending so echo-created files work without changing
    // intentional leading/trailing spaces or other password characters.
    let mut password = std::fs::read_to_string(file)
        .map_err(|e| format!("could not read LDAP bind password file: {e}"))?;
    if password.ends_with('\n') {
        password.pop();
        if password.ends_with('\r') {
            password.pop();
        }
    }
    if password.is_empty() {
        return Err("LDAP bind password file must not be empty".into());
    }
    Ok(password)
}

#[cfg(feature = "usr_ldap")]
pub fn user_details(
    m: &ArgMatches,
    directory: LdapDirectory,
) -> Result<LdapUserDetailProvider<User>, String> {
    let root_attribute = args::str_arg(m, cli::ROOT_ATTRIBUTE).map(str::to_owned);
    let attributes = root_attribute.iter().cloned().collect::<Vec<_>>();
    LdapUserDetailProvider::with_mapper(directory, attributes, move |principal, entry| {
        let mut user = User::with_defaults(&principal.username);
        if let Some(attribute) = &root_attribute {
            let values = entry
                .values(attribute)
                .filter(|values| values.len() == 1)
                .filter(|_| entry.binary_values(attribute).is_none())
                .ok_or_else(|| {
                    UserDetailError::new("LDAP storage root must have one text value")
                })?;
            user.root = Some(storage_root(&values[0])?);
        }
        // Eligibility is enforced by this lookup directory's filter. FTP-specific permissions can instead come from JSON or HTTP.
        Ok(user)
    })
    .map_err(|e| format!("LDAP user directory (--{}): {e}", cli::ROOT_ATTRIBUTE))
}

#[cfg(feature = "usr_ldap")]
fn storage_root(value: &str) -> Result<PathBuf, UserDetailError> {
    // RooterVfs expects a path relative to its backing storage, unlike the
    // built-in LDAP user's host-path home contract with unftp-sbe-fs.
    if value.trim().is_empty() || value.contains(['\\', '\0', ':']) {
        return Err(UserDetailError::new("invalid LDAP storage root"));
    }
    let relative = value.trim_start_matches('/');
    if Path::new(relative)
        .components()
        .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return Err(UserDetailError::new(
            "LDAP storage root must stay within the configured backend root",
        ));
    }
    Ok(PathBuf::from(relative))
}

#[cfg(test)]
mod tests;
