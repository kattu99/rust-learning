# IP Addresses, structs and Data Munging

- IPv4 is too small of a range so we moved to IP v6. 

## Subnets
- The first part of the IP is the network portion and the remainder is the host portion 
- The network portion is the netmask which is a bitwise AND with the IP address to get the network number out of it.
- You can have an arbitrary netmask and thats the /30 after the IP Address

## Port Numbers
- The port number is a 16 bit number thats the local address for the connection
- Different services have different well-known port numbers

## Byte Order
1. **Big Endian** ---> store most consequential bytes first
2. **Little Endian** --> store the least consequential bytes first 
3. **Network Byte Order** -> you store bytes in the network order because thats the order the network likes
4. **Host Byte Order** -> this is the order that the host machine stores data in 

| Function | Description                |
|----------|---------------------------|
| htons()  | host to network short     |
| htonl()  | host to network long      |
| ntohs()  | network to host short     |
| ntohl()  | network to host long      |

Basically, you’ll want to convert the numbers to Network Byte Order before they go out on the wire, and convert them to Host Byte Order as they come in off the wire.


## struct s
- The type of a socket descriptor is an int
- The addrinfo struct is used to prep the socket address structures for subsequent use.
- It's also used in host name lookups and service name lookups

```c
struct addrinfo {
    int              ai_flags;     // AI_PASSIVE, AI_CANONNAME, etc.
    int              ai_family;    // AF_INET, AF_INET6, AF_UNSPEC
    int              ai_socktype;  // SOCK_STREAM, SOCK_DGRAM
    int              ai_protocol;  // use 0 for "any"
    size_t           ai_addrlen;   // size of ai_addr in bytes
    struct sockaddr *ai_addr;      // struct sockaddr_in or _in6
    char            *ai_canonname; // full canonical hostname

    struct addrinfo *ai_next;      // linked list, next node
};
```
This is basically a linked list, with ai_next pointing to the next one 

The `struct sockaddr` holds the socket address information for many types of sockets.

`sa_family` can be a variety of things, but it’ll be AF_INET (IPv4) or AF_INET6 (IPv6) for everything we do in this document. sa_data contains a destination address and port number for the socket. This is rather unwieldy since you don’t want to tediously pack the address in the `sa_data` by hand.

```c
struct sockaddr {
    unsigned short sa_family; // address family, AF_xxx
    char sa_data[14] // 14 bytes of protocol adress
}
```

This is only for IPV4 but is less unwieldy to handle
```c
// (IPv4 only--see struct sockaddr_in6 for IPv6)

struct sockaddr_in {
    short int          sin_family;  // Address family, AF_INET
    unsigned short int sin_port;    // Port number
    struct in_addr     sin_addr;    // Internet address
    unsigned char      sin_zero[8]; // Same size as struct sockaddr
};
```

The structure makes it easy to reference elements of the socket address. 

```c
// (IPv4 only--see struct in6_addr for IPv6)

// Internet address (a structure for historical reasons)
struct in_addr {
    uint32_t s_addr; // that's a 32-bit int (4 bytes)
};
```

```c
struct sockaddr_storage {
    sa_family_t  ss_family;     // address family

    // all this is padding, implementation specific, ignore it:
    char      __ss_pad1[_SS_PAD1SIZE];
    int64_t   __ss_align;
    char      __ss_pad2[_SS_PAD2SIZE];
};
```

## How the structs fit together

### `struct addrinfo`: the result of a lookup
You don't usually fill this in by hand. You fill in a few fields of one as a "hints" struct (for example family and socktype), pass it to `getaddrinfo("example.com", "80", &hints, &res)`, and the OS gives you back a linked list of `addrinfo` results, one for each usable address it found. A hostname can resolve to several addresses (IPv4 and IPv6, or several servers), which is why it's a list.
- `ai_flags`: options for the lookup. `AI_PASSIVE` means "I'm a server, fill in my own address for me so I can `bind()`".
- `ai_family`: which IP version. `AF_INET` is IPv4, `AF_INET6` is IPv6, and `AF_UNSPEC` means you'll take either.
- `ai_socktype`: `SOCK_STREAM` for TCP (a reliable, ordered stream) or `SOCK_DGRAM` for UDP (individual packets).
- `ai_protocol`: usually 0, which lets the OS pick the right protocol for the socktype.
- `ai_addr` / `ai_addrlen`: the actual address, as a pointer to a `sockaddr` plus its size in bytes. This is the field you actually need.
- `ai_canonname`: the official hostname, only filled in if you asked for it with `AI_CANONNAME`.
- `ai_next`: the next result in the list, or `NULL` at the end.

The fields line up with the arguments of the socket calls: `socket(ai_family, ai_socktype, ai_protocol)`, then `connect(fd, ai_addr, ai_addrlen)` or `bind(...)`. When you're done, free the list with `freeaddrinfo(res)`.

### `struct sockaddr`: the generic address
This is the type that `connect()`, `bind()`, `accept()` and friends take as their argument. It's deliberately generic so one function signature can work for every kind of address (IPv4, IPv6, Unix sockets).
- `sa_family`: says what kind of address this really is, so the kernel knows how to read the rest.
- `sa_data`: 14 raw bytes holding the port and address. Filling these in by hand is awkward, so you almost never touch this directly.

Think of it as a base type: you never really build one, you build a specific struct and cast a pointer to it into `struct sockaddr *` when calling the function.

### `struct sockaddr_in`: the IPv4 version of `sockaddr`
Same size and same memory layout at the start as `sockaddr`, but with the bytes split into named fields. Because of that you can fill in a `sockaddr_in` and cast `(struct sockaddr *)&my_addr` when calling `connect()`.
- `sin_family`: always `AF_INET`. It sits in the same position as `sa_family`, which is what lets the kernel tell which struct it was given.
- `sin_port`: the port, in network byte order (big-endian). Convert with `htons(80)`, not just `80`.
- `sin_addr`: the IPv4 address, as a `struct in_addr` (below).
- `sin_zero`: padding so the struct is the same size as `sockaddr`. Set it to zeros with `memset`.

The IPv6 equivalent is `struct sockaddr_in6`, which has `sin6_family`, `sin6_port`, `sin6_addr` and a couple of extra fields.

### `struct in_addr`: the raw IPv4 address
Just a wrapper around one 32-bit integer, `s_addr`, which is the four bytes of the IP address (e.g. `192.168.0.1`) in network byte order. It's a struct only for historical reasons. You usually fill it with `inet_pton(AF_INET, "192.168.0.1", &sa.sin_addr)` rather than by hand. The IPv6 equivalent is `struct in6_addr`, which holds 16 bytes.

### `struct sockaddr_storage`: big enough for any address
Plain `sockaddr` is only 16 bytes, but `sockaddr_in6` is 28, so it can't hold an IPv6 address. `sockaddr_storage` is a buffer large enough (and aligned properly) to hold any address type. Use it when you don't know in advance whether you'll get IPv4 or IPv6, the classic case being `accept()` or `recvfrom()`, where the kernel tells you who connected.
- `ss_family`: in the same position as `sa_family`, so you check it after the call to find out what you actually got.
- The rest is padding you never touch directly.

```c
struct sockaddr_storage their_addr;
socklen_t addr_size = sizeof their_addr;
int fd = accept(sockfd, (struct sockaddr *)&their_addr, &addr_size);

if (their_addr.ss_family == AF_INET) {
    struct sockaddr_in *v4 = (struct sockaddr_in *)&their_addr;
    // use v4->sin_port, v4->sin_addr
} else if (their_addr.ss_family == AF_INET6) {
    struct sockaddr_in6 *v6 = (struct sockaddr_in6 *)&their_addr;
    // use v6->sin6_port, v6->sin6_addr
}
```

So `sockaddr` is the type in the function signatures, and `sockaddr_storage` is the memory you actually allocate when the kernel is writing the address to you.

### Putting it together
- `addrinfo` is what a lookup returns, and it points to a `sockaddr`.
- `sockaddr` is the generic type the socket functions accept.
- `sockaddr_in` (or `sockaddr_in6`) is what that `sockaddr` actually is underneath, with named fields.
- `sockaddr_storage` is a buffer big enough for any of them, for when you don't know which one you'll get.
- `in_addr` (or `in6_addr`) is the bare IP address inside it.


## Manipulating IP Addresses 

- inet_pton() - converts from dot notation into a struct in_addr or struct in6_addr based on what you specify. AF_INET or AF_INET6. 

```c
struct sockaddr_in sa;   // IPv4
struct sockaddr_in6 sa6; // IPv6

inet_pton(AF_INET, "10.12.110.57", &(sa.sin_addr));
inet_pton(AF_INET6, "2001:db8:63b3:1::3490", &(sa6.sin6_addr));
```

- inet_ntop - when you have a struct in_addr and you want it as numbers and dots. 

```c
// IPv4:

char ip4[INET_ADDRSTRLEN];  // space to hold the IPv4 string
struct sockaddr_in sa;      // pretend this is loaded with something

inet_ntop(AF_INET, &(sa.sin_addr), ip4, INET_ADDRSTRLEN);

printf("The IPv4 address is: %s\n", ip4);


// IPv6:

char ip6[INET6_ADDRSTRLEN]; // space to hold the IPv6 string
struct sockaddr_in6 sa6;    // pretend this is loaded with something

inet_ntop(AF_INET6, &(sa6.sin6_addr), ip6, INET6_ADDRSTRLEN);

printf("The address is: %s\n", ip6);
```

These functions only work with numeric IP addresses.

When you call these functions, you’ll pass the address type (IPv4 or IPv6), the address, a pointer to a string to hold the result, and the maximum length of that string. (Two macros conveniently hold the size of the string you’ll need to hold the largest IPv4 or IPv6 address: INET_ADDRSTRLEN and INET6_ADDRSTRLEN.)

### Private Networks
- You can have a private network with 24 bits allocated for hosts, which is about 16.7 million addresses (2^24). That's the `10.x.x.x` range.
- You have one public IP and a few private ones for the NAT

There are three private ranges, reserved so they are never used on the public internet:

| Range | Host bits | Addresses | Typical use |
|---|---|---|---|
| `10.0.0.0/8` | 24 | ~16.7 million | Large companies, cloud VPCs |
| `172.16.0.0/12` | 20 | ~1 million | Docker's default networks, some corporate networks |
| `192.168.0.0/16` | 16 | ~65,000 | Home routers (`192.168.0.x` / `192.168.1.x`) |

Because these ranges are never routed on the internet, every home and office can reuse the same addresses. Your laptop at `192.168.1.5` and someone else's laptop at `192.168.1.5` don't conflict, because neither address is ever seen outside its own network.

**NAT (Network Address Translation)** is what lets those private machines reach the internet anyway. The router has one public IP from your ISP. When your laptop sends a packet out:
1. The router rewrites the source address from `192.168.1.5:51000` to `<public IP>:62001` (it may change the port too).
2. It stores that mapping in a table.
3. When the reply comes back to `<public IP>:62001`, it looks up the table, rewrites the destination back to `192.168.1.5:51000`, and forwards it inside.

So from the outside, every device in your house looks like the same single IP.

Why it matters:
- **IPv4 exhaustion.** There are only ~4.3 billion IPv4 addresses (2^32), far fewer than devices. NAT lets many devices share one public address, which is a big reason IPv4 still works. IPv6 has so many addresses (2^128) that it doesn't need NAT for this.
- **Incoming connections don't just work.** Something outside can't start a connection to `192.168.1.5`, because the router has no table entry for it until your machine sends something first. That's why hosting a server at home needs port forwarding, and why peer-to-peer apps need tricks like hole punching.
- **When you write a server**, the address you `bind()` to is your private one (or `0.0.0.0` for all interfaces), not the public IP the rest of the world sees.
