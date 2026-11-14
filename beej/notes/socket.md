## What is a socket

- Unix programs do it by writing to a file descriptor or reading from it
- A file descriptor is an integer associated with an open file 
- The file can be a network connection, a FIFO, a pipe and a real on-disk file
- You make a call to socket() which returns the socket descriptor that you can use send() and recv() for

### Two Types of Sockets
1. **Stream Sockets**: A reliable communication stream that preserves the order. They use TCP to make sure data arrives sequentially and is error free. IP deals with internet routing and is not responsible for data integrity. 
2. **Datagram Sockets**: They are connectionless and unreliable. It may arrive out of order. They use UDP for communication. 
They are connectionless because you don't have to maintain an open connection as you do with stream sockets. 
- tftp is just a protocol on top of UDP that enforces acks. 
- its important for speed overall, and it helps you make sure that something has arrived safely and make sure its in order. 

### Network Theory

- Basically, it says this: a packet is born, the packet is wrapped (“encapsulated”) in a header (and rarely a footer) by the first protocol (say, the TFTP protocol), then the whole thing (TFTP header included) is encapsulated again by the next protocol (say, UDP), then again by the next (IP), then again by the final protocol on the hardware (physical) layer (say, Ethernet).

The 7 layers of the network stack
1. Application --> where user's interact with the network
2. Presentation
3. Session
4. Transport
5. Network
6. Data Link
7. Physical -> the hardware

All you have to do for stream sockets is send() the data out. All you have to do for datagram sockets is encapsulate the packet in the method of your choosing and sendto() it out. The kernel builds the Transport Layer and Internet Layer on for you and the hardware does the Network Access Layer. Ah, modern technology.
