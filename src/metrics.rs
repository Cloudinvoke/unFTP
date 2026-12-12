use prometheus::{Encoder, IntGauge, Opts, TextEncoder};

lazy_static! {
    static ref BUILD_INFO: IntGauge = {
        let gauge = IntGauge::with_opts(
            Opts::new(
                "unftp_build_info",
                "Build information for unFTP and libunftp.",
            )
            .const_label("version", crate::app::VERSION)
            .const_label("libunftp_version", crate::app::libunftp_version()),
        )
        .expect("build information metric should be valid");
        gauge.set(1);
        prometheus::default_registry()
            .register(Box::new(gauge.clone()))
            .expect("build information metric should only be registered once");
        gauge
    };
}

pub fn gather() -> Vec<u8> {
    lazy_static::initialize(&BUILD_INFO);
    let encoder = TextEncoder::new();
    let metric_families = prometheus::gather();
    let mut buffer = vec![];
    encoder.encode(&metric_families, &mut buffer).unwrap();
    buffer
}

#[cfg(test)]
mod tests {
    #[test]
    fn scrapes_include_build_versions() {
        for _ in 0..2 {
            let output = String::from_utf8(super::gather()).unwrap();
            assert!(output.contains("# TYPE unftp_build_info gauge"));
            let samples: Vec<_> = output
                .lines()
                .filter(|line| line.starts_with("unftp_build_info{"))
                .collect();
            assert_eq!(samples.len(), 1);
            assert!(samples[0].contains(&format!("version=\"{}\"", crate::app::VERSION)));
            assert!(samples[0].contains(&format!(
                "libunftp_version=\"{}\"",
                crate::app::libunftp_version()
            )));
            assert!(samples[0].ends_with(" 1"));
        }
    }
}
