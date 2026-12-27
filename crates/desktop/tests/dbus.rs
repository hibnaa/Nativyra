//! Messages that ended the D-Bus connection of unpatched zbus 5
//! (RUSTSEC-2026-0724). See third_party/README.md.
#![cfg(target_os = "linux")]
use std::{
    io::{Read, Write},
    os::unix::{fs::MetadataExt, net::UnixStream},
    time::Duration,
};
use zbus::{block_on, connection::Builder};

struct Service;
#[zbus::interface(name = "org.example.Service")]
impl Service {
    fn ping(&self) -> u32 {
        42
    }
}

fn pad(bytes: &mut Vec<u8>) {
    bytes.resize(bytes.len().next_multiple_of(8), 0);
}

/// A little-endian method call with an additional header field.
fn call(serial: u32, flags: u8, extra: &[u8]) -> Vec<u8> {
    let mut fields = vec![];
    for (code, kind, value) in [
        (1, b'o', "/service"),
        (2, b's', "org.example.Service"),
        (3, b's', "Ping"),
    ] {
        pad(&mut fields);
        fields.extend([code, 1, kind, 0]);
        fields.extend((value.len() as u32).to_le_bytes());
        fields.extend(value.as_bytes());
        fields.push(0);
    }
    if !extra.is_empty() {
        pad(&mut fields);
        fields.extend(extra);
    }
    let mut message = vec![b'l', 1, flags, 1, 0, 0, 0, 0];
    message.extend(serial.to_le_bytes());
    message.extend((fields.len() as u32).to_le_bytes());
    message.extend(fields);
    pad(&mut message);
    message
}

/// Whether a service still answers after a message.
fn answers_after(flags: u8, extra: &[u8]) -> bool {
    let (mut client, server) = UnixStream::pair().unwrap();
    let service = std::thread::spawn(move || {
        block_on(async {
            let guid = "0123456789abcdef0123456789abcdef";
            let builder = Builder::async_io_unix_stream(server);
            let builder = builder.server(guid).unwrap().p2p();
            let builder = builder.serve_at("/service", Service).unwrap();
            // Ends when the client hangs up.
            builder.build().await.unwrap().closed().await
        })
    });
    let wait = Some(Duration::from_secs(10));
    client.set_read_timeout(wait).unwrap();
    let uid = std::fs::metadata("/proc/self").unwrap().uid().to_string();
    let uid: String = uid.bytes().map(|b| format!("{b:02x}")).collect();
    let login = format!("\0AUTH EXTERNAL {uid}\r\n");
    client.write_all(login.as_bytes()).unwrap();
    let mut buffer = [0; 4096];
    let n = client.read(&mut buffer).unwrap();
    assert!(buffer[..n].starts_with(b"OK"));
    client.write_all(b"BEGIN\r\n").unwrap();
    client.write_all(&call(1, flags, extra)).unwrap();
    // Fails when the service has hung up already.
    let _ = client.write_all(&call(2, 0, &[]));
    // The header field that names the call this is a reply to.
    let reply = [5, 1, b'u', 0, 2, 0, 0, 0];
    let mut received = vec![];
    let answered = loop {
        match client.read(&mut buffer) {
            Ok(n) if n > 0 => received.extend_from_slice(&buffer[..n]),
            _ => break false,
        }
        if received.windows(8).any(|w| w == reply) {
            break true;
        }
    };
    drop(client);
    service.join().unwrap();
    answered
}

#[test]
fn unknown_header_fields_and_flags_do_not_end_the_connection() {
    let mut nested = vec![200, 1, b'v', 0];
    for _ in 0..40 {
        nested.extend([1, b'v', 0]);
    }
    nested.extend([1, b'y', 0, 7]);
    let fields: [(&str, &[u8]); 11] = [
        ("nothing", &[]),
        ("number", &[10, 1, b'u', 0, 1, 0, 0, 0]),
        ("string", &[77, 1, b's', 0, 1, 0, 0, 0, b'x', 0]),
        ("bytes", b"\x63\x02ay\0\0\0\0\x03\0\0\0\x01\x02\x03"),
        ("no elements", b"\x63\x02ax\0\0\0\0\0\0\0\0\0\0\0\0"),
        ("structure", b"\x63\x04(yu)\0\0\x01\0\0\0\x09\0\0\0"),
        // Nobody sent these descriptors.
        ("descriptor", &[255, 1, b'h', 0, 0, 0, 0, 0]),
        (
            "descriptors",
            b"\x63\x02ah\0\0\0\0\x08\0\0\0\x05\0\0\0\x06\0\0\0",
        ),
        (
            "descriptor in a structure",
            b"\x63\x04(yh)\0\0\x01\0\0\0\x09\0\0\0",
        ),
        (
            "descriptor in a dictionary",
            b"\x63\x05a{yv}\0\x08\0\0\0\0\0\0\0\x01\x01h\0\x09\0\0\0",
        ),
        ("nested variants", &nested),
    ];
    for (name, field) in fields {
        assert!(answers_after(0, field), "{name}");
    }
    assert!(answers_after(0x40, &[]), "unknown flag");
}
