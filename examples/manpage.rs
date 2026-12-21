//! Generate the manual without adding a runtime dependency to the server.
//! Run `make man` for the comprehensive Unix release manual.
#[allow(dead_code)]
#[path = "../src/args.rs"]
mod args;

// The CLI builder needs only these application metadata values. Use the package
// version rather than timestamped, host-specific build metadata in the manual.
mod app {
    pub const NAME: &str = "unftp";
    pub const VERSION: &str = env!("CARGO_PKG_VERSION");
    pub fn long_version() -> &'static str {
        VERSION
    }
}

fn main() -> std::io::Result<()> {
    let output = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "target/man/unftp.8".into());
    let command = args::clap_app("system temporary directory").override_usage("unftp [OPTIONS]");
    let man = clap_mangen::Man::new(command)
        .section("8")
        .date("2026-12-20")
        .source(format!("unFTP {}", app::VERSION))
        .manual("System Administration");
    let mut page = Vec::new();
    man.render_title(&mut page)?;
    man.render_name_section(&mut page)?;
    man.render_synopsis_section(&mut page)?;
    page.extend_from_slice(include_bytes!("../docs/man/intro.roff"));
    man.render_options_section(&mut page)?;
    page.extend_from_slice(include_bytes!("../docs/man/usage.roff"));
    if let Some(parent) = output.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    // clap_mangen emits redundant breaks around possible-value lists.
    // Normalize these to one paragraph break for portable mandoc rendering.
    let page = String::from_utf8(page)
        .expect("manual is UTF-8")
        .replace("\n.br\n\n.br\n", "\n.sp\n");
    std::fs::write(output, page)
}
