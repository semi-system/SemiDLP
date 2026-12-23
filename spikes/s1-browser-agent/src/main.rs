//! Spike S1: do Chrome, Edge and Firefox ask a custom local agent before a
//! file upload, paste or print, when it is configured only through policy?
//!
//! Throwaway code. It blocks anything that contains `CANARY`.

#[cfg(not(windows))]
fn main() {
    eprintln!("This spike only runs on Windows.");
}

#[cfg(windows)]
mod pipe;
#[cfg(windows)]
mod proto;
#[cfg(windows)]
mod receiver;

#[cfg(windows)]
pub const CANARY: &[u8] = b"SEMIDLP-CANARY-7F3A";

#[cfg(windows)]
pub fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[cfg(windows)]
pub fn log(line: &str) {
    use std::sync::LazyLock;
    use std::time::Instant;
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    println!("[{:8.3}] {line}", START.elapsed().as_secs_f64());
}

#[cfg(windows)]
fn main() -> std::io::Result<()> {
    imp::main()
}

#[cfg(windows)]
mod imp {
    use std::fs::{File, OpenOptions};
    use std::io::{self, Read, Write};
    use std::thread;
    use std::time::Instant;

    use prost::Message;

    use crate::proto::{self, AgentToChrome, ChromeToAgent, Request, Response, Rule, TagResult};
    use crate::{CANARY, contains, log, pipe, receiver};

    const INSTANCES: u32 = 8;
    const PROTECTED: &str = r"\\.\pipe\ProtectedPrefix\Administrators\";
    /// Name behind Chromium's generic `local_system_agent` provider.
    const CHROMIUM_NAME: &str = "brcm_chrm_cas";
    /// Name we choose ourselves in the Firefox policy.
    const FIREFOX_NAME: &str = "SemiDLP";
    const RECEIVER: &str = "127.0.0.1:8877";

    pub fn main() -> io::Result<()> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        match args
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .as_slice()
        {
            ["serve"] => {
                serve(&format!("{PROTECTED}{CHROMIUM_NAME}"))?;
                serve(&format!("{PROTECTED}{FIREFOX_NAME}"))?;
                receiver::run(RECEIVER)
            }
            // Receiver only: shows what the browser does when no agent runs.
            ["receive"] => receiver::run(RECEIVER),
            ["squat"] => {
                squat(&format!("{PROTECTED}{CHROMIUM_NAME}"));
                squat(&format!("{PROTECTED}{FIREFOX_NAME}"));
                Ok(())
            }
            ["self-test"] => self_test(),
            _ => {
                eprintln!("usage: s1-browser-agent serve | receive | squat | self-test");
                std::process::exit(2);
            }
        }
    }

    /// Creates every instance first, then serves each one on its own thread.
    fn serve(name: &str) -> io::Result<()> {
        let mut pipes = Vec::new();
        for i in 0..INSTANCES {
            pipes.push(pipe::create(name, i == 0, INSTANCES)?);
        }
        log(&format!("agent on {name}"));
        for mut instance in pipes {
            thread::spawn(move || {
                loop {
                    match pipe::accept(&instance) {
                        Ok(pid) => {
                            log(&format!("connected pid={pid}"));
                            if let Err(e) = session(&mut instance) {
                                log(&format!("session error: {e}"));
                            }
                        }
                        Err(e) => log(&format!("accept error: {e}")),
                    }
                    pipe::disconnect(&instance);
                }
            });
        }
        Ok(())
    }

    fn session(instance: &mut File) -> io::Result<()> {
        while let Some(bytes) = pipe::read_message(instance)? {
            let message = ChromeToAgent::decode(bytes.as_slice()).map_err(io::Error::other)?;
            if let Some(ack) = message.ack {
                log(&format!(
                    "ack status={:?} final_action={:?}",
                    ack.status, ack.final_action
                ));
            }
            if let Some(request) = message.request {
                let started = Instant::now();
                let block = is_sensitive(&request);
                instance.write_all(&respond(&request, block).encode_to_vec())?;
                let url = request.metadata.as_ref().and_then(|m| m.url.as_deref());
                log(&format!(
                    "REQUEST {} reason={} url={} -> {} in {} ms",
                    proto::connector_name(request.connector),
                    proto::reason_name(request.reason),
                    url.unwrap_or("-"),
                    if block { "BLOCK" } else { "ALLOW" },
                    started.elapsed().as_millis()
                ));
            }
        }
        Ok(())
    }

    /// A file that cannot be read counts as sensitive.
    fn is_sensitive(request: &Request) -> bool {
        if let Some(text) = &request.text {
            return contains(text.as_bytes(), CANARY);
        }
        if let Some(path) = &request.file_path {
            return std::fs::read(path).map_or(true, |data| contains(&data, CANARY));
        }
        // Print data needs handle duplication, which this spike leaves out.
        // Blocking every print shows whether the browser obeys.
        request.print.is_some()
    }

    fn respond(request: &Request, block: bool) -> AgentToChrome {
        let rules = if block {
            vec![Rule {
                action: Some(3),
                name: Some("SemiDLP canary".into()),
                id: Some("s1-canary".into()),
            }]
        } else {
            Vec::new()
        };
        let results = request
            .tags
            .iter()
            .map(|tag| TagResult {
                tag: Some(tag.clone()),
                status: Some(1),
                rules: rules.clone(),
            })
            .collect();
        AgentToChrome {
            response: Some(Response {
                request_token: request.request_token.clone(),
                results,
            }),
        }
    }

    /// Run as a standard user: tries to pose as the agent.
    fn squat(name: &str) {
        for first in [true, false] {
            match pipe::create(name, first, INSTANCES) {
                Ok(_) => log(&format!("SQUAT SUCCEEDED first={first} {name}")),
                Err(e) => log(&format!("squat refused first={first} {name}: {e}")),
            }
        }
    }

    /// Checks the protocol code without a browser, on a private pipe name.
    fn self_test() -> io::Result<()> {
        let name = format!(r"\\.\pipe\semidlp-s1-selftest-{}", std::process::id());
        serve(&name)?;
        let canary = String::from_utf8_lossy(CANARY).into_owned();
        let cases = [
            ("clean text", "hello".to_owned(), false),
            ("canary text", canary.clone(), true),
            // Longer than one pipe buffer, with the canary across a boundary.
            ("long text", format!("{}{canary}", "x".repeat(8185)), true),
        ];
        let mut failed = false;
        for (label, text, expect_block) in cases {
            let got = ask(&name, &text)?;
            let ok = got == expect_block;
            failed |= !ok;
            log(&format!(
                "{} {label}: block={got}",
                if ok { "PASS" } else { "FAIL" }
            ));
        }
        // All instances already exist, so nobody can add another one.
        let refused = pipe::create(&name, false, INSTANCES).is_err();
        failed |= !refused;
        log(&format!(
            "{} extra instance refused",
            if refused { "PASS" } else { "FAIL" }
        ));
        if failed {
            std::process::exit(1);
        }
        Ok(())
    }

    fn ask(name: &str, text: &str) -> io::Result<bool> {
        let mut client = OpenOptions::new().read(true).write(true).open(name)?;
        let request = ChromeToAgent {
            request: Some(Request {
                request_token: Some("t1".into()),
                connector: Some(3),
                tags: vec!["dlp".into()],
                text: Some(text.to_owned()),
                ..Default::default()
            }),
            ack: None,
        };
        client.write_all(&request.encode_to_vec())?;
        let mut buffer = [0u8; 4096];
        let count = client.read(&mut buffer)?;
        let reply = AgentToChrome::decode(&buffer[..count]).map_err(io::Error::other)?;
        let response = reply.response.unwrap_or_default();
        if response.request_token.as_deref() != Some("t1") {
            return Err(io::Error::other("token mismatch"));
        }
        Ok(response
            .results
            .iter()
            .any(|r| r.rules.iter().any(|rule| rule.action == Some(3))))
    }
}
