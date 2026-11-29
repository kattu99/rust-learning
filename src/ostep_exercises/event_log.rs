
use std::fs::File;
use std::io::{self, Read, Write};
use std::time::{Duration, Instant};
use std::io::BufWriter;
use std::io::BufReader;
use memmap2::Mmap;

const LOG_PATH: &str = "target/event_log.bin";
const RECORDS: usize = 100_000;


fn payload(i: usize) -> String {
    format!("job-{i},ok,{}\n", 1_710_000_000 + i)
}

fn frame(payload: &[u8], out: &mut Vec<u8>) {
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
}

struct CountingWriter<W: Write> {
    inner: W,
    writes: usize,
}

impl<W: Write> Write for CountingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.writes += 1;
        self.inner.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

fn write_each() -> Result<(Duration, usize), io::Error> {
    let file = File::create(LOG_PATH)?;
    let mut out = CountingWriter {
        inner: file,
        writes: 0,
    };
    let start = Instant::now();
    let mut buf = Vec::new();

    for i in 0..RECORDS {
        buf.clear();
        frame(payload(i).as_bytes(), &mut buf);
        out.write_all(&buf)?;
    }
    let elapsed = start.elapsed();
    Ok((elapsed, out.writes.into()))
}


fn buf_write() -> io::Result<(Duration, usize)> {
    let file = File::create(LOG_PATH)?;
    let mut out = BufWriter::new(CountingWriter {
        inner: file,
        writes: 0,
    });
    let start = Instant::now();
    let mut buf = Vec::new();

    for i in 0..RECORDS {
        buf.clear();
        frame(payload(i).as_bytes(), &mut buf);
        out.write_all(&buf)?;
    }
    out.flush()?;
    let elapsed = start.elapsed();
    Ok((elapsed, out.get_ref().writes))
}

struct Record {
    len: u32,
    payload: Vec<u8>,
}


struct CountingReader<R: Read> {
    inner: R,
    reads: usize,
}

impl<R: Read> Read for CountingReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.reads += 1;
        self.inner.read(buf)
    }
}

fn read_records(reader: &mut impl Read) -> io::Result<(usize, u64, bool)> {

    let mut records = 0;
    let mut checksum: u64 = 0;
    let mut incomplete_tail = false;

    let mut len_buf = [0u8; 4];
    let mut payload_buf = Vec::new();
    
    loop {
        let mut read = 0;
        while read < 4 {
            match reader.read(&mut len_buf[read..])? {
                0 => break,
                n => read += n,
            }
        }
        if read == 0 {
            break;
        }

        if read < 4 {
            incomplete_tail = true;
            break;
        }

        let len = u32::from_le_bytes(len_buf) as usize;

        payload_buf.resize(len, 0);

        match reader.read_exact(&mut payload_buf) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => {
                incomplete_tail = true;
                break;
            }
            Err(e) => return Err(e),
        }

        if payload_buf.last() != Some(&b'\n') {
            incomplete_tail = true;
            break;
        }

        for &b in &payload_buf {
            checksum = checksum.wrapping_add(b as u64);
        }
        records += 1;
    }

    Ok((records, checksum, incomplete_tail))
}

fn read_each() -> io::Result<(Duration, usize, (usize, u64, bool))> {
    let file = File::open(LOG_PATH)?;
    let mut reader = CountingReader{inner: file, reads: 0};
    let start = Instant::now();
    let (records, checksum, incomplete_tail) = read_records(&mut reader)?;
    let elapsed = start.elapsed();
    Ok((elapsed, reader.reads, (records, checksum, incomplete_tail)))
}

 
fn buf_read() -> io::Result<(Duration, usize, (usize, u64, bool))> {
    let file = File::open(LOG_PATH)?;
    let mut reader = BufReader::new(CountingReader { inner: file, reads: 0 });
    let start = Instant::now();
    let summary = read_records(&mut reader)?;
    Ok((start.elapsed(), reader.get_ref().reads, summary))
}

fn mmap_read() -> io::Result<(Duration, (usize, u64, bool))> {
    let file = File::open(LOG_PATH)?;
    let start = Instant::now();

    let mmap = unsafe { memmap2::Mmap::map(&file)? };
    let bytes: &[u8] = &mmap;
    let mut records = 0;
    let mut checksum: u64 = 0;
    let mut incomplete_tail = false;
    let mut pos = 0;

    while pos < bytes.len() {
        let Some(len_bytes) = bytes.get(pos..pos + 4) else {
            incomplete_tail = true;
            break;
        };
        let len = u32::from_le_bytes(len_bytes.try_into().unwrap()) as usize;
        let Some(payload) = bytes.get(pos + 4..pos + 4 + len) else {
            incomplete_tail = true;
            break;
        };
        if payload.last() != Some(&b'\n') {
            incomplete_tail = true;
            break;
        }
        for &b in payload {
            checksum = checksum.wrapping_add(b as u64);
        }
        records += 1;
        pos += 4 + len;
    }
    
    Ok((start.elapsed(), (records, checksum, incomplete_tail)))
}

#[derive(Clone, Copy, Debug)]
enum Durability {
    NoFlush,
    FlushEnd,
    SyncEnd,
    SyncEvery1000,
}

fn durable_write(mode: Durability) -> io::Result<(Duration, usize, usize, u64)> {
    let file = File::create(LOG_PATH)?;
    let mut out = BufWriter::new(CountingWriter { inner: file, writes: 0 });
    let mut syncs = 0;
    let start = Instant::now();
    let mut buf = Vec::new();

    for i in 0..RECORDS {
        buf.clear();
        frame(payload(i).as_bytes(), &mut buf);
        out.write_all(&buf)?;
        if matches!(mode, Durability::SyncEvery1000) && (i+1) % 1000 == 0 {
            out.flush()?;
            out.get_ref().inner.sync_all()?;
            syncs += 1;
        }
    }
    
    match mode {
        Durability::NoFlush => {},
        Durability::FlushEnd => {
            out.flush()?;
        }
        Durability::SyncEnd => {
            out.flush()?;
            out.get_ref().inner.sync_all()?;
            syncs += 1;
        }
        Durability::SyncEvery1000 => {},
    }
    
    let elapsed = start.elapsed();
    let visible = std::fs::metadata(LOG_PATH)?.len();
    Ok((elapsed, out.get_ref().writes, syncs, visible))
}


pub fn run() {
    let (elapsed, writes) = write_each().expect("Failed to write each");
    let bytes = std::fs::metadata(LOG_PATH).expect("Failed to get metadata").len();
    println!("write each: elapsed: {:?}, write_calls: {}, bytes: {}", elapsed, writes, bytes);

    let (elapsed, writes) = buf_write().expect("Failed to write buf");
    let bytes = std::fs::metadata(LOG_PATH).expect("Failed to get metadata").len();
    println!("buf write: elapsed: {:?}, write_calls: {}, bytes: {}", elapsed, writes, bytes);

    let (elapsed, reads, (records, checksum, tail)) = read_each().expect("read_each failed");
    println!("read each: elapsed: {:?}, read_calls: {}, records: {}, checksum: {}, incomplete_tail: {}", elapsed, reads, records, checksum, tail);
 
    let (elapsed, reads, (records, checksum, tail)) = buf_read().expect("buf_read failed");
    println!("buf read: elapsed: {:?}, read_calls: {}, records: {}, checksum: {}, incomplete_tail: {}", elapsed, reads, records, checksum, tail);
 
    let (elapsed, (records, checksum, tail)) = mmap_read().expect("mmap_read failed");
    println!("mmap: elapsed: {:?}, records: {}, checksum: {}, incomplete_tail: {}", elapsed, records, checksum, tail);
 
    for mode in [Durability::NoFlush, Durability::FlushEnd, Durability::SyncEnd, Durability::SyncEvery1000] {
        let (elapsed, writes, syncs, visible) = durable_write(mode).expect("durable_write failed");
        let after_drop = std::fs::metadata(LOG_PATH).expect("Failed to get metadata").len();
        println!("{:?}: elapsed: {:?}, write_calls: {}, sync_calls: {}, visible_before_drop: {}, after_drop: {}", mode, elapsed, writes, syncs, visible, after_drop);
    }
}
