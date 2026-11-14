use std::env;
use std::io;
use std::process::exit;
use std::net::{SocketAddr, ToSocketAddrs};
use socket2::{Domain, Protocol, Socket, Type, SockAddr};
use std::thread;
use std::time::Duration;

const SERVER_PORT: u16 = 4950;

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: {} <hostname> <message>", args[0]);
        exit(1);
    }
    let addrs: Vec<SocketAddr> = (
        args[1].as_str(), SERVER_PORT
    ).to_socket_addrs()?.filter(|addr| addr.is_ipv6()).collect();

    let Some(addr) = addrs.first() else {
        eprintln!("No IPv6 addresses found for {}", args[1]);
        exit(1);
    };
    let message = &args[2];

    let socket = Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::UDP))?;
    
    // Sleep for 1 second
    socket.connect(&SockAddr::from(*addr))?;

    for i in 1..=2 {
        match socket.send(message.as_bytes()) {
            Ok(n) => println!("talker: sent {} bytes to {}", n, addr),
            Err(e) => {
                eprintln!("talker: send failed: {}", e);
                break;
            }
        }
        thread::sleep(Duration::from_millis(250));
    }
    Ok(())
}