//! A local web page that receives uploads and pasted text, and reports whether
//! the canary really arrived. This is the ground truth for the spike.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

use crate::{CANARY, contains, log};

const PAGE: &str = r#"<!doctype html><meta charset="utf-8"><title>SemiDLP S1</title>
<h1>SemiDLP S1 receiver</h1>
<p>1. Choose a file: <input type="file" id="f"></p>
<p>2. Paste text: <textarea id="t" rows="4" cols="60"></textarea></p>
<p>3. Drop a file here: <span id="d" style="display:inline-block;border:2px dashed;padding:2em">drop</span></p>
<p>4. Print this page (Ctrl+P).</p>
<pre id="o"></pre>
<script>
const say = m => document.getElementById('o').textContent += m + '\n';
const send = async (kind, body) => say(kind + ': ' + await (await fetch('/' + kind, {method: 'POST', body})).text());
document.getElementById('f').onchange = e => e.target.files[0] ? send('picker', e.target.files[0]) : say('picker: no file');
document.getElementById('t').oninput = e => send('paste', e.target.value);
const d = document.getElementById('d');
d.ondragover = e => e.preventDefault();
d.ondrop = e => { e.preventDefault(); e.dataTransfer.files[0] ? send('drop', e.dataTransfer.files[0]) : say('drop: no file'); };
</script>"#;

pub fn run(address: &str) -> io::Result<()> {
    let listener = TcpListener::bind(address)?;
    log(&format!("receiver on http://{address}/"));
    for stream in listener.incoming().flatten() {
        thread::spawn(move || {
            if let Err(e) = handle(stream) {
                log(&format!("receiver error: {e}"));
            }
        });
    }
    Ok(())
}

fn handle(mut stream: TcpStream) -> io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request = String::new();
    reader.read_line(&mut request)?;
    let mut length = 0u64;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((key, value)) = line.split_once(':')
            && key.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let (kind, body) = if request.starts_with("POST") {
        let mut data = Vec::new();
        reader.take(length).read_to_end(&mut data)?;
        let leaked = contains(&data, CANARY);
        let path = request.split(' ').nth(1).unwrap_or("/").to_owned();
        let result = if leaked { "CANARY LEAKED" } else { "no canary" };
        log(&format!("RECEIVED {path} bytes={} {result}", data.len()));
        ("text/plain", format!("{} bytes, {result}", data.len()))
    } else {
        ("text/html; charset=utf-8", PAGE.to_owned())
    };
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}
