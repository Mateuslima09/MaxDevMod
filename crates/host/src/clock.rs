//! The time the multiplayer's search goes by: the internet's, not the PC's. Players find each other by the minute it is
//! (`distributed-topic-tracker`), so a PC over a minute or two wrong was never found (owner, 2026-12-23). Asked of public time
//! servers (SNTP, RFC 4330: 48 bytes with nothing of the player's); with no answer, the PC's own clock, as before.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::net::UdpSocket;

const SERVERS: [&str; 3] = ["time.cloudflare.com:123", "pool.ntp.org:123", "time.windows.com:123"];
/// How long a server has to answer, and how long a node waits for the first answer before it searches.
const ANSWER_WITHIN: Duration = Duration::from_secs(1);
const FIRST_WITHIN: Duration = Duration::from_secs(4);
/// Asked again: soon with no answer, else now and then.
const AGAIN: Duration = Duration::from_secs(20);
const REFRESH: Duration = Duration::from_secs(30 * 60);
/// From 1900 (the protocol's) to 1970.
const TO_UNIX: u64 = 2_208_988_800;

static STARTED: AtomicBool = AtomicBool::new(false);
static READY: AtomicBool = AtomicBool::new(false);

/// The PC's clock, in seconds since 1970. In a test, wrong by `MAXDEV_ATRASO` seconds.
fn local() -> f64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or_default();
    now - if cfg!(test) { late_by() } else { 0.0 }
}

fn late_by() -> f64 {
    std::env::var("MAXDEV_ATRASO").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0)
}

/// Begins keeping the time (once for the program) and waits a little for the first answer.
pub async fn ready() {
    if !STARTED.swap(true, Ordering::Relaxed) {
        // Not on a node's own runtime, which may end before the others do.
        let _ = std::thread::Builder::new().name("hora".into()).spawn(|| {
            if let Ok(runtime) = tokio::runtime::Builder::new_current_thread().enable_all().build() {
                runtime.block_on(keep());
            }
        });
    }
    let waited = tokio::time::Instant::now();
    while !READY.load(Ordering::Relaxed) && waited.elapsed() < FIRST_WITHIN {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn keep() {
    if cfg!(test) && late_by() != 0.0 {
        distributed_topic_tracker::set_time(local());
        if std::env::var_os("MAXDEV_SEM_HORA").is_some() {
            return;
        }
    }
    let mut told = false;
    loop {
        let mut real = None;
        for server in SERVERS {
            if let Ok(Some(time)) = tokio::time::timeout(ANSWER_WITHIN, ask(server)).await {
                real = Some(time);
                break;
            }
        }
        if let Some(real) = real {
            distributed_topic_tracker::set_time(real);
            READY.store(true, Ordering::Relaxed);
        }
        if !told {
            told = true;
            match real {
                Some(real) => crate::log!("multijogador: hora da internet; {}", said(local() - real)),
                None => crate::log!("multijogador: sem a hora da internet, usando a do PC"),
            }
        }
        tokio::time::sleep(if real.is_some() { REFRESH } else { AGAIN }).await;
    }
}

fn said(ahead: f64) -> String {
    match ahead.round() as i64 {
        -5..=5 => "o relógio do PC está certo".into(),
        late if late < 0 => format!("o relógio do PC está {} s atrasado", -late),
        early => format!("o relógio do PC está {early} s adiantado"),
    }
}

async fn ask(server: &str) -> Option<f64> {
    let socket = UdpSocket::bind("0.0.0.0:0").await.ok()?;
    let address = tokio::net::lookup_host(server).await.ok()?.find(|a| a.is_ipv4())?;
    socket.connect(address).await.ok()?;
    let mut question = [0u8; 48];
    // Version 4, a client. The answer repeats the last eight bytes: how it's known to be this question's.
    question[0] = 0x23;
    question[40..].copy_from_slice(&blake3::hash(format!("{:?}", SystemTime::now()).as_bytes()).as_bytes()[..8]);
    let sent = std::time::Instant::now();
    socket.send(&question).await.ok()?;
    let mut answer = [0u8; 48];
    if socket.recv(&mut answer).await.ok()? < 48 {
        return None;
    }
    read(&question, &answer).map(|time| time + sent.elapsed().as_secs_f64() / 2.0)
}

/// The time in a server's answer, or `None` for one that isn't to this question or whose server isn't set itself.
fn read(question: &[u8; 48], answer: &[u8; 48]) -> Option<f64> {
    let (leap, mode, stratum) = (answer[0] >> 6, answer[0] & 7, answer[1]);
    if leap == 3 || mode != 4 || !(1..=15).contains(&stratum) || answer[24..32] != question[40..48] {
        return None;
    }
    let seconds = u64::from(u32::from_be_bytes(answer[40..44].try_into().ok()?));
    let part = u32::from_be_bytes(answer[44..48].try_into().ok()?);
    // Past February 2036 the count starts over.
    let since_1900 = if seconds < 1 << 31 { seconds + (1 << 32) } else { seconds };
    Some((since_1900 - TO_UNIX) as f64 + f64::from(part) / 4_294_967_296.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_servers_answer_is_the_time() {
        let mut question = [0u8; 48];
        question[40..].copy_from_slice(b"pergunta");
        let answer = |seconds: u32| {
            let mut a = [0u8; 48];
            a[0] = 0x24;
            a[1] = 3;
            a[24..32].copy_from_slice(b"pergunta");
            a[40..44].copy_from_slice(&seconds.to_be_bytes());
            a[44] = 0x80;
            a
        };
        let good = answer((1_798_000_000u64 + TO_UNIX) as u32);
        assert_eq!(read(&question, &good), Some(1_798_000_000.5));
        // 2036-02-07 06:28:16, as the count starts over.
        assert_eq!(read(&question, &answer(0)), Some(2_085_978_496.5));
        let but = |at: usize, value: u8| {
            let mut a = good;
            a[at] = value;
            read(&question, &a)
        };
        assert_eq!(but(24, b'x'), None, "someone else's answer");
        assert_eq!(but(0, 0xE4), None, "a server not set itself");
        assert_eq!(but(1, 0), None, "a server that refuses");
        assert_eq!(but(0, 0x23), None, "a question, not an answer");
    }

    #[test]
    fn the_log_says_how_wrong_the_clock_is() {
        assert_eq!(said(-1.2), "o relógio do PC está certo");
        assert_eq!(said(-600.4), "o relógio do PC está 600 s atrasado");
        assert_eq!(said(75.0), "o relógio do PC está 75 s adiantado");
    }
}
