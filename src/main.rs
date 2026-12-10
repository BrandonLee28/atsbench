mod cli;
mod ingest;
mod matcher;
mod model;
mod parse;
mod posting;
mod report;
mod score;
mod taxonomy;
mod truthfulness;
mod vendor;

fn main() -> std::process::ExitCode {
    match cli::run() {
        Ok(code) => code.into(),
        Err(error) => {
            eprintln!("atsbench: {error}");
            2.into()
        }
    }
}
