use std::collections::HashSet;
use std::path::PathBuf;
use crate::index::{GraphIndex, FileId};
use rayon::prelude::*;

pub fn select_tests(changed_files: &[PathBuf], index: &GraphIndex) -> HashSet<FileId> {
    changed_files
        .par_iter()
        .map(|changed| {
            let mut local = HashSet::new();
            let changed_str = changed.to_string_lossy();

            if let Some(file_id) = index.interner.get_id(&changed_str) {
                select_for_file(file_id, index, &mut local);
            }

            local
        })
        .reduce(HashSet::new, |mut acc, set| {
            acc.extend(set);
            acc
        })
}

pub fn select_for_file(file_id: FileId, index: &GraphIndex, selected: &mut HashSet<FileId>) {

    let path = index.interner.get_path(file_id);
    if let Some(&module_id) = index.file_to_module.get(&file_id) {
        if let Some(tests) = index.module_to_tests.get(&module_id) {
            for &test_id in tests {
                selected.insert(test_id);
            }
        }
    }

    if GraphIndex::is_test_file(path) {
        selected.insert(file_id);
    }

    if let Some(deps) = index.dependents.get(&file_id) {
        for &dep_id in deps {
            let dep_path = index.interner.get_path(dep_id);

            if GraphIndex::is_test_file(dep_path) {
                selected.insert(dep_id);
            }

            if let Some(&dep_module) = index.file_to_module.get(&dep_id) {
                if let Some(dep_tests) = index.module_to_tests.get(&dep_module) {
                    for &test_id in dep_tests {
                        selected.insert(test_id);
                    }
                }
            }
            
        }
        
    }

    if path.ends_with("__init__.py") {
        if let Some(new_deps) = index.dependents.get(&file_id) {
            for &dep_id in new_deps {
                let dep_path = index.interner.get_path(dep_id);
                if !dep_path.ends_with("__init__.py") {
                    select_for_file(dep_id, index, selected);
                }
            }
        }
    }
    
}