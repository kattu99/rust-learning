
use std::io;
const MY_PORT: u16 = 4950;
const MAX_DATA_SIZE: usize = 100;
use std::net::{IpAddr, Ipv6Addr, SocketAddr, UdpSocket};
use socket2::{Domain, Socket, Type, Protocol};

fn main() -> io::Result<()> {
    println!("listener: listening on port {}", MY_PORT);
    let addr = SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), MY_PORT);

    let socket = Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::UDP))?;

    socket.set_only_v6(true)?;
    socket.bind(&addr.into())?;

    let socket: UdpSocket = socket.into();
    let mut buf = [0u8; MAX_DATA_SIZE];

    let (num_bytes, their_addr) = socket.recv_from(&mut buf)?;
    
    println!("Received {} bytes from {}", num_bytes, their_addr);
    std::thread::sleep(std::time::Duration::from_secs(30));

    Ok(())
}