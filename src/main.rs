use notify::{Config, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::{
    error::Error,
    path::Path,
    process::{Child, Command},
    sync::mpsc::{RecvTimeoutError, channel},
    time::Duration,
};

use blog::{
    init_dist,
    renderer::{SiteData, render_index, render_pages},
    walk,
};

use clap::{Parser, Subcommand};
use tera::Tera;

#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Generate pages into templated html files
    Generate {},

    /// Run development server
    Dev {},
}

fn main() {
    let cli = Cli::parse();

    match &cli.command {
        Some(Commands::Generate {}) => generate(GenerateMode::Production).unwrap_or_else(|err| {
            eprintln!("Generate Error: {}", err);
            std::process::exit(1);
        }),
        Some(Commands::Dev {}) => dev().unwrap_or_else(|err| {
            eprintln!("Development server Error: {}", err);
            std::process::exit(1);
        }),
        None => {}
    }
}

enum GenerateMode {
    Development,
    Production,
}

fn generate(_mode: GenerateMode) -> Result<(), Box<dyn Error>> {
    init_dist()?;
    let templates = concat!(env!("CARGO_MANIFEST_DIR"), "/templates/**/*.html");
    let mut tera = Tera::default();
    tera.load_from_glob(templates)?;

    let paths = walk();
    let mut site_data = SiteData { posts: Vec::new() };

    // first pass to render and get the needed site data for the index page
    render_pages(&tera, &paths, &mut site_data)?;
    render_index(&tera, "pages/index.md", &site_data)?;

    Ok(())
}

fn start_preview() -> std::io::Result<Child> {
    Command::new("python3")
        .args(["-m", "http.server", "8000", "--directory", "dist"])
        .spawn()
}

fn dev() -> Result<(), Box<dyn Error>> {
    generate(GenerateMode::Development)?;

    let mut server = start_preview()?;
    let (tx, rx) = channel();
    let mut watcher = RecommendedWatcher::new(tx, Config::default())?;

    watcher.watch(Path::new("pages"), RecursiveMode::Recursive)?;

    println!("Watching pages/...");
    println!("Preview available at http://localhost:8000");

    loop {
        match rx.recv() {
            Ok(Ok(event)) => {
                match event.kind {
                    EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_) => {
                        println!("Change detected: {:?}", event.paths);

                        // Debounce filesystem events
                        loop {
                            match rx.recv_timeout(Duration::from_millis(300)) {
                                Ok(_) => continue,
                                Err(RecvTimeoutError::Timeout) => break,
                                Err(RecvTimeoutError::Disconnected) => return Ok(()),
                            }
                        }

                        println!("Regenerating...");

                        if let Err(err) = generate(GenerateMode::Development) {
                            eprintln!("Generate Error: {}", err);
                        } else {
                            println!("Generation completed.");
                        }

                        // Check whether the preview server is still alive
                        if let Some(status) = server.try_wait()? {
                            eprintln!("Preview server exited: {}", status);
                            server = start_preview()?;
                        }
                    }
                    _ => continue,
                }
            }
            Ok(Err(err)) => {
                eprintln!("Watch Error: {}", err);
            }
            Err(err) => {
                eprintln!("Watcher channel error: {}", err);
                break;
            }
        }
    }

    Ok(())
}
