//
// Project: da-skills
// File:    skills.rs
//
// Description:
// Checks that every skill file carries the frontmatter and the pipeline wiring Claude Code expects.
//
// Author:
// Jan Alexandr Kopřiva
// jan.alexandr.kopriva@gmail.com
//
// License: AGPL-3.0-or-later
//

//! A skill with broken frontmatter is not loaded and not reported, so nothing
//! tells you it is missing until the pipeline silently skips a step.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const ENTRY: &str = "da-pipeline";

// The order the pipeline runs in. The entry point sits outside it, holding the map and the shared standard.
const PIPELINE: &[&str] = &[
    "da-review",
    "da-context",
    "da-inventory",
    "da-approach",
    "da-consolidation",
    "da-reference-data",
    "da-core-model",
    "da-integration",
    "da-mart",
    "da-governance",
    "da-handover",
];

// Data Vault branch: entered from da-core-model when da-approach chose Data Vault. The da-dv-* skills
// are adapted from Scalefree's datavault4dbt-agent-skills (Apache 2.0, see NOTICE).
const BRANCH: &[&str] = &[
    "da-data-vault",
    "da-dv-config",
    "da-dv-build",
    "da-dv-test",
    "da-dv-troubleshoot",
    "da-dv-rehash",
];

struct Skill {
    name: String,
    text: String,
}

fn skills_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("skills")
}

fn skills() -> Vec<Skill> {
    let mut found: Vec<Skill> = fs::read_dir(skills_dir())
        .expect("skills directory")
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let text = fs::read_to_string(e.path().join("SKILL.md")).ok()?;
            // Git on Windows may check out CRLF.
            Some(Skill {
                name: e.file_name().to_string_lossy().into_owned(),
                text: text.replace("\r\n", "\n"),
            })
        })
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

/// Returns the top-level frontmatter fields and the body, or None when there is no frontmatter.
fn split(text: &str) -> Option<(BTreeMap<String, String>, &str)> {
    let rest = text.strip_prefix("---\n")?;
    let end = rest.find("\n---\n")?;
    let fields = rest[..end]
        .lines()
        .filter(|l| !l.starts_with([' ', '\t']))
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
        .collect();
    Some((fields, &rest[end + 5..]))
}

fn field(skill: &Skill, key: &str) -> String {
    split(&skill.text)
        .and_then(|(f, _)| f.get(key).cloned())
        .unwrap_or_default()
}

/// Fails once with every offending skill named, instead of stopping at the first.
fn assert_all(what: &str, bad: Vec<String>) {
    assert!(bad.is_empty(), "{what}: {}", bad.join(", "));
}

#[test]
fn every_skill_directory_holds_a_skill_file() {
    let dirs: BTreeSet<String> = fs::read_dir(skills_dir())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let with_file: BTreeSet<String> = skills().into_iter().map(|s| s.name).collect();
    assert_eq!(dirs, with_file);
}

#[test]
fn a_skill_opens_with_frontmatter() {
    assert_all(
        "no readable frontmatter",
        skills()
            .into_iter()
            .filter(|s| split(&s.text).is_none())
            .map(|s| s.name)
            .collect(),
    );
}

/// Fields outside the Agent Skills spec are ignored, so a misplaced one fails silently.
#[test]
fn the_frontmatter_uses_only_known_fields() {
    const ALLOWED: &[&str] = &[
        "name",
        "description",
        "allowed-tools",
        "compatibility",
        "license",
        "metadata",
        "user-invocable",
    ];
    let bad = skills()
        .iter()
        .filter_map(|s| {
            let (fields, _) = split(&s.text)?;
            let extra: Vec<&str> = fields
                .keys()
                .map(String::as_str)
                .filter(|k| !ALLOWED.contains(k))
                .collect();
            (!extra.is_empty()).then(|| format!("{} ({})", s.name, extra.join(", ")))
        })
        .collect();
    assert_all("unknown frontmatter field", bad);
}

/// allowed-tools pre-approves tools without a permission prompt, it does not restrict them.
#[test]
fn no_skill_pre_approves_tools() {
    assert_all(
        "allowed-tools set",
        skills()
            .into_iter()
            .filter(|s| !field(s, "allowed-tools").is_empty())
            .map(|s| s.name)
            .collect(),
    );
}

/// The Review table is the checklist review mode walks, and the list of common mistakes.
#[test]
fn every_step_has_a_review_table() {
    let bad = skills()
        .into_iter()
        .filter(|s| s.name != "da-review" && PIPELINE.contains(&s.name.as_str()))
        .filter(|s| !s.text.contains("\n## Review"))
        .map(|s| s.name)
        .collect();
    assert_all("no ## Review section", bad);
}

/// A branch nobody points to is never reached.
#[test]
fn the_data_vault_branch_exists_and_is_wired() {
    let present: BTreeSet<String> = skills().into_iter().map(|s| s.name).collect();
    let entry = fs::read_to_string(skills_dir().join(ENTRY).join("SKILL.md")).unwrap();
    let core = fs::read_to_string(skills_dir().join("da-core-model").join("SKILL.md")).unwrap();
    let mut bad: Vec<String> = BRANCH
        .iter()
        .filter(|b| !present.contains(**b) || !entry.contains(**b))
        .map(|b| (*b).to_owned())
        .collect();
    if !core.contains("da-data-vault") {
        bad.push("da-core-model does not name da-data-vault".to_owned());
    }
    assert_all("branch skill missing or not in the entry point", bad);
}

/// Adapted skills keep the licence they came with.
#[test]
fn adapted_skills_keep_their_licence() {
    assert_all(
        "no LICENSE-APACHE",
        BRANCH
            .iter()
            .filter(|b| b.starts_with("da-dv-"))
            .filter(|b| !skills_dir().join(b).join("LICENSE-APACHE").exists())
            .map(|b| (*b).to_owned())
            .collect(),
    );
}

/// Claude Code resolves a skill by directory, so a mismatch is unreachable.
#[test]
fn the_name_matches_the_directory() {
    assert_all(
        "name differs from directory",
        skills()
            .into_iter()
            .filter(|s| field(s, "name") != s.name)
            .map(|s| s.name)
            .collect(),
    );
}

/// The description is what decides whether a skill activates.
#[test]
fn the_description_says_enough_to_be_matched_on() {
    let bad = skills()
        .iter()
        .filter_map(|s| {
            let n = field(s, "description").chars().count();
            (n < 80).then(|| format!("{} ({n} characters)", s.name))
        })
        .collect();
    assert_all("description too short", bad);
}

/// Keywords catch the terms a user types when the prose of the description does not.
#[test]
fn the_description_lists_keywords() {
    assert_all(
        "no Keywords: in description",
        skills()
            .into_iter()
            .filter(|s| !field(s, "description").contains("Keywords:"))
            .map(|s| s.name)
            .collect(),
    );
}

#[test]
fn a_skill_has_a_body() {
    let bad = skills()
        .into_iter()
        .filter(|s| split(&s.text).is_none_or(|(_, body)| body.trim().chars().count() <= 200))
        .map(|s| s.name)
        .collect();
    assert_all("body too short", bad);
}

#[test]
fn every_pipeline_step_exists() {
    let present: BTreeSet<String> = skills().into_iter().map(|s| s.name).collect();
    assert_all(
        "missing step",
        PIPELINE
            .iter()
            .filter(|p| !present.contains(**p))
            .map(|p| (*p).to_owned())
            .collect(),
    );
}

#[test]
fn the_entry_point_exists() {
    assert!(skills_dir().join(ENTRY).join("SKILL.md").exists());
}

/// The order is load-bearing: a core model before consolidation bakes in the wrong identities.
#[test]
fn the_pipeline_order_is_documented_in_the_entry_point() {
    let text = fs::read_to_string(skills_dir().join(ENTRY).join("SKILL.md")).unwrap();
    assert_all(
        "not named in the entry point",
        PIPELINE
            .iter()
            .filter(|p| !text.contains(**p))
            .map(|p| (*p).to_owned())
            .collect(),
    );
}

/// Each step has to say what runs before and after it, or the order is lost.
#[test]
fn a_skill_names_its_place_in_the_pipeline() {
    let bad = skills()
        .into_iter()
        .filter(|s| {
            let t = s.text.to_lowercase();
            !t.contains("pipeline") && !t.contains("da-")
        })
        .map(|s| s.name)
        .collect();
    assert_all("no pipeline reference", bad);
}

/// Every Markdown file under skills/, references included.
fn markdown_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).unwrap().filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            out.extend(markdown_files(&path));
        } else if path.extension().is_some_and(|e| e == "md") {
            out.push(path);
        }
    }
    out
}

/// The body of a `{% set x %}…{% endset %}` block goes to `fromyaml`, so a SQL `--` comment inside it is
/// a YAML syntax error and the model does not compile.
#[test]
fn yaml_metadata_examples_have_no_sql_comments() {
    let mut bad = Vec::new();
    for path in markdown_files(&skills_dir()) {
        let text = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
        let mut in_set = false;
        for (i, line) in text.lines().enumerate() {
            let t = line.trim();
            if t.starts_with("{%") && t.contains(" set ") && !t.contains('=') && t.ends_with("%}") {
                in_set = true;
            } else if t.contains("endset") {
                in_set = false;
            } else if in_set && line.contains("--") {
                bad.push(format!(
                    "{}:{}",
                    path.strip_prefix(skills_dir()).unwrap().display(),
                    i + 1
                ));
            }
        }
    }
    assert_all("SQL comment inside a YAML set block", bad);
}

/// The skill's own safe workflow keeps the `_deprecated` columns until validation. The macros default
/// `drop_old_values` to true, and on BigQuery, Databricks, Fabric Spark and Oracle that drops them at once.
#[test]
fn rehash_examples_keep_the_old_hash_columns() {
    let text = fs::read_to_string(skills_dir().join("da-dv-rehash").join("SKILL.md")).unwrap();
    let bad: Vec<String> = text
        .split("```")
        .skip(1)
        .step_by(2)
        .filter(|block| {
            block.contains("run-operation rehash_") || block.contains("datavault4dbt.rehash_")
        })
        .filter(|block| {
            !block.contains("drop_old_values: false") && !block.contains("drop_old_values=false")
        })
        .map(|block| block.lines().nth(1).unwrap_or_default().trim().to_owned())
        .collect();
    assert_all("rehash example without drop_old_values false", bad);
}
