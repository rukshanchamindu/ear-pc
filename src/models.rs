//! Device model registry and capability flags ported from `ear-web/res/js/control.js`
//! and `ear-web/res/js/bluetooth_socket.js`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceModel {
    pub base: &'static str,
    pub name: &'static str,
    pub has_anc: bool,
    pub has_transparency: bool,
    pub has_anc_strength: bool,
    pub has_mid_anc: bool,
    pub has_adaptive_anc: bool,
    pub has_bass_enhance: bool,
    pub three_stage_bass: bool,
    pub uses_listening_mode: bool,
    pub has_custom_eq: bool,
    pub has_in_ear: bool,
    pub has_ear_fit_test: bool,
    pub has_personalized_anc: bool,
    pub has_dual_connect: bool,
    pub has_spatial_audio: bool,
    pub has_codec: bool,
    pub single_body_ring: bool,
    pub ear1_ring: bool,
}

pub const MODELS: &[DeviceModel] = &[
    DeviceModel {
        base: "B181",
        name: "Nothing ear (1)",
        has_anc: true,
        has_transparency: true,
        has_anc_strength: true,
        has_mid_anc: false,
        has_adaptive_anc: false,
        has_bass_enhance: false,
        three_stage_bass: false,
        uses_listening_mode: false,
        has_custom_eq: false,
        has_in_ear: true,
        has_ear_fit_test: false,
        has_personalized_anc: false,
        has_dual_connect: false,
        has_spatial_audio: false,
        has_codec: false,
        single_body_ring: false,
        ear1_ring: true,
    },
    DeviceModel {
        base: "B157",
        name: "Ear (Stick)",
        has_anc: false,
        has_transparency: false,
        has_anc_strength: false,
        has_mid_anc: false,
        has_adaptive_anc: false,
        has_bass_enhance: false,
        three_stage_bass: false,
        uses_listening_mode: false,
        has_custom_eq: true,
        has_in_ear: true,
        has_ear_fit_test: false,
        has_personalized_anc: false,
        has_dual_connect: false,
        has_spatial_audio: false,
        has_codec: false,
        single_body_ring: false,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B155",
        name: "Ear (2)",
        has_anc: true,
        has_transparency: true,
        has_anc_strength: true,
        has_mid_anc: true,
        has_adaptive_anc: true,
        has_bass_enhance: false,
        three_stage_bass: false,
        uses_listening_mode: false,
        has_custom_eq: true,
        has_in_ear: true,
        has_ear_fit_test: true,
        has_personalized_anc: true,
        has_dual_connect: true,
        has_spatial_audio: false,
        has_codec: true,
        single_body_ring: false,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B171",
        name: "Nothing Ear",
        has_anc: true,
        has_transparency: true,
        has_anc_strength: true,
        has_mid_anc: true,
        has_adaptive_anc: true,
        has_bass_enhance: true,
        three_stage_bass: false,
        uses_listening_mode: false,
        has_custom_eq: true,
        has_in_ear: true,
        has_ear_fit_test: true,
        has_personalized_anc: false,
        has_dual_connect: true,
        has_spatial_audio: false,
        has_codec: true,
        single_body_ring: false,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B162",
        name: "Nothing Ear (a)",
        has_anc: true,
        has_transparency: true,
        has_anc_strength: true,
        has_mid_anc: true,
        has_adaptive_anc: true,
        has_bass_enhance: true,
        three_stage_bass: false,
        uses_listening_mode: false,
        has_custom_eq: true,
        has_in_ear: true,
        has_ear_fit_test: true,
        has_personalized_anc: false,
        has_dual_connect: true,
        has_spatial_audio: false,
        has_codec: true,
        single_body_ring: false,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B174",
        name: "Nothing Ear (open)",
        has_anc: false,
        has_transparency: false,
        has_anc_strength: false,
        has_mid_anc: false,
        has_adaptive_anc: false,
        has_bass_enhance: false,
        three_stage_bass: false,
        uses_listening_mode: false,
        has_custom_eq: true,
        has_in_ear: false,
        has_ear_fit_test: false,
        has_personalized_anc: false,
        has_dual_connect: true,
        has_spatial_audio: false,
        has_codec: false,
        single_body_ring: false,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B163",
        name: "Buds Pro",
        has_anc: true,
        has_transparency: true,
        has_anc_strength: true,
        has_mid_anc: false,
        has_adaptive_anc: false,
        has_bass_enhance: false,
        three_stage_bass: false,
        uses_listening_mode: false,
        has_custom_eq: true,
        has_in_ear: true,
        has_ear_fit_test: false,
        has_personalized_anc: false,
        has_dual_connect: false,
        has_spatial_audio: false,
        has_codec: false,
        single_body_ring: false,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B164",
        name: "Neckband Pro",
        has_anc: true,
        has_transparency: true,
        has_anc_strength: true,
        has_mid_anc: true,
        has_adaptive_anc: true,
        has_bass_enhance: true,
        three_stage_bass: false,
        uses_listening_mode: false,
        has_custom_eq: true,
        has_in_ear: false,
        has_ear_fit_test: false,
        has_personalized_anc: false,
        has_dual_connect: true,
        has_spatial_audio: true,
        has_codec: false,
        single_body_ring: true,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B168",
        name: "CMF Buds",
        has_anc: true,
        has_transparency: true,
        has_anc_strength: false,
        has_mid_anc: false,
        has_adaptive_anc: false,
        has_bass_enhance: true,
        three_stage_bass: false,
        uses_listening_mode: true,
        has_custom_eq: true,
        has_in_ear: true,
        has_ear_fit_test: false,
        has_personalized_anc: false,
        has_dual_connect: true,
        has_spatial_audio: false,
        has_codec: false,
        single_body_ring: false,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B172",
        name: "CMF Buds Pro 2",
        has_anc: true,
        has_transparency: true,
        has_anc_strength: true,
        has_mid_anc: true,
        has_adaptive_anc: true,
        has_bass_enhance: true,
        three_stage_bass: false,
        uses_listening_mode: true,
        has_custom_eq: true,
        has_in_ear: true,
        has_ear_fit_test: true,
        has_personalized_anc: false,
        has_dual_connect: true,
        has_spatial_audio: true,
        has_codec: true,
        single_body_ring: false,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B195",
        name: "CMF Buds Pro 2",
        has_anc: true,
        has_transparency: true,
        has_anc_strength: true,
        has_mid_anc: true,
        has_adaptive_anc: true,
        has_bass_enhance: true,
        three_stage_bass: true,
        uses_listening_mode: true,
        has_custom_eq: true,
        has_in_ear: true,
        has_ear_fit_test: true,
        has_personalized_anc: false,
        has_dual_connect: true,
        has_spatial_audio: true,
        has_codec: true,
        single_body_ring: false,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B179",
        name: "CMF Buds 2",
        has_anc: true,
        has_transparency: true,
        has_anc_strength: true,
        has_mid_anc: true,
        has_adaptive_anc: true,
        has_bass_enhance: true,
        three_stage_bass: false,
        uses_listening_mode: true,
        has_custom_eq: true,
        has_in_ear: true,
        has_ear_fit_test: true,
        has_personalized_anc: false,
        has_dual_connect: true,
        has_spatial_audio: true,
        has_codec: false,
        single_body_ring: false,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B197",
        name: "CMF Buds 2",
        has_anc: true,
        has_transparency: true,
        has_anc_strength: true,
        has_mid_anc: true,
        has_adaptive_anc: true,
        has_bass_enhance: true,
        three_stage_bass: true,
        uses_listening_mode: true,
        has_custom_eq: true,
        has_in_ear: true,
        has_ear_fit_test: true,
        has_personalized_anc: false,
        has_dual_connect: true,
        has_spatial_audio: true,
        has_codec: false,
        single_body_ring: false,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B184",
        name: "CMF Buds 2 Plus",
        has_anc: true,
        has_transparency: true,
        has_anc_strength: true,
        has_mid_anc: true,
        has_adaptive_anc: true,
        has_bass_enhance: true,
        three_stage_bass: false,
        uses_listening_mode: true,
        has_custom_eq: true,
        has_in_ear: true,
        has_ear_fit_test: true,
        has_personalized_anc: false,
        has_dual_connect: true,
        has_spatial_audio: true,
        has_codec: true,
        single_body_ring: false,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B185",
        name: "CMF Buds 2a",
        has_anc: true,
        has_transparency: true,
        has_anc_strength: true,
        has_mid_anc: true,
        has_adaptive_anc: true,
        has_bass_enhance: true,
        three_stage_bass: false,
        uses_listening_mode: true,
        has_custom_eq: true,
        has_in_ear: false,
        has_ear_fit_test: false,
        has_personalized_anc: false,
        has_dual_connect: true,
        has_spatial_audio: false,
        has_codec: false,
        single_body_ring: false,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B170",
        name: "Nothing Headphone (1)",
        has_anc: true,
        has_transparency: true,
        has_anc_strength: true,
        has_mid_anc: true,
        has_adaptive_anc: true,
        has_bass_enhance: true,
        three_stage_bass: false,
        uses_listening_mode: false,
        has_custom_eq: true,
        has_in_ear: true,
        has_ear_fit_test: false,
        has_personalized_anc: false,
        has_dual_connect: true,
        has_spatial_audio: true,
        has_codec: true,
        single_body_ring: true,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B173",
        name: "Nothing Ear (3)",
        has_anc: true,
        has_transparency: true,
        has_anc_strength: true,
        has_mid_anc: true,
        has_adaptive_anc: true,
        has_bass_enhance: true,
        three_stage_bass: false,
        uses_listening_mode: false,
        has_custom_eq: true,
        has_in_ear: true,
        has_ear_fit_test: true,
        has_personalized_anc: false,
        has_dual_connect: true,
        has_spatial_audio: true,
        has_codec: true,
        single_body_ring: false,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B175",
        name: "CMF Headphone Pro",
        has_anc: true,
        has_transparency: true,
        has_anc_strength: true,
        has_mid_anc: true,
        has_adaptive_anc: true,
        has_bass_enhance: false,
        three_stage_bass: false,
        uses_listening_mode: true,
        has_custom_eq: true,
        has_in_ear: false,
        has_ear_fit_test: false,
        has_personalized_anc: false,
        has_dual_connect: true,
        has_spatial_audio: true,
        has_codec: true,
        single_body_ring: true,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B186",
        name: "Nothing Headphone (a)",
        has_anc: true,
        has_transparency: true,
        has_anc_strength: true,
        has_mid_anc: true,
        has_adaptive_anc: true,
        has_bass_enhance: true,
        three_stage_bass: true,
        uses_listening_mode: false,
        has_custom_eq: true,
        has_in_ear: false,
        has_ear_fit_test: false,
        has_personalized_anc: false,
        has_dual_connect: true,
        has_spatial_audio: true,
        has_codec: true,
        single_body_ring: true,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B190",
        name: "Nothing Ear (3a)",
        has_anc: true,
        has_transparency: true,
        has_anc_strength: true,
        has_mid_anc: true,
        has_adaptive_anc: true,
        has_bass_enhance: false,
        three_stage_bass: false,
        uses_listening_mode: false,
        has_custom_eq: true,
        has_in_ear: true,
        has_ear_fit_test: true,
        has_personalized_anc: false,
        has_dual_connect: true,
        has_spatial_audio: true,
        has_codec: true,
        single_body_ring: false,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B189",
        name: "CMF Clip Pro",
        has_anc: false,
        has_transparency: false,
        has_anc_strength: false,
        has_mid_anc: false,
        has_adaptive_anc: false,
        has_bass_enhance: true,
        three_stage_bass: true,
        uses_listening_mode: true,
        has_custom_eq: true,
        has_in_ear: false,
        has_ear_fit_test: false,
        has_personalized_anc: false,
        has_dual_connect: true,
        has_spatial_audio: false,
        has_codec: false,
        single_body_ring: false,
        ear1_ring: false,
    },
    DeviceModel {
        base: "B192",
        name: "Nothing Headphone (1) Pro",
        has_anc: true,
        has_transparency: true,
        has_anc_strength: true,
        has_mid_anc: true,
        has_adaptive_anc: true,
        has_bass_enhance: false,
        three_stage_bass: false,
        uses_listening_mode: false,
        has_custom_eq: true,
        has_in_ear: true,
        has_ear_fit_test: false,
        has_personalized_anc: false,
        has_dual_connect: true,
        has_spatial_audio: true,
        has_codec: true,
        single_body_ring: true,
        ear1_ring: false,
    },
];

pub fn find_model(base: &str) -> Option<&'static DeviceModel> {
    MODELS.iter().find(|m| m.base.eq_ignore_ascii_case(base))
}

pub fn guess_model_from_name(name: &str) -> Option<&'static DeviceModel> {
    let lower = name.to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }

    // Match explicit base code if present (e.g. "B171").
    for model in MODELS {
        if lower.contains(&model.base.to_ascii_lowercase()) {
            return Some(model);
        }
    }

    // Check specific & prefix-free aliases first (most-specific first) so e.g.
    // "Buds Pro 2" matches B172 before "Buds Pro" matches B163.
    const ALIASES: &[(&str, &str)] = &[
        ("headphone (1) pro", "B192"),
        ("headphone (1)", "B170"),
        ("headphone (a)", "B186"),
        ("headphone pro", "B175"),
        ("clip pro", "B189"),
        ("buds pro 2", "B172"),
        ("buds 2 plus", "B184"),
        ("buds 2a", "B185"),
        ("buds 2", "B179"),
        ("buds pro", "B163"),
        ("cmf buds", "B168"),
        ("ear (3a)", "B190"),
        ("ear (3)", "B173"),
        ("ear (2)", "B155"),
        ("ear (1)", "B181"),
        ("ear (stick)", "B157"),
        ("ear (open)", "B174"),
        ("ear (a)", "B162"),
        ("nothing ear", "B171"),
    ];

    for (alias, base) in ALIASES {
        if lower.contains(alias) {
            return find_model(base);
        }
    }

    // Match longer / more specific product names before shorter prefixes.
    let ordered_bases = [
        "B192", // Nothing Headphone (1) Pro
        "B170", // Nothing Headphone (1)
        "B186", // Nothing Headphone (a)
        "B175", // CMF Headphone Pro
        "B189", // CMF Clip Pro
        "B172", // CMF Buds Pro 2
        "B184", // CMF Buds 2 Plus
        "B185", // CMF Buds 2a
        "B179", // CMF Buds 2
        "B168", // CMF Buds
        "B163", // Buds Pro
        "B164", // Neckband Pro
        "B190", // Nothing Ear (3a)
        "B173", // Nothing Ear (3)
        "B155", // Ear (2)
        "B181", // Nothing ear (1)
        "B157", // Ear (Stick)
        "B174", // Nothing Ear (open)
        "B162", // Nothing Ear (a)
        "B171", // Nothing Ear
    ];

    for base in ordered_bases {
        if let Some(model) = find_model(base) {
            if lower.contains(&model.name.to_ascii_lowercase()) {
                return Some(model);
            }
        }
    }

    None
}

pub fn is_listening_mode_model(base: &str) -> bool {
    matches!(
        base,
        "B172" | "B195" | "B168" | "B179" | "B197" | "B184" | "B185" | "B175" | "B189"
    )
}

pub fn supports_bass_enhance(base: &str) -> bool {
    matches!(
        base,
        "B171"
            | "B172"
            | "B195"
            | "B168"
            | "B162"
            | "B184"
            | "B179"
            | "B197"
            | "B170"
            | "B185"
            | "B164"
            | "B173"
            | "B189"
            | "B186"
    )
}

pub fn uses_three_stage_bass(base: &str) -> bool {
    matches!(base, "B189" | "B186" | "B195" | "B197")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_guess_model_from_name_prefix_free_aliases() {
        assert_eq!(guess_model_from_name("Buds 2 Plus").map(|m| m.base), Some("B184"));
        assert_eq!(guess_model_from_name("CMF Buds 2 Plus").map(|m| m.base), Some("B184"));
        assert_eq!(guess_model_from_name("Buds Pro 2").map(|m| m.base), Some("B172"));
        assert_eq!(guess_model_from_name("Buds 2a").map(|m| m.base), Some("B185"));
        assert_eq!(guess_model_from_name("Buds 2").map(|m| m.base), Some("B179"));
        assert_eq!(guess_model_from_name("Buds Pro").map(|m| m.base), Some("B163"));
        assert_eq!(guess_model_from_name("CMF Buds").map(|m| m.base), Some("B168"));
        assert_eq!(guess_model_from_name("Headphone Pro").map(|m| m.base), Some("B175"));
        assert_eq!(guess_model_from_name("Clip Pro").map(|m| m.base), Some("B189"));
        assert_eq!(guess_model_from_name("NTAPP"), None);
        assert_eq!(guess_model_from_name(""), None);
    }
}
