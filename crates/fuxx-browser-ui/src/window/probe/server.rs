//! The pages the self-tests open, served on 127.0.0.1.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};

/// The probe's main page: a heading, a link, a link to a new window, a text field and a
/// button that changes the heading.
const PROBE_PAGE: &str = r#"<!doctype html>
<html><head><meta charset="utf-8"><title>fuxx probe</title></head>
<body>
<h1 id="heading">Hello from fuxx</h1>
<p><a href="/two">page two</a> <a href="/two" target="_blank">page two in a new window</a></p>
<input id="name" type="text" placeholder="your name">
<button id="go" onclick="document.getElementById('heading').textContent = 'Hi, ' + document.getElementById('name').value">Go</button>
</body></html>"#;

/// The page the links lead to.
const PAGE_TWO: &str = r#"<!doctype html>
<html><head><meta charset="utf-8"><title>page two</title></head>
<body><h1>Page two</h1></body></html>"#;

/// A page that replaces `JSON.stringify` with one that throws; its button counts clicks in the
/// title.
const PATCHED_PAGE: &str = r#"<!doctype html>
<html><head><meta charset="utf-8"><title>clicks 0</title>
<script>window.clicks = 0; JSON.stringify = () => { throw new Error('patched'); };</script></head>
<body><button onclick="document.title = 'clicks ' + (++window.clicks)">Count</button></body></html>"#;

/// A page whose Content-Security-Policy allows no script at all (as strict sites do).
const LOCKED_PAGE: &str = r#"<!doctype html>
<html><head><meta charset="utf-8"><title>locked</title></head>
<body><h1>Locked page</h1><button>Press</button></body></html>"#;

/// A page with parts to pick, and listeners that count what they hear.
const PICK_PAGE: &str = include_str!("pick.html");

/// A page with everything an agent does to one, whose scripts have replaced some of JavaScript's own.
const DRIVE_PAGE: &str = include_str!("drive.html");

/// A field for a frame, which tells the page around it what is in it.
const FIELD_PAGE: &str = "<body style='margin:0'><input id=f style='position:absolute;left:10px;top:10px;width:150px;height:24px'>\
     <script>f.oninput = () => parent.postMessage(f.value, '*')</script>";

/// The script its Save button says it is made in, as a dev server serves one: the map inline, and its line 5 written on
/// line 8.
const CARD: &str = "// 1\n// 2\n// 3\n// 4\n                        made();\n\
                    //# sourceMappingURL=data:application/json;base64,eyJ2ZXJzaW9uIjozLCJzb3VyY2VzIjpbIkNhcmQudHN4Il0sIm5hbWVzIjpbXSwibWFwcGluZ3MiOiI7Ozs7d0JBT0EifQ==";

/// Serve the probe's pages on 127.0.0.1 (one thread per connection, for as long as the probe
/// runs); the port.
pub fn serve_probe_pages() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("couldn't start the test server: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || serve_one(stream));
        }
    });
    Ok(port)
}

/// How long `/slow` takes to answer.
const SLOW: std::time::Duration = std::time::Duration::from_millis(600);

/// Answer one request: `/`, `/two`, `/slow` (the same, later), `/drive`, `/locked` (with a no-script CSP), `/pick` (its own scripts and styles only), the
/// script it names, or 404.
fn serve_one(stream: TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(&stream);
    let mut request = String::new();
    reader.read_line(&mut request)?;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? <= 2 {
            break;
        }
    }
    let address = request.split_whitespace().nth(1).unwrap_or("/");
    let path = address.split('?').next().unwrap_or(address);
    let (status, extra, body) = match path {
        "/" => ("200 OK", "", PROBE_PAGE),
        "/two" => ("200 OK", "", PAGE_TWO),
        "/slow" => {
            std::thread::sleep(SLOW);
            ("200 OK", "", PAGE_TWO)
        }
        "/patched" => ("200 OK", "", PATCHED_PAGE),
        "/locked" => (
            "200 OK",
            "Content-Security-Policy: default-src 'none'\r\n",
            LOCKED_PAGE,
        ),
        "/pick" => (
            "200 OK",
            "Content-Security-Policy: default-src 'none'; frame-src 'self'; script-src 'nonce-fuxx'; \
             style-src 'nonce-fuxx'; style-src-attr 'unsafe-inline'; require-trusted-types-for 'script'\r\n",
            PICK_PAGE,
        ),
        "/drive" => ("200 OK", "", DRIVE_PAGE),
        "/src/Card.tsx" => ("200 OK", "", CARD),
        "/field" => ("200 OK", "", FIELD_PAGE),
        _ => ("404 Not Found", "", ""),
    };
    let mut stream = &stream;
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nConnection: close\r\n{extra}\r\n{body}",
        body.len()
    )
}

/// A local port nothing listens on (just freed).
pub fn unused_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    Ok(listener.local_addr().map_err(|e| e.to_string())?.port())
}
