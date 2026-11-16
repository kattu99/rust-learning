use std::io::{self, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

fn main() -> io::Result<()> {
    // Port 0 means "any free port", kerel 
    let listener = TcpListener::bind("[::1]:0")?;
    let addr = listener.local_addr()?;

    // connect returns as soon as the handshake finishes (kernel queues in backlog)
    let mut sender = TcpStream::connect(addr)?;
    let mut receiver = listener.accept()?.0;

    // set non-blocking so we can write as much as we want without blocking
    sender.set_nonblocking(true)?;

    // the vec! makes a Vec, which can be huge without using up the stack 
    let data = vec![b'x'; 10*1024*1024];
    let mut sent = 0;

    // &data is everything from where you got to, to the unsent part
    // It's the bug + total and every partial write moves the start forward
    // write --- != write_all so you see partial count
    send_until_full(&mut sender, &data, &mut sent)?;

    let mut buf = vec![0u8; 1024 * 1024];
    receiver.read_exact(&mut buf)?;

    println!("Received {} bytes", buf.len());
    thread::sleep(Duration::from_millis(100));

    send_until_full(&mut sender, &data, &mut sent)?;

    println!("Sent {} bytes", sent);
    Ok(())
}

fn send_until_full(sender: &mut TcpStream, data: &[u8], sent: &mut usize) -> io::Result<()> {
    while *sent < data.len() {
        match sender.write(&data[*sent..]) {
            Ok(n) => {
                *sent += n;
                println!("write accepted {n} bytes (total {})", *sent);
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                println!("write would block");
                return Ok(()); 
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/*
1. When write accepts 4 MB out of 10, where did those 4 MB go, and what happened to the other 6?
They go into the kernel's send buffer, and the other 6 end up not being sent. 

2. Why did the first write return a number, while the next one returned WouldBlock?
The first write returned a number because it was able to write some data to the kernel's send buffer. The next one returned WouldBlock because the kernel's send buffer was full.

3. Why is write_all risky on a non-blocking socket, and why is it fine on a blocking one?
The write_all keeps writing until data is sent, but on a non-blocking socket it returns an error and you can't tell how many were sent, 
so you should just call write and keep count. 

4. What does &data[*sent..] do, and which part of Beej's sendall does it replace?
It uses slicing to create a view from the *sent which takes a copy of the reference and takes a slice of that data starting from the sent position. It doesn't copy the data, it just creates a view.

5. After the receiver read 1 MiB, the sender could write more. Who told the sender's kernel that there was room?
the receiver's kernel told the sender's kernel that there was room by sending a notification when the buffer had space.

6. Back to the frozen chat from Part 5: in pollserver.rs, what would each client need to keep track of, and which poll flag would you add to events, so that a slow client can't freeze everyone else?
(not sure)
*/