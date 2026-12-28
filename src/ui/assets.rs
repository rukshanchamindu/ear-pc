use std::collections::HashMap;

use egui::{ColorImage, Context, TextureHandle, TextureOptions};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PartKind {
    Left,
    Right,
    Case,
    Stereo,
}

/// Lazily decodes and caches only the PNG textures for the active device model.
#[derive(Default)]
pub struct DeviceAssets {
    cache: HashMap<(&'static str, PartKind), Option<TextureHandle>>,
}

impl DeviceAssets {
    pub fn texture(
        &mut self,
        ctx: &Context,
        model_base: &str,
        part: PartKind,
    ) -> Option<&TextureHandle> {
        let key_base = normalize_base(model_base);
        let key = (key_base, part);
        if !self.cache.contains_key(&key) {
            let bytes = lookup_png(key_base, part);
            let handle = bytes.and_then(|data| decode_png_texture(ctx, key_base, part, data));
            self.cache.insert(key, handle);
        }
        self.cache.get(&key).and_then(|opt| opt.as_ref())
    }
}

fn normalize_base(base: &str) -> &'static str {
    match base {
        "B181" => "b181",
        "B157" => "b157",
        "B155" => "b155",
        "B171" => "b171",
        "B162" | "B183" => "b162",
        "B174" => "b174",
        "B163" => "b163",
        "B164" => "b164",
        "B168" => "b168",
        "B172" | "B187" | "B195" => "b172",
        "B173" | "B201" => "b173",
        "B175" => "b175",
        "B179" | "B197" => "b179",
        "B184" => "b184",
        "B185" => "b185",
        "B186" | "B198" => "b186",
        "B189" => "b189",
        "B190" => "b190",
        "B192" => "b192",
        "B170" => "b170",
        _ => "default",
    }
}

fn lookup_png(base: &str, part: PartKind) -> Option<&'static [u8]> {
    Some(match (base, part) {
        ("b181", PartKind::Left) => include_bytes!("../../assets/devices/b181_left.png"),
        ("b181", PartKind::Right) => include_bytes!("../../assets/devices/b181_right.png"),
        ("b181", PartKind::Case) => include_bytes!("../../assets/devices/b181_case.png"),
        ("b157", PartKind::Left) => include_bytes!("../../assets/devices/b157_left.png"),
        ("b157", PartKind::Right) => include_bytes!("../../assets/devices/b157_right.png"),
        ("b157", PartKind::Case) => include_bytes!("../../assets/devices/b157_case.png"),
        ("b155", PartKind::Left) => include_bytes!("../../assets/devices/b155_left.png"),
        ("b155", PartKind::Right) => include_bytes!("../../assets/devices/b155_right.png"),
        ("b155", PartKind::Case) => include_bytes!("../../assets/devices/b155_case.png"),
        ("b171", PartKind::Left) => include_bytes!("../../assets/devices/b171_left.png"),
        ("b171", PartKind::Right) => include_bytes!("../../assets/devices/b171_right.png"),
        ("b171", PartKind::Case) => include_bytes!("../../assets/devices/b171_case.png"),
        ("b162", PartKind::Left) => include_bytes!("../../assets/devices/b162_left.png"),
        ("b162", PartKind::Right) => include_bytes!("../../assets/devices/b162_right.png"),
        ("b162", PartKind::Case) => include_bytes!("../../assets/devices/b162_case.png"),
        ("b174", PartKind::Left) => include_bytes!("../../assets/devices/b174_left.png"),
        ("b174", PartKind::Right) => include_bytes!("../../assets/devices/b174_right.png"),
        ("b174", PartKind::Case) => include_bytes!("../../assets/devices/b174_case.png"),
        ("b163", PartKind::Left) => include_bytes!("../../assets/devices/b163_left.png"),
        ("b163", PartKind::Right) => include_bytes!("../../assets/devices/b163_right.png"),
        ("b163", PartKind::Case) => include_bytes!("../../assets/devices/b163_case.png"),
        ("b164", PartKind::Stereo) => include_bytes!("../../assets/devices/b164_stereo.png"),
        ("b168", PartKind::Left) => include_bytes!("../../assets/devices/b168_left.png"),
        ("b168", PartKind::Right) => include_bytes!("../../assets/devices/b168_right.png"),
        ("b168", PartKind::Case) => include_bytes!("../../assets/devices/b168_case.png"),
        ("b172", PartKind::Left) => include_bytes!("../../assets/devices/b172_left.png"),
        ("b172", PartKind::Right) => include_bytes!("../../assets/devices/b172_right.png"),
        ("b172", PartKind::Case) => include_bytes!("../../assets/devices/b172_case.png"),
        ("b173", PartKind::Left) => include_bytes!("../../assets/devices/b173_left.png"),
        ("b173", PartKind::Right) => include_bytes!("../../assets/devices/b173_right.png"),
        ("b173", PartKind::Case) => include_bytes!("../../assets/devices/b173_case.png"),
        ("b175", PartKind::Stereo) => include_bytes!("../../assets/devices/b175_stereo.png"),
        ("b179", PartKind::Left) => include_bytes!("../../assets/devices/b179_left.png"),
        ("b179", PartKind::Right) => include_bytes!("../../assets/devices/b179_right.png"),
        ("b179", PartKind::Case) => include_bytes!("../../assets/devices/b179_case.png"),
        ("b184", PartKind::Left) => include_bytes!("../../assets/devices/b184_left.png"),
        ("b184", PartKind::Right) => include_bytes!("../../assets/devices/b184_right.png"),
        ("b184", PartKind::Case) => include_bytes!("../../assets/devices/b184_case.png"),
        ("b185", PartKind::Left) => include_bytes!("../../assets/devices/b185_left.png"),
        ("b185", PartKind::Right) => include_bytes!("../../assets/devices/b185_right.png"),
        ("b185", PartKind::Case) => include_bytes!("../../assets/devices/b185_case.png"),
        ("b186", PartKind::Left) => include_bytes!("../../assets/devices/b186_left.png"),
        ("b186", PartKind::Right) => include_bytes!("../../assets/devices/b186_right.png"),
        ("b186", PartKind::Case) => include_bytes!("../../assets/devices/b186_case.png"),
        ("b189", PartKind::Left) => include_bytes!("../../assets/devices/b189_left.png"),
        ("b189", PartKind::Right) => include_bytes!("../../assets/devices/b189_right.png"),
        ("b189", PartKind::Case) => include_bytes!("../../assets/devices/b189_case.png"),
        ("b190", PartKind::Left) => include_bytes!("../../assets/devices/b190_left.png"),
        ("b190", PartKind::Right) => include_bytes!("../../assets/devices/b190_right.png"),
        ("b190", PartKind::Case) => include_bytes!("../../assets/devices/b190_case.png"),
        ("b192", PartKind::Stereo) => include_bytes!("../../assets/devices/b192_stereo.png"),
        ("b170", PartKind::Stereo) => include_bytes!("../../assets/devices/b170_stereo.png"),
        (_, PartKind::Left) => include_bytes!("../../assets/devices/default_left.png"),
        (_, PartKind::Right) => include_bytes!("../../assets/devices/default_right.png"),
        (_, PartKind::Case) => include_bytes!("../../assets/devices/default_case.png"),
        (_, PartKind::Stereo) => include_bytes!("../../assets/devices/default_case.png"),
    })
}

fn decode_png_texture(
    ctx: &Context,
    base: &str,
    part: PartKind,
    data: &[u8],
) -> Option<TextureHandle> {
    let img = image::load_from_memory_with_format(data, image::ImageFormat::Png).ok()?;
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let color_img = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    let name = format!("device_{base}_{part:?}");
    Some(ctx.load_texture(name, color_img, TextureOptions::LINEAR))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::MODELS;

    const PNG_SIG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

    #[test]
    fn test_every_model_has_valid_embedded_pngs() {
        for model in MODELS {
            let base = normalize_base(model.base);
            let parts: &[PartKind] = if matches!(model.base, "B164" | "B170" | "B175" | "B192") {
                &[PartKind::Stereo]
            } else {
                &[PartKind::Left, PartKind::Right, PartKind::Case]
            };
            for &part in parts {
                let bytes = lookup_png(base, part)
                    .unwrap_or_else(|| panic!("missing asset for {} ({part:?})", model.base));
                assert!(
                    bytes.starts_with(PNG_SIG),
                    "invalid PNG signature for {} ({part:?})",
                    model.base
                );
            }
        }
    }

    #[test]
    fn test_normalize_base_aliases_and_fallback() {
        assert_eq!(normalize_base("B195"), "b172");
        assert_eq!(normalize_base("B197"), "b179");
        assert_eq!(normalize_base("B183"), "b162");
        assert_eq!(normalize_base("B187"), "b172");
        assert_eq!(normalize_base("B198"), "b186");
        assert_eq!(normalize_base("B201"), "b173");
        assert_eq!(normalize_base("UNKNOWN"), "default");
        for part in [PartKind::Left, PartKind::Right, PartKind::Case, PartKind::Stereo] {
            let bytes = lookup_png("default", part).expect("missing default fallback PNG");
            assert!(bytes.starts_with(PNG_SIG));
        }
    }
}
