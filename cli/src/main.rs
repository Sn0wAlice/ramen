//! `ramen add <component>...` copies registry components into your project.
//! After that the files are yours: the CLI never overwrites one unless told to.
//! `ramen mcp` exposes the same registry to AI agents.

mod mcp;

use std::{fs, io, path::Path, process::ExitCode};

pub struct Component {
    pub name: String,
    /// The struct the file defines, re-exported from `mod.rs`.
    pub ty: String,
    pub category: String,
    pub description: String,
    pub source: &'static str,
    /// The component's documentation page (Markdown).
    pub doc: &'static str,
}

macro_rules! files {
    ($($name:literal $ty:literal)*) => {
        &[$((
            $name,
            $ty,
            include_str!(concat!("../../registry/", $name, ".rs")),
            include_str!(concat!("../../docs/Component-", $ty, ".md")),
        )),*]
    };
}

// ponytail: the registry is compiled into the binary, so a component update needs a
// new CLI build. Fetch from a remote index when third-party registries are wanted.
const FILES: &[(&str, &str, &str, &str)] = files! {
    "alert" "Alert"
    "badge" "Badge"
    "button" "Button"
    "card" "Card"
    "dialog" "Dialog"
    "field" "Field"
    "input" "Input"
};
const INDEX: &str = include_str!("../../registry/registry.json");
const CSS: &str = include_str!("../../registry/ramen.css");

/// `registry.json` is the source of truth for what exists; `FILES` only attaches
/// the embedded contents. The test below keeps the two in step.
pub fn registry() -> Vec<Component> {
    let index: serde_json::Value =
        serde_json::from_str(INDEX).expect("registry.json is valid JSON");
    let items = index["items"].as_array().expect("registry.json has items");
    items
        .iter()
        .map(|item| {
            let field = |key: &str| item[key].as_str().unwrap_or_default().to_string();
            let name = field("name");
            let (_, ty, source, doc) = FILES.iter().find(|f| f.0 == name).unwrap_or_else(|| {
                panic!("registry.json lists \"{name}\" but the CLI does not embed it")
            });
            assert_eq!(field("struct"), *ty, "struct name of \"{name}\"");
            Component {
                name,
                ty: ty.to_string(),
                category: field("category"),
                description: field("description"),
                source,
                doc,
            }
        })
        .collect()
}

/// Start of a new `mod.rs`. Named items below it win over the glob, so the module
/// exposes every library component, with yours replacing the ones you copied.
const MOD_HEADER: &str = "\
// Import components from this module: you get every ramen component, and the
// ones you copied here with `ramen add` replace the library versions.
#![allow(dead_code, unused_imports)]

pub use ramen::ui::*;

pub const CSS: &str = include_str!(\"ramen.css\");
";

const USAGE: &str = "\
Usage:
  ramen add [--dir <path>] [--force] <component>...
  ramen list
  ramen mcp

Commands:
  add    Copy components into your project, to customise them
  list   Show the available components
  mcp    Run the MCP server for AI agents (stdio)

Options for add:
  --dir <path>   Where components go (default: src/components)
  --force        Overwrite component files that already exist";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let registry = registry();
    let result = match args.first().map(String::as_str) {
        Some("list") => {
            for c in &registry {
                // First sentence only: the full text is for `ramen mcp` and the docs.
                let summary = c
                    .description
                    .split_inclusive(". ")
                    .next()
                    .unwrap_or_default();
                println!("{:<8} {}", c.name, summary.trim_end());
            }
            Ok(())
        }
        Some("add") => parse_add(&registry, &args[1..]).and_then(|(dir, force, names)| {
            let log = add(Path::new(&dir), force, &names).map_err(|e| format!("{dir}: {e}"))?;
            println!("{}", log.join("\n"));
            Ok(())
        }),
        Some("mcp") => mcp::serve(&registry).map_err(|e| e.to_string()),
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("{msg}");
            ExitCode::FAILURE
        }
    }
}

pub fn find<'r>(registry: &'r [Component], name: &str) -> Result<&'r Component, String> {
    registry.iter().find(|c| c.name == name).ok_or_else(|| {
        let known: Vec<_> = registry.iter().map(|c| c.name.as_str()).collect();
        format!(
            "unknown component \"{name}\". Available: {}",
            known.join(", ")
        )
    })
}

fn parse_add<'r>(
    registry: &'r [Component],
    args: &[String],
) -> Result<(String, bool, Vec<&'r Component>), String> {
    let (mut dir, mut force, mut names) = ("src/components".to_string(), false, Vec::new());
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--force" => force = true,
            "--dir" => dir = args.next().ok_or("--dir needs a path")?.clone(),
            flag if flag.starts_with('-') => {
                return Err(format!("unknown option {flag}\n\n{USAGE}"));
            }
            name => names.push(find(registry, name)?),
        }
    }
    if names.is_empty() {
        return Err(format!("name at least one component\n\n{USAGE}"));
    }
    Ok((dir, force, names))
}

/// Every name is resolved before this runs, so a typo never leaves a half-done copy.
/// Returns what was done, one line per file.
pub fn add(dir: &Path, force: bool, components: &[&Component]) -> io::Result<Vec<String>> {
    let mut log = Vec::new();
    fs::create_dir_all(dir)?;

    for c in components {
        let path = dir.join(format!("{}.rs", c.name));
        if path.exists() && !force {
            log.push(format!(
                "kept     {} (already exists, --force to overwrite)",
                path.display()
            ));
        } else {
            fs::write(&path, c.source)?;
            log.push(format!("wrote    {}", path.display()));
        }
    }

    let css = dir.join("ramen.css");
    if !css.exists() {
        fs::write(&css, CSS)?;
        log.push(format!("wrote    {}", css.display()));
    }

    let mod_path = dir.join("mod.rs");
    let is_new = !mod_path.exists();
    let mut module = if is_new {
        MOD_HEADER.to_string()
    } else {
        fs::read_to_string(&mod_path)?
    };
    let before = module.len();
    for c in components {
        let declare = format!("pub mod {};", c.name);
        if !module.contains(&declare) {
            if !module.ends_with('\n') {
                module.push('\n');
            }
            module.push_str(&format!("{declare}\npub use {}::{};\n", c.name, c.ty));
        }
    }
    if module.len() != before || is_new {
        fs::write(&mod_path, module)?;
        log.push(format!("updated  {}", mod_path.display()));
    }
    if is_new {
        let name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("components");
        log.push(format!(
            "\nNext: declare the module (`mod {name};`), import components from it \
             (`use {name}::*;`), and serve {name}::CSS at /ramen.css."
        ));
    }
    Ok(log)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_and_embedded_files_match() {
        let registry = registry();
        assert_eq!(
            registry.len(),
            FILES.len(),
            "a component is embedded but not in registry.json"
        );
        for c in &registry {
            assert!(
                c.source.contains(&format!("pub struct {}", c.ty)),
                "{}",
                c.name
            );
            assert!(c.doc.starts_with(&format!("# {}", c.ty)), "{}", c.name);
            assert!(
                !c.description.is_empty() && !c.category.is_empty(),
                "{}",
                c.name
            );
        }
    }

    #[test]
    fn add_copies_registers_and_never_clobbers() {
        let registry = registry();
        let dir = std::env::temp_dir().join(format!("ramen-cli-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let pick = |names: &[&str]| -> Vec<&Component> {
            names.iter().map(|n| find(&registry, n).unwrap()).collect()
        };

        add(&dir, false, &pick(&["button"])).unwrap();
        add(&dir, false, &pick(&["button", "dialog"])).unwrap();
        let module = fs::read_to_string(dir.join("mod.rs")).unwrap();
        assert_eq!(module.matches("pub mod button;").count(), 1, "{module}");
        assert!(
            module.contains("pub use dialog::Dialog;")
                && module.contains("CSS")
                && module.contains("pub use ramen::ui::*;"),
            "{module}"
        );
        assert!(dir.join("ramen.css").exists());

        // The user's edits survive a second `add`; --force is the explicit way out.
        fs::write(dir.join("button.rs"), "// mine").unwrap();
        fs::write(dir.join("ramen.css"), "/* mine */").unwrap();
        let log = add(&dir, false, &pick(&["button"])).unwrap();
        assert!(log[0].starts_with("kept"), "{log:?}");
        assert_eq!(
            fs::read_to_string(dir.join("button.rs")).unwrap(),
            "// mine"
        );
        add(&dir, true, &pick(&["button"])).unwrap();
        assert!(
            fs::read_to_string(dir.join("button.rs"))
                .unwrap()
                .contains("pub struct Button")
        );
        assert_eq!(
            fs::read_to_string(dir.join("ramen.css")).unwrap(),
            "/* mine */"
        );

        let unknown = find(&registry, "buton").err().unwrap();
        assert!(
            unknown.contains("unknown component") && unknown.contains("button"),
            "{unknown}"
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}
