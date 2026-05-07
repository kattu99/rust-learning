use std::process::Command;
use std::path::{Path, PathBuf};

pub fn changed_files(repo_root: &Path) -> Result<Vec<PathBuf>, String> {
    let output = Command::new("git")
        .args(["diff", "--name-only", "master...HEAD"])
        .current_dir(repo_root)
        .output()
        .map_err(|e| format!("failed to run git: {e}"))?;
    
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("git diff failed: {stderr}"));
        }

        let stdout = String::from_utf8(output.stdout)
            .map_err(|e| format!("invalid utf8 output: {e}"))?;
        
        let files = stdout
            .lines()
            .filter(|line| !line.is_empty())
            .map(|line| PathBuf::from(line))
            .collect();
        
        Ok(files)
}
