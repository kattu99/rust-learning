use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddrV4};


fn main() {

    // Converting Ip addresses (inet_pton, inet_ntop)
    let v4: Ipv4Addr = "10.12.110.57".parse().unwrap();          // inet_pton(AF_INET, ...)
    let v6: Ipv6Addr = "2001:db8:63b3:1::3490".parse().unwrap(); // inet_pton(AF_INET6, ...)
    let s: String = v4.to_string();                              // inet_ntop, no buffer sizes needed
    let sa = SocketAddrV4::new(v4, 3490);                        // a filled-in sockaddr_in

    // Byte Order
    // 3490 is 0x0DA2. Big-endian (network order) stores it as [0x0D, 0xA2];
    // little-endian (x86, Apple Silicon) stores it as [0xA2, 0x0D].
    let port: u16 = 3490;

    // to_be: htons. Returns a u16 whose in-memory bytes are big-endian.
    // On a little-endian machine the bytes get swapped, so printing `wire`
    // shows 0xA20D (41485), not 3490. On a big-endian machine it's a no-op.
    let wire = port.to_be();

    // from_be: ntohs. Treats `wire` as big-endian and converts it back to
    // host order, so `back == 3490` again.
    let back = u16::from_be(wire);

    // to_be_bytes: gives the big-endian bytes as an array, [0x0D, 0xA2].
    // Usually more useful than to_be because you write bytes, not integers,
    // into a network buffer.
    let bytes = port.to_be_bytes();

    // from_be_bytes: the reverse. Builds a u16 from bytes read off the wire,
    // so `parsed == 3490`.
    // There are also to_le/from_le/to_le_bytes/from_le_bytes, and
    // to_ne_bytes/from_ne_bytes (native endian, i.e. whatever this machine uses).
    // The same methods exist on u32 (htonl/ntohl), u64, i32, etc.
    let parsed = u16::from_be_bytes(bytes);

    // Subnets
    let ip: Ipv4Addr = "192.168.1.5".parse().unwrap();
    let prefix = 24; 
    // /24 means the top 24 bits are 1s: 0xFFFFFF00 = 255.255.255.0
    let mask = u32::MAX << (32 - prefix);

    // u32::from(ip): turns the Ipv4Addr into one 32-bit number, with the first
    // octet as the most significant byte. 192.168.1.5 -> 0xC0A80105.
    // This is a plain number, so you don't need to worry about byte order here.
    // `& mask` clears the host bits: 0xC0A80105 & 0xFFFFFF00 = 0xC0A80100.
    // Ipv4Addr::from(...): the reverse, turns that u32 back into an address
    // (192.168.1.0). Both work because std implements From<Ipv4Addr> for u32
    // and From<u32> for Ipv4Addr.
    let network = Ipv4Addr::from(u32::from(ip) & mask);
    println!("Network: {}", network); 
    println!("{}", ip.is_private());
}