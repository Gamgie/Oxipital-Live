//! WebSocket client to Unity's LiveServer, on its own thread.
//!
//! The thread connects (and reconnects every second while Unity is not in Play mode), asks for the whole tree,
//! listens to every value and the preset list, then forwards each message to the engine node through a channel and
//! wakes it. Outgoing commands come the other way through another channel.

use super::live::{self, Message};
use std::io::ErrorKind;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::JoinHandle;
use std::time::Duration;
use tungstenite::{Message as WsMessage, WebSocket};

pub enum Incoming {
    Connected,
    Disconnected(String),
    Message(Message),
}

/// Latest frame of the binary position stream, shared with the 3D view (read through an app operation).
#[derive(Default)]
pub struct StreamFrame {
    pub bytes: Vec<u8>,
    pub sequence: u64,
}

pub type SharedFrame = Arc<std::sync::Mutex<StreamFrame>>;

pub struct Transport {
    outgoing: Sender<String>,
    pub incoming: Receiver<Incoming>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Transport {
    pub fn start(
        host: String,
        port: u16,
        frame: SharedFrame,
        wake: impl Fn() + Send + 'static,
    ) -> Transport {
        let (out_tx, out_rx) = mpsc::channel::<String>();
        let (in_tx, in_rx) = mpsc::channel::<Incoming>();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        let thread = std::thread::Builder::new()
            .name("golden-oxipital-link".into())
            .spawn(move || run(host, port, out_rx, in_tx, frame, stop_thread, wake))
            .ok();
        Transport {
            outgoing: out_tx,
            incoming: in_rx,
            stop,
            thread,
        }
    }

    /// Queues a command; dropped while disconnected (the state is sent again on connection).
    pub fn send(&self, text: String) {
        let _ = self.outgoing.send(text);
    }
}

impl Drop for Transport {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(
    host: String,
    port: u16,
    outgoing: Receiver<String>,
    incoming: Sender<Incoming>,
    frame: SharedFrame,
    stop: Arc<AtomicBool>,
    wake: impl Fn(),
) {
    let mut last_error = String::new();
    while !stop.load(Ordering::Relaxed) {
        match connect(&host, port) {
            Ok(mut socket) => {
                last_error.clear();
                // Commands queued while disconnected refer to an old state
                while outgoing.try_recv().is_ok() {}
                let _ = incoming.send(Incoming::Connected);
                wake();
                let reason = serve(&mut socket, &outgoing, &incoming, &frame, &stop, &wake);
                let _ = socket.close(None);
                let _ = incoming.send(Incoming::Disconnected(reason));
                wake();
            }
            Err(error) => {
                if error != last_error {
                    let _ = incoming.send(Incoming::Disconnected(error.clone()));
                    wake();
                    last_error = error;
                }
            }
        }
        for _ in 0..10 {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

fn connect(host: &str, port: u16) -> Result<WebSocket<TcpStream>, String> {
    let address = (host, port)
        .to_socket_addrs()
        .map_err(|e| format!("{host}:{port}: {e}"))?
        .next()
        .ok_or_else(|| format!("{host}: no address"))?;
    let stream = TcpStream::connect_timeout(&address, Duration::from_secs(2))
        .map_err(|e| format!("Unity is not reachable at {host}:{port} ({e}). Is the scene in Play mode with a LiveServer?"))?;
    stream.set_nodelay(true).ok();
    let url = format!("ws://{host}:{port}/");
    let (socket, _) = tungstenite::client(url.as_str(), stream)
        .map_err(|e| format!("WebSocket handshake: {e}"))?;
    socket
        .get_ref()
        .set_read_timeout(Some(Duration::from_millis(20)))
        .map_err(|e| e.to_string())?;
    Ok(socket)
}

fn serve(
    socket: &mut WebSocket<TcpStream>,
    outgoing: &Receiver<String>,
    incoming: &Sender<Incoming>,
    frame: &SharedFrame,
    stop: &AtomicBool,
    wake: &impl Fn(),
) -> String {
    for text in [
        live::command("HOST_INFO", serde_json::Value::Null),
        live::command("GET", "/".into()),
        live::command("LISTEN", "/".into()),
        live::command("PRESET_LIST", serde_json::Value::Null),
    ] {
        if let Err(e) = socket.send(WsMessage::Text(text.into())) {
            return e.to_string();
        }
    }
    loop {
        if stop.load(Ordering::Relaxed) {
            return "stopped".into();
        }
        loop {
            match outgoing.try_recv() {
                Ok(text) => {
                    if let Err(e) = socket.write(WsMessage::Text(text.into())) {
                        return e.to_string();
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return "stopped".into(),
            }
        }
        if let Err(e) = socket.flush() {
            if !is_timeout(&e) {
                return e.to_string();
            }
        }
        let mut received = false;
        loop {
            match socket.read() {
                Ok(WsMessage::Text(text)) => match serde_json::from_str::<Message>(text.as_str()) {
                    Ok(message) => {
                        let _ = incoming.send(Incoming::Message(message));
                        received = true;
                    }
                    Err(e) => eprintln!("Golden Oxipital: unreadable message from Unity: {e}"),
                },
                Ok(WsMessage::Binary(bytes)) => {
                    if let Ok(mut latest) = frame.lock() {
                        latest.bytes.clear();
                        latest.bytes.extend_from_slice(&bytes);
                        latest.sequence += 1;
                    }
                }
                Ok(WsMessage::Close(_)) => {
                    return "Unity closed the connection (Play mode stopped?)".into();
                }
                Ok(_) => {}
                Err(e) if is_timeout(&e) => break,
                Err(e) => return e.to_string(),
            }
        }
        if received {
            wake();
        }
    }
}

fn is_timeout(error: &tungstenite::Error) -> bool {
    matches!(error, tungstenite::Error::Io(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut))
}
