'''
Send UDP data to a broadcast address.
- Setting SO_BROADCAST on the socket says "yes, I really mean to broadcast". It protects you from flooding the network by accident, for instance with a mistyped address that happens to end in .255.
- Every machine has to process it. Every machine on the network receives the datagram and its kernel checks it, even if no program is listening on that port.
- IPv6 has no broadcast. It uses multicast instead, for example ff02::1, the "all nodes on this link" group. So broadcast means IPv4.
'''

use std::env;
use std::io;
use std::net::UdpSocket;
use std::process:exit;

const SERVER_PORT: u16 = 4950;

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: {} <message>", args[0]);
        exit(1);
    }

    // An IPv4 UDP Socket, on a free local port
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    // Permission to broadcast
    socket.set_broadcast(true)?;

    let n = socket.send_to(args[1].as_bytes(), "255.255.255.255:{}".parse::<u16>()?)?;
    println!("Sent {} bytes", n);
    Ok(())
}