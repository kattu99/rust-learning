mod walker;
mod config;
mod select;
mod git;
use clap::{Parser, Subcommand};
use std::path::{Path, PathBuf};
mod ruff;
mod index;

#[derive(Parser)]
#[command(name="fast-test-select")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Changed {
        #[arg(long)]
        explain: bool,
    },
    Select {
        #[arg(long)]
        changed_files: PathBuf,
        #[arg(long)]
        explain: bool
    },
    Explain {
        #[arg(long)]
        changed_files: PathBuf,
        #[arg(long)]
        selected_tests: PathBuf
    },
}

fn main() {
    
    let cli = Cli::parse();

    match cli.command {
        Command::Changed { explain } => {
            let changed_files = match git::changed_files(Path::new("../../rippling/rippling-main")) {
                Ok(files) => {
                    println!("changed files ({}):", files.len());
                    for f in &files {
                        println!("  {}", f.display());
                    }
                    files
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return;
                }
            };

            let configs = config::load_all_configs(Path::new("test_repo"));
            println!("\nloaded {} .rippling.toml configs:", configs.len());
            for (dir, cfg) in &configs {
                println!(" {} => {:?}", dir.display(), cfg);
            }

            match ruff::load_graph(Path::new("test_repo/ruff-dependents-graph.json"), true) {
                Ok(graph) => {
                    println!("\nloaded ruff graph with {} entries", graph.len());
            
                    let mut idx = index::GraphIndex::new();
                    idx.build_from_graph(&graph);
            
                    println!("interned {} files", idx.interner.len());
                    println!("found {} modules", idx.module_names.len());
                    println!("found {} modules with tests", idx.module_to_tests.len());
            
                    let total_tests: usize = idx.module_to_tests.values().map(|v| v.len()).sum();
                    println!("total test file entries: {}", total_tests);
                
                    let selected = select::select_tests(&changed_files, &idx);
                    println!("\nselected {} test files:", selected.len());
                    let mut test_paths: Vec<&str> = selected
                        .iter()
                        .map(|&id| idx.interner.get_path(id))
                        .collect();
                    test_paths.sort_unstable();
                    for path in &test_paths {
                        println!("  {path}");
                    }
                    if !test_paths.is_empty() {
                        println!("\n./cde local test {}", test_paths.join(" "));
                    }
                    
                }
                Err(e) => eprintln!("error loading graph: {e}"),
            }
        }
        Command::Select { changed_files, explain } => {
            println!("select mode, file={}, explain={explain}", changed_files.display());
        }
        Command::Explain { changed_files, selected_tests} => {
            println!("explain mode, changed={}, selected={}", 
                changed_files.display(), selected_tests.display());
        }
    }
}
