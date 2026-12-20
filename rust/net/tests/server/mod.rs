//! A small web server on this PC (127.0.0.1, a port Windows picks) for the web client's tests: a test says what each
//! path answers, and reads back the requests it got. Each connection is answered on a thread of its own and closed
//! after one answer; the server stops when the test drops it.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// What the server answers for a path.
pub enum Reply {
    /// This status, these headers and this body (with its length).
    Page { status: u16, headers: Vec<(&'static str, String)>, body: Vec<u8> },
    /// One byte every so often, for ever (no length: the body ends when the connection does).
    Drip(Duration),
    /// Bytes as fast as they go, for ever.
    Endless,
    /// Nothing at all: the connection stays open until the client closes it.
    Silent,
    /// The head of a file of `length` bytes and its first bytes, then nothing until the client closes the connection.
    Stops { length: usize, sent: Vec<u8> },
}

impl Reply {
    pub fn ok(body: &str) -> Reply {
        Reply::Page { status: 200, headers: Vec::new(), body: body.as_bytes().to_vec() }
    }

    pub fn status(status: u16) -> Reply {
        Reply::Page { status, headers: Vec::new(), body: b"no page".to_vec() }
    }

    pub fn redirect(status: u16, to: &str) -> Reply {
        Reply::Page { status, headers: vec![("Location", to.to_owned())], body: Vec::new() }
    }
}

/// A request the server got: its path and its whole head (the request line and the headers).
#[derive(Clone, Debug)]
pub struct Request {
    pub path: String,
    pub head: String,
}

pub struct Server {
    pub port: u16,
    stop: Arc<AtomicBool>,
    seen: Arc<Mutex<Vec<Request>>>,
    accepting: Option<JoinHandle<()>>,
}

type Handler = dyn Fn(&str) -> Reply + Send + Sync;

impl Server {
    pub fn start(answer: impl Fn(&str) -> Reply + Send + Sync + 'static) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port on this PC");
        let port = listener.local_addr().expect("its address").port();
        let stop = Arc::new(AtomicBool::new(false));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let answer: Arc<Handler> = Arc::new(answer);
        let (stop2, seen2) = (stop.clone(), seen.clone());
        let accepting = std::thread::spawn(move || {
            for stream in listener.incoming() {
                if stop2.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(stream) = stream else { continue };
                let (answer, seen, stop) = (answer.clone(), seen2.clone(), stop2.clone());
                std::thread::spawn(move || serve(stream, &*answer, &seen, &stop));
            }
        });
        Server { port, stop, seen, accepting: Some(accepting) }
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    pub fn requests(&self) -> Vec<Request> {
        self.seen.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // (one more connection wakes the accepting thread, which then sees the stop)
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        if let Some(t) = self.accepting.take() {
            let _ = t.join();
        }
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        _ => "Other",
    }
}

fn serve(mut stream: TcpStream, answer: &Handler, seen: &Mutex<Vec<Request>>, stop: &AtomicBool) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        match stream.read(&mut byte) {
            Ok(1) => head.push(byte[0]),
            _ => return,
        }
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    let path = head.split_whitespace().nth(1).unwrap_or("").to_owned();
    seen.lock().unwrap_or_else(|e| e.into_inner()).push(Request { path: path.clone(), head });
    match answer(&path) {
        Reply::Page { status, headers, body } => {
            let mut out = format!(
                "HTTP/1.1 {status} {}\r\nContent-Length: {}\r\nConnection: close\r\n",
                reason(status),
                body.len()
            );
            for (k, v) in headers {
                out.push_str(&format!("{k}: {v}\r\n"));
            }
            out.push_str("\r\n");
            let _ = stream.write_all(out.as_bytes());
            let _ = stream.write_all(&body);
        }
        Reply::Drip(every) => {
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n");
            while !stop.load(Ordering::SeqCst) && stream.write_all(b"x").is_ok() {
                std::thread::sleep(every);
            }
        }
        Reply::Endless => {
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n");
            let chunk = vec![b'x'; 1 << 16];
            while !stop.load(Ordering::SeqCst) && stream.write_all(&chunk).is_ok() {}
        }
        // (the client sends nothing more: the read ends when it closes the connection, or after the 10 s above)
        Reply::Silent => {
            let _ = stream.read(&mut byte);
        }
        Reply::Stops { length, sent } => {
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n");
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&sent);
            let _ = stream.read(&mut byte);
        }
    }
}
