# System Calls

- These are the functions you call for the kernel to take over

> **Why every address comes with a length (`addrlen`, `tolen`, `fromlen`, `ai_addrlen`)**
>
> The functions take a generic `struct sockaddr *`, which is just a pointer. A pointer doesn't say how big the struct behind it is, and the real struct could be `sockaddr_in` (16 bytes), `sockaddr_in6` (28 bytes), a Unix socket address (~106 bytes) or `sockaddr_storage` (128 bytes). So the length is always passed alongside it:
> - **Passing an address in** (`bind()`, `connect()`, `sendto()`): a plain value, telling the kernel how many bytes to read.
> - **Getting an address back** (`accept()`, `recvfrom()`): a pointer, used both ways. Before the call it holds your buffer's size, so the kernel doesn't write past the end. After the call it holds how many bytes the kernel actually wrote.
>
> C arrays and pointers carry no size of their own, so this pointer-plus-length pattern shows up everywhere (compare `buf` + `len` in `recv()`). In Rust, a slice `&[u8]` carries its length with it.

## `getaddrinfo()`

```c
#include <sys/types.h>
#include <sys/socket.h>
#include <netdb.h>

int getaddrinfo(
    const char *node,
    const char *service,
    const struct addrinfo *hints,
    struct addrinfo **res
);
```
- You get a res which is a linkedlist of results with addrinfo
- node is the host name to connect to
- the serrvice is the port number or name of a service like "telnet" or "http"
- hints point to an addrinfo with more relevant info

### Sample call for server listening to host IP
```c
int status;
struct addrinfo hints;
struct addrinfo *servinfo;  // will point to the results

memset(&hints, 0, sizeof hints); // make sure the struct is empty
hints.ai_family = AF_UNSPEC;     // don't care IPv4 or IPv6
hints.ai_socktype = SOCK_STREAM; // TCP stream sockets
hints.ai_flags = AI_PASSIVE;     // fill in my IP for me

if ((status = getaddrinfo(NULL, "3490", &hints, &servinfo)) != 0) {
    fprintf(stderr, "gai error: %s\n", gai_strerror(status));
    exit(1);
}

// servinfo now points to a linked list of 1 or more
// struct addrinfos

// ... do everything until you don't need servinfo anymore ....

freeaddrinfo(servinfo); // free the linked-lis
```
- `AF_UNSPEC`: accept either IPv4 or IPv6
- `AI_PASSIVE`: fill in the local host's address for us
- On error, `getaddrinfo()` returns non-zero; print it with `gai_strerror()`
- On success, `servinfo` points to a linked list of `addrinfo`s, each holding a `sockaddr` to use later
- Free the list with `freeaddrinfo()` when done

### Sample call for a client connecting to a server

```c
int status;
struct addrinfo hints;
struct addrinfo *servinfo;

memset(&hints, 0, sizeof hints); // make sure its empty
hints.ai_family = AF_UNSPEC
hints.ai_socktype = SOCK_STREAM; // TCP stream sockets

status = getaddrinfo("www.example.net", 3490, &hints, &servinfo);
```

## `socket()` 

```c
#include <sys/types.h>
#include <sys/socket.h>

int socket(int domain, int type, int protocol);
```
- The arguments allow you to say which socket you want
- domain is PF_INET or PF_INET6
- type is SOCK_STREAM or SOCK_DGRAM
- protocol can eb sent to 0 --> getprotobyname() for "tcp" or "udp" 

You can chain getaddrinfo() into this call like this
```c
int s;
struct addrinfo hints, *res;

// do the look up first
getaddrinfo("www.example.com", "http", &hints, &res);

s = socket(res->ai_family, res->ai_socktype, res->ai_protocol);
```

The socket function returns a socket descriptor for later calls

## `bind()`

You want to associate it with a port on your machine so you can listen() to incoming connections. 
The port number is used by the kernel to match an incoming packet to your socket descriptor.
This is for the server not the client. 

```c
#include <sys/types.h>
#include <sys/socket.h>

int bind(int sockfd, struct sockaddr *my_addr, int addrlen);
```

- sockfd is a socket descriptor returned by `socket()`
- myaddr is a pointer to a sockaddr with information about your address like port and IP address
- addrlen is the length in bytes of that address

### Example of binding socket to the host program 

```c

struct addrinfo hints, *res;
int sock fd; 

// first load up address structs with getaddrinfo()

memset(&hints, 0, sizeof hints);
hints.ai_family = AF_UNSPEC;  // use IPv4 or IPv6, whichever
hints.ai_socktype = SOCK_STREAM;
hints.ai_flags = AI_PASSIVE;     // fill in my IP for me, bind to the IP of the host

getaddrinfo(NULL, "3490", &hints, &res);

sockfd = socket(res->ai_family, res->ai_socktype, res->ai_protocol);

// bind it to the port we passed in to getaddrinfo():

bind(sockfd, res->ai_addr, res->ai_addrlen);
```

For re-using the port if its being hogged

```c
int yes=1;
//char yes='1'; // Solaris people use this

// lose the pesky "Address already in use" error message
setsockopt(listener, SOL_SOCKET, SO_REUSEADDR, &yes, sizeof yes);
```
- Works: when the port is only held by leftover connections from a server that just exited (the `TIME_WAIT` state), so you can restart immediately. Must be called before `bind()`.
- Doesn't work: when another process is still actively listening on that port; `bind()` still fails with "Address already in use".

## `connect()`
- connect() initiates a connection from your socket to a remote address and port.
- It's used by clients to establish a connection to a server before sending/receiving data.

```c
#include <sys/types.h>
#include <sys/socket.h>

int connect(int sockfd, struct sockaddr *serv_addr, int addrlen); 
```
- **Arguments:**
  - `sockfd`: the socket file descriptor, returned from `socket()`.
  - `serv_addr`: pointer to a struct sockaddr describing the address and port of the remote server to connect to.
  - `addrlen`: the size in bytes of the struct pointed to by `serv_addr` (e.g. `sizeof(struct sockaddr_in)` for IPv4).

- **Returns:**
  - `0` on success (connection established).
  - `-1` on error, with `errno` set.
  - Common errors: `ECONNREFUSED` (nothing is listening at that address/port), `ETIMEDOUT` (no response within timeout), `EINPROGRESS` (if the socket is non-blocking and connection is still being set up).

- **Blocking/Non-blocking:** By default, `connect()` blocks until the connection is established or fails. For non-blocking connect, see the `O_NONBLOCK` flag with `fcntl()`.

** Code Example**

```c
struct addrinfo hints, *res;
int sockfd;

memset(&hints, 0, sizeof hints);
hints.ai_family = AF_UNSPEC;
hints.ai_socktype = SOCK_STREAM;

getaddrinfo("www.example.com", "3490", &hints, &res);

sockfd = socket(res->ai_family, res->ai_socktype, res->ai_protocol);

connect(sockfd, res->ai_addr, res->ai_addrlen);
```

> **Note:**  
> In the client code above, we didn’t call `bind()`. That’s because as a client, we’re not concerned with which local port we use—we only care about the remote address and port we’re connecting to. The kernel will automatically select an available local port for us. The server will receive our chosen local address and port (assigned by the kernel) when we connect. You don’t have to worry about this unless you have a specific reason for choosing your own local port.



Example:
```c
if (connect(sockfd, res->ai_addr, res->ai_addrlen) == -1) {
    perror("connect");
    // handle error
}
```



## `listen()`

The listen call is simple

```c
int listen(int sockfd, int backlog);
```

- The sockfd is the usual file descriptor from the socket() system call
- backlog is number of connections on the queue
- They wait until you `accept` them.

## `accept()`

- You call accept and it gets the pending connection

```c
#include <sys/types.h>
#include <sys/socket.h>

int accept(int sockfd, struct sockaddr *addr, socklen_t *addrlen);
```

- `sockfd`: the listening socket (already `bind()`ed and `listen()`ed). It isn't used for data; it stays open to accept more clients.
- `addr`: filled in with the client's IP and port. Usually a `struct sockaddr_storage` cast to `struct sockaddr *`, since the client could be IPv4 or IPv6. Pass `NULL` if you don't care.
- `addrlen`: in and out. Set it to `sizeof` your struct before the call so the kernel doesn't overflow it; afterwards it holds how many bytes were actually written.
- Returns: a new socket descriptor for this one connection. Use it for `send()`/`recv()`, then `close()` it. Returns `-1` on error with `errno` set.

```c
struct sockaddr_storage their_addr;
socklen_t addr_size = sizeof their_addr;
int new_fd = accept(sockfd, (struct sockaddr *)&their_addr, &addr_size);
```

Code Fragment

```c
#include <string.h>
#include <sys/types.h>
#include <sys/socket.h>
#include <netdb.h>

#define MYPORT "3490"  // the port users will be connecting to
#define BACKLOG 10     // how many pending connections queue holds

int main(void)
{
    struct sockaddr_storage their_addr;
    socklen_t addr_size;
    struct addrinfo hints, *res;
    int sockfd, new_fd;

    // !! don't forget your error checking for these calls !!

    // first, load up address structs with getaddrinfo():

    memset(&hints, 0, sizeof hints);
    hints.ai_family = AF_UNSPEC;  // use IPv4 or IPv6, whichever
    hints.ai_socktype = SOCK_STREAM;
    hints.ai_flags = AI_PASSIVE;     // fill in my IP for me

    getaddrinfo(NULL, MYPORT, &hints, &res);

    // make a socket, bind it, and listen on it:

    sockfd = socket(res->ai_family, res->ai_socktype,
                                                 res->ai_protocol);
    bind(sockfd, res->ai_addr, res->ai_addrlen);
    listen(sockfd, BACKLOG);

    // now accept an incoming connection:

    addr_size = sizeof their_addr;
    new_fd = accept(sockfd, (struct sockaddr *)&their_addr,
                                                       &addr_size);

    // ready to communicate on socket descriptor
```

## `send()` and `recv()`

```
int send(int sockfd, const void *msg, int len, int flags);
```

- sockfd is the descriptor you send data to 
- msg is a pointer to what you want to send
- len is length of bytes

```
char *msg = "Beej was here!";
int len, bytes_sent;

len = strlen(msg);
bytes_sent = send(sockfd, msg, len, 0)
```
Returns:
- The number of bytes actually sent, which may be less than `len`. If so, it's up to you to call `send()` again with the rest.
- `-1`: error, with `errno` set

`recv()` is the mirror of `send()`:

```c
int recv(int sockfd, void *buf, int len, int flags);
```

- `sockfd`: the socket to read from
- `buf`: the buffer to read into
- `len`: the maximum size of `buf`
- `flags`: usually `0` (see `man recv`)

Returns:
- `> 0`: number of bytes actually read (may be less than `len`)
- `0`: the other side closed the connection
- `-1`: error, with `errno` set



## `sendto()` and `recvfrom()`

- This is for datagram sockets where there's no connected remote host 

This is the same as the call to send
```
int sendto(int sockfd, const void *msg, int len, unsigned int flags,
           const struct sockaddr *to, socklen_t tolen); 
```

```
int recvfrom(int sockfd, void *buf, int len, unsigned int flags,
             struct sockaddr *from, int *fromlen);
```

### How these differ from `send()` / `recv()`
- **Two extra arguments.** With TCP, `connect()`/`accept()` already fixed who's on the other end, so `send()`/`recv()` don't need an address. UDP has no connection, so every call names the other side:
  - `sendto()`: `to`/`tolen` is where this datagram goes. Usually `res->ai_addr` and `res->ai_addrlen` from `getaddrinfo()`.
  - `recvfrom()`: `from`/`fromlen` is filled in with who sent it, so you know where to reply. Same pattern as `accept()`: pass a `sockaddr_storage`, and `fromlen` is in and out.
- **One call = one whole message.** TCP is a byte stream: `send()` may send only part, and one `recv()` can return half a message or two messages glued together. UDP keeps message boundaries: `sendto()` sends the whole datagram or fails, and each `recvfrom()` returns exactly one datagram. If `buf` is too small, the rest of that datagram is thrown away.
- **Returning 0 doesn't mean "closed".** There's no connection to close, so `recvfrom()` returning 0 just means someone sent an empty datagram.
- **No delivery guarantee.** Datagrams can be lost, duplicated or arrive out of order, and nothing tells you. Retrying and ordering are up to you.
- **Shortcut:** if you call `connect()` on a UDP socket, it just records a default address, and then you can use plain `send()`/`recv()` with it.

## `close()` and `shutdown()`

```c
close(sockfd);
```
- Same as closing any file descriptor: frees it, and any further reads/writes on it fail.

```c
int shutdown(int sockfd, int how);
```

`shutdown()` shuts down one or both directions of the connection, without freeing the descriptor. `how` picks the direction:

| `how` | Constant | Effect |
|---|---|---|
| `0` | `SHUT_RD` | Stop receiving. Further `recv()`s return 0; incoming data is ignored. |
| `1` | `SHUT_WR` | Stop sending. The other side's `recv()` returns 0 (it sees "end of data"), but **you can still receive** their reply. |
| `2` | `SHUT_RDWR` | Both directions. |

- `SHUT_WR` is the useful one: "I'm done sending, but keep talking to me." For example, a client sends a whole request, calls `shutdown(fd, SHUT_WR)` so the server knows the request is finished, then reads the response.
- `shutdown()` doesn't free the descriptor. You still need `close()` afterwards.
- `SHUT_RDWR` isn't quite the same as `close()`. `close()` only drops *your* reference, and the connection stays open while any other process (say, a `fork()`ed child) still has the fd open. `shutdown()` affects the connection itself, for everyone who holds it.

## `getpeername`

The function getpeername() will tell you who is at the other end of a connected stream socket.

```c
#include <sys/socket.h>

int getpeername(int sockfd, struct sockaddr *addr, int *addrlen); 
```

- sockfd is the descriptor of the connected stream socket
- addr is a pointer to a struct sockaddr which holds information about the other side of the connection 
- addrlen is a pointer to an int, that should be initialized to sizeof *addr or sizeof(struct sockaddr)

## gethostname()

It returns the name of the computer that your program is running on. The name can then be used by getaddrinfo(), above, to determine the IP address of your local machine.

```c
#include <unistd.h>

int gethostname(char *hostname, size_t size); 
```

- `hostname` is a pointer to a buffer to receive the hostname.
- `size` is the length of the buffer.

Returns `0` on success, or `-1` on error (see `errno`). Make sure your buffer is large enough for a typical hostname plus the terminating `\0`. The POSIX limit for a hostname is usually 255 bytes, so a buffer of length 256 is safe.

Example:

```c
char name[256];
if (gethostname(name, sizeof name) == 0) {
    printf("Host name: %s\n", name);
} else {
    perror("gethostname");
}
```