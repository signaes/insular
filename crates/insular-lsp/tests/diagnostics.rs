//! Integration test for LSP diagnostics.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};

fn spawn_server() -> Child {
    Command::new(env!("CARGO_BIN_EXE_insular-lsp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("cannot spawn insular-lsp")
}

fn write_message(stdin: &mut ChildStdin, message: &serde_json::Value) {
    let body = serde_json::to_string(message).expect("valid json");
    let header = format!("Content-Length: {}\r\n\r\n{}", body.len(), body);
    stdin
        .write_all(header.as_bytes())
        .expect("cannot write to stdin");
    stdin.flush().expect("cannot flush stdin");
}

fn read_message<R: Read>(reader: &mut BufReader<R>) -> serde_json::Value {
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
    serde_json::from_slice(&body).expect("body is valid json")
}

#[test]
fn publishes_diagnostics_on_did_open() {
    let mut child = spawn_server();
    let stdin = child.stdin.as_mut().expect("stdin is piped");
    let stdout = child.stdout.as_mut().expect("stdout is piped");
    let mut reader = BufReader::new(stdout);

    let initialize = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "processId": std::process::id(),
            "rootUri": serde_json::Value::Null,
            "capabilities": {}
        }
    });
    write_message(stdin, &initialize);

    let init_response = read_message(&mut reader);
    assert_eq!(init_response["id"], 1);

    let initialized = serde_json::json!({
        "jsonrpc": "2.0",
        "method": "initialized",
        "params": {}
    });
    write_message(stdin, &initialized);

    let did_open = serde_json::json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didOpen",
        "params": {
            "textDocument": {
                "uri": "file:///tmp/site/pages/index.html",
                "languageId": "html",
                "version": 1,
                "text": "<div :foo></div>"
            }
        }
    });
    write_message(stdin, &did_open);

    let mut found = false;
    for _ in 0..5 {
        let message = read_message(&mut reader);
        if message["method"] == "textDocument/publishDiagnostics" {
            let diagnostics = &message["params"]["diagnostics"];
            assert!(diagnostics.is_array());
            assert!(
                diagnostics.as_array().unwrap().iter().any(|d| d["message"]
                    .as_str()
                    .unwrap_or("")
                    .contains("unknown directive")),
                "expected unknown directive diagnostic, got {diagnostics:?}"
            );
            found = true;
            break;
        }
    }

    let _ = child.kill();
    let _ = child.wait();

    assert!(found, "never received publishDiagnostics");
}
