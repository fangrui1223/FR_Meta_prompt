//! Explicit local maintenance using the same resource and composition transactions as the UI.
#![allow(dead_code)]
#[path = "../src/error.rs"] mod error;
#[path = "../src/repository.rs"] mod repository;
#[path = "../src/resource_current.rs"] mod resource_current;
#[path = "../src/resource_create.rs"] mod resource_create;
#[path = "../src/resource_specification.rs"] mod resource_specification;
#[path = "../src/composition.rs"] mod composition;
use serde_json::{Value, json};
use std::{fs, path::PathBuf};
fn read(p: &std::path::Path) -> Value { serde_json::from_slice(&fs::read(p).unwrap()).unwrap() }
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 7 { return Err("Usage: maintain_resources ROOT check|apply CANDIDATE EXPECTED_CARD RECIPE_ID RESULT_PATH".into()); }
    let root=PathBuf::from(&args[1]).canonicalize()?;
    let candidate=read(&PathBuf::from(&args[3]));
    let expected=read(&PathBuf::from(&args[4]));
    resource_current::validate(&candidate)?;
    let current=resource_current::read(&root,candidate["id"].as_str().ok_or("Missing ID")?)?;
    if resource_current::hash(&current)!=resource_current::hash(&expected) { return Err("Current resource changed since the candidate was prepared.".into()); }
    let recipe=read(&root.join(format!("compositions/{}.json",args[5])));
    let checked=composition::check_composition(root.to_string_lossy().into(),recipe.clone())?;
    if checked["valid"]!=true { return Err(format!("Composition rejected: {}",checked["errors"]).into()); }
    if args[2]=="check" { println!("{}",json!({"valid":true,"rule_revision":checked["rule_revision"],"current_revision":current["revision"]}));return Ok(()); }
    if args[2]!="apply" { return Err("Mode must be check or apply.".into()); }
    let saved=resource_current::save(&root,candidate,expected["revision"].as_u64().ok_or("Missing revision")?,&resource_current::hash(&expected))?;
    let built=composition::build_composition(root.to_string_lossy().into(),recipe)?;
    fs::write(&args[6],serde_json::to_vec_pretty(&built)?)?;
    println!("{}",json!({"updated_resource":saved["id"],"revision":saved["revision"],"prompt_references":built["prompt_references"],"version_path":built["path"],"rule_revision":built["report"]["rule_revision"]}));
    Ok(())
}
