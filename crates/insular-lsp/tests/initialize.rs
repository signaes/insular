//! Integration tests for the `insular-lsp` binary.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};

#[test]
fn binary_responds_to_initialize() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_insular-lsp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("cannot spawn insular-lsp");

    let request = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"processId":12345,"rootUri":"file:///tmp/site","capabilities":{}}}"#;
    let message = format!("Content-Length: {}\r\n\r\n{}", request.len(), request);

    let mut stdin = child.stdin.take().expect("stdin is piped");
    stdin
        .write_all(message.as_bytes())
        .expect("cannot write to stdin");
    stdin.flush().expect("cannot flush stdin");

    let stdout = child.stdout.take().expect("stdout is piped");
    let mut reader = BufReader::new(stdout);
    let response = read_body(&mut reader);

    assert!(response.contains("\"jsonrpc\":\"2.0\""));
    assert!(response.contains("\"id\":1"));
    assert!(response.contains("\"capabilities\""));
    assert!(response.contains("\"textDocumentSync\""));

    let shutdown = r#"{"jsonrpc":"2.0","id":2,"method":"shutdown","params":null}"#;
    let message = format!("Content-Length: {}\r\n\r\n{}", shutdown.len(), shutdown);
    stdin
        .write_all(message.as_bytes())
        .expect("cannot write to stdin");
    stdin.flush().expect("cannot flush stdin");
    let response = read_body(&mut reader);
    assert!(response.contains("\"id\":2"));

    let exit = r#"{"jsonrpc":"2.0","method":"exit","params":null}"#;
    let message = format!("Content-Length: {}\r\n\r\n{}", exit.len(), exit);
    stdin
        .write_all(message.as_bytes())
        .expect("cannot write to stdin");
    stdin.flush().expect("cannot flush stdin");
    drop(stdin);

    let status = child.wait().expect("server exits");
    assert!(status.success());
}

fn read_body<R: Read>(reader: &mut BufReader<R>) -> String {
    let mut header = String::new();
    reader
        .read_line(&mut header)
        .expect("cannot read content-length header");

    let length: usize = header
        .trim()
        .strip_prefix("Content-Length: ")
        .expect("missing content-length header")
        .parse()
        .expect("invalid content-length");

    header.clear();
    reader
        .read_line(&mut header)
        .expect("cannot read empty separator");

    let mut body = vec![0; length];
    reader.read_exact(&mut body).expect("cannot read body");
    String::from_utf8(body).expect("body is utf-8")
}
