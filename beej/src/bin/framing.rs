use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};

fn frame(payload: &[u8]) -> Vec<u8> {
    // reserve for that many bytes, so it doesn't grow dynamically
    let mut out = Vec::with_capacity(2 + payload.len());
    // add the length as a 2-byte header
    out.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    // add the payload
    out.extend_from_slice(payload);
    out
}

fn take_frame(pending: &mut Vec<u8>) -> Option<Vec<u8>> {
    // check if we have enough data to read the header
    let header = pending.get(0..2)?;
    // convert the header to a u16, header[0] is the most significant byte, header[1] is the least significant byte
    let len = u16::from_be_bytes([header[0], header[1]]) as usize;
    // check if we have enough data to read the payload
    if pending.len() < 2 + len {
        return None;
    }
    // extract the payload
    let payload = pending[2..2+len].to_vec();
    // remove the processed data from pending
    pending.drain(..2+len);
    Some(payload)
}

fn main() -> io::Result<()> {
    // Create a TCP listener on localhost
    let listener = TcpListener::bind("[::1]:0")?;
    // connect to the listener
    let mut sender = TcpStream::connect(listener.local_addr()?)?;
    // accept the connection
    let (mut receiver, _) = listener.accept()?;

    let mut wire = Vec::new();
    // create frames and add them to the wire
    for msg in ["hello", "world", "foo", "bar"] {
        wire.extend_from_slice(&frame(msg.as_bytes()));
    }
    // send the wire
    sender.write_all(&wire)?;
    // close the sender
    drop(sender);
    println!("Sent {} bytes", wire.len());

    let mut pending = Vec::new();
    // read data from the receiver, a purposefully small buffer to simulate real-world conditions
    let mut buf = [0u8; 5];

    loop {
        // read data from the receiver
        let n = receiver.read(&mut buf)?;
        if n == 0 {
            break;
        }
        // add the data to our pending buffer
        pending.extend_from_slice(&buf[..n]);
        // extract frames from the pending buffer
        while let Some(frame) = take_frame(&mut pending) {
            println!("Received frame: {}", String::from_utf8_lossy(&frame));
        }
    }

    if !pending.is_empty() {
        println!("connection closed with {} bytes of an incomplete message", pending.len());
    } else {
        println!("connection closed cleanly");
    }


    Ok(())
}