use std::io;
use std::ptr;

const STDIN: i32 = 0;

fn main() -> io::Result<()> {
    // the libc::timeval is a struct that represents a time value
    let mut tv = libc::timeval {
        tv_sec: 2,
        tv_usec: 500_000
    };
    
    // the libc::fd_set is a struct that represents a set of file descriptors
    // this is unsafe because it's a C-style struct and we're initializing it manually
    let mut readfds: libc::fd_set = unsafe { std::mem::zeroed() };
    // you take a raw pointer to the fd_set and pass it to the FD_ZERO function 
    unsafe {
        libc::FD_ZERO(&mut readfds);
        // you take a raw pointer to the fd_set and pass it to the FD_SET function which adds the file descriptor to the set
        // STDIN is the file descriptor for standard input (0)
        // &mut readfds is a raw pointer to the fd_set
        // its unsafe because nothing checks that the file descriptor is below FD_SETSIZE (1024)
        libc::FD_SET(STDIN, &mut readfds);
    }

    println!("Waiting for input...");

    // the null_mut is a null pointer to the writefds and exceptfds parameters
    // STDIN + 1 is the number of file descriptors to check
    // we have a null pointer for writefds and exceptfds because we're only checking for read events
    let n = unsafe { libc::select(STDIN + 1, &mut readfds, ptr::null_mut(), ptr::null_mut(), &mut tv)};
    if n == -1 {
        let err = io::Error::last_os_error();
        eprintln!("select error");
        return Err(io::Error::last_os_error());
    }
    println!("Select returned: {}", n);
    
    // unsafe block to check if the file descriptor is set
    if unsafe { libc::FD_ISSET(STDIN, &readfds)} {
        println!("Data is available on stdin!");
    } else {
        println!("No data available on stdin");
    }

    Ok(())
}
