//! Path resolution, color/value parsing, rlimit tuning, and child-process helpers.

use std::{
    fs,
    path::{Path, PathBuf},
};

use super::types::ColorRgba;

const MAX_SYMLINK_DEPTH: usize = 40;

/// Expands a leading `~` or `~/` to `$HOME`.
#[must_use]
pub fn expand_tilde(raw: &str) -> PathBuf {
    if raw == "~" {
        return std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(raw));
    }
    if let Some(rest) = raw.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME")
    {
        return PathBuf::from(home).join(rest);
    }
    PathBuf::from(raw)
}

/// Resolves relative paths against `base_dir` and follows symlinks up to 40 hops (Nix/HM friendly).
#[must_use]
pub fn resolve_config_path(base_dir: Option<&Path>, raw: &str) -> PathBuf {
    let expanded = expand_tilde(raw.trim());
    let joined = if expanded.is_relative()
        && let Some(dir) = base_dir
    {
        dir.join(expanded)
    } else {
        expanded
    };

    let mut current = joined;
    for _ in 0..MAX_SYMLINK_DEPTH {
        let Ok(meta) = fs::symlink_metadata(&current) else {
            break;
        };
        if !meta.file_type().is_symlink() {
            break;
        }
        let Ok(target) = fs::read_link(&current) else {
            break;
        };
        current = if target.is_relative() {
            current
                .parent()
                .map_or(target.clone(), |parent| parent.join(&target))
        } else {
            target
        };
    }
    current
}

/// Parses Mango color literals (`0xRRGGBBAA`, `0xRRGGBB`, `#RRGGBBAA`, `#RRGGBB`, `rgba(...)`, `rgb(...)`).
pub fn parse_color(raw: &str) -> Option<ColorRgba> {
    let s = raw.trim();
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        return parse_hex_digits(hex);
    }
    if let Some(hex) = s.strip_prefix('#') {
        return parse_hex_digits(hex);
    }
    if let Some(inner) = s.strip_prefix("rgba(").and_then(|v| v.strip_suffix(')')) {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() != 4 {
            return None;
        }
        let r = parse_rgb_channel(parts[0])?;
        let g = parse_rgb_channel(parts[1])?;
        let b = parse_rgb_channel(parts[2])?;
        let a_raw = parse_finite_f32(parts[3])?;
        let a = if a_raw > 1.0 {
            a_raw.clamp(0.0, 255.0) / 255.0
        } else {
            a_raw.clamp(0.0, 1.0)
        };
        return Some(ColorRgba::new(r, g, b, a));
    }
    if let Some(inner) = s.strip_prefix("rgb(").and_then(|v| v.strip_suffix(')')) {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() != 3 {
            return None;
        }
        let r = parse_rgb_channel(parts[0])?;
        let g = parse_rgb_channel(parts[1])?;
        let b = parse_rgb_channel(parts[2])?;
        return Some(ColorRgba::new(r, g, b, 1.0));
    }
    None
}

fn parse_finite_f32(raw: &str) -> Option<f32> {
    raw.parse::<f32>().ok().filter(|v| v.is_finite())
}

fn parse_rgb_channel(raw: &str) -> Option<f32> {
    Some(parse_finite_f32(raw)?.clamp(0.0, 255.0) / 255.0)
}

fn parse_hex_digits(hex: &str) -> Option<ColorRgba> {
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    match hex.len() {
        8 => u32::from_str_radix(hex, 16)
            .ok()
            .map(ColorRgba::from_u32_rgba),
        6 => u32::from_str_radix(hex, 16)
            .ok()
            .map(|rgb| ColorRgba::from_u32_rgba((rgb << 8) | 0xff)),
        _ => None,
    }
}

/// Parses boolean-like integers matching Mango (`true`/`false`/`yes`/`no`/`on`/`off`/integers).
pub fn parse_bool_int(raw: &str) -> Option<i32> {
    let s = raw.trim();
    if s.eq_ignore_ascii_case("true")
        || s.eq_ignore_ascii_case("yes")
        || s.eq_ignore_ascii_case("on")
    {
        return Some(1);
    }
    if s.eq_ignore_ascii_case("false")
        || s.eq_ignore_ascii_case("no")
        || s.eq_ignore_ascii_case("off")
    {
        return Some(0);
    }
    s.parse::<i32>().ok().map(|v| i32::from(v != 0))
}

const LAYOUT_MAPPINGS: &[(&str, &str)] = &[
    ("English (US)", "us"),
    ("English (UK)", "gb"),
    ("Russian", "ru"),
    ("German", "de"),
    ("French", "fr"),
    ("Spanish", "es"),
    ("Italian", "it"),
    ("Japanese", "jp"),
    ("Chinese", "cn"),
    ("Korean", "kr"),
    ("Arabic", "ar"),
    ("Hebrew", "il"),
    ("Greek", "gr"),
    ("Turkish", "tr"),
    ("Portuguese", "pt"),
    ("Portuguese (Brazil)", "br"),
    ("Swedish", "se"),
    ("Norwegian", "no"),
    ("Danish", "dk"),
    ("Finnish", "fi"),
    ("Polish", "pl"),
    ("Czech", "cz"),
    ("Hungarian", "hu"),
    ("Ukrainian", "ua"),
    ("Belarusian", "by"),
    ("Bulgarian", "bg"),
    ("Croatian", "hr"),
    ("Romanian", "ro"),
    ("Serbian", "rs"),
    ("Slovak", "sk"),
    ("Slovenian", "si"),
    ("Estonian", "ee"),
    ("Latvian", "lv"),
    ("Lithuanian", "lt"),
    ("Dutch", "nl"),
    ("Flemish", "be"),
    ("Swiss German", "ch"),
    ("French (Canada)", "ca"),
    ("French (Switzerland)", "ch-fr"),
    ("Icelandic", "is"),
    ("Maltese", "mt"),
    ("Irish", "ie"),
    ("Albanian", "al"),
    ("Macedonian", "mk"),
    ("Bosnian", "ba"),
    ("Montenegrin", "me"),
    ("Dvorak", "dv"),
    ("Colemak", "cm"),
    ("Workman", "wm"),
    ("Norman", "nm"),
    ("QGMLWY", "qg"),
    ("AZERTY", "az"),
    ("QWERTZ", "qz"),
    ("BÉPO (French ergonomic)", "bepo"),
    ("Neo", "neo"),
    ("Turkish F", "trf"),
    ("Tibetan", "bo"),
    ("Thai", "th"),
    ("Vietnamese", "vn"),
    ("Lao", "la"),
    ("Khmer", "kh"),
    ("Hindi", "in"),
    ("Persian", "ir"),
    ("Urdu", "pk"),
    ("Bangla", "bd"),
    ("Sinhala", "lk"),
    ("Nepali", "np"),
    ("Tamil", "ta"),
    ("Telugu", "te"),
    ("Kannada", "kn"),
    ("Malayalam", "ml"),
];

/// Abbreviates an XKB layout description or short code matching upstream `get_layout_abbr`.
#[must_use]
pub fn get_layout_abbr(full_name: &str) -> String {
    for &(name, abbr) in LAYOUT_MAPPINGS {
        if full_name == name {
            return abbr.to_owned();
        }
    }
    if let (Some(open), Some(close)) = (full_name.rfind('('), full_name.rfind(')'))
        && close > open + 1
    {
        let inner = &full_name[open + 1..close];
        if (1..=4).contains(&inner.len()) {
            return inner.to_ascii_lowercase();
        }
    }
    let mut out = String::with_capacity(3);
    for ch in full_name.chars() {
        if ch.is_ascii_alphabetic() {
            out.push(ch.to_ascii_lowercase());
            if out.len() == 3 {
                break;
            }
        }
    }
    if out.len() >= 2 {
        return out;
    }
    if out.len() == 1 {
        if let Some(second) = full_name.chars().nth(1) {
            out.push(second.to_ascii_lowercase());
        }
        return out;
    }
    "xx".to_owned()
}

/// Raises `RLIMIT_NOFILE` up to the hard limit and returns the previous soft limit if changed.
pub fn raise_nofile_limit() -> Option<u64> {
    let cur = rustix::process::getrlimit(rustix::process::Resource::Nofile);
    let orig = cur.current;
    if cur.maximum > cur.current {
        let raised = rustix::process::Rlimit {
            current: cur.maximum,
            maximum: cur.maximum,
        };
        if rustix::process::setrlimit(rustix::process::Resource::Nofile, raised).is_ok() {
            return orig;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    #[test]
    fn parses_mango_color_variants() {
        assert_eq!(
            parse_color("0x201b14ff").map(ColorRgba::to_u32_rgba),
            Some(0x201b_14ff)
        );
        assert_eq!(
            parse_color("#ad741fff").map(ColorRgba::to_u32_rgba),
            Some(0xad74_1fff)
        );
        assert_eq!(
            parse_color("#334455").map(ColorRgba::to_u32_rgba),
            Some(0x3344_55ff)
        );
        assert_eq!(
            parse_color("rgba(255, 0, 128, 0.5)").map(ColorRgba::to_u32_rgba),
            Some(0xff00_8080)
        );
    }

    #[test]
    fn parses_color_table_driven_valid_and_alpha_forms() {
        let cases: &[(&str, u32)] = &[
            ("0x00000000", 0x0000_0000),
            ("0X00000055", 0x0000_0055),
            ("0xAABBCCDD", 0xaabb_ccdd),
            ("0x112233", 0x1122_33ff),
            ("0X445566", 0x4455_66ff),
            ("#aAbBcCdD", 0xaabb_ccdd),
            ("#000000", 0x0000_00ff),
            ("  \t0x201b14ff\n ", 0x201b_14ff),
            ("\u{00a0}#112233\u{3000}", 0x1122_33ff),
            ("rgb(0, 128, 255)", 0x0080_ffff),
            ("rgb( 10 , 20 , 30 )", 0x0a14_1eff),
            ("rgb(-10, 300, 127.5)", 0x00ff_80ff),
            ("rgba(255, 0, 128, 0.0)", 0xff00_8000),
            ("rgba(255, 0, 128, 0.5)", 0xff00_8080),
            ("rgba(255, 0, 128, 1.0)", 0xff00_80ff),
            ("rgba(255, 0, 128, 128)", 0xff00_8080),
            ("rgba(255, 0, 128, 255)", 0xff00_80ff),
            ("rgba(255, 0, 128, 300)", 0xff00_80ff),
            ("rgba(255, 0, 128, -0.5)", 0xff00_8000),
        ];

        for &(input, expected) in cases {
            let parsed = parse_color(input);
            assert_eq!(
                parsed.map(ColorRgba::to_u32_rgba),
                Some(expected),
                "expected {input:?} to parse as {expected:#010x}"
            );
            let c = parsed.unwrap();
            assert!(
                c.to_premultiplied().iter().all(|n| n.is_finite()),
                "expected finite channels for {input:?}"
            );
        }
    }

    #[test]
    fn rejects_malformed_and_unicode_boundary_color_inputs() {
        let invalid_cases = [
            "",
            "   ",
            "0x",
            "0X",
            "#",
            "112233ff",
            "0x123",
            "#123",
            "#1234",
            "0x12345",
            "#1234567",
            "0x123456789",
            "0x+1234567",
            "#+1234567",
            "0x+12345",
            "#+12345",
            "0x-123456",
            "#-123456",
            "0xGGGGGG",
            "#12345z",
            "#ééé",
            "0x112233é",
            "#🦀🦀",
            "rgb()",
            "rgb(1, 2)",
            "rgb(1, 2, 3, 4)",
            "rgb(1, 2, )",
            "rgb(a, b, c)",
            "rgb(NaN, 0, 0)",
            "rgb(inf, 0, 0)",
            "rgb(-inf, 0, 0)",
            "rgb(1, 2, 🦀)",
            "rgba(1, 2, 3)",
            "rgba(1, 2, 3, 4, 5)",
            "rgba(1, 2, 3, )",
            "rgba(0, 0, 0, NaN)",
            "rgba(0, 0, 0, inf)",
            "rgba(0, 0, 0, -inf)",
            "rgba(0, 0, 0, Infinity)",
            "rgba(255, 0, 128, 0.5🦀)",
        ];

        for input in invalid_cases {
            assert_eq!(
                parse_color(input),
                None,
                "expected malformed input {input:?} to be rejected"
            );
        }
    }

    #[test]
    fn abbreviates_keyboard_layout_names() {
        let cases = [
            ("English (US)", "us"),
            ("Russian", "ru"),
            ("BÉPO (French ergonomic)", "bepo"),
            ("Custom (DVK)", "dvk"),
            ("Custom (éé)", "éé"),
            ("us", "us"),
            ("a🦀b", "ab"),
            ("a🦀", "a🦀"),
            ("🦀🦀", "xx"),
            ("", "xx"),
        ];

        for (input, expected) in cases {
            assert_eq!(get_layout_abbr(input), expected, "input: {input:?}");
        }
    }

    #[test]
    fn symlink_resolution_follows_nested_targets() {
        let tmp = tempfile::tempdir().unwrap();
        let real = tmp.path().join("real.conf");
        fs::write(&real, "# ok\n").unwrap();
        let link1 = tmp.path().join("link1.conf");
        let link2 = tmp.path().join("link2.conf");
        symlink("real.conf", &link1).unwrap();
        symlink(&link1, &link2).unwrap();
        assert_eq!(resolve_config_path(None, link2.to_str().unwrap()), real);
    }
}
