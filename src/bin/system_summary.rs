use std::process::ExitCode;

use planetary_city_builder::universe::{
    GenerationConfig, SystemId, format_system_summary, generate_system,
};

fn main() -> ExitCode {
    match run(std::env::args().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: impl IntoIterator<Item = String>) -> Result<(), String> {
    let mut seed = 42_u64;
    let mut system_id = 1_u64;
    let mut args = args.into_iter();
    while let Some(argument) = args.next() {
        match argument.as_str() {
            "--seed" => {
                let value = args.next().ok_or("--seed requires an unsigned integer")?;
                seed = value
                    .parse()
                    .map_err(|_| format!("invalid seed: {value}"))?;
            }
            "--system-id" => {
                let value = args
                    .next()
                    .ok_or("--system-id requires an unsigned integer")?;
                system_id = value
                    .parse()
                    .map_err(|_| format!("invalid system ID: {value}"))?;
            }
            "--help" | "-h" => {
                println!("Usage: system_summary [--seed <u64>] [--system-id <u64>]");
                return Ok(());
            }
            _ => return Err(format!("unknown argument: {argument}")),
        }
    }

    let system = generate_system(SystemId(system_id), seed, &GenerationConfig::default())
        .map_err(|error| error.to_string())?;
    print!("{}", format_system_summary(&system));
    Ok(())
}
