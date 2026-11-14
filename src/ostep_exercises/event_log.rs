
use std::fs::File;
use std::io::{self, Write};
use std::time::{Duration, Instant};
use std::io::BufWriter;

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

pub fn run() {
    let (elapsed, writes) = write_each().expect("Failed to write each");
    let bytes = std::fs::metadata(LOG_PATH).expect("Failed to get metadata").len();
    println!("write each: elapsed: {:?}, write_calls: {}, bytes: {}", elapsed, writes, bytes);

    let (elapsed, writes) = buf_write().expect("Failed to write buf");
    let bytes = std::fs::metadata(LOG_PATH).expect("Failed to get metadata").len();
    println!("buf write: elapsed: {:?}, write_calls: {}, bytes: {}", elapsed, writes, bytes);
}
