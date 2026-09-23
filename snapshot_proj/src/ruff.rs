use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;

pub type DependentsGraph = HashMap<String, Vec<String>>;

pub fn load_graph(path: &Path, from_file: bool) -> Result<DependentsGraph, String> {
    let bytes = if from_file {
        fs::read(path)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))?
    } else {
        let output = Command::new("python")
            .args(["-m", "ruff", "analyze", "graph", "--direction=dependents", "."])
            .current_dir(path)
            .output()
            .map_err(|e| format!("failed to run ruff: {e}"))?;
        
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("ruff failed {stderr}"));
        }

        output.stdout
    };
    
    let graph: DependentsGraph = serde_json::from_slice(&bytes)
        .map_err(|e| format!("failed to parse graph: {e}"))?;
    
    Ok(graph)
}
