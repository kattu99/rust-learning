use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::collections::HashMap;
use std::fs;

#[derive(Debug, Deserialize)]
pub struct RipplingToml {
    #[serde(rename = "select-tests", default)]
    pub select_tests: Option<SelectTestsConfig>,
}

#[derive(Debug, Deserialize)]
pub struct SelectTestsConfig {
    pub selection_method: Option<String>,
    #[serde(default)]
    pub required_tests: Vec<String>,
    #[serde(default)]
    pub dependency_overrides: Vec<DependencyOverride>,
}

#[derive(Debug, Deserialize)]
pub struct DependencyOverride {
    pub source: String,
    pub targets: Vec<String>,
}

pub fn parse_toml(path: &Path) -> Result<RipplingToml, String> {
    let contents = fs::read_to_string(path)
        .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    
    let config: RipplingToml = toml::from_str(&contents)
        .map_err(|e| format!("failed to parse {}: {e}", path.display()))?;
    Ok(config)
}

pub fn load_all_configs(repo_root: &Path) -> HashMap<PathBuf, RipplingToml> {
    let mut configs = HashMap::new();

    let found = crate::walker::walk_parallel(repo_root, 4, Some(".rippling.toml"));

    for file_info in &found {
        let path = PathBuf::from(&file_info.name);
        match parse_toml(&path) {
            Ok(config) => {
                if let Some(dir) = path.parent() {
                    configs.insert(dir.to_path_buf(), config);
                }
            }
            Err(e) => eprintln!("warning: {e}"),
        }
    }

    configs
}