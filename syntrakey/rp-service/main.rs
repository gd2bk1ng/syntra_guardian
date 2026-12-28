#![forbid(unsafe_code)]

#[path = "protocol.rs"]
mod protocol;

#[path = "linux_transport.rs"]
mod linux_transport;

#[path = "service.rs"]
mod service;

use std::process::ExitCode;

use syntrakey_durable_store::DurableStore;

use syntrakey_webauthn_backend::{Backend, api::WebauthnBackend};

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

    let paths = service::DeploymentPaths::reference();
    if paths.validate().is_err() {
        eprintln!("syntrakey-rp-service: deployment paths rejected");
        return ExitCode::from(2);
    }

    let config = match service::load_config(paths.config_file()) {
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

    // Open and validate durable state before accepting any local IPC traffic.
    // The handle stays alive for the service lifetime; no authorization API is exposed.
    let _store = match DurableStore::open_existing(paths.state_dir()) {
        Ok(store) => store,
        Err(_) => {
            eprintln!("syntrakey-rp-service: durable state unavailable or unsafe");
            return ExitCode::from(2);
        }
    };
    if _store.integrity_check().is_err() {
        eprintln!("syntrakey-rp-service: durable state integrity check failed");
        return ExitCode::from(2);
    }
    if _store.verify_evidence_chain().is_err() {
        eprintln!("syntrakey-rp-service: durable evidence chain verification failed");
        return ExitCode::from(2);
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
    match service::run(config, service_uid, backend_id, &paths) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => {
            eprintln!("syntrakey-rp-service: service stopped after an internal failure");
            ExitCode::from(2)
        }
    }
}
