
use std::io;
use std::net::UdpSocket;
use std::os::fd::AsRawFd;

fn main() -> io::Result<()> {
    let socket = UdpSocket::bind("[::1]:4960")?;
    let mut pfds = [
        libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 },
        libc::pollfd { fd: socket.as_raw_fd(), events: libc::POLLIN, revents: 0 },
    ];

    println!("Hit return or wait 2.5s for timeout");

    let num_events = unsafe { libc::poll(pfds.as_mut_ptr(), pfds.len() as libc::nfds_t, 10_000)};
    if num_events == -1 {
        return Err(io::Error::last_os_error());
    }

    println!("poll returned {num_events}");
    for p in &pfds {
        if p.revents & libc::POLLIN != 0 {
            println!("  fd {}: POLLIN = true", p.fd);
        }
    }
    Ok(())
}
