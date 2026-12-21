//! Exercise the actual subprocess runner and loopback scrcpy transport without a TV.
#![cfg(unix)]

use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, sync::Arc, time::Duration};
use tokio::{io::AsyncWriteExt, net::TcpListener, sync::watch};
use tv_studio_lib::{
    adb::{
        connect_device, pair_device, AdbDeviceState, AdbRunner, AdbSource, ConnectRequest,
        ConnectionMode, PairRequest, ResolvedAdb,
    },
    preview::{
        scrcpy::{prepare_scrcpy_session, run_scrcpy_stream},
        PreviewFramePacket, StartPreviewRequest,
    },
};
use uuid::Uuid;

// The other test can fork while a fixture script is open for writing,
// temporarily keeping it busy on Linux (ETXTBSY) when we try to exec it.
static FIXTURE_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
async fn pair_connect_then_read_v51_session_and_resize() {
    let _guard = FIXTURE_LOCK.lock().await;
    let dir = Fixture(std::env::temp_dir().join(format!("tv-studio-test-{}", Uuid::new_v4())));
    fs::create_dir(&dir.0).unwrap();
    let path = dir.0.join("fake adb");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    fs::write(dir.0.join("scrcpy-server.jar"), []).unwrap();
    fs::write(
        &path,
        format!(
            r#"#!/bin/sh
case "$*" in
  "pair 192.0.2.7:37120 123456") echo "Successfully paired to 192.0.2.7:37120" ;;
  "connect 192.0.2.7:35010") echo "connected to 192.0.2.7:35010" ;;
  "devices -l") echo "192.0.2.7:35010 device model:Test_TV" ;;
  "-s 192.0.2.7:35010 forward tcp:0 "*) echo "{port}" ;;
  "-s 192.0.2.7:35010 shell env "*send_stream_meta=true) exec sleep 10 ;;
  "-s 192.0.2.7:35010 push "*|*"forward --remove "*|*"shell rm -f "*) exit 0 ;;
  *) exit 1 ;;
esac
"#
        ),
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    let runner = AdbRunner::new(ResolvedAdb {
        path,
        source: AdbSource::Bundled,
    });
    let host = String::from("192.0.2.7");
    let paired = pair_device(
        &runner,
        &PairRequest {
            host: host.clone(),
            port: 37120,
            code: "123456".into(),
        },
    )
    .await
    .unwrap();
    assert!(paired.success);
    let connected = connect_device(
        &runner,
        &ConnectRequest {
            host,
            port: 35010,
            mode: ConnectionMode::WirelessTls,
            set_active: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(connected.state, AdbDeviceState::Device);

    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        socket.write_all(&[0; 65]).await.unwrap(); // dummy byte and name
        socket.write_all(b"h264").await.unwrap();
        for (width, height) in [(1280u32, 720u32), (720, 1280)] {
            socket.write_u32(0x80000000).await.unwrap();
            socket.write_u32(width).await.unwrap();
            socket.write_u32(height).await.unwrap();
            for (flags, nal) in [(0x4000000000000000u64, 0x67), (0x2000000000000001, 0x65)] {
                socket.write_u64(flags).await.unwrap();
                socket.write_u32(5).await.unwrap();
                socket.write_all(&[0, 0, 0, 1, nal]).await.unwrap();
            }
        }
    });
    let (_cancel, mut rx) = watch::channel(false);
    let session = prepare_scrcpy_session(
        &runner,
        Some(&dir.0),
        &connected.serial,
        &StartPreviewRequest::default(),
        &mut rx,
    )
    .await
    .unwrap();
    let (tx, frames) = std::sync::mpsc::channel();
    let read = run_scrcpy_stream(
        session,
        "fixture".into(),
        rx,
        Arc::new(|_| {}),
        Arc::new(move |bytes| {
            let f = PreviewFramePacket::decode_binary_frame(&bytes).unwrap();
            tx.send((f.width, f.height, f.sequence, f.is_keyframe))
                .unwrap();
        }),
    );
    tokio::time::timeout(Duration::from_secs(5), read)
        .await
        .unwrap();
    server.await.unwrap();
    assert_eq!(
        frames.try_iter().collect::<Vec<_>>(),
        vec![
            (1280, 720, 0, false),
            (1280, 720, 1, true),
            (720, 1280, 2, false),
            (720, 1280, 3, true)
        ]
    );
}

#[tokio::test]
async fn legacy_retries_network_failure_then_waits_for_approval() {
    let _guard = FIXTURE_LOCK.lock().await;
    let dir = Fixture(std::env::temp_dir().join(format!("tv-studio-test-{}", Uuid::new_v4())));
    fs::create_dir(&dir.0).unwrap();
    let path = dir.0.join("fake adb");
    fs::write(
        &path,
        r#"#!/bin/sh
case "$*" in
  "connect 192.0.2.9:5555")
    echo attempt >> "$0.count"
    if [ ! -e "$0.started" ]; then
      touch "$0.started"
      echo "failed to connect to '192.0.2.9:5555': No route to host" >&2
      exit 1
    fi
    echo "failed to authenticate to 192.0.2.9:5555" ;;
  "devices -l")
    if [ -e "$0.allowed" ]; then
      echo "192.0.2.9:5555 device model:Test_TV"
    else
      echo "192.0.2.9:5555 unauthorized"
    fi ;;
  *) exit 1 ;;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    let runner = AdbRunner::new(ResolvedAdb {
        path: path.clone(),
        source: AdbSource::Bundled,
    });
    let result = connect_device(
        &runner,
        &ConnectRequest {
            host: "192.0.2.9".into(),
            port: 5555,
            mode: ConnectionMode::LegacyTcp,
            set_active: Some(true),
        },
    )
    .await
    .unwrap();
    assert_eq!(result.state, AdbDeviceState::Unauthorized);
    fs::write(path.with_extension("allowed"), []).unwrap();
    let devices = tv_studio_lib::adb::list_devices(&runner).await.unwrap();
    assert_eq!(devices[0].serial, result.serial);
    assert_eq!(devices[0].state, AdbDeviceState::Device);
    assert_eq!(
        fs::read_to_string(path.with_extension("count"))
            .unwrap()
            .lines()
            .count(),
        2
    );
}
