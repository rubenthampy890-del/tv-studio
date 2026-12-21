//! Launch the production frontend in a real WebView without scanning the CI network.
use std::{process, thread, time::Duration};
use tauri::webview::PageLoadEvent;
use tv_studio_lib::adb::{AdbError, AdbRunner, AdbSource, ResolvedAdb};

fn main() {
    // Use this executable as a portable subprocess fixture on Windows and Unix.
    match std::env::args().nth(1).as_deref() {
        Some("stall") => return thread::sleep(Duration::from_secs(15)),
        Some("probe") => return println!("ready"),
        _ => {}
    }
    thread::spawn(|| {
        thread::sleep(Duration::from_secs(60));
        eprintln!("Desktop smoke test stalled");
        process::exit(1);
    });
    let runner = AdbRunner::new(ResolvedAdb {
        path: std::env::current_exe().unwrap(),
        source: AdbSource::Bundled,
    });
    tauri::async_runtime::block_on(async {
        let stalled = runner
            .run_with_timeout(&["stall"], Duration::from_millis(500))
            .await;
        assert!(matches!(stalled, Err(AdbError::Timeout { .. })));
        let retry = runner
            .run_with_timeout(&["probe"], Duration::from_secs(5))
            .await
            .unwrap();
        assert_eq!(retry.stdout.trim(), "ready");
        println!("Stalled subprocess timed out and a new command succeeded");
    });

    let connected = std::sync::atomic::AtomicBool::new(false);
    let commands = tv_studio_lib::desktop_commands();
    tv_studio_lib::desktop_builder()
        .invoke_handler(move |invoke| {
            match invoke.message.command() {
                "discover_all" => invoke.resolver.resolve(serde_json::json!({
                    "devices": [{"host":"192.0.2.8","port":5555,"source":"tcp_scan","suggestedMode":"legacy_tcp","latencyMs":null}],
                    "warnings": [], "subnet": null, "durationMs": 0
                })),
                "list_saved_devices" => invoke.resolver.resolve(serde_json::json!([{
                    "id":"tv","host":"192.0.2.8","port":5555,"nickname":"Test TV",
                    "lastMode":"legacy_tcp","lastSeenIso":"2026-01-01T00:00:00Z","model":null
                }])),
                "reconnect_saved_device" => invoke.resolver.resolve(serde_json::json!({"state":"unauthorized"})),
                "connect_device" => {
                    let tauri::ipc::InvokeBody::Json(body) = invoke.message.payload() else { panic!("Expected JSON") };
                    assert_eq!(body["request"], serde_json::json!({"host":"192.0.2.9","port":5555,"mode":"legacy_tcp","setActive":true}));
                    connected.store(true, std::sync::atomic::Ordering::Relaxed);
                    invoke.resolver.resolve(serde_json::json!({"state":"unauthorized"}));
                }
                "list_adb_devices" => invoke.resolver.resolve(serde_json::json!([])),
                "get_adb_status" => invoke.resolver.reject("Test environment has no TV"),
                "smoke_pass" => {
                    assert!(connected.load(std::sync::atomic::Ordering::Relaxed));
                    println!(
                        "Desktop rendered, responded to IPC and opened and closed the pairing form"
                    );
                    process::exit(0);
                }
                "smoke_fail" => {
                    eprintln!("Desktop check failed: {:?}", invoke.message.payload());
                    process::exit(1);
                }
                _ => return commands(invoke),
            }
            true
        })
        .on_page_load(|webview, payload| {
            if payload.event() == PageLoadEvent::Finished {
                webview.eval(include_str!("desktop_smoke.js")).unwrap();
            }
        })
        .run(tv_studio_lib::desktop_context())
        .expect("Could not open TV Studio");
    process::exit(1);
}
