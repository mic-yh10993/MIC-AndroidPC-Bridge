use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

const SETTINGS_FILE: &str = "~/.config/MIC-AndroidPC-Bridge/settings.json";

mod avd;
mod desktop;
mod guest;

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Request {
    Launch { package: String },
    Open { package: String, uri: String },
    Configure { gapps_enabled: bool },
    Desktop { event: desktop::DesktopEvent },
    Status,
    Stop { package: String },
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Response {
    Ok {
        message: String,
    },
    Status {
        apps: Vec<AppState>,
        gapps_enabled: bool,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize)]
struct AppState {
    package: String,
    launches: u64,
    last_uri: Option<String>,
}

#[derive(Default)]
struct RuntimeState {
    apps: BTreeMap<String, AppState>,
    gapps_enabled: bool,
    surface_manager: desktop::SurfaceManager,
}

impl RuntimeState {
    fn handle(&mut self, request: Request) -> Response {
        match request {
            Request::Launch { package } => {
                if !valid_package(&package) {
                    return Response::Error {
                        message: format!("invalid package: {package}"),
                    };
                }
                let entry = self
                    .apps
                    .entry(package.clone())
                    .or_insert_with(|| AppState {
                        package: package.clone(),
                        launches: 0,
                        last_uri: None,
                    });
                entry.launches += 1;
                Response::Ok {
                    message: format!("launched {package}"),
                }
            }
            Request::Open { package, uri } => {
                if !valid_package(&package) || !uri.starts_with("file://") {
                    return Response::Error {
                        message: "package or file URI is invalid".to_string(),
                    };
                }
                let entry = self
                    .apps
                    .entry(package.clone())
                    .or_insert_with(|| AppState {
                        package: package.clone(),
                        launches: 0,
                        last_uri: None,
                    });
                entry.launches += 1;
                entry.last_uri = Some(uri);
                Response::Ok {
                    message: format!("opened in {package}"),
                }
            }
            Request::Configure { gapps_enabled } => {
                self.gapps_enabled = gapps_enabled;
                if let Err(error) = persist_gapps(gapps_enabled) {
                    return Response::Error {
                        message: format!("failed to persist gapps setting: {error}"),
                    };
                }
                Response::Ok {
                    message: format!(
                        "gapps {}",
                        if gapps_enabled { "enabled" } else { "disabled" }
                    ),
                }
            }
            Request::Desktop { event } => {
                if let Err(message) = event.validate() {
                    return Response::Error { message };
                }
                let new_state = self.surface_manager.handle_event(event);
                match new_state {
                    Ok(state) => Response::Ok {
                        message: format!("desktop event accepted: {:?}", state),
                    },
                    Err(message) => Response::Error { message },
                }
            }
            Request::Status => Response::Status {
                apps: self.apps.values().cloned().collect(),
                gapps_enabled: self.gapps_enabled,
            },
            Request::Stop { package } => {
                if self.apps.remove(&package).is_some() {
                    Response::Ok {
                        message: format!("stopped {package}"),
                    }
                } else {
                    Response::Error {
                        message: format!("package not running: {package}"),
                    }
                }
            }
        }
    }
}

fn valid_package(package: &str) -> bool {
    !package.is_empty()
        && package.split('.').all(|part| {
            !part.is_empty()
                && part.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

fn settings_file_path() -> Result<PathBuf, String> {
    let expanded = if SETTINGS_FILE.starts_with("~/") {
        match env::var("HOME") {
            Ok(home) => format!("{}/{}", home, &SETTINGS_FILE[2..]),
            Err(_) => SETTINGS_FILE.to_string(),
        }
    } else {
        SETTINGS_FILE.to_string()
    };
    expanded
        .parse::<PathBuf>()
        .map_err(|error| format!("invalid settings path: {error}"))
}

fn load_gapps_from_file() -> bool {
    match settings_file_path() {
        Ok(path) if path.exists() => match fs::read_to_string(&path) {
            Ok(content) => match serde_json::from_str::<serde_json::Value>(&content) {
                Ok(value) => value
                    .get("gapps_enabled")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                Err(_) => false,
            },
            Err(_) => false,
        },
        _ => false,
    }
}

fn persist_gapps(enabled: bool) -> Result<(), String> {
    let path = settings_file_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create settings dir: {e}"))?;
    }
    let content = serde_json::to_string(&serde_json::json!({ "gapps_enabled": enabled }))
        .map_err(|e| format!("serialize settings: {e}"))?;
    fs::write(&path, format!("{content}\n")).map_err(|e| format!("write settings: {e}"))?;
    Ok(())
}

fn socket_path() -> PathBuf {
    if let Ok(path) = env::var("MIC_ANDROIDPC_RUNTIME_SOCKET") {
        return PathBuf::from(path);
    }
    PathBuf::from(format!("/tmp/mic-androidpc-runtime-{}.sock", libc_getuid()))
}

fn libc_getuid() -> u32 {
    env::var("UID")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

fn serve(path: &Path) -> std::io::Result<()> {
    if path.exists() {
        fs::remove_file(path)?;
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let listener = UnixListener::bind(path)?;
    let mut state = RuntimeState {
        gapps_enabled: load_gapps_from_file(),
        ..Default::default()
    };
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => handle_stream(stream, &mut state),
            Err(error) => eprintln!("runtime socket error: {error}"),
        }
    }
    Ok(())
}

fn handle_stream(mut stream: UnixStream, state: &mut RuntimeState) {
    let request = BufReader::new(match stream.try_clone() {
        Ok(clone) => clone,
        Err(error) => {
            let _ = write_response(
                &mut stream,
                Response::Error {
                    message: error.to_string(),
                },
            );
            return;
        }
    });
    for line in request.lines() {
        let response = match line {
            Ok(line) => match serde_json::from_str::<Request>(&line) {
                Ok(request) => state.handle(request),
                Err(error) => Response::Error {
                    message: format!("invalid request: {error}"),
                },
            },
            Err(error) => Response::Error {
                message: error.to_string(),
            },
        };
        if write_response(&mut stream, response).is_err() {
            break;
        }
    }
}

fn write_response(stream: &mut UnixStream, response: Response) -> std::io::Result<()> {
    serde_json::to_writer(&mut *stream, &response)?;
    stream.write_all(b"\n")
}

fn send_request(path: &Path, request: Request) -> std::io::Result<()> {
    let mut stream = UnixStream::connect(path)?;
    serde_json::to_writer(&mut stream, &request)?;
    stream.write_all(b"\n")?;
    let mut response = String::new();
    BufReader::new(stream).read_line(&mut response)?;
    println!("{}", response.trim_end());
    Ok(())
}

fn usage() -> ! {
    eprintln!("usage: mic-androidpc-runtime [--socket PATH] serve|guest-plan ...|avd-plan --package-dir DIR --qemu PATH --data-dir DIR --shared-dir DIR --memory-mb N --cpus N|avd-start --package-dir DIR --qemu PATH --data-dir DIR --shared-dir DIR --memory-mb N --cpus N [--dry-run] [--wait-for-boot --adb PATH --serial SERIAL --timeout-sec N]|launch --package PKG|open --package PKG --uri URI|configure --gapps on|off|status|stop --package PKG");
    std::process::exit(2);
}

fn main() -> std::io::Result<()> {
    let mut args = env::args().skip(1).collect::<Vec<_>>();
    let mut path = socket_path();
    if args.first().map(String::as_str) == Some("--socket") {
        if args.len() < 2 {
            usage();
        }
        path = PathBuf::from(args.remove(1));
        args.remove(0);
    }
    let operation = args.first().map(String::as_str).unwrap_or_else(|| usage());
    match operation {
        "serve" => serve(&path),
        "guest-plan" => {
            let config = guest::GuestConfig {
                backend: value_after(&args, "--backend").unwrap_or_else(|| usage()),
                executable: PathBuf::from(
                    value_after(&args, "--executable").unwrap_or_else(|| usage()),
                ),
                system_image: PathBuf::from(
                    value_after(&args, "--system-image").unwrap_or_else(|| usage()),
                ),
                data_dir: PathBuf::from(
                    value_after(&args, "--data-dir").unwrap_or_else(|| usage()),
                ),
                shared_dir: PathBuf::from(
                    value_after(&args, "--shared-dir").unwrap_or_else(|| usage()),
                ),
                components_dir: value_after(&args, "--components-dir").map(PathBuf::from),
                memory_mb: value_after(&args, "--memory-mb")
                    .and_then(|value| value.parse().ok())
                    .unwrap_or_else(|| usage()),
                cpus: value_after(&args, "--cpus")
                    .and_then(|value| value.parse().ok())
                    .unwrap_or_else(|| usage()),
            };
            config.prepare().map_err(std::io::Error::other)?;
            let plan = config.plan().map_err(std::io::Error::other)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&plan).map_err(std::io::Error::other)?
            );
            Ok(())
        }
        "avd-plan" => {
            let package_dir =
                PathBuf::from(value_after(&args, "--package-dir").unwrap_or_else(|| usage()));
            let qemu = PathBuf::from(value_after(&args, "--qemu").unwrap_or_else(|| usage()));
            let data_dir =
                PathBuf::from(value_after(&args, "--data-dir").unwrap_or_else(|| usage()));
            let shared_dir =
                PathBuf::from(value_after(&args, "--shared-dir").unwrap_or_else(|| usage()));
            let memory_mb = value_after(&args, "--memory-mb")
                .and_then(|value| value.parse().ok())
                .unwrap_or_else(|| usage());
            let cpus = value_after(&args, "--cpus")
                .and_then(|value| value.parse().ok())
                .unwrap_or_else(|| usage());
            let images = avd::AvdImages::discover(&package_dir).map_err(std::io::Error::other)?;
            let plan = images
                .plan_with_runtime(qemu, memory_mb, cpus, &data_dir, &shared_dir)
                .map_err(std::io::Error::other)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&plan).map_err(std::io::Error::other)?
            );
            Ok(())
        }
        "avd-start" => {
            let package_dir =
                PathBuf::from(value_after(&args, "--package-dir").unwrap_or_else(|| usage()));
            let qemu = PathBuf::from(value_after(&args, "--qemu").unwrap_or_else(|| usage()));
            let data_dir =
                PathBuf::from(value_after(&args, "--data-dir").unwrap_or_else(|| usage()));
            let shared_dir =
                PathBuf::from(value_after(&args, "--shared-dir").unwrap_or_else(|| usage()));
            let memory_mb = value_after(&args, "--memory-mb")
                .and_then(|value| value.parse().ok())
                .unwrap_or_else(|| usage());
            let cpus = value_after(&args, "--cpus")
                .and_then(|value| value.parse().ok())
                .unwrap_or_else(|| usage());
            let images = avd::AvdImages::discover(&package_dir).map_err(std::io::Error::other)?;
            let plan = images
                .plan_with_runtime(qemu, memory_mb, cpus, &data_dir, &shared_dir)
                .map_err(std::io::Error::other)?;
            if args.iter().any(|arg| arg == "--dry-run") {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&plan).map_err(std::io::Error::other)?
                );
                return Ok(());
            }
            let mut child = avd::spawn_qemu(&plan.qemu).map_err(std::io::Error::other)?;
            println!("started QEMU/KVM guest pid={}", child.id());
            if args.iter().any(|arg| arg == "--wait-for-boot") {
                let adb =
                    PathBuf::from(value_after(&args, "--adb").unwrap_or_else(|| "adb".into()));
                let serial =
                    value_after(&args, "--serial").unwrap_or_else(|| "127.0.0.1:5555".into());
                let timeout_sec = value_after(&args, "--timeout-sec")
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(120);
                if let Err(error) =
                    avd::wait_for_boot(&adb, &serial, Duration::from_secs(timeout_sec))
                {
                    let _ = child.kill();
                    return Err(std::io::Error::other(error));
                }
                println!("Android guest boot completed: serial={serial}");
            }
            Ok(())
        }
        "status" => send_request(&path, Request::Status),
        "configure" => {
            let value = value_after(&args, "--gapps").unwrap_or_else(|| usage());
            let gapps_enabled = match value.as_str() {
                "on" => true,
                "off" => false,
                _ => usage(),
            };
            send_request(&path, Request::Configure { gapps_enabled })
        }
        "launch" | "open" | "stop" => {
            let package = value_after(&args, "--package").unwrap_or_else(|| usage());
            let request = match operation {
                "launch" => Request::Launch { package },
                "stop" => Request::Stop { package },
                "open" => Request::Open {
                    package,
                    uri: value_after(&args, "--uri").unwrap_or_else(|| usage()),
                },
                _ => unreachable!(),
            };
            send_request(&path, request)
        }
        _ => usage(),
    }
}

fn value_after(args: &[String], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|pair| pair[0] == flag)
        .map(|pair| pair[1].clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_and_open_are_tracked() {
        let mut state = RuntimeState::default();
        state.handle(Request::Launch {
            package: "com.example.editor".into(),
        });
        state.handle(Request::Open {
            package: "com.example.editor".into(),
            uri: "file:///tmp/a.txt".into(),
        });
        match state.handle(Request::Status) {
            Response::Status {
                apps,
                gapps_enabled,
            } => {
                assert_eq!(apps.len(), 1);
                assert_eq!(apps[0].launches, 2);
                assert_eq!(apps[0].last_uri.as_deref(), Some("file:///tmp/a.txt"));
                assert!(!gapps_enabled);
            }
            _ => panic!("expected status"),
        }
    }

    #[test]
    fn configure_gapps_is_reflected_in_status() {
        let mut state = RuntimeState::default();
        state.handle(Request::Configure {
            gapps_enabled: true,
        });
        assert!(matches!(
            state.handle(Request::Status),
            Response::Status {
                gapps_enabled: true,
                ..
            }
        ));
    }

    #[test]
    fn invalid_package_and_uri_are_rejected() {
        let mut state = RuntimeState::default();
        assert!(matches!(
            state.handle(Request::Launch {
                package: "bad package".into()
            }),
            Response::Error { .. }
        ));
        assert!(matches!(
            state.handle(Request::Open {
                package: "com.example.ok".into(),
                uri: "http://bad".into()
            }),
            Response::Error { .. }
        ));
    }

    #[test]
    fn desktop_events_are_accepted_only_after_validation() {
        let mut state = RuntimeState::default();
        assert!(matches!(
            state.handle(Request::Desktop {
                event: desktop::DesktopEvent::CreateSurface {
                    id: desktop::SurfaceId(1),
                    app_id: "com.example.editor".into(),
                    title: "Editor".into(),
                    width: 800,
                    height: 600,
                },
            }),
            Response::Ok { .. }
        ));
        assert!(matches!(
            state.handle(Request::Desktop {
                event: desktop::DesktopEvent::DropFiles {
                    uris: vec!["https://invalid.example/file".into()],
                },
            }),
            Response::Error { .. }
        ));
    }
}
