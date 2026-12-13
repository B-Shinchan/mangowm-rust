//! Single-pass `$VAR` / `${VAR}` variable store and expander matching `src/config/variable_expand.c`.

use std::collections::HashMap;

use super::error_store::ConfigErrorStore;

/// Maximum variable name length accepted during expansion (`name_len < 128` in `variable_expand.c`).
const MAX_VAR_NAME_LEN: usize = 127;

/// Upper bound on expanded output bytes to prevent unbounded memory growth.
const MAX_EXPANDED_BYTES: usize = 16 * 1024 * 1024;

/// Config variable table populated by `var=name,value` / TOML `[var]`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConfigVarTable {
    vars: HashMap<String, String>,
}

impl ConfigVarTable {
    /// Creates an empty variable table.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Validates C identifier syntax `[A-Za-z_][A-Za-z0-9_]*`.
    #[must_use]
    pub fn is_valid_name(name: &str) -> bool {
        let mut chars = name.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        (first.is_ascii_alphabetic() || first == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
    }

    /// Inserts or replaces a variable definition.
    pub fn set(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.vars.insert(name.into(), value.into());
    }

    /// Removes all variables.
    pub fn clear(&mut self) {
        self.vars.clear();
    }

    /// Looks up a configured variable by name (does not consult process environment).
    #[must_use]
    pub fn get(&self, name: &str) -> Option<String> {
        self.vars.get(name).cloned()
    }

    /// Expands `$VAR` and `${VAR}` in a single pass matching `expand_config_variables`.
    pub fn expand(
        &self,
        input: &str,
        file: Option<&str>,
        line: usize,
        errors: &mut ConfigErrorStore,
    ) -> String {
        self.expand_with_limit(input, MAX_EXPANDED_BYTES, file, line, errors)
    }

    fn expand_with_limit(
        &self,
        input: &str,
        max_bytes: usize,
        file: Option<&str>,
        line: usize,
        errors: &mut ConfigErrorStore,
    ) -> String {
        let mut out = String::with_capacity(input.len().min(max_bytes));
        let mut rest = input;
        while !rest.is_empty() {
            // Limit braced searches to 127 bytes. A long run of unterminated
            // expressions must not scan the remaining string once per dollar.
            let (piece, consumed) = if let Some(after) = rest.strip_prefix('$') {
                let token = if let Some(braced) = after.strip_prefix('{') {
                    braced
                        .as_bytes()
                        .iter()
                        .take(MAX_VAR_NAME_LEN + 1)
                        .position(|&c| c == b'}')
                        .filter(|&len| len > 0)
                        .map(|len| (&braced[..len], len + 3))
                } else if after
                    .as_bytes()
                    .first()
                    .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
                {
                    let len = after
                        .bytes()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == b'_')
                        .count();
                    (len <= MAX_VAR_NAME_LEN).then(|| (&after[..len], len + 1))
                } else {
                    None
                };
                if let Some((name, n)) = token {
                    (self.vars.get(name).map_or(&rest[..n], String::as_str), n)
                } else {
                    ("$", 1)
                }
            } else {
                let n = rest.find('$').unwrap_or(rest.len());
                (&rest[..n], n)
            };
            if piece.len() > max_bytes - out.len() {
                errors.record_error(
                    file,
                    line,
                    Some(input),
                    "Config variable expansion exceeded maximum output size",
                );
                return input.to_owned();
            }
            out.push_str(piece);
            rest = &rest[consumed..];
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_c_identifier_names() {
        for valid in ["a", "_", "_a1", "MOD_1", "A9_z"] {
            assert!(
                ConfigVarTable::is_valid_name(valid),
                "expected '{valid}' to be valid"
            );
        }
        for invalid in ["", "1a", "a-b", "a.b", "a b", "$a", "é", "aé", "a\0b"] {
            assert!(
                !ConfigVarTable::is_valid_name(invalid),
                "expected '{invalid}' to be invalid"
            );
        }
    }

    #[test]
    fn expands_adjacent_braced_and_set_clear_variables_in_single_pass() {
        let mut vars = ConfigVarTable::new();
        vars.set("mod", "SUPER");
        vars.set("a", "foo");
        vars.set("b", "bar");
        vars.set("a_b", "joined");
        vars.set("combo", "${mod}+SHIFT");
        vars.set("empty", "");
        let mut errors = ConfigErrorStore::new();

        assert_eq!(vars.expand("$a$b", None, 1, &mut errors), "foobar");
        assert_eq!(vars.expand("${a}${b}", None, 1, &mut errors), "foobar");
        assert_eq!(vars.expand("${a}b", None, 1, &mut errors), "foob");
        assert_eq!(vars.expand("$a_b", None, 1, &mut errors), "joined");
        assert_eq!(vars.expand("${a}_b", None, 1, &mut errors), "foo_b");
        assert_eq!(
            vars.expand("pre$a:${b}:post", None, 1, &mut errors),
            "prefoo:bar:post"
        );
        assert_eq!(vars.expand("x${empty}y", None, 1, &mut errors), "xy");
        // Single-pass C behavior: stored values are not recursively re-expanded.
        assert_eq!(
            vars.expand("$combo,Return", None, 1, &mut errors),
            "${mod}+SHIFT,Return"
        );

        vars.set("a", "baz");
        assert_eq!(vars.expand("$a", None, 2, &mut errors), "baz");
        vars.clear();
        assert_eq!(vars.get("a"), None);
        assert_eq!(vars.expand("$a", None, 3, &mut errors), "$a");
        assert!(!errors.has_errors());
    }

    #[test]
    fn preserves_backslashes_and_undefined_names_without_env_fallback() {
        let mut vars = ConfigVarTable::new();
        vars.set("mod", "SUPER");
        let mut errors = ConfigErrorStore::new();

        // variable_expand.c has no \$ escape handling; backslash stays literal.
        assert_eq!(
            vars.expand("\\$mod,\\${mod},\\\\$mod,\\$undef", None, 1, &mut errors),
            "\\SUPER,\\SUPER,\\\\SUPER,\\$undef"
        );
        assert_eq!(
            vars.expand("$UNDEF,${UNDEF}", None, 2, &mut errors),
            "$UNDEF,${UNDEF}"
        );

        // Process environment variables must not be expanded unless defined in ConfigVarTable.
        if let Some((env_key, _)) = std::env::vars().find(|(k, _)| ConfigVarTable::is_valid_name(k))
        {
            assert_eq!(vars.get(&env_key), None);
            let expr = format!("${env_key},${{{env_key}}}");
            assert_eq!(vars.expand(&expr, None, 3, &mut errors), expr);
        }
        assert!(!errors.has_errors());
    }

    #[test]
    fn handles_invalid_syntax_and_non_identifier_braces_like_c() {
        let mut vars = ConfigVarTable::new();
        vars.set("bar", "X");
        let mut errors = ConfigErrorStore::new();

        assert_eq!(vars.expand("", None, 1, &mut errors), "");
        assert_eq!(vars.expand("$", None, 1, &mut errors), "$");
        assert_eq!(vars.expand("^foot$", None, 1, &mut errors), "^foot$");
        assert_eq!(
            vars.expand("$1,$1bar,$-,$ bar", None, 1, &mut errors),
            "$1,$1bar,$-,$ bar"
        );
        assert_eq!(vars.expand("$$bar", None, 1, &mut errors), "$X");
        assert_eq!(vars.expand("${}", None, 1, &mut errors), "${}");
        assert_eq!(vars.expand("${123}", None, 1, &mut errors), "${123}");
        assert_eq!(vars.expand("${a-b}", None, 1, &mut errors), "${a-b}");
        // C consumes ${...} up to '}' when 0 < len < 128 without backtracking into inner '$'.
        assert_eq!(
            vars.expand("${foo$bar}", None, 1, &mut errors),
            "${foo$bar}"
        );
        assert_eq!(
            vars.expand("${foo${bar}}", None, 1, &mut errors),
            "${foo${bar}}"
        );
        // Unclosed '${' falls back to literal '$' and continues scanning.
        assert_eq!(vars.expand("${bar", None, 1, &mut errors), "${bar");
        assert_eq!(vars.expand("${$bar", None, 1, &mut errors), "${X");
        assert!(!errors.has_errors());
    }

    #[test]
    fn handles_self_and_mutual_references_without_cycles_or_errors() {
        let mut vars = ConfigVarTable::new();
        vars.set("self_ref", "$self_ref");
        vars.set("wrapped", "pre_${wrapped}_post");
        vars.set("a", "$b");
        vars.set("b", "$a");
        let mut errors = ConfigErrorStore::new();

        assert_eq!(vars.expand("$self_ref", None, 1, &mut errors), "$self_ref");
        assert_eq!(
            vars.expand("$wrapped", None, 2, &mut errors),
            "pre_${wrapped}_post"
        );
        assert_eq!(vars.expand("$a", Some("test.conf"), 3, &mut errors), "$b");
        assert_eq!(vars.expand("$b", Some("test.conf"), 4, &mut errors), "$a");
        assert!(!errors.has_errors());
    }

    #[test]
    fn enforces_name_length_and_output_bounds_with_safe_unicode() {
        let mut vars = ConfigVarTable::new();
        let name_127 = "a".repeat(MAX_VAR_NAME_LEN);
        let name_128 = "a".repeat(MAX_VAR_NAME_LEN + 1);
        vars.set(name_127.clone(), "ok");
        vars.set(name_128.clone(), "too_long");
        vars.set("x", "Z");
        vars.set("uni", "🦀✨");
        let mut errors = ConfigErrorStore::new();

        assert_eq!(
            vars.expand(&format!("${name_127}"), None, 1, &mut errors),
            "ok"
        );
        assert_eq!(
            vars.expand(&format!("${{{name_127}}}"), None, 1, &mut errors),
            "ok"
        );
        assert_eq!(
            vars.expand(&format!("${name_128}"), None, 2, &mut errors),
            format!("${name_128}")
        );
        assert_eq!(
            vars.expand(&format!("${{{name_128}}}"), None, 2, &mut errors),
            format!("${{{name_128}}}")
        );

        // 127-byte braced content is consumed verbatim; 128-byte falls back to '$' scan.
        let inner_127 = format!("${{{}$x}}", "a".repeat(125));
        assert_eq!(vars.expand(&inner_127, None, 3, &mut errors), inner_127);
        let inner_128 = format!("${{{}$x}}", "a".repeat(126));
        assert_eq!(
            vars.expand(&inner_128, None, 4, &mut errors),
            format!("${{{}Z}}", "a".repeat(126))
        );

        // Multi-byte UTF-8 around and inside tokens never panics or slices mid-codepoint.
        assert_eq!(
            vars.expand("α_${x}_🦀_${uni}_日本語", None, 5, &mut errors),
            "α_Z_🦀_🦀✨_日本語"
        );
        assert_eq!(
            vars.expand("$é,$xé,${é},${🦀}", None, 6, &mut errors),
            "$é,Zé,${é},${🦀}"
        );
        let utf8_128 = format!("${{{}}}", "🦀".repeat(32));
        assert_eq!(vars.expand(&utf8_128, None, 7, &mut errors), utf8_128);
        assert!(!errors.has_errors());

        // Output size bound records a diagnostic and returns the raw input safely.
        vars.set("chunk", "12345");
        assert_eq!(vars.expand("$x_", None, 8, &mut errors), "$x_");
        assert_eq!(
            vars.expand_with_limit("$chunk!", 5, None, 8, &mut errors),
            "$chunk!"
        );
        let bounded =
            vars.expand_with_limit("$chunk$chunk", 8, Some("bounds.conf"), 9, &mut errors);
        assert_eq!(bounded, "$chunk$chunk");
        assert!(errors.has_errors());
        assert!(errors.format_detailed_report().contains("bounds.conf:9"));
    }
}
