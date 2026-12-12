// [LAYER: DOMAIN]
//! Native MEOW/ACC & HEAV3NS-CODE runtime harness adapter.

use crate::domain::telemetry::harnesses::{
    descriptor_from_spec, HarnessCategory, HarnessStaticSpec, HarnessSyncTransport,
    IRankingHarnessAdapter, RankingHarnessDescriptor,
};

#[derive(Debug, Clone, Copy)]
pub struct NativeHarnessAdapter {
    spec: HarnessStaticSpec,
}

impl NativeHarnessAdapter {
    pub const ALL: &'static [Self] = &[Self {
        spec: HarnessStaticSpec {
            id: "heav3ns-code",
            display_name: "HEAV3NS-CODE",
            monogram: "HC",
            color_hex: "#ff4fa3",
            category: HarnessCategory::NativeRuntime,
            sync_transport: HarnessSyncTransport::NativeGlxbV3,
            config_path: "~/.heav3ns/config.toml",
            summary: "Native Rust DAG coding harness with zero-PII HEAV3NS-MICRO receipt streaming and GLXB v3 sharded sync.",
            aliases: &[
                "heav3ns",
                "heav3ns-micro",
                "heavens",
                "heavens-code",
                "meowacc",
                "meowacc-native",
            ],
        },
    }];

    pub fn all() -> &'static [Self] {
        Self::ALL
    }
}

impl IRankingHarnessAdapter for NativeHarnessAdapter {
    fn id(&self) -> &'static str {
        self.spec.id
    }

    fn aliases(&self) -> &'static [&'static str] {
        self.spec.aliases
    }

    fn descriptor(&self) -> RankingHarnessDescriptor {
        descriptor_from_spec(self.spec)
    }
}
