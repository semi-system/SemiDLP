//! Spike S3: can user mode alone block network access per application?
//!
//! Throwaway code. Refuses to change filters outside a virtual machine.

#[cfg(not(windows))]
fn main() {
    eprintln!("This spike only runs on Windows.");
}

#[cfg(windows)]
mod wfp;

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.split_first() {
        Some((command, apps)) if command == "run" => run(apps),
        Some((command, apps)) if command == "install" => install(apps),
        Some((command, [])) if command == "remove" => remove(),
        _ => {
            eprintln!("usage: s3-app-firewall run <exe>... | install <exe>... | remove");
            std::process::exit(2);
        }
    };
    if let Err(message) = result {
        eprintln!("error: {message}");
        std::process::exit(1);
    }
}

#[cfg(windows)]
fn run(apps: &[String]) -> Result<(), String> {
    wfp::require_vm()?;
    let engine = wfp::Engine::open(true)?;
    let count = engine.apply(apps, wfp::Lifetime::Session)?;
    println!("{count} filters active. Press Enter to remove them.");
    let mut line = String::new();
    std::io::stdin()
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(windows)]
fn install(apps: &[String]) -> Result<(), String> {
    wfp::require_vm()?;
    let engine = wfp::Engine::open(false)?;
    engine.remove()?;
    let count = engine.apply(apps, wfp::Lifetime::Persistent)?;
    println!("{count} filters installed. They survive a restart.");
    Ok(())
}

#[cfg(windows)]
fn remove() -> Result<(), String> {
    let count = wfp::Engine::open(false)?.remove()?;
    println!("{count} filters removed.");
    Ok(())
}
