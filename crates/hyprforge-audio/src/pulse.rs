//! The real client: the PulseAudio native protocol, which `pipewire-pulse`
//! serves, spoken over a Unix socket on tokio.
//!
//! Only the `pulseaudio` crate's `protocol` module is used, to encode commands
//! and decode replies. Its own `Client` has no subscribe, no volume or mute
//! setter and no sink-input listing, so the transport is this file's
//! `Connection`. A native PipeWire backend would replace this file and
//! nothing above [`AudioBackend`].
//!
//! # What a wait on the server looks like
//!
//! Every request is bounded by [`TIMEOUT`], and the four ways a call goes
//! wrong stay four: [`AudioError::Unavailable`] (no socket, or the socket
//! closed), [`AudioError::TimedOut`] (it was there and did not answer),
//! [`AudioError::Gone`] (the server said no such entity) and
//! [`AudioError::Refused`] (anything else it said). A connection that failed
//! is never remembered: [`PulseBackend`] holds only a live one, and every call
//! that finds none connects again.

use std::collections::HashMap;
use std::ffi::CString;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pulseaudio::protocol::{
    self as proto, ChannelVolume, Command, CommandReply, Prop, Props, ProtocolError, PulseError,
    ServerInfo, SinkInfo, SinkInputInfo, SourceInfo, SubscriptionMask,
};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, WriteHalf};
use tokio::net::UnixStream;
use tokio::sync::{oneshot, watch};

use crate::backend::AudioBackend;
use crate::types::{
    AppIdentity, AudioError, Device, DeviceKind, Snapshot, Stream, Target, Volume,
};

/// How long any one wait on the server may take, as `power_profiles.rs` bounds
/// its own.
pub const TIMEOUT: Duration = Duration::from_secs(5);

/// PulseAudio's own pstream cap on one frame. A length past it is a server
/// that is broken or a socket that is not one, and nothing is allocated for it.
const MAX_FRAME: usize = 16 * 1024 * 1024;

/// A request's answer: the whole reply frame, descriptor included, so the
/// crate's own `read_reply_message` can decode it, or why there is none.
type Reply = Result<Vec<u8>, AudioError>;

// --- Pure decisions ----------------------------------------------------------

/// A property's value as text. `Props::set` stores a value with its trailing
/// NUL, as the wire does, and a NUL is not part of an application's name.
/// Empty is no value.
fn prop(props: &Props, key: Prop) -> Option<String> {
    let bytes = props.get(key)?;
    let bytes = bytes.strip_suffix(&[0]).unwrap_or(bytes);
    let text = String::from_utf8_lossy(bytes).into_owned();
    (!text.is_empty()).then_some(text)
}

fn volume_of(cvolume: &ChannelVolume) -> Volume {
    Volume::from_channels(cvolume.channels().iter().map(|v| v.as_u32()).collect())
}

fn text(c: &CString) -> String {
    c.to_string_lossy().into_owned()
}

fn describe(name: &CString, description: &Option<CString>) -> String {
    match description {
        Some(d) if !d.as_bytes().is_empty() => text(d),
        _ => text(name),
    }
}

fn device_from_sink(sink: &SinkInfo) -> Device {
    Device {
        index: sink.index,
        name: text(&sink.name),
        description: describe(&sink.name, &sink.description),
        volume: volume_of(&sink.cvolume),
        muted: sink.muted,
    }
}

/// `None` for a sink's monitor: it is how the server lets a program record
/// what is playing, and is not a microphone anyone chose.
fn device_from_source(source: &SourceInfo) -> Option<Device> {
    if source.monitor_of_sink_index.is_some() {
        return None;
    }
    Some(Device {
        index: source.index,
        name: text(&source.name),
        description: describe(&source.name, &source.description),
        volume: volume_of(&source.cvolume),
        muted: source.muted,
    })
}

fn stream_from_sink_input(input: &SinkInputInfo) -> Stream {
    Stream {
        index: input.index,
        output: input.sink_index,
        app: AppIdentity {
            name: prop(&input.props, Prop::ApplicationName),
            binary: prop(&input.props, Prop::ApplicationProcessBinary),
            pid: prop(&input.props, Prop::ApplicationProcessId).and_then(|p| p.parse().ok()),
        },
        title: text(&input.name),
        volume: volume_of(&input.cvolume),
        muted: input.muted,
        adjustable: input.has_volume && input.volume_writable,
    }
}

fn snapshot_from(
    server: ServerInfo,
    sinks: Vec<SinkInfo>,
    sources: Vec<SourceInfo>,
    inputs: Vec<SinkInputInfo>,
) -> Snapshot {
    let named = |n: &Option<CString>| n.as_ref().map(text).filter(|n| !n.is_empty());
    Snapshot {
        server: server.server_name.as_ref().map(text).unwrap_or_default(),
        default_output: named(&server.default_sink_name),
        default_input: named(&server.default_source_name),
        outputs: sinks.iter().map(device_from_sink).collect(),
        inputs: sources.iter().filter_map(device_from_source).collect(),
        streams: inputs.iter().map(stream_from_sink_input).collect(),
    }
}

/// What a failed read or write on the socket means. A closed socket is the
/// server going away, and is not a failure of the request.
fn io_gone(kind: io::ErrorKind) -> bool {
    use io::ErrorKind::*;
    matches!(
        kind,
        UnexpectedEof | BrokenPipe | ConnectionReset | ConnectionAborted | NotConnected
    )
}

fn classify(error: ProtocolError) -> AudioError {
    match error {
        ProtocolError::ServerError(PulseError::NoEntity) => AudioError::Gone,
        ProtocolError::Io(e) if io_gone(e.kind()) => AudioError::Unavailable,
        ProtocolError::Timeout => AudioError::TimedOut(TIMEOUT),
        other => AudioError::Refused(other.to_string()),
    }
}

/// A reply that arrived and could not be understood. The frame was whole and
/// the stream is still in step, so this is a refusal of that one request and
/// not the server going away: an `UnexpectedEof` out of a body that is merely
/// short must not read as `Unavailable`. Names what was being read, never
/// the bytes.
fn unreadable(what: &str, error: ProtocolError) -> AudioError {
    match error {
        ProtocolError::ServerError(_) | ProtocolError::Timeout => classify(error),
        _ => {
            let what = what.rsplit("::").next().unwrap_or(what);
            AudioError::Refused(format!("The sound server's reply ({what}) could not be understood."))
        }
    }
}

/// `path` is `None` when no socket was found at all.
fn classify_connect(path: Option<&Path>, error: io::Error) -> AudioError {
    use io::ErrorKind::*;
    if path.is_none() {
        return AudioError::Unavailable;
    }
    match error.kind() {
        NotFound | ConnectionRefused => AudioError::Unavailable,
        TimedOut => AudioError::TimedOut(TIMEOUT),
        _ => AudioError::Refused(error.to_string()),
    }
}

/// Where to look for the server's socket, in the order the PulseAudio client
/// library documents: `$PULSE_SERVER` when it names a unix socket,
/// `$PULSE_RUNTIME_PATH/native`, `$XDG_RUNTIME_DIR/pulse/native`.
///
/// Done here and not by `pulseaudio::socket_path_from_env`, which gives up
/// when its *first* candidate fails `stat` (`.ok()?` inside the loop) instead
/// of trying the next: a stale `$PULSE_SERVER` then hides a perfectly good
/// `$XDG_RUNTIME_DIR/pulse/native`. Pure over an environment lookup so the
/// order is tested without touching the process environment.
fn socket_candidates(env: impl Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(server) = env("PULSE_SERVER") {
        // Anything but `unix:` is a remote server, which this crate does not
        // speak to.
        if let Some(path) = server.strip_prefix("unix:").filter(|p| !p.is_empty()) {
            out.push(PathBuf::from(path));
        }
    }
    if let Some(dir) = env("PULSE_RUNTIME_PATH").filter(|d| !d.is_empty()) {
        out.push(PathBuf::from(dir).join("native"));
    }
    if let Some(dir) = env("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()) {
        out.push(PathBuf::from(dir).join("pulse/native"));
    }
    out
}

/// No candidate was a socket. Says which were tried, so "no sound server" can
/// be told apart from "looked in the wrong place".
#[derive(Debug, PartialEq, Eq)]
struct NoSocket {
    tried: Vec<PathBuf>,
}

impl std::fmt::Display for NoSocket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.tried.is_empty() {
            return write!(f, "no socket location is set (PULSE_SERVER, PULSE_RUNTIME_PATH, XDG_RUNTIME_DIR)");
        }
        write!(f, "no sound server socket at")?;
        for (i, path) in self.tried.iter().enumerate() {
            write!(f, "{} {}", if i == 0 { "" } else { "," }, path.display())?;
        }
        Ok(())
    }
}

/// The first candidate `usable` accepts. Every candidate is tried: one that
/// fails does not end the search.
fn locate_socket(
    env: impl Fn(&str) -> Option<String>,
    usable: impl Fn(&Path) -> bool,
) -> Result<PathBuf, NoSocket> {
    let tried = socket_candidates(env);
    match tried.iter().find(|p| usable(p)) {
        Some(found) => Ok(found.clone()),
        None => Err(NoSocket { tried }),
    }
}

fn is_socket(path: &Path) -> bool {
    use std::os::unix::fs::FileTypeExt;
    std::fs::metadata(path).is_ok_and(|m| m.file_type().is_socket())
}

/// PulseAudio's `PA_NATIVE_COOKIE_LENGTH`.
const COOKIE_LEN: usize = 256;

/// What the cookie file turned out to be. Absent is fine (`pipewire-pulse`
/// ignores the cookie); *present but unusable* is not the same thing, and is
/// carried so a refused login can say so. Never holds a reason that quotes
/// the bytes, and never prints them.
#[derive(Default)]
pub(crate) enum Cookie {
    /// No cookie file exists: authenticate without one.
    #[default]
    Absent,
    Bytes(Vec<u8>),
    /// The file exists and could not be used. The path and a short reason.
    Unusable { path: PathBuf, reason: String },
}

// Hand-written: the derived one would print the cookie.
impl std::fmt::Debug for Cookie {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Cookie::Absent => f.write_str("Cookie::Absent"),
            Cookie::Bytes(_) => f.write_str("Cookie::Bytes(..)"),
            Cookie::Unusable { path, reason } => {
                write!(f, "Cookie::Unusable {{ path: {path:?}, reason: {reason:?} }}")
            }
        }
    }
}

impl Cookie {
    /// `path` is where the cookie is if it exists at all (`None`: nowhere).
    pub(crate) fn read(path: Option<PathBuf>) -> Cookie {
        let Some(path) = path else { return Cookie::Absent };
        match std::fs::read(&path) {
            Ok(bytes) if bytes.len() == COOKIE_LEN => Cookie::Bytes(bytes),
            // Only that it is the wrong size, not what size it is.
            Ok(_) => Cookie::Unusable { path, reason: "is the wrong size for a cookie".into() },
            Err(e) if e.kind() == io::ErrorKind::NotFound => Cookie::Absent,
            Err(e) => Cookie::Unusable { path, reason: format!("could not be read ({})", e.kind()) },
        }
    }

    fn bytes(&self) -> Vec<u8> {
        match self {
            Cookie::Bytes(b) => b.clone(),
            _ => Vec::new(),
        }
    }

    /// An authentication refusal, with the cookie's state if it is a
    /// plausible cause.
    fn explain(&self, refusal: AudioError) -> AudioError {
        match (self, refusal) {
            (Cookie::Unusable { path, reason }, AudioError::Refused(why)) => AudioError::Refused(format!(
                "{why}. The authentication cookie at {} {reason}, so the server was asked without one.",
                path.display()
            )),
            (_, other) => other,
        }
    }
}

/// The command tag and sequence number at the front of a frame's payload: two
/// tagged u32s, `'L'` and four big-endian bytes each. Read by hand, before
/// any body is parsed, so a reply whose body the crate cannot read still goes
/// to the request that is waiting for it.
fn frame_header(payload: &[u8]) -> Option<(u32, u32)> {
    fn tagged(bytes: &[u8]) -> Option<u32> {
        match bytes {
            [b'L', a, b, c, d, ..] => Some(u32::from_be_bytes([*a, *b, *c, *d])),
            _ => None,
        }
    }
    Some((tagged(payload)?, tagged(payload.get(5..)?)?))
}

// --- Transport -----------------------------------------------------------------

#[derive(Default)]
struct State {
    pending: HashMap<u32, oneshot::Sender<Reply>>,
    dead: bool,
}

/// What the reader task and the requests share. The one lock is held for
/// bookkeeping only, never across an await.
#[derive(Default)]
struct Shared {
    state: Mutex<State>,
}

impl Shared {
    fn register(&self, seq: u32) -> Result<oneshot::Receiver<Reply>, AudioError> {
        let mut state = self.state.lock().unwrap();
        if state.dead {
            return Err(AudioError::Unavailable);
        }
        let (tx, rx) = oneshot::channel();
        state.pending.insert(seq, tx);
        Ok(rx)
    }

    fn forget(&self, seq: u32) {
        self.state.lock().unwrap().pending.remove(&seq);
    }

    fn deliver(&self, seq: u32, reply: Reply) {
        if let Some(tx) = self.state.lock().unwrap().pending.remove(&seq) {
            let _ = tx.send(reply);
        }
    }

    /// The connection is over: nothing new is accepted, and everything
    /// waiting is told the server is gone rather than left to time out.
    fn die(&self) {
        let mut state = self.state.lock().unwrap();
        state.dead = true;
        for (_, tx) in state.pending.drain() {
            let _ = tx.send(Err(AudioError::Unavailable));
        }
    }

    fn is_dead(&self) -> bool {
        self.state.lock().unwrap().dead
    }
}

/// Reads frames until the socket ends. It owns the only `watch::Sender`, so
/// when it ends every watcher sees the server leave.
async fn read_loop<R: AsyncRead + Unpin>(mut reader: R, shared: Arc<Shared>, changes: watch::Sender<()>) {
    loop {
        let mut head = [0u8; proto::DESCRIPTOR_SIZE];
        if reader.read_exact(&mut head).await.is_err() {
            break;
        }
        let length = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let channel = u32::from_be_bytes([head[4], head[5], head[6], head[7]]);

        // Before anything is allocated for it: a length past the cap ends the
        // connection, since the stream cannot be trusted past it.
        if length > MAX_FRAME {
            tracing::warn!(length, "sound server frame over the size cap; closing");
            break;
        }

        if channel != u32::MAX {
            // A memblock: stream data. Nothing here asks for any, so it is
            // read past and dropped.
            let mut data = (&mut reader).take(length as u64);
            if tokio::io::copy(&mut data, &mut tokio::io::sink()).await.is_err() {
                break;
            }
            continue;
        }

        let mut frame = vec![0u8; proto::DESCRIPTOR_SIZE + length];
        frame[..proto::DESCRIPTOR_SIZE].copy_from_slice(&head);
        if reader.read_exact(&mut frame[proto::DESCRIPTOR_SIZE..]).await.is_err() {
            break;
        }

        // The tag and sequence number first, by hand: a body this crate cannot
        // parse must still answer the request it belongs to, and not leave it
        // waiting out the timeout (which then ends the connection).
        let header = frame_header(&frame[proto::DESCRIPTOR_SIZE..]);
        match header {
            Some((tag, seq)) if tag == proto::CommandTag::Reply as u32 => {
                shared.deliver(seq, Ok(frame));
            }
            Some((tag, seq)) if tag == proto::CommandTag::Error as u32 => {
                let answer = match proto::read_ack_message(&mut Cursor::new(&frame)) {
                    Err(ProtocolError::ServerError(e)) => classify(ProtocolError::ServerError(e)),
                    _ => AudioError::Refused("the sound server reported an error this client could not read".into()),
                };
                shared.deliver(seq, Err(answer));
            }
            // Not something this crate asked for (a stream's own commands,
            // say), or a frame with no readable header, is skipped, not
            // fatal. An event ticks once however many arrive: the sender holds
            // one value.
            _ => {
                if let Ok((_, Command::SubscribeEvent(_))) =
                    proto::read_command_message(&mut Cursor::new(&frame), proto::MAX_VERSION)
                {
                    changes.send_replace(());
                }
            }
        }
    }
    shared.die();
}

/// One live connection. Dropping it ends the reader task.
pub(crate) struct Connection<S> {
    writer: tokio::sync::Mutex<WriteHalf<S>>,
    shared: Arc<Shared>,
    next_seq: AtomicU32,
    /// What the server and this crate settled on; `MAX_VERSION` until then.
    version: AtomicU16,
    changes: watch::Receiver<()>,
    timeout: Duration,
    reader: tokio::task::AbortHandle,
}

impl<S: AsyncRead + AsyncWrite + Unpin + Send + 'static> Connection<S> {
    pub(crate) fn new(stream: S, timeout: Duration) -> Self {
        let (read_half, write_half) = tokio::io::split(stream);
        let shared = Arc::new(Shared::default());
        let (tx, rx) = watch::channel(());
        let reader = tokio::spawn(read_loop(read_half, shared.clone(), tx)).abort_handle();
        Connection {
            writer: tokio::sync::Mutex::new(write_half),
            shared,
            next_seq: AtomicU32::new(0),
            version: AtomicU16::new(proto::MAX_VERSION),
            changes: rx,
            timeout,
            reader,
        }
    }

    pub(crate) fn is_dead(&self) -> bool {
        self.shared.is_dead()
    }

    /// A receiver that has seen everything so far, so its first `changed()`
    /// is the next change and not one from before it was asked for.
    pub(crate) fn changes(&self) -> watch::Receiver<()> {
        let mut rx = self.changes.clone();
        rx.borrow_and_update();
        rx
    }

    fn die(&self) {
        self.shared.die();
        self.reader.abort();
    }

    /// Sends a command and waits for its reply frame, bounded. A wedged
    /// server is not reused: a timeout ends the connection.
    async fn call(&self, command: &Command) -> Result<Vec<u8>, AudioError> {
        let seq = self.next_seq.fetch_add(1, Ordering::Relaxed);
        let version = self.version.load(Ordering::Relaxed);
        let reply = self.shared.register(seq)?;

        let mut bytes = Vec::new();
        if let Err(e) = proto::write_command_message(&mut bytes, seq, command, version) {
            self.shared.forget(seq);
            return Err(classify(e));
        }

        // A caller may drop this future at any await (a `select!`). Dropped
        // before its reply, the request must not stay in `pending`; dropped
        // mid-write, a partial frame is on the socket and the next frame would
        // be garbage to the server, so the connection ends and the next call
        // reconnects.
        let guard = InFlight { shared: &self.shared, reader: &self.reader, seq, writing: AtomicBool::new(false) };
        let exchange = async {
            {
                let mut writer = self.writer.lock().await;
                // Checked after the wait for the lock, not before: a
                // connection that died while this request queued must not be
                // written to.
                if self.is_dead() {
                    return Err(AudioError::Unavailable);
                }
                guard.writing.store(true, Ordering::Relaxed);
                if let Err(e) = writer.write_all(&bytes).await {
                    return Err(classify(ProtocolError::Io(e)));
                }
                if let Err(e) = writer.flush().await {
                    return Err(classify(ProtocolError::Io(e)));
                }
                guard.writing.store(false, Ordering::Relaxed);
            }
            reply.await.unwrap_or(Err(AudioError::Unavailable))
        };

        match tokio::time::timeout(self.timeout, exchange).await {
            Ok(Ok(frame)) => Ok(frame),
            Ok(Err(e)) => {
                if matches!(e, AudioError::Unavailable) {
                    self.die();
                }
                Err(e)
            }
            Err(_) => {
                self.shared.forget(seq);
                self.die();
                Err(AudioError::TimedOut(self.timeout))
            }
        }
    }

    async fn query<T: CommandReply>(&self, command: &Command) -> Result<T, AudioError> {
        let frame = self.call(command).await?;
        let version = self.version.load(Ordering::Relaxed);
        proto::read_reply_message::<T>(&mut Cursor::new(&frame), version)
            .map(|(_, reply)| reply)
            .map_err(|e| unreadable(std::any::type_name::<T>(), e))
    }

    async fn ack(&self, command: &Command) -> Result<(), AudioError> {
        let frame = self.call(command).await?;
        proto::read_ack_message(&mut Cursor::new(&frame)).map(|_| ()).map_err(|e| unreadable("an acknowledgement", e))
    }

    /// Auth, the client's name, then the one subscription this crate needs:
    /// sinks, sources, sink inputs and the server (which carries the default
    /// device). Nothing else is subscribed, so nothing else wakes the reader.
    pub(crate) async fn handshake(&self, client_name: &str, cookie: &Cookie) -> Result<(), AudioError> {
        // An absent cookie is empty: pipewire-pulse ignores it, a real
        // PulseAudio wants it. Never logged.
        let auth = proto::AuthParams {
            version: proto::MAX_VERSION,
            supports_shm: false,
            supports_memfd: false,
            cookie: cookie.bytes(),
        };
        let reply: proto::AuthReply =
            self.query(&Command::Auth(auth)).await.map_err(|e| cookie.explain(e))?;
        self.version.store(reply.version.min(proto::MAX_VERSION), Ordering::Relaxed);

        let mut props = Props::new();
        let name: Vec<u8> = client_name.bytes().filter(|b| *b != 0).collect();
        props.set(Prop::ApplicationName, CString::new(name).unwrap_or_default());
        self.query::<proto::SetClientNameReply>(&Command::SetClientName(props)).await?;

        let mask = SubscriptionMask::SINK
            | SubscriptionMask::SOURCE
            | SubscriptionMask::SINK_INPUT
            | SubscriptionMask::SERVER;
        self.ack(&Command::Subscribe(mask)).await
    }

    async fn raw_listing(&self) -> Result<RawListing, AudioError> {
        let (sinks, sources) = tokio::try_join!(
            self.query::<proto::SinkInfoList>(&Command::GetSinkInfoList),
            self.query::<proto::SourceInfoList>(&Command::GetSourceInfoList),
        )?;
        Ok(RawListing {
            sinks: sinks
                .iter()
                .map(|s| (text(&s.name), s.monitor_source_name.as_ref().map(text)))
                .collect(),
            sources: sources
                .iter()
                .map(|s| (text(&s.name), s.monitor_of_sink_index.is_some()))
                .collect(),
            // From the same reply, so a hotplug cannot fall between two reads.
            inputs: sources.iter().filter_map(device_from_source).map(|d| d.name).collect(),
        })
    }

    pub(crate) async fn snapshot(&self) -> Result<Snapshot, AudioError> {
        let (server, sinks, sources, inputs) = tokio::try_join!(
            self.query::<ServerInfo>(&Command::GetServerInfo),
            self.query::<proto::SinkInfoList>(&Command::GetSinkInfoList),
            self.query::<proto::SourceInfoList>(&Command::GetSourceInfoList),
            self.query::<proto::SinkInputInfoList>(&Command::GetSinkInputInfoList),
        )?;
        Ok(snapshot_from(server, sinks, sources, inputs))
    }
}

/// One request between registering and its answer. Whatever way the future
/// ends, including being dropped, its `pending` entry goes; and if it ended
/// partway through writing its frame, the connection is not trusted again.
struct InFlight<'a> {
    shared: &'a Shared,
    reader: &'a tokio::task::AbortHandle,
    seq: u32,
    writing: AtomicBool,
}

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        self.shared.forget(self.seq);
        if self.writing.load(Ordering::Relaxed) {
            self.shared.die();
            self.reader.abort();
        }
    }
}

impl<S> Drop for Connection<S> {
    fn drop(&mut self) {
        self.reader.abort();
    }
}

// --- The backend -----------------------------------------------------------------

fn channel_volume(volume: &Volume) -> Result<ChannelVolume, AudioError> {
    if volume.channels().is_empty() {
        return Err(AudioError::Refused("a volume needs at least one channel".into()));
    }
    let mut cv = ChannelVolume::empty();
    for &raw in volume.channels() {
        cv.push(proto::Volume::from_u32_clamped(raw));
    }
    Ok(cv)
}

fn c_name(name: &str) -> Result<CString, AudioError> {
    CString::new(name).map_err(|_| AudioError::Refused("a device name can't contain a NUL".into()))
}

/// What the server listed before this crate filtered it. Only the live test
/// that shows the monitor filter has something to filter reads this.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawListing {
    /// Each sink's name and its monitor source's name.
    pub sinks: Vec<(String, Option<String>)>,
    /// Each source's name and whether it monitors a sink.
    pub sources: Vec<(String, bool)>,
    /// The names this crate lists as inputs, filtered from `sources`' own
    /// reply.
    pub inputs: Vec<String>,
}

/// The sound server over its socket. Connects lazily, and a failed connect is
/// never cached: every call that finds no live connection tries again.
///
/// Must be used from a tokio runtime: the reader is spawned with
/// `tokio::spawn`, so a caller on another executor would panic.
pub struct PulseBackend {
    client_name: String,
    /// Where to connect instead of where the environment says. Only tests.
    socket: Option<PathBuf>,
    connection: tokio::sync::Mutex<Option<Arc<Connection<UnixStream>>>>,
}

impl PulseBackend {
    /// `client_name` is what the server lists this program as. Cannot fail:
    /// nothing is connected until the first call.
    pub fn new(client_name: &str) -> PulseBackend {
        PulseBackend {
            client_name: client_name.to_string(),
            socket: None,
            connection: tokio::sync::Mutex::new(None),
        }
    }

    #[cfg(test)]
    fn with_socket_path(client_name: &str, path: PathBuf) -> PulseBackend {
        PulseBackend { socket: Some(path), ..PulseBackend::new(client_name) }
    }

    /// The unfiltered sink and source lists. For the live tier only.
    #[doc(hidden)]
    pub async fn raw_listing(&self) -> Result<RawListing, AudioError> {
        self.connection().await?.raw_listing().await
    }

    async fn connect(&self) -> Result<Connection<UnixStream>, AudioError> {
        let path = match &self.socket {
            Some(path) => path.clone(),
            None => match locate_socket(|k| std::env::var(k).ok(), is_socket) {
                Ok(path) => path,
                Err(none) => {
                    // The error a caller sees is the one for "not running";
                    // where it looked is for whoever is asking why.
                    tracing::debug!("{none}");
                    return Err(classify_connect(None, io::ErrorKind::NotFound.into()));
                }
            },
        };
        let stream = match tokio::time::timeout(TIMEOUT, UnixStream::connect(&path)).await {
            Err(_) => return Err(AudioError::TimedOut(TIMEOUT)),
            Ok(Err(e)) => return Err(classify_connect(Some(&path), e)),
            Ok(Ok(stream)) => stream,
        };
        let cookie = Cookie::read(pulseaudio::cookie_path_from_env());
        let connection = Connection::new(stream, TIMEOUT);
        connection.handshake(&self.client_name, &cookie).await?;
        Ok(connection)
    }

    /// The live connection, or a fresh one. A dead one is dropped, never
    /// reused, and a failure to connect is returned without being stored.
    async fn connection(&self) -> Result<Arc<Connection<UnixStream>>, AudioError> {
        let mut slot = self.connection.lock().await;
        if let Some(c) = slot.as_ref().filter(|c| !c.is_dead()) {
            return Ok(c.clone());
        }
        *slot = None;
        let fresh = Arc::new(self.connect().await?);
        *slot = Some(fresh.clone());
        Ok(fresh)
    }
}

#[async_trait::async_trait]
impl AudioBackend for PulseBackend {
    async fn snapshot(&self) -> Result<Snapshot, AudioError> {
        self.connection().await?.snapshot().await
    }

    async fn set_volume(&self, target: &Target, volume: &Volume) -> Result<(), AudioError> {
        let volume = channel_volume(volume)?;
        let command = match target {
            Target::Device(kind, name) => {
                let params = proto::SetDeviceVolumeParams {
                    device_index: None,
                    device_name: Some(c_name(name)?),
                    volume,
                };
                match kind {
                    DeviceKind::Output => Command::SetSinkVolume(params),
                    DeviceKind::Input => Command::SetSourceVolume(params),
                }
            }
            Target::Stream(index) => {
                Command::SetSinkInputVolume(proto::SetStreamVolumeParams { index: *index, volume })
            }
        };
        self.connection().await?.ack(&command).await
    }

    async fn set_muted(&self, target: &Target, muted: bool) -> Result<(), AudioError> {
        let command = match target {
            Target::Device(kind, name) => {
                let params = proto::SetDeviceMuteParams {
                    device_index: None,
                    device_name: Some(c_name(name)?),
                    mute: muted,
                };
                match kind {
                    DeviceKind::Output => Command::SetSinkMute(params),
                    DeviceKind::Input => Command::SetSourceMute(params),
                }
            }
            Target::Stream(index) => {
                Command::SetSinkInputMute(proto::SetStreamMuteParams { index: *index, mute: muted })
            }
        };
        self.connection().await?.ack(&command).await
    }

    async fn set_default(&self, kind: DeviceKind, name: &str) -> Result<(), AudioError> {
        let name = c_name(name)?;
        let command = match kind {
            DeviceKind::Output => Command::SetDefaultSink(name),
            DeviceKind::Input => Command::SetDefaultSource(name),
        };
        self.connection().await?.ack(&command).await
    }

    async fn watch(&self) -> Result<watch::Receiver<()>, AudioError> {
        Ok(self.connection().await?.changes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::fixtures::this_machine;
    use tokio::io::DuplexStream;

    fn cv(raw: &[u32]) -> ChannelVolume {
        let mut c = ChannelVolume::empty();
        for &r in raw {
            c.push(proto::Volume::from_u32_clamped(r));
        }
        c
    }

    fn cstr(s: &str) -> CString {
        CString::new(s).unwrap()
    }

    // The fixtures are this machine, 2026-12-01 (`pactl -f json list ...`).
    const ANALOG: &str = "alsa_output.pci-0000_c3_00.6.analog-stereo";
    const MIC: &str = "alsa_input.pci-0000_c3_00.6.analog-stereo";

    fn server() -> ServerInfo {
        ServerInfo {
            server_name: Some(cstr("PulseAudio (on PipeWire 1.6.11)")),
            server_version: Some(cstr("15.0.0")),
            default_sink_name: Some(cstr(ANALOG)),
            default_source_name: Some(cstr(MIC)),
            ..Default::default()
        }
    }

    fn analog_sink() -> SinkInfo {
        SinkInfo {
            index: 60,
            name: cstr(ANALOG),
            description: Some(cstr("Ryzen HD Audio Controller Analog Stereo")),
            cvolume: cv(&[49810, 49810]),
            monitor_source_index: Some(60),
            ..Default::default()
        }
    }

    fn analog_monitor() -> SourceInfo {
        SourceInfo {
            index: 60,
            name: cstr(&format!("{ANALOG}.monitor")),
            description: Some(cstr("Monitor of Ryzen HD Audio Controller Analog Stereo")),
            cvolume: cv(&[65536, 65536]),
            monitor_of_sink_index: Some(60),
            ..Default::default()
        }
    }

    fn microphone() -> SourceInfo {
        SourceInfo {
            index: 61,
            name: cstr(MIC),
            description: Some(cstr("Ryzen HD Audio Controller Analog Stereo")),
            cvolume: cv(&[6424, 6424]),
            monitor_of_sink_index: None,
            ..Default::default()
        }
    }

    /// The property keys come from `pactl -f json list clients` ("Claude" with
    /// binary "claude-desktop", a real case of name differing from binary), not
    /// from a sink input: nothing was playing when this was sampled. The live
    /// test `every_playing_stream_names_its_application` is what confirms
    /// pipewire-pulse carries them onto a sink input.
    fn claude_stream() -> SinkInputInfo {
        let mut props = Props::new();
        props.set(Prop::ApplicationName, cstr("Claude"));
        props.set(Prop::ApplicationProcessBinary, cstr("claude-desktop"));
        props.set(Prop::ApplicationProcessId, cstr("4242"));
        SinkInputInfo {
            index: 7,
            name: cstr("Playback"),
            sink_index: 60,
            cvolume: cv(&[65536, 65536]),
            props,
            has_volume: true,
            volume_writable: true,
            ..Default::default()
        }
    }

    // --- Decisions ----------------------------------------------------------

    #[test]
    fn a_sinks_monitor_is_never_offered_as_a_microphone() {
        // Index 60 is shared with the sink: indices are per facility.
        assert!(device_from_source(&analog_monitor()).is_none());
        let mic = device_from_source(&microphone()).unwrap();
        assert_eq!((mic.index, mic.volume.percent()), (61, 10));
    }

    #[test]
    fn a_device_with_no_description_is_called_by_its_name() {
        let mut sink = analog_sink();
        sink.description = None;
        assert_eq!(device_from_sink(&sink).description, ANALOG);
        sink.description = Some(cstr(""));
        assert_eq!(device_from_sink(&sink).description, ANALOG);
    }

    /// `pw-dump` on this machine had `default.configured.audio.sink` naming an
    /// HDMI sink that was not there, while the effective default was the analog
    /// one. The protocol reports the effective one, and that is the default.
    #[test]
    fn the_effective_default_is_shown_even_while_the_configured_one_is_absent() {
        let snap = snapshot_from(
            server(),
            vec![analog_sink()],
            vec![analog_monitor(), microphone()],
            vec![],
        );
        assert_eq!(snap.default_output().unwrap().name, ANALOG);
        assert_eq!(snap.default_input().unwrap().name, MIC);
        assert_eq!(snap.server, "PulseAudio (on PipeWire 1.6.11)");
        assert_eq!(snap.outputs.len(), 1);
        assert_eq!(snap.inputs.len(), 1, "the monitor is not an input");
        assert_eq!(snap.outputs[0].volume.percent(), 76);
        assert_eq!(snap, {
            let mut expected = this_machine();
            expected.streams.clear();
            expected
        });
    }

    #[test]
    fn a_stream_is_named_from_its_application_properties_not_its_title() {
        let stream = stream_from_sink_input(&claude_stream());
        assert_eq!(stream.app.name.as_deref(), Some("Claude"));
        assert_eq!(stream.app.binary.as_deref(), Some("claude-desktop"));
        assert_eq!(stream.app.pid, Some(4242));
        assert_eq!(stream.title, "Playback");
        assert_eq!(stream.output, 60);
        assert_eq!(stream.fallback_label(), "Claude");
    }

    #[test]
    fn a_stream_that_refuses_a_volume_is_not_adjustable() {
        let mut input = claude_stream();
        assert!(stream_from_sink_input(&input).adjustable);
        input.volume_writable = false;
        assert!(!stream_from_sink_input(&input).adjustable);
        input.volume_writable = true;
        input.has_volume = false;
        assert!(!stream_from_sink_input(&input).adjustable);
    }

    #[test]
    fn a_property_value_is_read_without_its_trailing_nul() {
        let mut props = Props::new();
        props.set(Prop::ApplicationName, cstr("waybar"));
        // `set` stores the value as the wire carries it, NUL included.
        assert_eq!(props.get(Prop::ApplicationName).unwrap().last(), Some(&0));
        assert_eq!(prop(&props, Prop::ApplicationName).as_deref(), Some("waybar"));
        assert_eq!(prop(&props, Prop::ApplicationProcessBinary), None);
    }

    #[test]
    fn no_such_entity_from_the_server_is_gone() {
        assert!(matches!(
            classify(ProtocolError::ServerError(PulseError::NoEntity)),
            AudioError::Gone
        ));
        assert!(matches!(
            classify(ProtocolError::ServerError(PulseError::AccessDenied)),
            AudioError::Refused(_)
        ));
        assert!(matches!(
            classify(ProtocolError::Io(io::ErrorKind::UnexpectedEof.into())),
            AudioError::Unavailable
        ));
        assert!(matches!(
            classify(ProtocolError::Io(io::ErrorKind::BrokenPipe.into())),
            AudioError::Unavailable
        ));
    }

    #[test]
    fn a_missing_socket_is_the_server_not_running_not_a_failure() {
        let path = Path::new("/run/user/1000/pulse/native");
        assert!(matches!(
            classify_connect(Some(path), io::ErrorKind::NotFound.into()),
            AudioError::Unavailable
        ));
        assert!(matches!(
            classify_connect(None, io::ErrorKind::PermissionDenied.into()),
            AudioError::Unavailable
        ));
    }

    #[test]
    fn a_server_that_refused_the_connection_is_not_running() {
        let path = Path::new("/run/user/1000/pulse/native");
        assert!(matches!(
            classify_connect(Some(path), io::ErrorKind::ConnectionRefused.into()),
            AudioError::Unavailable
        ));
        assert!(matches!(
            classify_connect(Some(path), io::ErrorKind::TimedOut.into()),
            AudioError::TimedOut(_)
        ));
        assert!(matches!(
            classify_connect(Some(path), io::ErrorKind::PermissionDenied.into()),
            AudioError::Refused(_)
        ));
    }

    // --- Transport against a hand-driven server -----------------------------

    /// The server's half of a `duplex`: reads a request frame as the client
    /// wrote it.
    async fn read_request(s: &mut DuplexStream) -> (u32, Command) {
        let mut head = [0u8; proto::DESCRIPTOR_SIZE];
        s.read_exact(&mut head).await.unwrap();
        let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let mut frame = head.to_vec();
        frame.resize(proto::DESCRIPTOR_SIZE + len, 0);
        s.read_exact(&mut frame[proto::DESCRIPTOR_SIZE..]).await.unwrap();
        proto::read_command_message(&mut Cursor::new(frame), proto::MAX_VERSION).unwrap()
    }

    async fn send_reply<R: CommandReply>(s: &mut DuplexStream, seq: u32, reply: &R) {
        let mut buf = Vec::new();
        proto::write_reply_message(&mut buf, seq, reply, proto::MAX_VERSION).unwrap();
        s.write_all(&buf).await.unwrap();
    }

    fn pair() -> (Connection<DuplexStream>, DuplexStream) {
        let (client, server) = tokio::io::duplex(1 << 16);
        (Connection::new(client, TIMEOUT), server)
    }

    #[tokio::test]
    async fn a_reply_reaches_the_request_with_its_sequence_number_not_the_oldest_waiting() {
        let (conn, mut srv) = pair();
        let serving = async {
            let (first, _) = read_request(&mut srv).await;
            let (second, _) = read_request(&mut srv).await;
            // Answered in the opposite order to the asking.
            send_reply(&mut srv, second, &vec![analog_sink()]).await;
            send_reply(&mut srv, first, &server()).await;
        };
        let (info, sinks, ()) = tokio::join!(
            conn.query::<ServerInfo>(&Command::GetServerInfo),
            conn.query::<proto::SinkInfoList>(&Command::GetSinkInfoList),
            serving,
        );
        assert_eq!(info.unwrap().default_sink_name, Some(cstr(ANALOG)));
        assert_eq!(sinks.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn an_event_between_replies_wakes_the_watch_and_answers_no_request() {
        let (conn, mut srv) = pair();
        let changes = conn.changes();
        assert!(!changes.has_changed().unwrap());

        let serving = async {
            let (seq, _) = read_request(&mut srv).await;
            let event = Command::SubscribeEvent(proto::SubscriptionEvent {
                event_facility: proto::SubscriptionEventFacility::Sink,
                event_type: proto::SubscriptionEventType::Changed,
                index: Some(60),
            });
            let mut buf = Vec::new();
            proto::write_command_message(&mut buf, u32::MAX, &event, proto::MAX_VERSION).unwrap();
            srv.write_all(&buf).await.unwrap();
            send_reply(&mut srv, seq, &server()).await;
        };
        let (info, ()) = tokio::join!(conn.query::<ServerInfo>(&Command::GetServerInfo), serving);

        // The request still got its own reply, and the event woke the watch.
        assert!(info.unwrap().default_sink_name.is_some());
        assert!(changes.has_changed().unwrap());
    }

    #[tokio::test]
    async fn a_frame_claiming_more_than_16_mib_is_refused_before_it_is_allocated() {
        let (conn, mut srv) = pair();
        let mut changes = conn.changes();
        let serving = async {
            let _ = read_request(&mut srv).await;
            // A descriptor that promises 4 GiB and then says nothing more: a
            // reader that tried to wait for the payload would hang here.
            let mut head = [0u8; proto::DESCRIPTOR_SIZE];
            head[0..4].copy_from_slice(&u32::MAX.to_be_bytes());
            head[4..8].copy_from_slice(&u32::MAX.to_be_bytes());
            srv.write_all(&head).await.unwrap();
        };
        let (result, ()) = tokio::join!(conn.query::<ServerInfo>(&Command::GetServerInfo), serving);
        assert!(matches!(result, Err(AudioError::Unavailable)));
        assert!(changes.changed().await.is_err(), "the watch ends with the connection");
        assert!(conn.is_dead());
    }

    #[tokio::test(start_paused = true)]
    async fn a_server_that_never_answers_is_timed_out_not_waited_on() {
        let (conn, _srv) = pair();
        let result = conn.query::<ServerInfo>(&Command::GetServerInfo).await;
        assert!(matches!(result, Err(AudioError::TimedOut(d)) if d == TIMEOUT));
        // A wedged server is not reused.
        assert!(conn.is_dead());
        assert!(matches!(
            conn.query::<ServerInfo>(&Command::GetServerInfo).await,
            Err(AudioError::Unavailable)
        ));
    }

    #[tokio::test]
    async fn a_closed_socket_answers_every_waiting_request_as_unavailable_and_ends_the_watch() {
        let (conn, mut srv) = pair();
        let mut changes = conn.changes();
        let serving = async {
            read_request(&mut srv).await;
            read_request(&mut srv).await;
            drop(srv);
        };
        let (a, b, ()) = tokio::join!(
            conn.query::<ServerInfo>(&Command::GetServerInfo),
            conn.query::<proto::SinkInfoList>(&Command::GetSinkInfoList),
            serving,
        );
        assert!(matches!(a, Err(AudioError::Unavailable)));
        assert!(matches!(b, Err(AudioError::Unavailable)));
        assert!(changes.changed().await.is_err());
    }

    #[tokio::test]
    async fn a_request_dropped_before_its_reply_leaves_nothing_pending() {
        let (conn, mut srv) = pair();
        let dropped = async {
            // Dropped by the select once the server has the request.
            tokio::select! {
                _ = conn.query::<ServerInfo>(&Command::GetServerInfo) => panic!("no reply was sent"),
                _ = read_request(&mut srv) => {}
            }
        };
        dropped.await;
        assert!(conn.shared.state.lock().unwrap().pending.is_empty());
        assert!(!conn.is_dead(), "a request abandoned after its write leaves the stream sound");

        // And the connection still works for the next one.
        let serving = async {
            let (seq, _) = read_request(&mut srv).await;
            send_reply(&mut srv, seq, &server()).await;
        };
        let (info, ()) = tokio::join!(conn.query::<ServerInfo>(&Command::GetServerInfo), serving);
        assert!(info.is_ok());
    }

    #[tokio::test]
    async fn a_request_dropped_mid_write_ends_the_connection_rather_than_desynchronising_it() {
        // A pipe too small for one frame: the write cannot finish until the
        // server reads, so the request is parked inside `write_all`.
        let (client, mut srv) = tokio::io::duplex(8);
        let conn = Connection::new(client, TIMEOUT);
        let mut request = Box::pin(conn.query::<ServerInfo>(&Command::GetServerInfo));
        tokio::select! {
            _ = &mut request => panic!("cannot complete with nobody reading"),
            _ = tokio::time::sleep(Duration::from_millis(50)) => {}
        }
        drop(request);

        assert!(conn.is_dead(), "half a frame is on the socket");
        assert!(conn.shared.state.lock().unwrap().pending.is_empty());
        assert!(matches!(
            conn.query::<ServerInfo>(&Command::GetServerInfo).await,
            Err(AudioError::Unavailable)
        ));
        let _ = &mut srv;
    }

    #[tokio::test]
    async fn a_server_error_reaches_only_the_request_it_answers() {
        let (conn, mut srv) = pair();
        let serving = async {
            let (seq, _) = read_request(&mut srv).await;
            let mut buf = Vec::new();
            proto::write_error(&mut buf, seq, &PulseError::NoEntity).unwrap();
            srv.write_all(&buf).await.unwrap();
        };
        let (result, ()) = tokio::join!(conn.ack(&Command::SetSinkInputMute(
            proto::SetStreamMuteParams { index: 999, mute: true }
        )), serving);
        assert!(matches!(result, Err(AudioError::Gone)));
        assert!(!conn.is_dead(), "an error answer is not a dead connection");
    }

    // --- A reply this crate cannot read ----------------------------------------

    /// A frame as a server would send it: descriptor, then `payload`.
    fn raw_frame(payload: &[u8]) -> Vec<u8> {
        let mut frame = vec![0u8; proto::DESCRIPTOR_SIZE];
        frame[0..4].copy_from_slice(&(payload.len() as u32).to_be_bytes());
        frame[4..8].copy_from_slice(&u32::MAX.to_be_bytes());
        frame.extend_from_slice(payload);
        frame
    }

    fn tagged(value: u32) -> Vec<u8> {
        let mut out = vec![b'L'];
        out.extend_from_slice(&value.to_be_bytes());
        out
    }

    /// Asks `request`, answers it with `bad`, and checks that the next request
    /// on the same connection is still served.
    async fn bad_answer_then_a_good_one(bad: impl FnOnce(u32) -> Vec<u8>) -> AudioError {
        let (conn, mut srv) = pair();
        let started = std::time::Instant::now();
        let serving = async {
            let (seq, _) = read_request(&mut srv).await;
            srv.write_all(&bad(seq)).await.unwrap();
        };
        let (result, ()) = tokio::join!(conn.query::<ServerInfo>(&Command::GetServerInfo), serving);
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "the request waited {:?}, which is the timeout and not an answer",
            started.elapsed()
        );
        assert!(!conn.is_dead(), "one reply this crate cannot read is not a dead connection");

        let serving = async {
            let (seq, _) = read_request(&mut srv).await;
            send_reply(&mut srv, seq, &server()).await;
        };
        let (next, ()) = tokio::join!(conn.query::<ServerInfo>(&Command::GetServerInfo), serving);
        assert!(next.is_ok(), "the connection serves the next request");
        result.expect_err("an unreadable reply is an error")
    }

    #[tokio::test]
    async fn a_reply_whose_body_cannot_be_parsed_answers_its_request_and_keeps_the_connection() {
        let refused = bad_answer_then_a_good_one(|seq| {
            // A valid header (reply, this sequence number), then a tag byte no
            // field uses.
            let mut payload = tagged(2);
            payload.extend(tagged(seq));
            payload.extend([b'?', 1, 2, 3]);
            raw_frame(&payload)
        })
        .await;
        match refused {
            AudioError::Refused(why) => assert!(why.contains("ServerInfo"), "names what was read: {why}"),
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn a_reply_cut_short_is_a_refusal_and_not_the_server_going_away() {
        // Header only, no body at all: reading the body hits the end of the
        // frame, which is an `UnexpectedEof` that must not read as "not running".
        let refused = bad_answer_then_a_good_one(|seq| {
            let mut payload = tagged(2);
            payload.extend(tagged(seq));
            raw_frame(&payload)
        })
        .await;
        assert!(matches!(refused, AudioError::Refused(_)), "got {refused:?}");
    }

    #[tokio::test]
    async fn an_error_answer_with_a_code_nobody_knows_still_answers_its_request() {
        let refused = bad_answer_then_a_good_one(|seq| {
            let mut payload = tagged(0);
            payload.extend(tagged(seq));
            payload.extend(tagged(9999));
            raw_frame(&payload)
        })
        .await;
        assert!(matches!(refused, AudioError::Refused(_)), "got {refused:?}");
    }

    #[tokio::test]
    async fn a_request_that_queued_for_the_writer_while_the_connection_died_writes_nothing() {
        let (conn, mut srv) = pair();
        let lock = conn.writer.lock().await;
        let request = conn.query::<ServerInfo>(&Command::GetServerInfo);
        let dying = async {
            // The request is now parked on the lock; the connection ends under it.
            tokio::time::sleep(Duration::from_millis(50)).await;
            conn.shared.die();
            drop(lock);
        };
        let (result, ()) = tokio::join!(request, dying);
        assert!(matches!(result, Err(AudioError::Unavailable)));
        drop(conn);
        let mut written = Vec::new();
        srv.read_to_end(&mut written).await.unwrap();
        assert!(written.is_empty(), "{} bytes were written to a dead connection", written.len());
    }

    // --- Where the socket is ---------------------------------------------------

    fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |key| vars.iter().find(|(k, _)| *k == key).map(|(_, v)| v.to_string())
    }

    #[test]
    fn the_socket_is_looked_for_in_the_documented_order() {
        let vars = [
            ("PULSE_SERVER", "unix:/srv/pulse/sock"),
            ("PULSE_RUNTIME_PATH", "/run/pa"),
            ("XDG_RUNTIME_DIR", "/run/user/1000"),
        ];
        assert_eq!(
            socket_candidates(env(&vars)),
            [
                PathBuf::from("/srv/pulse/sock"),
                PathBuf::from("/run/pa/native"),
                PathBuf::from("/run/user/1000/pulse/native"),
            ]
        );
    }

    #[test]
    fn a_remote_pulse_server_is_not_a_socket_candidate() {
        let vars = [("PULSE_SERVER", "tcp:host:4713"), ("XDG_RUNTIME_DIR", "/run/user/1000")];
        assert_eq!(socket_candidates(env(&vars)), [PathBuf::from("/run/user/1000/pulse/native")]);
    }

    #[test]
    fn a_stale_first_candidate_does_not_hide_the_second() {
        // Upstream's `socket_path_from_env` returns `None` here.
        let vars = [("PULSE_SERVER", "unix:/gone/native"), ("XDG_RUNTIME_DIR", "/run/user/1000")];
        let found = locate_socket(env(&vars), |p| p == Path::new("/run/user/1000/pulse/native"));
        assert_eq!(found, Ok(PathBuf::from("/run/user/1000/pulse/native")));
    }

    #[test]
    fn the_first_candidate_that_is_a_socket_wins() {
        let vars = [("PULSE_RUNTIME_PATH", "/run/pa"), ("XDG_RUNTIME_DIR", "/run/user/1000")];
        let found = locate_socket(env(&vars), |_| true);
        assert_eq!(found, Ok(PathBuf::from("/run/pa/native")));
    }

    #[test]
    fn no_socket_anywhere_lists_every_place_that_was_tried() {
        let vars = [("PULSE_SERVER", "unix:/gone/native"), ("XDG_RUNTIME_DIR", "/run/user/1000")];
        let none = locate_socket(env(&vars), |_| false).unwrap_err();
        let message = none.to_string();
        assert!(message.contains("/gone/native") && message.contains("/run/user/1000/pulse/native"), "{message}");
        let nothing = locate_socket(env(&[]), |_| true).unwrap_err();
        assert!(nothing.to_string().contains("XDG_RUNTIME_DIR"), "{nothing}");
    }

    #[test]
    fn a_directory_or_a_plain_file_is_not_a_socket() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!is_socket(dir.path()));
        let file = dir.path().join("native");
        std::fs::write(&file, b"").unwrap();
        assert!(!is_socket(&file));
        let bound = dir.path().join("real");
        let _listener = std::os::unix::net::UnixListener::bind(&bound).unwrap();
        assert!(is_socket(&bound));
    }

    // --- The cookie ------------------------------------------------------------

    #[test]
    fn no_cookie_file_is_no_cookie_and_nothing_to_explain() {
        assert!(matches!(Cookie::read(None), Cookie::Absent));
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(Cookie::read(Some(dir.path().join("cookie"))), Cookie::Absent));
        let refusal = Cookie::Absent.explain(AudioError::Refused("server error: AccessDenied".into()));
        assert!(matches!(&refusal, AudioError::Refused(m) if !m.contains("cookie")), "{refusal:?}");
    }

    #[test]
    fn a_cookie_of_the_right_size_is_sent() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cookie");
        std::fs::write(&path, [7u8; COOKIE_LEN]).unwrap();
        let cookie = Cookie::read(Some(path));
        assert_eq!(cookie.bytes(), vec![7u8; COOKIE_LEN]);
        assert!(!format!("{cookie:?}").contains('7'), "Debug never shows the bytes");
    }

    #[test]
    fn a_cookie_of_the_wrong_size_is_unusable_and_a_refusal_says_so_without_its_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cookie");
        std::fs::write(&path, b"hunter2-not-a-cookie").unwrap();
        let cookie = Cookie::read(Some(path.clone()));
        assert!(cookie.bytes().is_empty(), "a wrong-sized cookie is not sent");
        let refusal = cookie.explain(AudioError::Refused("server error: AccessDenied".into())).to_string();
        assert!(refusal.contains("wrong size") && refusal.contains(&path.display().to_string()), "{refusal}");
        assert!(!refusal.contains("hunter2") && !refusal.contains("20"), "no bytes, no length: {refusal}");
        assert!(!format!("{cookie:?}").contains("hunter2"));
    }

    #[test]
    fn a_cookie_that_is_a_directory_is_unusable_not_absent() {
        let dir = tempfile::tempdir().unwrap();
        let cookie = Cookie::read(Some(dir.path().to_path_buf()));
        assert!(matches!(cookie, Cookie::Unusable { .. }), "{cookie:?}");
        let refusal = cookie.explain(AudioError::Refused("server error: AccessDenied".into())).to_string();
        assert!(refusal.contains("could not be read"), "{refusal}");
    }

    #[test]
    fn an_unusable_cookie_never_turns_another_kind_of_failure_into_a_refusal() {
        let cookie = Cookie::Unusable { path: "/x".into(), reason: "could not be read".into() };
        assert!(matches!(cookie.explain(AudioError::Unavailable), AudioError::Unavailable));
    }

    // --- The backend ---------------------------------------------------------

    #[tokio::test]
    async fn a_failed_connect_is_tried_again_on_the_next_call() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("native");
        let backend = PulseBackend::with_socket_path("hyprforge-test", path.clone());

        assert!(matches!(backend.snapshot().await, Err(AudioError::Unavailable)));
        assert!(matches!(backend.snapshot().await, Err(AudioError::Unavailable)));

        // Now something is there. If the failure had been remembered, nothing
        // would ever connect to it.
        let listener = tokio::net::UnixListener::bind(&path).unwrap();
        let accepting = async {
            let (stream, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
                .await
                .expect("the third call never reached the socket")
                .unwrap();
            // A server that hangs up on the handshake: enough to be an error.
            drop(stream);
        };
        let (result, ()) = tokio::join!(backend.snapshot(), accepting);
        assert!(result.is_err());
    }
}
