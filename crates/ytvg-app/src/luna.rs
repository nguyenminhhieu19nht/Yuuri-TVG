//! LunaTranslator's original-text WebSocket. See docs/LUNA.md for setup.

use anyhow::{Result, ensure};
use std::{
    io::ErrorKind,
    net::{Ipv4Addr, SocketAddr, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use tungstenite::{
    Error, Message, WebSocket, client::client_with_config, protocol::WebSocketConfig,
};

const MAX_BYTES: usize = 64 * 1024;
const IO_TIMEOUT: Duration = Duration::from_millis(150);

fn connect(port: u16) -> Result<WebSocket<TcpStream>> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let stream = TcpStream::connect_timeout(&addr, IO_TIMEOUT)?;
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    let config = WebSocketConfig::default()
        .max_frame_size(Some(MAX_BYTES))
        .max_message_size(Some(MAX_BYTES));
    // Upgrade this socket directly. Do not follow redirects to another host.
    let url = format!("ws://{addr}/api/ws/text/origin");
    let (socket, _) = client_with_config(url, stream, Some(config))?;
    Ok(socket)
}

/// Run on a worker thread. Callbacks run inline and should return promptly.
pub fn listen(
    port: u16,
    stop: Arc<AtomicBool>,
    mut on_text: impl FnMut(String),
    mut status: impl FnMut(String),
) -> Result<()> {
    ensure!(
        port != 0,
        "LunaTranslator requires a port between 1 and 65535"
    );
    let stopped = || stop.load(Ordering::Acquire);
    let mut waiting = false;
    while !stopped() {
        if let Ok(mut socket) = connect(port) {
            if stopped() {
                break;
            }
            waiting = false;
            status(format!("Connected to LunaTranslator on port {port}"));
            while !stopped() {
                match socket.read() {
                    Ok(Message::Text(text)) if !stopped() && !text.trim().is_empty() => {
                        on_text(text.to_string());
                    }
                    Ok(Message::Close(_)) => {
                        let _ = socket.flush();
                        break;
                    }
                    // Tungstenite automatically queues pong replies on read.
                    Ok(_) => {}
                    Err(Error::Io(e))
                        if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                    Err(_) => break,
                }
            }
        }
        if !waiting && !stopped() {
            status(format!(
                "Waiting for LunaTranslator Network Service on port {port}. Retrying…"
            ));
            waiting = true;
        }
        let retry = Instant::now() + Duration::from_secs(1);
        while !stopped() && Instant::now() < retry {
            thread::sleep(Duration::from_millis(50));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{net::TcpListener, sync::mpsc};
    use tungstenite::{accept_hdr, handshake::server::Request};

    #[test]
    fn reads_only_original_text_and_reconnects_after_oversize_frame() {
        let server = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = server.local_addr().unwrap().port();
        let (connected, connections) = mpsc::channel();
        thread::spawn(move || {
            for stream in server.incoming().take(2) {
                let socket = accept_hdr(stream.unwrap(), |req: &Request, reply| {
                    assert_eq!(req.uri(), "/api/ws/text/origin");
                    Ok(reply)
                })
                .unwrap();
                connected.send(socket).unwrap();
            }
        });
        let stop = Arc::new(AtomicBool::new(false));
        let (send, recv) = mpsc::channel();
        let (done, finished) = mpsc::channel();
        let flag = stop.clone();
        let worker = thread::spawn(move || {
            listen(port, flag, |text| send.send(text).unwrap(), |_| {}).unwrap();
            done.send(()).unwrap();
        });
        let timeout = Duration::from_secs(3);
        let mut first = connections.recv_timeout(timeout).unwrap();
        first.send(Message::binary(vec![65])).unwrap();
        first.send(Message::text(" \n")).unwrap();
        thread::sleep(IO_TIMEOUT * 2);
        first.send(Message::text(" 合成\nテスト ")).unwrap();
        assert_eq!(recv.recv_timeout(timeout).unwrap(), " 合成\nテスト ");
        first
            .send(Message::text("x".repeat(MAX_BYTES + 1)))
            .unwrap();
        let mut second = connections.recv_timeout(timeout).unwrap();
        second.send(Message::text("second")).unwrap();
        assert_eq!(recv.recv_timeout(timeout).unwrap(), "second");
        stop.store(true, Ordering::Release);
        finished.recv_timeout(Duration::from_secs(1)).unwrap();
        worker.join().unwrap();
    }
}
