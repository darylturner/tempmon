mod aggregate;
mod config;
mod html;
mod probe;
mod server;

use std::collections::HashMap;
use std::io;
use std::sync::{Arc, RwLock};
use std::thread::sleep;
use std::time;

use prometheus::{register_counter_vec, register_gauge_vec};

use config::load_config;
use probe::{Probe, discover_probes};
use server::ProbeMap;

fn run_loop(
    probes: &[Probe],
    port: u16,
    interval: time::Duration,
    calibration_offsets: &HashMap<String, f32>,
) -> Result<(), Box<dyn std::error::Error>> {
    let probe_data: ProbeMap = Arc::new(RwLock::new(HashMap::new()));

    // sets up a scope so that the lock is dropped once done
    {
        let mut data = probe_data.write().unwrap();
        for probe in probes {
            data.insert(probe.name.clone(), aggregate::ProbeData::new());
        }
    }

    let prom_temp_readings = register_gauge_vec!(
        "dash_temp_readings",
        "calibrated readings from the temperature probes",
        &["probe"]
    )?;

    let prom_temp_readings_raw = register_gauge_vec!(
        "dash_temp_readings_raw",
        "uncalibrated readings from the temperature probes",
        &["probe"]
    )?;

    let prom_temp_read_errors = register_counter_vec!(
        "dash_temp_read_errors_total",
        "total number of failed temperature reads",
        &["probe", "error_type"]
    )?;

    // start http server with two request handler thread
    server::start(port, probe_data.clone(), 2)?;

    // probe loop
    loop {
        for p in probes {
            match p.read_temperature() {
                Ok(raw_temp) => {
                    let offset = calibration_offsets.get(&p.id).copied().unwrap_or(0.0);
                    let temp = raw_temp + offset;

                    prom_temp_readings_raw
                        .with_label_values(&[&p.name])
                        .set(raw_temp.into());
                    prom_temp_readings
                        .with_label_values(&[&p.name])
                        .set(temp.into());

                    let mut data = probe_data.write().unwrap();
                    if let Some(probe) = data.get_mut(&p.name) {
                        probe.update(temp);
                    }

                    println!("probe: {}, temperature: {:.2}°c", p.name, temp);
                }
                Err(e) => {
                    let error_type = match e.kind() {
                        io::ErrorKind::NotFound => "not_found",
                        io::ErrorKind::PermissionDenied => "permission_denied",
                        io::ErrorKind::InvalidData => "invalid_data",
                        _ => "other",
                    };
                    prom_temp_read_errors
                        .with_label_values(&[&p.name, error_type])
                        .inc();

                    let mut data = probe_data.write().unwrap();
                    if let Some(probe) = data.get_mut(&p.name) {
                        probe.clear_latest();
                    }

                    println!("probe: {}, error reading temperature: {}", p.name, e);
                }
            }
        }
        sleep(interval);
    }
}

fn main() {
    let config = match load_config() {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("error loading config: {}", e);
            std::process::exit(1);
        }
    };

    let probe_interval = time::Duration::from_secs(config.settings.probe_interval);

    println!("discovering ds18b20 temperature probes...");
    match discover_probes(&config.probe_labels) {
        Ok(probes) => {
            println!("found {} probe(s):\n", probes.len());
            if !probes.is_empty() {
                for probe in &probes {
                    if let Err(e) = probe.set_resolution(config.settings.probe_resolution) {
                        eprintln!(
                            "warning: failed to set resolution for {}: {}",
                            probe.name, e
                        );
                    }
                }
                if let Err(e) = run_loop(
                    &probes,
                    config.settings.metrics_port,
                    probe_interval,
                    &config.calibration_offsets,
                ) {
                    eprintln!("error on loop initialisation: {e}");
                };
            }
        }
        Err(e) => {
            eprintln!("error discovering probes: {}", e);
        }
    }
}
