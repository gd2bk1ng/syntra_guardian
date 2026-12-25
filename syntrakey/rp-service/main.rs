#![forbid(unsafe_code)]

#[path = "service.rs"]
mod service;

use std::process::ExitCode;

use syntrakey_webauthn_backend::{api::WebauthnBackend, Backend};

const RP_ID: &str = "localhost";
const RP_ORIGIN: &str = "http://localhost:8765";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.as_slice() == ["--help"] {
        println!("usage: syntrakey-rp-service [--check-config]");
        return ExitCode::SUCCESS;
    }

    let check_only = match args.as_slice() {
        [] => false,
        [flag] if flag == "--check-config" => true,
        _ => {
            eprintln!("syntrakey-rp-service: invalid arguments");
            return ExitCode::from(2);
        }
    };

    let config = match service::load_config(service::CONFIG_PATH) {
        Ok(config) => config,
        Err(_) => {
            eprintln!("syntrakey-rp-service: trusted configuration unavailable");
            return ExitCode::from(2);
        }
    };

    let service_uid = nix::unistd::geteuid().as_raw();
    if config.validate(service_uid).is_err() {
        eprintln!("syntrakey-rp-service: trusted configuration rejected");
        return ExitCode::from(2);
    }

    if check_only {
        println!("configuration valid; authorization remains disabled");
        return ExitCode::SUCCESS;
    }

    let backend = match Backend::new(RP_ID, RP_ORIGIN) {
        Ok(backend) => backend,
        Err(_) => {
            eprintln!("syntrakey-rp-service: WebAuthn backend initialization failed");
            return ExitCode::from(2);
        }
    };
    let backend_id = backend.backend_id();

    println!("SyntraKey RP service starting in NON-AUTHORIZING mode ({backend_id})");
    match service::run(config, service_uid, backend_id) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => {
            eprintln!("syntrakey-rp-service: service stopped after an internal failure");
            ExitCode::from(2)
        }
    }
}
