use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::thread;

use prometheus::{Encoder, TextEncoder};
use tiny_http::{Header, Response, Server};
use serde_json::json;

use crate::html;
use crate::aggregate::ProbeData;

const FAVICON: &[u8] = include_bytes!("../assets/favicon.png");
const APPLE_TOUCH_ICON: &[u8] = include_bytes!("../assets/apple-touch-icon.png");

pub type ProbeMap = Arc<RwLock<HashMap<String, ProbeData>>>;

pub fn start(
    port: u16,
    probes: ProbeMap,
    threads: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let server = Arc::new(
        Server::http(format!("0.0.0.0:{port}"))
            .map_err(|e| format!("failed to start http server: {}", e))?,
    );

    println!("http server listening on 0.0.0.0:{}", port);

    for _ in 0..threads {
        let server = server.clone();
        let probes = probes.clone();

        thread::spawn(move || {
            for request in server.incoming_requests() {
                let base = url::Url::parse("http://localhost").unwrap();
                let parsed = match base.join(request.url()) {
                    Ok(p) => p,
                    Err(e) => {
                        let response = Response::from_string(e.to_string()).with_status_code(400);
                        let _ = request.respond(response);
                        continue
                    }
                };

                eprintln!("url: {}, path: {}", request.url(), parsed.path());

                match parsed.path() {
                    "/favicon.png" => {
                        let response = Response::from_data(FAVICON).with_header(
                            Header::from_bytes(
                                &b"Content-Type"[..],
                                &b"image/x-icon"[..],
                            )
                            .unwrap(),
                        );
                        let _ = request.respond(response);
                    }
                    "/apple-touch-icon.png" => {
                        let response = Response::from_data(APPLE_TOUCH_ICON).with_header(
                            Header::from_bytes(
                                &b"Content-Type"[..],
                                &b"image/png"[..],
                            )
                            .unwrap(),
                        );
                        let _ = request.respond(response);
                    }
                    "/metrics" => {
                        let encoder = TextEncoder::new();
                        let metric_families = prometheus::gather();
                        let mut buffer = vec![];
                        encoder.encode(&metric_families, &mut buffer).unwrap();

                        let response = Response::from_data(buffer).with_header(
                            Header::from_bytes(
                                &b"Content-Type"[..],
                                &b"text/plain; version=0.0.4"[..],
                            )
                            .unwrap(),
                        );
                        let _ = request.respond(response);
                    }
                    "/" => {
                        let data = probes.read().unwrap();
                        let temps: HashMap<String, Option<f32>> = data
                            .iter()
                            .map(|(k, v)| (k.clone(), v.latest))
                            .collect();
                        let html = html::generate_temperature_page(&temps);
                        let response = Response::from_string(html).with_header(
                            Header::from_bytes(
                                &b"Content-Type"[..],
                                &b"text/html; charset=utf-8"[..],
                            )
                            .unwrap(),
                        );
                        let _ = request.respond(response);
                    }
                    "/health" => {
                        let response = Response::from_string("OK");
                        let _ = request.respond(response);
                    }
                    "/api/averages" => {
                        let mut mins = 1;
                        for (k, v) in parsed.query_pairs() {
                            if k == "mins" {
                                mins = v.parse().unwrap_or(1);
                                break
                            }
                        }

                        let mut response_data = json!({});

                        let data = probes.read().unwrap();
                        for (name, probe) in data.iter() {
                            response_data[name] = probe.avg_over_mins(mins).into();
                        }

                        let response = Response::from_string(response_data.to_string() + "\n").with_header(
                            Header::from_bytes(
                                &b"Content-type"[..],
                                &b"application/json"[..],
                            ).unwrap()
                        );

                        let _ = request.respond(response);
                    },
                    "/api/history" => {
                        let mut mins: usize = 60;
                        let mut size: usize = 1;
                        for (k, v) in parsed.query_pairs() {
                            match k.as_ref() {
                                "mins" => mins = v.parse().unwrap_or(60),
                                "size" => size = v.parse().unwrap_or(1),
                                _ => {}
                            }
                        }

                        let mut response_data = json!({});

                        let data = probes.read().unwrap();
                        for (name, probe) in data.iter() {
                            response_data[name] = serde_json::to_value(probe.history(mins, size)).unwrap();
                        }

                        let response = Response::from_string(response_data.to_string() + "\n").with_header(
                            Header::from_bytes(
                                &b"Content-type"[..],
                                &b"application/json"[..],
                            ).unwrap()
                        );

                        let _ = request.respond(response);
                    },
                    "/api/current" => {
                        let mut response_data = json!({});

                        let data = probes.read().unwrap();
                        for (name, probe) in data.iter() {
                            response_data[name] = probe.latest.into();
                        }

                        let response = Response::from_string(response_data.to_string() + "\n").with_header(
                            Header::from_bytes(
                                &b"Content-type"[..],
                                &b"application/json"[..],
                            ).unwrap()
                        );

                        let _ = request.respond(response);
                    },
                    _ => {
                        let response = Response::from_string("404 Not Found").with_status_code(404);
                        let _ = request.respond(response);
                    }
                }
            }
        });
    }

    Ok(())
}
