mod walker;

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
            match git::changed_files(Path::new(".")) {
                Ok(files) => {
                    println!("changed files ({}):", files.len());
                    for f in &files {
                        println!("  {}", f.display());
                    }
                }
                Err(e) => eprintln!("error: {e}"),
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
