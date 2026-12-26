use reel_runbooks_app::{Result, config::Config, db::Db, import, sample, server};
use std::path::Path;

const USAGE: &str = "usage: reel-runbooks-app serve | import <export-folder> | sample <new-folder>";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["sample", dir] => sample::write(Path::new(dir)),
        ["import", dir] => {
            let config = Config::load(&Config::root()?)?;
            let mut db = Db::open(&config.database, &config.data_dir)?;
            let done = import::run(&mut db, Path::new(dir))?;
            println!("{} posts read, {} new", done.read, done.new);
            if done.skipped > 0 {
                println!(
                    "{} entries in collections have no link to a post; skipped",
                    done.skipped
                );
            }
            Ok(())
        }
        ["--version"] => {
            println!("reel-runbooks-app {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["serve"] => {
            let config = Config::load(&Config::root()?)?;
            server::serve(config)
        }
        _ => Err(USAGE.into()),
    }
}
