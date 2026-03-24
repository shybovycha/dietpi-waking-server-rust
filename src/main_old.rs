use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;

fn send_wake_on_lan(mac: &str) -> bool {
    println!("Wakeing server {}", mac);
    Command::new("wakeonlan")
        .arg(mac)
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

fn is_server_online(ip: &str) -> bool {
    Command::new("ping")
        .args(["-c", "1", "-W", "1", ip])
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

fn send_response(stream: &mut TcpStream, content_type: &str, body: &str) {
    let response = format!(
        "HTTP/1.1 200 OK\r\n\
         Content-Type: {}\r\n\
         Content-Length: {}\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Connection: close\r\n\r\n\
         {}",
        content_type,
        body.len(),
        body
    );

    let _ = stream.write_all(response.as_bytes());
}

fn send_file(stream: &mut TcpStream, filepath: &str) {
    match fs::read_to_string(filepath) {
        Ok(content) => {
            let response = format!(
                "HTTP/1.1 200 OK\r\n\
                 Content-Type: text/html; charset=UTF-8\r\n\
                 Content-Length: {}\r\n\
                 Connection: close\r\n\r\n\
                 {}",
                content.len(),
                content
            );

            let _ = stream.write_all(response.as_bytes());
        }

        Err(e) => {
            println!("Could not read file {}: {}", filepath, e);
            let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\n\r\nFile not found");
        }
    }
}

fn handle_client(mut stream: TcpStream, server_ip: &str, server_mac: &str) {
    let mut buffer = [0u8; 4096];

    if let Ok(n) = stream.read(&mut buffer) {
        let request = String::from_utf8_lossy(&buffer[..n]);

        if request.starts_with("GET / ") {
            send_file(&mut stream, "index.html");
        } else if request.starts_with("GET /status") {
            let online = is_server_online(server_ip);
            let json = format!(r#"{{"online":{}}}"#, online);
            send_response(&mut stream, "application/json", &json);
        } else if request.starts_with("POST /wake") {
            let success = send_wake_on_lan(server_mac);
            let json = format!(r#"{{"success":{}}}"#, success);
            send_response(&mut stream, "application/json", &json);
        }
    }
}

fn main() -> std::io::Result<()> {
    let server_mac = env::var("SERVER_MAC")
        .ok()
        .filter(|s| !s.is_empty())
        .expect("SERVER_MAC env var must be set");
    let server_ip = env::var("SERVER_IP")
        .ok()
        .filter(|s| !s.is_empty())
        .expect("SERVER_IP envvar must be set");
    let port: u16 = env::var("PORT")
        .and_then(|s| s.parse::<u16>().map_err(|_| env::VarError::NotPresent))
        .unwrap_or(8080);

    let listener = TcpListener::bind(format!("0.0.0.0:{}", port))?;
    println!("Monitoring server {} / {}", server_ip, server_mac);
    println!("Wake server running on port {}", port);

    for stream in listener.incoming() {
        if let Ok(stream) = stream {
            handle_client(stream, &server_ip, &server_mac);
        }
    }

    println!("No incoming connections, shutting down");

    Ok(())
}
