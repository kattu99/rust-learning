
use std::collections::HashMap;
use crate::ruff::DependentsGraph;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ModuleId(pub u32);

pub struct PathInterner {
    path_to_id: HashMap<String, FileId>,
    id_to_path: Vec<String>
}

impl PathInterner {
    pub fn new() -> Self {
        PathInterner {
            path_to_id: HashMap::new(),
            id_to_path: Vec::new()
        }
    }

    pub fn intern(&mut self, path: &str) -> FileId {
        if let Some(&id) = self.path_to_id.get(path) {
            return id;
        }
        let id = FileId(self.id_to_path.len() as u32);
        self.id_to_path.push(path.to_string());
        self.path_to_id.insert(path.to_string(), id);
        id
    }

    pub fn get_id(&self, path: &str) -> Option<FileId> {
        self.path_to_id.get(path).copied()
    }

    pub fn get_path(&self, id: FileId) -> &str {
        &self.id_to_path[id.0 as usize]
    }

    pub fn len(&self) -> usize {
        self.id_to_path.len()
    }
}

pub struct GraphIndex {
    pub interner: PathInterner,
    pub module_names: HashMap<String, ModuleId>,
    pub file_to_module: HashMap<FileId, ModuleId>,
    pub module_to_tests: HashMap<ModuleId, Vec<FileId>>,
    pub dependents: HashMap<FileId, Vec<FileId>>,
}

impl GraphIndex {
    pub fn new() -> Self {
        GraphIndex {
            interner: PathInterner::new(),
            module_names: HashMap::new(),
            file_to_module: HashMap::new(),
            module_to_tests: HashMap::new(),
            dependents: HashMap::new()
        }
    }

    pub fn get_or_create_module_id(&mut self, path: &str) -> Option<ModuleId> {
        let parts: Vec<&str> = path.split("/").collect();

        if parts.len() >= 2 && parts[0] == "app" {
            let module_name = parts[1];

            let next_id = ModuleId(self.module_names.len() as u32);
            let module_id = *self.module_names
                .entry(module_name.to_string())
                .or_insert(next_id);
            Some(module_id)
        } else {
            None
        }
    }

    pub fn is_test_file(path: &str) -> bool {
        path.split('/')
            .last()
            .map_or(false, |name| name.starts_with("test_"))
    }


    pub fn build_from_graph(&mut self, graph: &DependentsGraph) {
        for (path, dependents) in graph {
            let path_id = self.interner.intern(&path);
            if let Some(module_id) = self.get_or_create_module_id(&path) {
                self.file_to_module.insert(path_id, module_id);
            }

            let dep_ids: Vec<FileId> = dependents
                .iter()
                .map(|d| self.interner.intern(d))
                .collect();
            self.dependents.insert(path_id, dep_ids);

            for dependent in dependents {
                let dependent_path_id = self.interner.intern(&dependent);
                if let Some(dependent_module_id) = self.get_or_create_module_id(&dependent) {
                    self.file_to_module.insert(dependent_path_id, dependent_module_id);
                    if GraphIndex::is_test_file(dependent) {
                        self.module_to_tests
                            .entry(dependent_module_id)
                            .or_insert_with(Vec::new)
                            .push(dependent_path_id);
                    }
                }
            }
        }
    }
}

