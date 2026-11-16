// serialize: turn a struct into bytes in an agreed format ("pack"), and turn
// those bytes back into the struct ("unpack"). No sockets here; these bytes are
// what you would send with write_all and receive with read.
//
// The format both sides agree on (all numbers big-endian, "network byte order"):
//
//   [ id: u32 ][ temperature: f32 ][ name length: u16 ][ name: UTF-8 bytes ]
//    4 bytes       4 bytes              2 bytes           `length` bytes

// An ordinary Rust struct. We never send its raw memory: the layout is up to
// the compiler, and `name` is really a pointer to heap memory on this machine.
struct Reading {
    id: u32,
    temperature: f32,
    name: String,
}

// Reading -> bytes, field by field, in the agreed order.
fn pack(r: &Reading) -> Vec<u8> {
    let mut buf = Vec::new();
    // to_be_bytes() gives the number's bytes most significant first, on any
    // machine: 1 -> [00, 00, 00, 01]. The & lends the array as a slice.
    buf.extend_from_slice(&r.id.to_be_bytes());
    // f32 is always IEEE 754 in Rust, so this is all a float needs.
    buf.extend_from_slice(&r.temperature.to_be_bytes());
    // The name can be any length, so its length goes first; that's how the
    // receiver knows where the name ends. `as u16` converts without checking:
    // a name longer than 65,535 bytes would silently get the wrong length.
    buf.extend_from_slice(&(r.name.len() as u16).to_be_bytes());
    // Then the name itself, as its UTF-8 bytes.
    buf.extend_from_slice(r.name.as_bytes());
    buf
}

// bytes -> Reading. Network bytes can't be trusted, so every step is checked,
// and any problem returns None instead of panicking.
fn unpack(bytes: &[u8]) -> Option<Reading> {
    // .get(0..4) is Some(slice) only if those bytes exist; `?` returns None
    // from unpack straight away if not. try_into() turns the slice into the
    // fixed-size [u8; 4] that from_be_bytes needs; .ok()? handles its Result.
    let id = u32::from_be_bytes(bytes.get(0..4)?.try_into().ok()?);
    // Bytes 4..8: the temperature, same pattern.
    let temperature = f32::from_be_bytes(bytes.get(4..8)?.try_into().ok()?);
    // Bytes 8..10: how long the name is. `as usize` so it can be used in a range.
    let len = u16::from_be_bytes(bytes.get(8..10)?.try_into().ok()?) as usize;
    // The next `len` bytes are the name. .get fails if the length claims more
    // bytes than there are; from_utf8 fails if they aren't valid text.
    let name = String::from_utf8(bytes.get(10..10 + len)?.to_vec()).ok()?;
    // Every check passed: build the struct.
    Some(Reading { id, temperature, name })
}  


fn main() {
    let reading = Reading {
        id: 1,
        temperature: 25.0,
        name: "Test".to_string(),
    };

    // Round trip: pack, then unpack, and check we get the same values back.
    let packed = pack(&reading);
    // A copy we can damage later without touching `packed`.
    let mut bad = packed.clone();
    // {:?} prints each byte in decimal: [0, 0, 0, 1, 65, 200, 0, 0, 0, 4, 84, 101, 115, 116]
    println!("Packed: {:?}", packed);
    match unpack(&packed) {
        Some(back) => println!(
            "unpacked: id={} temperature={} name={:?}",
            back.id, back.temperature, back.name
        ),
        None => println!("Failed to unpack"),
    }

    // Only the first 6 of the 14 bytes, as if a read returned part of a
    // message. bytes.get(4..8) fails, so unpack returns None.
    println!("truncated: {}", if unpack(&packed[..6]).is_some() { "ok" } else { "None" });

    // Byte 9 is the low byte of the name length: it now claims 200 bytes of
    // name, but only 4 follow, so bytes.get(10..210) fails.
    bad[9] = 200;
    println!("lying length: {}", if unpack(&bad).is_some() { "ok" } else { "None" });
}
