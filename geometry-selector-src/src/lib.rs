wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

use craft::plugin::commands;
use craft::plugin::types::{FieldFailure, PluginError};
use exports::craft::plugin::entry::Guest;
use serde_json::{Value, json};

struct Plugin;

impl Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        let input: Value = serde_json::from_str(&params).map_err(|e| invalid("params", e))?;
        match entry.as_str() {
            "select-similar" => select_similar(&input),
            "select-contour" => select_contour(&input),
            _ => Err(invalid("entry", "unknown selector command")),
        }
    }
}

fn invalid(field: &str, reason: impl ToString) -> PluginError {
    PluginError::InvalidInput(FieldFailure {
        field: field.into(),
        reason: reason.to_string(),
    })
}

fn command(id: &str, args: Value) -> Result<Value, PluginError> {
    let reply = commands::run(id, &args.to_string())?;
    serde_json::from_str(&reply).map_err(|e| invalid(id, e))
}

fn input_items(params: &Value, field: &str) -> Result<Vec<Value>, PluginError> {
    if let Some(items) = params[field].as_array() {
        if !items.is_empty() {
            return Ok(items.clone());
        }
    }
    let selected = command("selection.get", json!({"detail": true}))?;
    Ok(selected["items"].as_array().cloned().unwrap_or_default())
}

fn kind(item: &Value) -> &str {
    item["type"]
        .as_str()
        .or_else(|| item["kind"].as_str())
        .unwrap_or("")
}

fn body(item: &Value) -> Option<&str> {
    item["body"]
        .as_str()
        .or_else(|| item["name"].as_str().filter(|_| kind(item) == "body"))
}

fn index(item: &Value) -> Option<u64> {
    item["index"].as_u64()
}

fn identity(item: &Value) -> Option<(String, u64)> {
    Some((body(item)?.to_string(), index(item)?))
}

fn face_matches(sample: &Value, candidate: &Value, tolerance: f64, normal_filter: bool) -> bool {
    if sample["surface_type"] != candidate["surface_type"] {
        return false;
    }
    let Some(a) = sample["area"].as_f64() else {
        return false;
    };
    let Some(b) = candidate["area"].as_f64() else {
        return false;
    };
    if (a - b).abs() > a.max(b).max(1.0) * tolerance {
        return false;
    }
    if let (Some(ar), Some(br)) = (
        sample["cylinder"]["radius"].as_f64(),
        candidate["cylinder"]["radius"].as_f64(),
    ) {
        if (ar - br).abs() > ar.max(br).max(1.0) * tolerance {
            return false;
        }
    }
    if normal_filter && sample["surface_type"] == "plane" {
        let (Some(an), Some(bn)) = (
            sample["plane_normal"].as_array(),
            candidate["plane_normal"].as_array(),
        ) else {
            return false;
        };
        if an.len() != 3 || bn.len() != 3 {
            return false;
        }
        let dot = (0..3)
            .map(|i| an[i].as_f64().unwrap_or(0.0) * bn[i].as_f64().unwrap_or(0.0))
            .sum::<f64>();
        if dot.abs() < 0.995 {
            return false;
        }
    }
    true
}

fn edge_matches(sample: &Value, candidate: &Value, tolerance: f64) -> bool {
    let (Some(a), Some(b)) = (sample["length"].as_f64(), candidate["length"].as_f64()) else {
        return false;
    };
    if (a - b).abs() > a.max(b).max(1.0) * tolerance {
        return false;
    }
    let closed = |edge: &Value| {
        let (Some(start), Some(end)) = (edge["start"].as_array(), edge["end"].as_array()) else {
            return false;
        };
        if start.len() != 3 || end.len() != 3 {
            return false;
        }
        (0..3)
            .map(|i| (start[i].as_f64().unwrap_or(0.0) - end[i].as_f64().unwrap_or(0.0)).powi(2))
            .sum::<f64>()
            < 1e-8
    };
    if closed(sample) != closed(candidate) {
        return false;
    }
    let straight = |edge: &Value| {
        let (Some(start), Some(end), Some(length)) = (
            edge["start"].as_array(),
            edge["end"].as_array(),
            edge["length"].as_f64(),
        ) else {
            return false;
        };
        let distance = (0..3)
            .map(|i| (start[i].as_f64().unwrap_or(0.0) - end[i].as_f64().unwrap_or(0.0)).powi(2))
            .sum::<f64>()
            .sqrt();
        (distance - length).abs() <= length.max(1.0) * 0.001
    };
    straight(sample) == straight(candidate)
}

fn select_similar(params: &Value) -> Result<String, PluginError> {
    let mode = params["kind"].as_str().unwrap_or("faces");
    if !matches!(mode, "faces" | "edges") {
        return Err(invalid("kind", "choose faces or edges"));
    }
    let item_type = if mode == "faces" { "face" } else { "edge" };
    let examples: Vec<Value> = input_items(params, "examples")?
        .into_iter()
        .filter(|x| kind(x) == item_type)
        .collect();
    if examples.is_empty() {
        return Err(invalid(
            "examples",
            format!("select at least one {item_type}"),
        ));
    }
    let exclusions: Vec<(String, u64)> = params["exclude"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(identity)
        .collect();
    let tol_pct = params["tolerance_pct"].as_f64().unwrap_or(2.0);
    if !(0.0..=50.0).contains(&tol_pct) {
        return Err(invalid("tolerance_pct", "must be 0 to 50%"));
    }
    let tolerance = tol_pct / 100.0;
    let all_bodies = params["scope"].as_str() == Some("all_bodies");
    let bodies: Vec<String> = if all_bodies {
        command("inspect.measure", json!({"names_only": true}))?["bodies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| {
                x["name"]
                    .as_str()
                    .or_else(|| x["body"].as_str())
                    .map(str::to_string)
            })
            .collect()
    } else {
        let mut names: Vec<String> = examples
            .iter()
            .filter_map(body)
            .map(str::to_string)
            .collect();
        names.sort();
        names.dedup();
        names
    };
    if bodies.len() > 64 {
        return Err(invalid("scope", "more than 64 bodies; narrow the scope"));
    }
    let listing_id = if mode == "faces" {
        "model.faces"
    } else {
        "model.edges"
    };
    let collection = if mode == "faces" { "faces" } else { "edges" };
    let mut samples = Vec::new();
    for example in &examples {
        let listing = command(
            listing_id,
            json!({"body": body(example).ok_or_else(|| invalid("examples", "example has no body"))?}),
        )?;
        let found = listing[collection]
            .as_array()
            .into_iter()
            .flatten()
            .find(|x| index(x) == index(example));
        samples.push(
            found
                .cloned()
                .ok_or_else(|| invalid("examples", "example index no longer exists"))?,
        );
    }
    let mut selected = Vec::new();
    for body_name in bodies {
        let listing = command(listing_id, json!({"body": body_name}))?;
        for candidate in listing[collection].as_array().into_iter().flatten() {
            let Some(candidate_index) = index(candidate) else {
                continue;
            };
            if exclusions.contains(&(body_name.clone(), candidate_index)) {
                continue;
            }
            let matches = samples.iter().any(|sample| {
                if mode == "faces" {
                    face_matches(
                        sample,
                        candidate,
                        tolerance,
                        params["parallel_planes"].as_bool().unwrap_or(false),
                    )
                } else {
                    edge_matches(sample, candidate, tolerance)
                }
            });
            if matches {
                selected
                    .push(json!({"type": item_type, "body": body_name, "index": candidate_index}));
            }
        }
    }
    if selected.is_empty() {
        return Err(invalid("examples", "no matching geometry found"));
    }
    command(
        "select.set",
        json!({"items": selected, "add": params["add"].as_bool().unwrap_or(false)}),
    )?;
    Ok(json!({"status":"success", "kind":mode, "selected":selected.len()}).to_string())
}

fn select_contour(params: &Value) -> Result<String, PluginError> {
    let example = input_items(params, "example")?
        .into_iter()
        .find(|x| matches!(kind(x), "edge" | "face"))
        .ok_or_else(|| invalid("example", "select a face or edge"))?;
    let body_name = body(&example).ok_or_else(|| invalid("example", "example has no body"))?;
    let idx = index(&example).ok_or_else(|| invalid("example", "example has no index"))?;
    let result = if kind(&example) == "edge" {
        command(
            "select.edge_loop",
            json!({"body": body_name, "edge": idx, "add": params["add"].as_bool().unwrap_or(false)}),
        )?
    } else {
        command(
            "select.boundary",
            json!({"body": body_name, "faces": [idx], "holes": params["include_holes"].as_bool().unwrap_or(false), "add": params["add"].as_bool().unwrap_or(false)}),
        )?
    };
    Ok(json!({"status":"success", "selection":result}).to_string())
}

export!(Plugin);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn face_matching_checks_area_surface_and_optional_direction() {
        let a = json!({"surface_type":"plane","area":100.0,"plane_normal":[1,0,0]});
        let b = json!({"surface_type":"plane","area":101.0,"plane_normal":[-1,0,0]});
        assert!(face_matches(&a, &b, 0.02, true));
        assert!(!face_matches(&a, &b, 0.005, false));
        assert!(!face_matches(
            &a,
            &json!({"surface_type":"cylinder","area":100.0}),
            0.02,
            false
        ));
    }
}
