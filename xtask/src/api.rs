//! `check-api <sdk dir>`: the committed bindings and the API match `dxfg-api.json`, the description of the SDK API in
//! an unpacked SDK archive, as they must after an SDK bump:
//!
//! - the SDK version and the advanced revision of the description are those of the bindings and the crates;
//! - every function of the description is bound with its number of parameters, except the deprecated ones, which
//!   `gen-bindings` leaves out; every bound SDK function is described;
//! - every macro of the description is bound, with its value when the description gives an integer; a described
//!   function, type or macro is experimental in the bindings exactly when it is in the description;
//! - the optional features of the description are the `DXFG_V4_FEATURE_` macros and the names of `system::feature`;
//! - no Rust source names a deprecated function, except its `#[deprecated]` declaration in
//!   `dxfeed-graal-sys/src/lib.rs`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use serde_json::Value;

/// The file of the SDK archive that describes its API.
pub const API_FILE: &str = "dxfg-api.json";

/// The file whose `#[deprecated]` declarations may name deprecated SDK functions.
const SYS_LIB: &str = "dxfeed-graal-sys/src/lib.rs";

pub fn check_api(sdk_dir: &Path) -> Result<String, String> {
    let root = crate::workspace_root();
    let read = crate::read_file;
    let api = Api::parse(&read(&sdk_dir.join(API_FILE))?)?;
    let bindings = Bindings::parse(&read(&root.join("dxfeed-graal-sys/src/bindings.rs"))?);
    let crate_versions = [
        ("xtask", crate::SDK_VERSION.to_owned()),
        (SYS_LIB, rust_str_const(&read(&root.join(SYS_LIB))?, "SDK_VERSION")?),
    ];
    let features = system_features(&read(&root.join("dxfeed-graal/src/system.rs"))?)?;
    let mut errors = check(&api, &bindings, &crate_versions, &features);
    let deprecated: Vec<&str> = api.deprecated().collect();
    for file in rust_sources()? {
        let text = read(&root.join(&file))?;
        errors.extend(check_source(&file, &text, &deprecated));
    }
    if errors.is_empty() {
        Ok(format!(
            "the bindings match {API_FILE} of SDK {}: {} functions ({} deprecated, not bound), {} macros, {} features",
            api.sdk_version,
            api.functions.len(),
            deprecated.len(),
            api.macros.len(),
            api.features.len()
        ))
    } else {
        Err(errors.join("\n"))
    }
}

/// The names of the deprecated functions in a description, which `gen-bindings` leaves out.
pub fn deprecated_functions(text: &str) -> Result<Vec<String>, String> {
    Ok(Api::parse(text)?.deprecated().map(str::to_owned).collect())
}

/// The part of `dxfg-api.json` that the bindings follow: the SDK functions, types and macros of the `dxfg_v4_` API.
#[derive(Debug)]
struct Api {
    sdk_version: String,
    advanced_revision: i64,
    features: BTreeSet<String>,
    functions: Vec<Function>,
    types: Vec<Item>,
    macros: Vec<Item>,
}

#[derive(Debug)]
struct Function {
    name: String,
    experimental: bool,
    deprecated: bool,
    parameters: usize,
}

#[derive(Debug)]
struct Item {
    name: String,
    experimental: bool,
    /// The value of a macro, as C source.
    value: Option<String>,
}

impl Api {
    fn parse(text: &str) -> Result<Self, String> {
        let json: Value = serde_json::from_str(text).map_err(|error| format!("{API_FILE}: {error}"))?;
        let field = |name: &str| json.get(name).ok_or_else(|| format!("{API_FILE} has no {name}"));
        if field("schema_version")?.as_i64() != Some(1) {
            return Err(format!(
                "{API_FILE} has the schema version {}, not 1",
                field("schema_version")?
            ));
        }
        let list = |name: &str| -> Result<Vec<&Value>, String> {
            let items = field(name)?
                .as_array()
                .ok_or_else(|| format!("{API_FILE}: {name} is not a list"))?;
            Ok(items.iter().filter(|item| bound_name(&name_of(item))).collect())
        };
        let item = |value: &Value| Item {
            name: name_of(value),
            experimental: value.get("tier").and_then(Value::as_str) == Some("experimental"),
            value: value.get("value").and_then(Value::as_str).map(str::to_owned),
        };
        let functions = list("functions")?
            .into_iter()
            .map(|value| {
                let parameters = value.get("parameters").and_then(Value::as_array).map(Vec::len);
                Ok(Function {
                    name: name_of(value),
                    experimental: item(value).experimental,
                    deprecated: value.get("deprecated").is_some_and(|value| !value.is_null()),
                    parameters: parameters
                        .ok_or_else(|| format!("{API_FILE}: {} has no parameters", name_of(value)))?,
                })
            })
            .collect::<Result<_, String>>()?;
        Ok(Api {
            sdk_version: field("sdk_version")?.as_str().unwrap_or_default().to_owned(),
            advanced_revision: field("advanced_revision")?.as_i64().unwrap_or(-1),
            features: field("features")?
                .as_array()
                .map(|features| features.iter().filter_map(Value::as_str).map(str::to_owned).collect())
                .unwrap_or_default(),
            functions,
            types: list("types")?.into_iter().map(item).collect(),
            macros: list("macros")?.into_iter().map(item).collect(),
        })
    }

    fn deprecated(&self) -> impl Iterator<Item = &str> {
        self.functions
            .iter()
            .filter(|function| function.deprecated)
            .map(|function| function.name.as_str())
    }
}

fn name_of(value: &Value) -> String {
    value.get("name").and_then(Value::as_str).unwrap_or_default().to_owned()
}

/// Whether bindgen binds an SDK item of this name (`gen-bindings` allows `dxfg_v4_`, `graal_` and `DXFG_`).
fn bound_name(name: &str) -> bool {
    name.starts_with("dxfg_v4_") || name.starts_with("graal_") || name.starts_with("DXFG_")
}

/// The items of the bindings: whether their documentation has `@experimental`, the number of parameters of a function
/// and the value of a constant.
#[derive(Debug, Default)]
struct Bindings {
    items: BTreeMap<String, Bound>,
}

#[derive(Debug, Default)]
struct Bound {
    experimental: bool,
    parameters: Option<usize>,
    value: Option<String>,
}

impl Bindings {
    /// Reads the bindings as bindgen writes them: one `#[doc]` line before an item, perhaps with other attributes
    /// between them, and a function's parameters on its line or on the lines after it.
    fn parse(text: &str) -> Self {
        const KINDS: [&str; 7] = ["fn ", "struct ", "union ", "enum ", "type ", "const ", "static "];
        let mut bindings = Bindings::default();
        let mut experimental = false;
        let mut offset = 0;
        for raw in text.split_inclusive('\n') {
            let start = offset;
            offset += raw.len();
            let line = raw.trim_start();
            let line_start = start + raw.len() - line.len();
            if line.starts_with("#[doc = ") {
                experimental |= line.contains("@experimental");
                continue;
            }
            let Some(rest) = line.strip_prefix("pub ") else {
                continue;
            };
            let found = KINDS.iter().find_map(|kind| Some((*kind, rest.strip_prefix(kind)?)));
            if let Some((kind, rest)) = found {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if !name.is_empty() {
                    let after = &text[line_start + line.len() - rest.len() + name.len()..];
                    let bound = Bound {
                        experimental,
                        parameters: (kind == "fn ").then(|| parameter_count(after)).flatten(),
                        value: (kind == "const ").then(|| const_value(after)).flatten(),
                    };
                    bindings.items.insert(name, bound);
                }
            }
            experimental = false;
        }
        bindings
    }

    fn functions(&self) -> impl Iterator<Item = &str> {
        self.items
            .iter()
            .filter(|(_, bound)| bound.parameters.is_some())
            .map(|(name, _)| name.as_str())
    }
}

/// The number of parameters of the function whose parameter list starts `text`: the top-level commas between the
/// parentheses, with a trailing comma and the parameters of function pointer types not counted.
fn parameter_count(text: &str) -> Option<usize> {
    let text = text.strip_prefix('(')?;
    let mut depth = 0usize;
    let mut count = 0;
    let mut current = false;
    let mut previous = ' ';
    for c in text.chars() {
        match c {
            '(' | '<' | '[' => depth += 1,
            '>' if previous == '-' => {}
            ')' | '>' | ']' if depth > 0 => depth -= 1,
            ')' => return Some(count + usize::from(current)),
            ',' if depth == 0 => {
                count += usize::from(current);
                current = false;
            }
            c if !c.is_whitespace() => current = true,
            _ => {}
        }
        previous = c;
    }
    None
}

/// The value of the constant whose type starts `text` (`: TYPE = VALUE;`).
fn const_value(text: &str) -> Option<String> {
    let (_, value) = text.split_once(" = ")?;
    Some(value.split_once(';')?.0.trim().to_owned())
}

fn check(
    api: &Api,
    bindings: &Bindings,
    crate_versions: &[(&str, String)],
    features: &BTreeSet<String>,
) -> Vec<String> {
    let mut errors = Vec::new();
    for (owner, version) in crate_versions {
        if *version != api.sdk_version {
            errors.push(format!(
                "{owner} has the SDK version {version}, but {API_FILE} is of {}",
                api.sdk_version
            ));
        }
    }
    let revision = bindings
        .items
        .get("DXFG_V4_ADVANCED_REVISION")
        .and_then(|bound| bound.value.as_deref());
    if revision != Some(api.advanced_revision.to_string().as_str()) {
        errors.push(format!(
            "the bindings have the advanced revision {}, but {API_FILE} has {}",
            revision.unwrap_or("none"),
            api.advanced_revision
        ));
    }
    let described: BTreeSet<&str> = api.functions.iter().map(|function| function.name.as_str()).collect();
    for function in &api.functions {
        let bound = bindings.items.get(&function.name);
        match (bound.and_then(|bound| bound.parameters), function.deprecated) {
            (Some(_), true) => errors.push(format!("{} is deprecated, but bound", function.name)),
            (None, false) => errors.push(format!("{} is not bound", function.name)),
            (Some(count), false) if count != function.parameters => errors.push(format!(
                "{} has {count} parameters in the bindings, but {} in {API_FILE}",
                function.name, function.parameters
            )),
            _ => {}
        }
    }
    for name in bindings
        .functions()
        .filter(|name| !name.starts_with("graal_") && !described.contains(name))
    {
        errors.push(format!("{name} is bound, but not in {API_FILE}"));
    }
    for item in &api.macros {
        let Some(bound) = bindings.items.get(&item.name) else {
            errors.push(format!("the macro {} is not bound", item.name));
            continue;
        };
        let value = bound.value.as_deref();
        if let Some(expected) = item.value.as_deref().and_then(c_integer)
            && value.and_then(|value| value.parse::<i64>().ok()) != Some(expected)
        {
            errors.push(format!(
                "the macro {} is {} in the bindings, but {expected} in {API_FILE}",
                item.name,
                value.unwrap_or("none")
            ));
        }
    }
    let items = api
        .functions
        .iter()
        .map(|function| (&function.name, function.experimental));
    let items = items.chain(
        api.types
            .iter()
            .chain(&api.macros)
            .map(|item| (&item.name, item.experimental)),
    );
    for (name, experimental) in items {
        if let Some(bound) = bindings.items.get(name)
            && bound.experimental != experimental
        {
            let tier = |experimental| if experimental { "experimental" } else { "stable" };
            errors.push(format!(
                "{name} is {} in the bindings, but {} in {API_FILE}",
                tier(bound.experimental),
                tier(experimental)
            ));
        }
    }
    let bound_features: BTreeSet<String> = bindings
        .items
        .iter()
        .filter(|(name, _)| name.starts_with("DXFG_V4_FEATURE_"))
        .filter_map(|(_, bound)| {
            Some(
                bound
                    .value
                    .as_deref()?
                    .strip_prefix("b\"")?
                    .strip_suffix("\\0\"")?
                    .to_owned(),
            )
        })
        .collect();
    for (owner, names) in [("the bindings", &bound_features), ("system::feature", features)] {
        let missing: Vec<&String> = api.features.difference(names).collect();
        let unknown: Vec<&String> = names.difference(&api.features).collect();
        if !missing.is_empty() || !unknown.is_empty() {
            errors.push(format!(
                "{owner} lack the features {missing:?} of {API_FILE} and have the features {unknown:?} it has not"
            ));
        }
    }
    errors
}

/// The integer of a C macro value such as `((int32_t)-1)`, or `None` for another value.
fn c_integer(value: &str) -> Option<i64> {
    value
        .trim_end_matches(')')
        .rsplit(['(', ')'])
        .next()?
        .trim()
        .parse()
        .ok()
}

/// The errors of a Rust source that names a deprecated function outside a comment, other than in its `#[deprecated]`
/// declaration in `dxfeed-graal-sys/src/lib.rs`.
fn check_source(file: &str, text: &str, deprecated: &[&str]) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut errors = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if line.trim_start().starts_with("//") {
            continue;
        }
        for name in deprecated.iter().filter(|name| contains_word(line, name)) {
            let declaration = file == SYS_LIB
                && line.trim_start().starts_with(&format!("pub fn {name}("))
                && lines[..index]
                    .iter()
                    .rev()
                    .take(3)
                    .any(|line| line.trim_start().starts_with("#[deprecated"));
            if !declaration {
                errors.push(format!("{file}:{}: names the deprecated {name}", index + 1));
            }
        }
    }
    errors
}

fn contains_word(line: &str, word: &str) -> bool {
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    line.match_indices(word).any(|(start, _)| {
        !line[..start].chars().next_back().is_some_and(is_word)
            && !line[start + word.len()..].chars().next().is_some_and(is_word)
    })
}

/// The value of `pub const NAME: &str = "VALUE";` in a Rust source.
fn rust_str_const(text: &str, name: &str) -> Result<String, String> {
    let prefix = format!("pub const {name}: &str = \"");
    text.lines()
        .find_map(|line| line.trim_start().strip_prefix(&prefix)?.strip_suffix("\";"))
        .map(str::to_owned)
        .ok_or_else(|| format!("no {name} in {SYS_LIB}"))
}

/// The names of `system::feature`: its `pub const X: &str = "name";` lines.
fn system_features(text: &str) -> Result<BTreeSet<String>, String> {
    let start = text
        .find("pub mod feature {")
        .ok_or("no `pub mod feature` in dxfeed-graal/src/system.rs")?;
    let body = &text[start..];
    let body = &body[..body.find("\n}").unwrap_or(body.len())];
    Ok(body
        .lines()
        .filter_map(|line| {
            let rest = line.trim_start().strip_prefix("pub const ")?;
            Some(rest.split_once(": &str = \"")?.1.strip_suffix("\";")?.to_owned())
        })
        .collect())
}

/// The Rust sources of the workspace that git tracks or would track, without the generated bindings.
fn rust_sources() -> Result<Vec<String>, String> {
    let output = Command::new("git")
        .args(["ls-files", "--cached", "--others", "--exclude-standard", "--", "*.rs"])
        .current_dir(crate::workspace_root())
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git ls-files failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|file| *file != "dxfeed-graal-sys/src/bindings.rs")
        .map(str::to_owned)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const API: &str = r#"{
        "schema_version": 1, "sdk_version": "1.2.3", "advanced_revision": 2, "features": ["alpha"],
        "headers": [],
        "functions": [
            {"name": "dxfg_v4_a", "tier": "stable", "deprecated": null, "parameters": [{"name": "thread"}]},
            {"name": "dxfg_v4_b", "tier": "experimental", "deprecated": null,
             "parameters": [{"name": "thread"}, {"name": "callback"}, {"name": "out"}]},
            {"name": "dxfg_v4_old", "tier": "stable", "deprecated": {"message": "use a"}, "parameters": []},
            {"name": "dxfg_legacy", "tier": "stable", "deprecated": null, "parameters": []}
        ],
        "types": [{"name": "dxfg_v4_t", "tier": "experimental"}],
        "macros": [{"name": "DXFG_V4_ADVANCED_REVISION", "tier": "stable", "value": "2"},
                   {"name": "DXFG_V4_FEATURE_ALPHA", "tier": "stable", "value": "\"alpha\""},
                   {"name": "DXFG_FAIL", "tier": "stable", "value": "((int32_t)-1)"}]
    }"#;

    const BINDINGS: &str = r#"pub const DXFG_V4_ADVANCED_REVISION: u32 = 2;
pub const DXFG_FAIL: i32 = -1;
#[doc = " @brief Alpha."]
pub const DXFG_V4_FEATURE_ALPHA: &[u8; 6] = b"alpha\0";
#[doc = " @experimental"]
#[repr(C)]
pub struct dxfg_v4_t {
    pub field: i32,
}
unsafe extern "C" {
    pub fn graal_create_isolate(params: *mut i32, isolate: *mut i32, thread: *mut i32) -> i32;
}
unsafe extern "C" {
    #[doc = " @brief A."]
    pub fn dxfg_v4_a(thread: *mut graal_isolatethread_t) -> i32;
}
unsafe extern "C" {
    #[doc = " @brief B.\n @experimental"]
    pub fn dxfg_v4_b(
        thread: *mut graal_isolatethread_t,
        callback: Option<unsafe extern "C" fn(thread: *mut graal_isolatethread_t, data: *mut [u8; 4]) -> i32>,
        out: *mut *mut dxfg_v4_t,
    ) -> i32;
}
"#;

    fn errors(api: &str, bindings: &str) -> Vec<String> {
        let features = BTreeSet::from(["alpha".to_owned()]);
        check(
            &Api::parse(api).unwrap(),
            &Bindings::parse(bindings),
            &[("crate", "1.2.3".to_owned())],
            &features,
        )
    }

    #[test]
    fn matching_bindings_pass() {
        assert_eq!(errors(API, BINDINGS), Vec::<String>::new());
        let bindings = Bindings::parse(BINDINGS);
        assert_eq!(bindings.items["dxfg_v4_b"].parameters, Some(3));
        assert_eq!(bindings.items["graal_create_isolate"].parameters, Some(3));
        assert!(bindings.items["dxfg_v4_t"].experimental && !bindings.items["dxfg_v4_a"].experimental);
    }

    #[test]
    fn a_planted_mismatch_fails() {
        let cases = [
            (
                "dxfg_v4_a(thread: *mut graal_isolatethread_t)",
                "dxfg_v4_a(thread: *mut graal_isolatethread_t, x: i32)",
                "dxfg_v4_a has 2 parameters in the bindings, but 1",
            ),
            ("pub fn dxfg_v4_a(", "pub fn dxfg_v4_c(", "dxfg_v4_a is not bound"),
            (
                "pub fn dxfg_v4_a(",
                "pub fn dxfg_v4_c(",
                "dxfg_v4_c is bound, but not in",
            ),
            (
                "\" @brief B.\\n @experimental\"",
                "\" @brief B.\"",
                "dxfg_v4_b is stable in the bindings, but experimental",
            ),
            ("#[doc = \" @experimental\"]", "", "dxfg_v4_t is stable in the bindings"),
            (
                "REVISION: u32 = 2;",
                "REVISION: u32 = 3;",
                "the advanced revision 3, but dxfg-api.json has 2",
            ),
            (
                "b\"alpha\\0\"",
                "b\"beta\\0\"",
                "the bindings lack the features [\"alpha\"] of dxfg-api.json and have the features [\"beta\"]",
            ),
            (
                "DXFG_FAIL: i32 = -1;",
                "DXFG_FAIL: i32 = 1;",
                "the macro DXFG_FAIL is 1 in the bindings, but -1 in",
            ),
            (
                "pub const DXFG_V4_FEATURE_ALPHA",
                "pub const DXFG_V4_FEATURE_X",
                "the macro DXFG_V4_FEATURE_ALPHA is not bound",
            ),
            (
                "unsafe extern \"C\" {\n    #[doc = \" @brief A.\"]",
                "unsafe extern \"C\" {\n    pub fn dxfg_v4_old() -> i32;\n}\nunsafe extern \"C\" {\n    #[doc = \" @brief A.\"]",
                "dxfg_v4_old is deprecated, but bound",
            ),
        ];
        for (from, to, expected) in cases {
            assert_eq!(BINDINGS.matches(from).count(), 1, "{from}");
            let errors = errors(API, &BINDINGS.replace(from, to));
            assert!(
                errors.iter().any(|error| error.contains(expected)),
                "{expected}: {errors:?}"
            );
        }
        let errors = errors(&API.replace("\"1.2.3\"", "\"1.2.4\""), BINDINGS);
        assert!(
            errors
                .iter()
                .any(|error| error.contains("crate has the SDK version 1.2.3, but")),
            "{errors:?}"
        );
        let features = BTreeSet::from(["alpha".to_owned(), "beta".to_owned()]);
        let errors = check(&Api::parse(API).unwrap(), &Bindings::parse(BINDINGS), &[], &features);
        assert!(
            errors.iter().any(|error| error
                .starts_with("system::feature lack the features [] of dxfg-api.json and have the features [\"beta\"]")),
            "{errors:?}"
        );
    }

    #[test]
    fn deprecated_functions_are_listed_for_gen_bindings() {
        assert_eq!(deprecated_functions(API).unwrap(), ["dxfg_v4_old"]);
        assert!(Api::parse(&API.replace("\"schema_version\": 1", "\"schema_version\": 2")).is_err());
    }

    #[test]
    fn a_deprecated_function_may_be_named_only_in_its_declaration() {
        let declaration = "unsafe extern \"C\" {\n    #[deprecated(note = \"use a\")]\n    pub fn dxfg_v4_old(\n";
        assert!(check_source(SYS_LIB, declaration, &["dxfg_v4_old"]).is_empty());
        let undeprecated = declaration.replace("#[deprecated(note = \"use a\")]", "#[doc = \"old\"]");
        assert_eq!(
            check_source(SYS_LIB, &undeprecated, &["dxfg_v4_old"]),
            [format!("{SYS_LIB}:3: names the deprecated dxfg_v4_old")]
        );
        let call = "fn f() {\n    // dxfg_v4_old is gone\n    unsafe { sys::dxfg_v4_old(t) };\n    sys::dxfg_v4_older(t);\n}\n";
        assert_eq!(
            check_source("a.rs", call, &["dxfg_v4_old"]),
            ["a.rs:3: names the deprecated dxfg_v4_old"]
        );
    }

    #[test]
    fn the_features_of_the_system_module_are_read() {
        let text = "pub mod feature {\n    /// A.\n    pub const A: &str = \"alpha\";\n    pub const B: &str = \"beta\";\n}\npub const C: &str = \"x\";\n";
        assert_eq!(
            system_features(text).unwrap(),
            BTreeSet::from(["alpha".to_owned(), "beta".to_owned()])
        );
    }
}
