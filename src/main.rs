use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::process::Command;
use std::thread;
use std::time::Duration;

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

fn send_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &str) {
    let response = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n{}",
        status, content_type, body.len(), body
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
    let _ = stream.shutdown(Shutdown::Write);
}

fn send_file(stream: &mut TcpStream, filepath: &str) {
    match fs::read_to_string(filepath) {
        Ok(content) => {
            send_response(stream, "200 OK", "text/html; charset=UTF-8", &content);
        }
        Err(e) => {
            eprintln!("Could not read file {}: {}", filepath, e);
            send_response(stream, "404 Not Found", "text/plain", "File not found");
        }
    }
}

fn handle_client(mut stream: TcpStream, server_ip: &str, server_mac: &str) {
    // Prevent a slow/stuck client from blocking this thread indefinitely.
    let timeout = Some(Duration::from_secs(5));
    if stream.set_read_timeout(timeout).is_err() || stream.set_write_timeout(timeout).is_err() {
        return;
    }

    let mut buffer = [0u8; 4096];

    match stream.read(&mut buffer) {
        Ok(n) => {
            let request = String::from_utf8_lossy(&buffer[..n]);

            if request.starts_with("GET / ") {
                send_file(&mut stream, "index.html");
            } else if request.starts_with("GET /status") {
                let online = is_server_online(server_ip);
                let json = format!(r#"{{"online":{}}}"#, online);
                send_response(&mut stream, "200 OK", "application/json", &json);
            } else if request.starts_with("POST /wake") {
                let success = send_wake_on_lan(server_mac);
                let json = format!(r#"{{"success":{}}}"#, success);
                send_response(&mut stream, "200 OK", "application/json", &json);
            } else {
                send_response(&mut stream, "404 Not Found", "text/plain", "Not Found");
            }
        }
        Err(e) => {
            eprintln!("Read error from {}: {}", stream.peer_addr().map_or("?".into(), |a| a.to_string()), e);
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
        match stream {
            Ok(stream) => {
                let server_ip = server_ip.clone();
                let server_mac = server_mac.clone();
                thread::spawn(move || {
                    handle_client(stream, &server_ip, &server_mac);
                });
            }
            Err(e) => {
                eprintln!("Accept error: {}", e);
            }
        }
    }

    println!("No incoming connections, shutting down");

    Ok(())
}
